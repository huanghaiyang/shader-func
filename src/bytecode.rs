//! shaderFunc 字节码与栈式虚拟机。
//!
//! 编译结果是一段扁平的指令序列，`funcs[0]` 是主程序，其余是用户用 `def`
//! 定义的函数。解释器每次求值一个像素：把 `uv / res / t / mouse / px` 作为
//! 只读 uniform 注入，在固定大小的值栈上执行指令，最后返回程序输出值。
//!
//! 设计要点：
//! - 值栈上同时存放「顶层 `let` 绑定」与「函数调用的参数 / 临时值」；
//! - 函数调用使用轻量帧（返回地址、函数序号、帧基址），支持递归；
//! - 每条指令都记录源码行号，运行时错误可以定位到行。

use crate::ast::BinOp;
use crate::builtins;
use crate::procedural::sd_polygon;
use crate::value::{Val, binop, swizzle, unop};

/// 单次求值允许的最大值栈深度（与 `CompiledShader::max_depth` 配合使用）。
pub const MAX_EVAL_DEPTH: u32 = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uniform {
    /// 归一化像素坐标（0..1，左下角为原点，y 向上）。
    Uv,
    /// 画布像素尺寸 (宽, 高)。
    Res,
    /// 动画时间（秒）。
    T,
    /// 鼠标位置（uv 空间，未移动过时为 (0.5, 0.5)）。
    Mouse,
    /// 单个像素在 uv 空间中的大小 (1/宽, 1/高)，用于抗锯齿。
    Px,
}

impl Uniform {
    pub fn name(self) -> &'static str {
        match self {
            Uniform::Uv => "uv",
            Uniform::Res => "res",
            Uniform::T => "t",
            Uniform::Mouse => "mouse",
            Uniform::Px => "px",
        }
    }

    pub fn from_name(name: &str) -> Option<Uniform> {
        match name {
            "uv" => Some(Uniform::Uv),
            "res" => Some(Uniform::Res),
            "t" => Some(Uniform::T),
            "mouse" => Some(Uniform::Mouse),
            "px" => Some(Uniform::Px),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Instr {
    /// 压入常量。
    Const(Val),
    /// 压入内置 uniform。
    Uniform(Uniform),
    /// 二元运算（弹出 b、a，压入 a op b）。
    Bin(BinOp),
    Neg,
    Not,
    /// 三元选择（弹出 条件、真值、假值，压入结果）。
    Select,
    /// 分量选择（`xyzw` / `rgba` 掩码，编码见 `value::encode_swizzle`）。
    Swizzle(u16),
    /// 读取当前函数帧的槽位（参数）。
    Load(u16),
    /// 读取主程序顶层 `let` 绑定的槽位（绝对下标）。
    LoadGlobal(u16),
    /// 调用内置函数（`id` 是 `builtins::BUILTINS` 的下标）。
    CallBuiltin { id: u16, argc: u8 },
    /// 调用用户函数（`funcs` 的下标）。
    CallUser(u16),
    /// 多边形 SDF（`lists` 的下标，栈顶弹出一个 vec2 点）。
    Poly(u16),
    /// 从当前函数返回（栈顶为返回值）。
    Ret,
}

#[derive(Clone, Debug)]
pub struct FuncInfo {
    pub name: String,
    pub entry: u32,
    pub argc: u8,
    /// 该函数体内值栈相对帧基址的最大深度（含参数）。
    pub max_depth: u32,
}

/// 编译后的着色器程序（只读、可被多线程共享）。
#[derive(Clone, Debug)]
pub struct CompiledShader {
    pub code: Vec<Instr>,
    /// 与 `code` 等长：每条指令对应的源码行号（1 起始）。
    pub lines: Vec<u32>,
    /// `funcs[0]` 是主程序。
    pub funcs: Vec<FuncInfo>,
    /// 多边形顶点表（`poly` 的常量顶点）。
    pub lists: Vec<Vec<[f32; 2]>>,
    /// 顶层 `let` 的数量（主程序求值结束时值栈上会保留这些槽位）。
    pub globals: u16,
    /// 整个程序的最大求值栈深度。
    pub max_depth: u32,
}

impl CompiledShader {
    pub fn instruction_count(&self) -> usize {
        self.code.len()
    }

    pub fn user_function_count(&self) -> usize {
        self.funcs.len().saturating_sub(1)
    }
}

/// 单像素求值时的 uniform 输入。
#[derive(Clone, Copy, Debug)]
pub struct Uniforms {
    pub uv: [f32; 2],
    pub res: [f32; 2],
    pub t: f32,
    pub mouse: [f32; 2],
    pub px: [f32; 2],
}

impl Uniforms {
    pub fn probe() -> Self {
        Uniforms {
            uv: [0.5, 0.5],
            res: [512.0, 512.0],
            t: 0.0,
            mouse: [0.5, 0.5],
            px: [1.0 / 512.0, 1.0 / 512.0],
        }
    }

    #[inline]
    fn value(&self, u: Uniform) -> Val {
        match u {
            Uniform::Uv => Val::vec2(self.uv[0], self.uv[1]),
            Uniform::Res => Val::vec2(self.res[0], self.res[1]),
            Uniform::T => Val::num(self.t),
            Uniform::Mouse => Val::vec2(self.mouse[0], self.mouse[1]),
            Uniform::Px => Val::vec2(self.px[0], self.px[1]),
        }
    }
}

/// 运行时错误（带源码行号）。
#[derive(Clone, Debug)]
pub struct ExecError {
    pub message: String,
    pub line: Option<u32>,
    pub ip: usize,
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "第 {line} 行：{}", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ExecError {}

#[derive(Clone, Copy)]
struct Frame {
    func: u16,
    ip: u32,
    base: u32,
}

/// 单线程求值器：在固定容量的值栈上逐条执行字节码。
/// 每个线程各自持有一个实例（内部缓冲可复用，避免逐像素分配）。
pub struct Evaluator<'a> {
    prog: &'a CompiledShader,
    stack: Vec<Val>,
    frames: Vec<Frame>,
    capacity: usize,
}

impl<'a> Evaluator<'a> {
    pub fn new(prog: &'a CompiledShader) -> Self {
        let capacity = (prog.max_depth as usize).max(16) + 8;
        Self {
            prog,
            stack: Vec::with_capacity(capacity),
            frames: Vec::with_capacity(32),
            capacity,
        }
    }

    pub fn program(&self) -> &'a CompiledShader {
        self.prog
    }

    #[inline]
    fn push(&mut self, v: Val, ip: usize) -> Result<(), ExecError> {
        if self.stack.len() >= self.capacity {
            return Err(self.err(
                format!("求值栈溢出（深度上限 {}，请检查表达式嵌套或递归）", self.capacity),
                ip,
            ));
        }
        self.stack.push(v);
        Ok(())
    }

    #[inline]
    fn pop(&mut self, ip: usize) -> Result<Val, ExecError> {
        self.stack
            .pop()
            .ok_or_else(|| self.err("内部错误：求值栈下溢".into(), ip))
    }

    fn err(&self, message: String, ip: usize) -> ExecError {
        ExecError {
            message,
            line: self.prog.lines.get(ip).copied(),
            ip,
        }
    }

    /// 求值一个像素，返回程序输出值。
    pub fn run(&mut self, u: Uniforms) -> Result<Val, ExecError> {
        let prog = self.prog;
        let code = &prog.code;
        let funcs = &prog.funcs;
        self.stack.clear();
        self.frames.clear();

        let mut cur_func: usize = 0;
        let mut base: usize = 0;
        let mut ip: usize = funcs[0].entry as usize;

        loop {
            let ins = match code.get(ip) {
                Some(i) => *i,
                None => return Err(self.err("内部错误：指令指针越界".into(), ip)),
            };
            match ins {
                Instr::Const(v) => self.push(v, ip)?,
                Instr::Uniform(uniform) => self.push(u.value(uniform), ip)?,
                Instr::Bin(op) => {
                    let b = self.pop(ip)?;
                    let a = self.pop(ip)?;
                    let r = binop(op, a, b).map_err(|m| self.err(m, ip))?;
                    self.push(r, ip)?;
                }
                Instr::Neg => {
                    let a = self.pop(ip)?;
                    let r = unop(crate::ast::UnOp::Neg, a).map_err(|m| self.err(m, ip))?;
                    self.push(r, ip)?;
                }
                Instr::Not => {
                    let a = self.pop(ip)?;
                    let r = unop(crate::ast::UnOp::Not, a).map_err(|m| self.err(m, ip))?;
                    self.push(r, ip)?;
                }
                Instr::Select => {
                    let cond = self.pop(ip)?;
                    let then_v = self.pop(ip)?;
                    let else_v = self.pop(ip)?;
                    if cond.n != 1 {
                        return Err(self.err(
                            format!(
                                "三元表达式 `? :` 的条件必须是 number，实际是 {}",
                                cond.type_name()
                            ),
                            ip,
                        ));
                    }
                    let r = if cond.v[0] != 0.0 { then_v } else { else_v };
                    self.push(r, ip)?;
                }
                Instr::Swizzle(mask) => {
                    let a = self.pop(ip)?;
                    let r = swizzle(a, mask).map_err(|m| self.err(m, ip))?;
                    self.push(r, ip)?;
                }
                Instr::Load(slot) => {
                    let idx = base + slot as usize;
                    let v = *self.stack.get(idx).ok_or_else(|| {
                        self.err("内部错误：读取了未初始化的函数参数槽位".into(), ip)
                    })?;
                    self.push(v, ip)?;
                }
                Instr::LoadGlobal(slot) => {
                    let v = *self.stack.get(slot as usize).ok_or_else(|| {
                        self.err("内部错误：读取了尚未初始化的顶层变量".into(), ip)
                    })?;
                    self.push(v, ip)?;
                }
                Instr::CallBuiltin { id, argc } => {
                    let argc = argc as usize;
                    if self.stack.len() < argc {
                        return Err(self.err("内部错误：内置函数参数不足".into(), ip));
                    }
                    let start = self.stack.len() - argc;
                    let info = builtins::info_by_index(id);
                    let result = builtins::eval(info, &self.stack[start..]).map_err(|m| self.err(m, ip));
                    self.stack.truncate(start);
                    let r = result?;
                    self.push(r, ip)?;
                }
                Instr::CallUser(idx) => {
                    let f = &funcs[idx as usize];
                    let argc = f.argc as usize;
                    if self.stack.len() < argc {
                        return Err(self.err("内部错误：函数参数不足".into(), ip));
                    }
                    if self.frames.len() >= 512 {
                        return Err(self.err(
                            format!("函数 `{}` 调用层数过深（超过 512 层，可能是无限递归）", f.name),
                            ip,
                        ));
                    }
                    self.frames.push(Frame {
                        func: cur_func as u16,
                        ip: (ip + 1) as u32,
                        base: base as u32,
                    });
                    base = self.stack.len() - argc;
                    cur_func = idx as usize;
                    ip = f.entry as usize;
                    continue;
                }
                Instr::Poly(list) => {
                    let p = self.pop(ip)?;
                    let p2 = p.as_vec2().ok_or_else(|| {
                        self.err(
                            format!("poly 的第 1 个参数 p 必须是 vec2，实际是 {}", p.type_name()),
                            ip,
                        )
                    })?;
                    let verts = &prog.lists[list as usize];
                    self.push(Val::num(sd_polygon(p2, verts)), ip)?;
                }
                Instr::Ret => {
                    let result = self.pop(ip)?;
                    self.stack.truncate(base);
                    self.push(result, ip)?;
                    match self.frames.pop() {
                        Some(f) => {
                            cur_func = f.func as usize;
                            ip = f.ip as usize;
                            base = f.base as usize;
                            continue;
                        }
                        None => return Ok(result),
                    }
                }
            }
            ip += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_roundtrip_names() {
        for u in [Uniform::Uv, Uniform::Res, Uniform::T, Uniform::Mouse, Uniform::Px] {
            assert_eq!(Uniform::from_name(u.name()), Some(u));
        }
        assert_eq!(Uniform::from_name("time"), None);
        let u = Uniforms::probe();
        assert_eq!(u.value(Uniform::T), Val::num(0.0));
        assert_eq!(u.value(Uniform::Uv), Val::vec2(0.5, 0.5));
    }
}