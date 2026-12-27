//! shaderFunc 编译器：把语法树编译为 [`CompiledShader`] 字节码。
//!
//! 编译期完成的工作：
//! - 变量解析：顶层 `let` → 全局槽位（`LoadGlobal`），函数参数 → 帧内槽位（`Load`）；
//! - 函数解析：`def` 先登记后编译，允许前向调用、递归与互相递归；
//! - 名字解析：用户函数优先于内置函数；未绑定变量时再认 uniform（uv / res / t / mouse / px）与常量 pi / tau / e；
//! - `poly` 的常量顶点表、方法调用语法糖（`p.rot(a)` 等价于 `rot(p, a)`）、分量选择掩码；
//! - 常量折叠：纯常量表达式在编译期算完，只留一个 `Const` 指令。

use std::collections::HashMap;

use crate::ast::{BinOp, Expr, Program, Stmt, UnOp};
use crate::builtins::{self, Builtin};
use crate::bytecode::{CompiledShader, FuncInfo, Instr, Uniform, MAX_EVAL_DEPTH};
use crate::lexer::{LineMap, Span};
use crate::value::{Val, binop, encode_swizzle, swizzle, unop};

#[derive(Clone, Debug)]
pub struct CompileError {
    pub message: String,
    pub span: Span,
}

impl CompileError {
    pub fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }
}

#[derive(Clone)]
struct FuncDecl {
    name: String,
    params: Vec<String>,
    body: Expr,
    /// 定义处可见的顶层 `let` 快照（名字 → 槽位）。
    visible_globals: HashMap<String, u16>,
    /// 定义处可见的常量顶点表快照（名字 → `lists` 下标）。
    visible_lists: HashMap<String, u16>,
}

struct Compiler<'a> {
    lm: &'a LineMap,
    code: Vec<Instr>,
    lines: Vec<u32>,
    lists: Vec<Vec<[f32; 2]>>,
    decls: Vec<FuncDecl>,
    decl_index: HashMap<String, u16>,
    funcs: Vec<FuncInfo>,

    // 主程序编译状态
    main_env: HashMap<String, u16>,
    main_list_env: HashMap<String, u16>,
    main_slot_next: u16,
    main_list_next: u16,

    // 当前编译上下文（主程序或某个函数体）
    cur_is_main: bool,
    cur_params: HashMap<String, u16>,
    cur_globals: HashMap<String, u16>,
    cur_lists: HashMap<String, u16>,
    cur_func_name: String,

    depth: i32,
    max_depth: i32,
}

/// 把已解析的程序编译成字节码。
pub fn compile_program(program: &Program, lm: &LineMap) -> Result<CompiledShader, CompileError> {
    let stmts = &program.stmts;

    // ── 第 1 遍：登记所有 def、常量顶点表与顶层变量槽位（为主程序与函数共享）──
    let mut decls: Vec<FuncDecl> = Vec::new();
    let mut decl_index: HashMap<String, u16> = HashMap::new();
    let mut visible_globals: HashMap<String, u16> = HashMap::new();
    let mut visible_lists: HashMap<String, u16> = HashMap::new();
    let mut lists: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut slot_count: u16 = 0;

    for stmt in stmts {
        match stmt {
            Stmt::Def {
                name,
                name_span,
                params,
                body,
                ..
            } => {
                if decl_index.contains_key(name) {
                    return Err(CompileError::at(
                        *name_span,
                        format!("函数 `{name}` 重复定义"),
                    ));
                }
                let mut seen = std::collections::HashSet::new();
                for p in params {
                    if !seen.insert(p.name.as_str()) {
                        return Err(CompileError::at(
                            p.span,
                            format!("函数 `{name}` 的参数 `{}` 重复", p.name),
                        ));
                    }
                }
                let idx = decls.len() as u16;
                decl_index.insert(name.clone(), idx);
                decls.push(FuncDecl {
                    name: name.clone(),
                    params: params.iter().map(|p| p.name.clone()).collect(),
                    body: body.clone(),
                    visible_globals: visible_globals.clone(),
                    visible_lists: visible_lists.clone(),
                });
            }
            Stmt::Let { name, value, .. } => {
                if is_poly_list_expr(value) {
                    let verts = eval_poly_list(value).map_err(|(m, sp)| CompileError::at(sp, m))?;
                    let idx = lists.len() as u16;
                    lists.push(verts);
                    visible_lists.insert(name.clone(), idx);
                    visible_globals.remove(name);
                } else {
                    visible_globals.insert(name.clone(), slot_count);
                    visible_lists.remove(name);
                    if slot_count == u16::MAX {
                        return Err(CompileError::at(
                            value.span(),
                            "顶层变量过多（超过 65535 个）",
                        ));
                    }
                    slot_count += 1;
                }
            }
            Stmt::Expr(_) => {}
        }
    }

    let mut c = Compiler {
        lm,
        code: Vec::new(),
        lines: Vec::new(),
        lists,
        decls,
        decl_index,
        funcs: vec![FuncInfo {
            name: "<main>".into(),
            entry: 0,
            argc: 0,
            max_depth: 0,
        }],
        main_env: HashMap::new(),
        main_list_env: HashMap::new(),
        main_slot_next: 0,
        main_list_next: 0,
        cur_is_main: true,
        cur_params: HashMap::new(),
        cur_globals: HashMap::new(),
        cur_lists: HashMap::new(),
        cur_func_name: String::new(),
        depth: 0,
        max_depth: 0,
    };

    // ── 第 2 遍：编译主程序 ──
    let last_idx = stmts.len() - 1;
    for (i, stmt) in stmts.iter().enumerate() {
        match stmt {
            Stmt::Def { span, .. } => {
                if i == last_idx {
                    return Err(CompileError::at(
                        *span,
                        "程序最后需要输出颜色表达式（`def` 只是定义函数，不产生输出）",
                    ));
                }
            }
            Stmt::Let {
                name, value, span, ..
            } => {
                if i == last_idx {
                    return Err(CompileError::at(
                        *span,
                        "程序最后需要输出颜色表达式（只有 `let` 不会产生输出，请在最后的 let 之后写一条颜色表达式）",
                    ));
                }
                if is_poly_list_expr(value) {
                    let idx = c.main_list_next;
                    c.main_list_next += 1;
                    c.main_env.remove(name);
                    c.main_list_env.insert(name.clone(), idx);
                } else {
                    c.compile_operand(value)?;
                    let slot = c.main_slot_next;
                    c.main_slot_next += 1;
                    c.main_env.remove(name);
                    c.main_list_env.remove(name);
                    c.main_env.insert(name.clone(), slot);
                }
            }
            Stmt::Expr(e) => {
                if i != last_idx {
                    return Err(CompileError::at(
                        e.span(),
                        "只有最后一条语句可以是输出表达式（前面的计算结果请用 let 绑定）",
                    ));
                }
                c.compile_operand(e)?;
            }
        }
    }
    c.emit(Instr::Ret, Span::default(), 0);
    c.funcs[0].max_depth = c.max_depth.max(0) as u32;

    // ── 第 3 遍：编译各用户函数体 ──
    let decl_count = c.decls.len();
    for idx in 0..decl_count {
        let d = c.decls[idx].clone();
        let entry = c.code.len() as u32;
        c.cur_is_main = false;
        c.cur_params = d
            .params
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i as u16))
            .collect();
        c.cur_globals = d.visible_globals.clone();
        c.cur_lists = d.visible_lists.clone();
        c.cur_func_name = d.name.clone();
        c.depth = d.params.len() as i32;
        c.max_depth = c.depth;
        c.compile_operand(&d.body)?;
        c.emit(Instr::Ret, d.body.span(), 0);
        c.funcs.push(FuncInfo {
            name: d.name.clone(),
            entry,
            argc: d.params.len() as u8,
            max_depth: c.max_depth.max(0) as u32,
        });
    }

    let max_depth = c
        .funcs
        .iter()
        .map(|f| f.max_depth)
        .max()
        .unwrap_or(0)
        .max(8);
    if max_depth > MAX_EVAL_DEPTH {
        return Err(CompileError::at(
            Span::default(),
            format!("表达式嵌套过深（求值栈深度 {max_depth} 超过上限 {MAX_EVAL_DEPTH}）"),
        ));
    }
    let globals = c.main_slot_next;
    debug_assert_eq!(globals, slot_count, "两遍扫描的顶层槽位数应当一致");

    Ok(CompiledShader {
        code: c.code,
        lines: c.lines,
        funcs: c.funcs,
        lists: c.lists,
        globals,
        max_depth,
    })
}

impl<'a> Compiler<'a> {
    fn emit(&mut self, ins: Instr, span: Span, delta: i32) {
        self.code.push(ins);
        self.lines.push(self.lm.line_of(span.start) as u32);
        self.depth += delta;
        if self.depth < 0 {
            self.depth = 0;
        }
        if self.depth > self.max_depth {
            self.max_depth = self.depth;
        }
    }

    fn is_bound(&self, name: &str) -> bool {
        if self.cur_is_main {
            self.main_env.contains_key(name)
        } else {
            self.cur_params.contains_key(name) || self.cur_globals.contains_key(name)
        }
    }

    /// 返回 `(是否帧内局部槽位, 槽位号)`。
    fn resolve_var(&self, name: &str) -> Option<(bool, u16)> {
        if self.cur_is_main {
            self.main_env.get(name).map(|s| (false, *s))
        } else if let Some(s) = self.cur_params.get(name) {
            Some((true, *s))
        } else {
            self.cur_globals.get(name).map(|s| (false, *s))
        }
    }

    /// 编译一个操作数：若能编译期折叠则直接生成 `Const`，否则生成代码把值压栈。
    fn compile_operand(&mut self, e: &Expr) -> Result<(), CompileError> {
        if let Some(v) = self.try_const(e)? {
            self.emit(Instr::Const(v), e.span(), 1);
            return Ok(());
        }
        self.compile_expr_code(e)
    }

    /// 常量折叠：不生成任何代码，仅在表达式完全由常量组成时返回计算结果。
    fn try_const(&self, e: &Expr) -> Result<Option<Val>, CompileError> {
        match e {
            Expr::Num(v, _) => Ok(Some(Val::num(*v))),
            Expr::Color(c, _) => Ok(Some(Val::vec3(c[0], c[1], c[2]))),
            Expr::Var(name, sp) => {
                if self.is_bound(name) {
                    return Ok(None);
                }
                match name.as_str() {
                    "pi" => Ok(Some(Val::num(std::f32::consts::PI))),
                    "tau" => Ok(Some(Val::num(std::f32::consts::TAU))),
                    "e" => Ok(Some(Val::num(std::f32::consts::E))),
                    _ => {
                        // uniform 与「未定义的变量」都不是编译期常量：统一交给 compile_expr_code，
                        // 由它区分 uniform、真正的未定义，以及「变量定义在函数之后」这种顺序问题。
                        let _ = sp;
                        Ok(None)
                    }
                }
            }
            Expr::List(items, sp) => {
                // 向量字面量：[a, b] → vec2，[a, b, c] → vec3，[a, b, c, d] → vec4
                if items.iter().any(|it| matches!(it, Expr::List(..))) {
                    return Err(CompileError::at(
                        *sp,
                        "嵌套列表只能用作 `poly(p, [[x, y], ...])` 的顶点表，或先用 let 绑定成常量顶点表",
                    ));
                }
                if items.len() < 2 || items.len() > 4 {
                    return Err(CompileError::at(
                        *sp,
                        format!(
                            "向量字面量需要 2~4 个元素，当前有 {} 个（单个数字请直接写数字）",
                            items.len()
                        ),
                    ));
                }
                let mut vals = Vec::with_capacity(items.len());
                for it in items {
                    match self.try_const(it)? {
                        Some(v) => vals.push(v),
                        None => return Ok(None),
                    }
                }
                let info = builtins::lookup(vec_ctor_name(items.len())).unwrap();
                let r = builtins::eval(info, &vals).map_err(|m| CompileError::at(*sp, m))?;
                Ok(Some(r))
            }
            Expr::Unary { op, inner, span } => match self.try_const(inner)? {
                Some(v) => {
                    let r = unop(*op, v).map_err(|m| CompileError::at(*span, m))?;
                    Ok(Some(r))
                }
                None => Ok(None),
            },
            Expr::Bin {
                op, lhs, rhs, span,
            } => match (self.try_const(lhs)?, self.try_const(rhs)?) {
                (Some(a), Some(b)) => {
                    let r = binop(*op, a, b).map_err(|m| CompileError::at(*span, m))?;
                    Ok(Some(r))
                }
                _ => Ok(None),
            },
            Expr::Ternary {
                cond, then, els, span,
            } => match (self.try_const(cond)?, self.try_const(then)?, self.try_const(els)?) {
                (Some(c), Some(a), Some(b)) => {
                    if c.n != 1 {
                        return Err(CompileError::at(
                            *span,
                            format!(
                                "三元表达式 `? :` 的条件必须是 number，实际是 {}",
                                c.type_name()
                            ),
                        ));
                    }
                    Ok(Some(if c.v[0] != 0.0 { a } else { b }))
                }
                _ => Ok(None),
            },
            Expr::Swizzle { recv, mask, span } => match self.try_const(recv)? {
                Some(v) => {
                    let code = encode_swizzle(mask).map_err(|m| CompileError::at(*span, m))?;
                    let r = swizzle(v, code).map_err(|m| CompileError::at(*span, m))?;
                    Ok(Some(r))
                }
                None => Ok(None),
            },
            Expr::Call {
                name,
                name_span,
                args,
                span,
            } => {
                let refs: Vec<&Expr> = args.iter().collect();
                self.try_const_call(name, *name_span, &refs, *span)
            }
            Expr::Method {
                recv,
                name,
                name_span,
                args,
                span,
            } => {
                let mut refs: Vec<&Expr> = Vec::with_capacity(args.len() + 1);
                refs.push(recv.as_ref());
                refs.extend(args.iter());
                self.try_const_call(name, *name_span, &refs, *span)
            }
        }
    }

    fn try_const_call(
        &self,
        name: &str,
        name_span: Span,
        args: &[&Expr],
        span: Span,
    ) -> Result<Option<Val>, CompileError> {
        // 用户函数不内联（保持函数的动态语义，也支持递归）
        if self.decl_index.contains_key(name) {
            return Ok(None);
        }
        let Some(info) = builtins::lookup(name) else {
            return Err(CompileError::at(
                name_span,
                format!("未定义的函数 `{name}`"),
            ));
        };
        if !info.arities.contains(&(args.len() as u8)) {
            return Err(arity_error(info, args.len(), span));
        }
        if info.id == Builtin::Poly {
            return Ok(None);
        }
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            match self.try_const(a)? {
                Some(v) => vals.push(v),
                None => return Ok(None),
            }
        }
        let r = builtins::eval(info, &vals).map_err(|m| CompileError::at(span, m))?;
        Ok(Some(r))
    }

    /// 生成非恒定表达式的求值代码（结果压入值栈）。
    fn compile_expr_code(&mut self, e: &Expr) -> Result<(), CompileError> {
        match e {
            Expr::Num(v, sp) => self.emit(Instr::Const(Val::num(*v)), *sp, 1),
            Expr::Color(c, sp) => self.emit(Instr::Const(Val::vec3(c[0], c[1], c[2])), *sp, 1),
            Expr::Var(name, sp) => {
                if let Some((is_local, slot)) = self.resolve_var(name) {
                    if is_local {
                        self.emit(Instr::Load(slot), *sp, 1);
                    } else {
                        self.emit(Instr::LoadGlobal(slot), *sp, 1);
                    }
                    return Ok(());
                }
                if let Some(u) = Uniform::from_name(name) {
                    self.emit(Instr::Uniform(u), *sp, 1);
                    return Ok(());
                }
                match name.as_str() {
                    "pi" => self.emit(Instr::Const(Val::num(std::f32::consts::PI)), *sp, 1),
                    "tau" => self.emit(Instr::Const(Val::num(std::f32::consts::TAU)), *sp, 1),
                    "e" => self.emit(Instr::Const(Val::num(std::f32::consts::E)), *sp, 1),
                    _ => {
                        if !self.cur_is_main && self.main_env.contains_key(name) {
                            return Err(CompileError::at(
                                *sp,
                                format!(
                                    "变量 `{name}` 定义在函数 `{}` 之后，函数内看不到它（请把 `let {name} = ...;` 移到 def 之前）",
                                    self.cur_func_name
                                ),
                            ));
                        }
                        return Err(CompileError::at(*sp, format!("未定义的变量 `{name}`")));
                    }
                }
            }
            Expr::List(items, sp) => {
                if items.iter().any(|it| matches!(it, Expr::List(..))) {
                    return Err(CompileError::at(
                        *sp,
                        "嵌套列表只能用作 `poly(p, [[x, y], ...])` 的顶点表，或先用 let 绑定成常量顶点表",
                    ));
                }
                if items.len() < 2 || items.len() > 4 {
                    return Err(CompileError::at(
                        *sp,
                        format!(
                            "向量字面量需要 2~4 个元素，当前有 {} 个（单个数字请直接写数字）",
                            items.len()
                        ),
                    ));
                }
                for it in items {
                    self.compile_operand(it)?;
                }
                let info = builtins::lookup(vec_ctor_name(items.len())).unwrap();
                self.emit(
                    Instr::CallBuiltin {
                        id: info.id as u16,
                        argc: items.len() as u8,
                    },
                    *sp,
                    1 - items.len() as i32,
                );
            }
            Expr::Unary { op, inner, span } => {
                self.compile_operand(inner)?;
                let ins = match op {
                    UnOp::Neg => Instr::Neg,
                    UnOp::Not => Instr::Not,
                };
                self.emit(ins, *span, 0);
            }
            Expr::Bin {
                op, lhs, rhs, span,
            } => {
                self.compile_operand(lhs)?;
                self.compile_operand(rhs)?;
                self.emit(Instr::Bin(*op), *span, -1);
            }
            Expr::Ternary {
                cond, then, els, span,
            } => {
                self.compile_operand(cond)?;
                self.compile_operand(then)?;
                self.compile_operand(els)?;
                self.emit(Instr::Select, *span, -2);
            }
            Expr::Swizzle { recv, mask, span } => {
                let code = encode_swizzle(mask).map_err(|m| CompileError::at(*span, m))?;
                self.compile_operand(recv)?;
                self.emit(Instr::Swizzle(code), *span, 0);
            }
            Expr::Call {
                name,
                name_span,
                args,
                span,
            } => {
                let refs: Vec<&Expr> = args.iter().collect();
                self.compile_call(name, *name_span, &refs, *span)?;
            }
            Expr::Method {
                recv,
                name,
                name_span,
                args,
                span,
            } => {
                let mut refs: Vec<&Expr> = Vec::with_capacity(args.len() + 1);
                refs.push(recv.as_ref());
                refs.extend(args.iter());
                self.compile_call(name, *name_span, &refs, *span)?;
            }
        }
        Ok(())
    }

    fn compile_call(
        &mut self,
        name: &str,
        name_span: Span,
        args: &[&Expr],
        span: Span,
    ) -> Result<(), CompileError> {
        // 1) 用户函数优先（允许用户函数遮挡同名内置函数）
        if let Some(&idx) = self.decl_index.get(name) {
            let want = self.decls[idx as usize].params.len();
            if want != args.len() {
                return Err(CompileError::at(
                    span,
                    format!("函数 `{name}` 需要 {want} 个参数，实际传入了 {} 个", args.len()),
                ));
            }
            for a in args {
                self.compile_operand(a)?;
            }
            self.emit(Instr::CallUser(idx + 1), span, 1 - args.len() as i32);
            return Ok(());
        }
        // 2) 内置函数
        let Some(info) = builtins::lookup(name) else {
            return Err(CompileError::at(name_span, format!("未定义的函数 `{name}`")));
        };
        if !info.arities.contains(&(args.len() as u8)) {
            return Err(arity_error(info, args.len(), span));
        }
        // 3) poly：第 2 个参数必须是常量顶点表
        if info.id == Builtin::Poly {
            self.compile_operand(args[0])?;
            let list_idx = self.resolve_list(args[1])?;
            self.emit(Instr::Poly(list_idx), span, 0);
            return Ok(());
        }
        // 4) 普通内置函数
        for a in args {
            self.compile_operand(a)?;
        }
        self.emit(
            Instr::CallBuiltin {
                id: info.id as u16,
                argc: args.len() as u8,
            },
            span,
            1 - args.len() as i32,
        );
        Ok(())
    }

    fn resolve_list(&mut self, e: &Expr) -> Result<u16, CompileError> {
        match e {
            Expr::List(..) => {
                let verts = eval_poly_list(e).map_err(|(m, sp)| CompileError::at(sp, m))?;
                let idx = self.lists.len() as u16;
                self.lists.push(verts);
                Ok(idx)
            }
            Expr::Var(name, sp) => {
                let found = if self.cur_is_main {
                    self.main_list_env.get(name)
                } else {
                    self.cur_lists.get(name)
                };
                found.copied().ok_or_else(|| {
                    CompileError::at(
                        *sp,
                        format!(
                            "`{name}` 不是常量顶点表（需要先写 `let {name} = [[x, y], ...];`，坐标必须是数字常量）"
                        ),
                    )
                })
            }
            other => Err(CompileError::at(
                other.span(),
                "poly 的第 2 个参数必须是常量顶点表 `[[x, y], ...]`（或指向它的变量名）",
            )),
        }
    }
}

fn vec_ctor_name(len: usize) -> &'static str {
    match len {
        2 => "vec2",
        3 => "vec3",
        _ => "vec4",
    }
}

/// 是否是「常量顶点表」写法：外层列表的每个元素都是列表（如 `[[x, y], ...]`）。
fn is_poly_list_expr(e: &Expr) -> bool {
    matches!(e, Expr::List(items, _) if !items.is_empty() && items.iter().all(|it| matches!(it, Expr::List(..))))
}

fn arity_error(info: &builtins::BuiltinInfo, got: usize, span: Span) -> CompileError {
    let want = info
        .arities
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(" 或 ");
    CompileError::at(
        span,
        format!(
            "`{}` 的参数个数应为 {want} 个，实际传入了 {got} 个（签名：{}）",
            info.name, info.sig
        ),
    )
}

/// 顶点表中的单个坐标：只接受数字字面量与它们的四则 / 幂运算。
fn eval_const_num(e: &Expr) -> Option<f32> {
    match e {
        Expr::Num(v, _) => Some(*v),
        Expr::Unary {
            op: UnOp::Neg,
            inner,
            ..
        } => eval_const_num(inner).map(|x| -x),
        Expr::Bin { op, lhs, rhs, .. } => {
            let a = eval_const_num(lhs)?;
            let b = eval_const_num(rhs)?;
            match op {
                BinOp::Add => Some(a + b),
                BinOp::Sub => Some(a - b),
                BinOp::Mul => Some(a * b),
                BinOp::Div => Some(a / b),
                BinOp::Pow => Some(a.powf(b)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// 把 `[[x, y], ...]` 形式的常量顶点表解析成点列表。
fn eval_poly_list(e: &Expr) -> Result<Vec<[f32; 2]>, (String, Span)> {
    let Expr::List(items, span) = e else {
        return Err(("poly 的顶点表必须是列表字面量 [[x, y], ...]".to_string(), e.span()));
    };
    if items.len() < 3 {
        return Err((
            format!("多边形至少需要 3 个顶点，当前只有 {} 个", items.len()),
            *span,
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let Expr::List(pair, pspan) = it else {
            return Err((
                "顶点必须写成 `[x, y]` 两个数字".to_string(),
                it.span(),
            ));
        };
        if pair.len() != 2 {
            return Err((
                format!("每个顶点必须是 `[x, y]` 两个数字，当前有 {} 个", pair.len()),
                *pspan,
            ));
        }
        let x = eval_const_num(&pair[0]).ok_or_else(|| {
            ("顶点坐标必须是数字常量（可用 - + * / ** 组合）".to_string(), pair[0].span())
        })?;
        let y = eval_const_num(&pair[1]).ok_or_else(|| {
            ("顶点坐标必须是数字常量（可用 - + * / ** 组合）".to_string(), pair[1].span())
        })?;
        out.push([x, y]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::LineMap;
    use crate::parser::parse_program;

    fn compile_src(src: &str) -> Result<CompiledShader, CompileError> {
        let prog = parse_program(src).map_err(|e| CompileError::at(e.span, e.message))?;
        let lm = LineMap::new(src);
        compile_program(&prog, &lm)
    }

    #[test]
    fn compiles_basic_program() {
        let c = compile_src("let a = 1;\nlet b = a + 2 * 3;\nvec3(a, b, 0)").unwrap();
        assert_eq!(c.globals, 2);
        assert!(c.instruction_count() > 0);
        assert!(c.code.iter().any(|i| matches!(i, Instr::Uniform(Uniform::Uv)) == false));
        // 2 * 3 与 a + 2*3 中的 2*3 被折叠
        assert!(c.code.iter().filter(|i| matches!(i, Instr::Const(_))).count() >= 2);
    }

    #[test]
    fn constant_folding_reduces_code() {
        let c = compile_src("vec3(sin(pi / 2), 2 ** 3, 1 + 2)").unwrap();
        // 整个表达式都折叠成一条 Const + Ret
        match c.code[0] {
            Instr::Const(v) => assert!((v.v[0] - 1.0).abs() < 1e-6 && (v.v[1] - 8.0).abs() < 1e-6 && (v.v[2] - 3.0).abs() < 1e-6),
            _ => panic!("应当折叠成常量，实际是 {:?}", c.code[0]),
        }
    }

    #[test]
    fn functions_can_be_forward_referenced_and_recursive() {
        let src = "def main_color() = helper(3);\n\ndef helper(n) = n;\nmain_color()";
        let c = compile_src(src).unwrap();
        assert_eq!(c.user_function_count(), 2);
        // 递归函数定义（不调用）也能编译
        let c2 = compile_src("def f(n) = n < 1 ? 0 : f(n - 1) + 1;\nf(3)").unwrap();
        assert_eq!(c2.user_function_count(), 1);
    }

    #[test]
    fn global_visibility_errors_are_clear() {
        let err = compile_src("def f() = g;\nlet g = 1;\nf()").unwrap_err();
        assert!(err.message.contains("定义在函数"), "{}", err.message);
        let err = compile_src("nope + 1").unwrap_err();
        assert!(err.message.contains("未定义的变量"), "{}", err.message);
        let err = compile_src("foo(1)").unwrap_err();
        assert!(err.message.contains("未定义的函数"), "{}", err.message);
    }

    #[test]
    fn arity_and_poly_lists_checked() {
        let err = compile_src("circle(uv)").unwrap_err();
        assert!(err.message.contains("参数个数"), "{}", err.message);
        let ok = compile_src("let tri = [[-0.5, -0.5], [0.5, -0.5], [0.0, 0.5]];\npoly(uv - 0.5, tri)").unwrap();
        assert_eq!(ok.lists.len(), 1);
        let ok2 = compile_src("poly(uv - 0.5, [[-0.5, -0.5], [0.5, -0.5], [0.0, 0.5]])").unwrap();
        assert_eq!(ok2.lists.len(), 1);
        let err = compile_src("poly(uv, [[0, 0], [1, 1]])").unwrap_err();
        assert!(err.message.contains("至少需要 3 个顶点"), "{}", err.message);
        let err = compile_src("let x = 1;\npoly(uv, x)").unwrap_err();
        assert!(err.message.contains("常量顶点表"), "{}", err.message);
    }

    #[test]
    fn method_syntax_desugars_to_first_arg_call() {
        let c1 = compile_src("(uv - 0.5).rot(t)").unwrap();
        let c2 = compile_src("rot(uv - 0.5, t)").unwrap();
        assert_eq!(c1.code.len(), c2.code.len());
    }

    #[test]
    fn middle_expression_statements_are_rejected() {
        let err = compile_src("1 + 2;\nvec3(1, 0, 0)").unwrap_err();
        assert!(err.message.contains("最后一条语句"), "{}", err.message);
        let err = compile_src("let a = 1;\ndef f(x) = x;").unwrap_err();
        assert!(err.message.contains("输出"), "{}", err.message);
    }

    #[test]
    fn error_lines_follow_source() {
        let err = compile_src("let a = 1;\nlet b = a + 1;\nnope").unwrap_err();
        assert_eq!(err.span.start, 26);
        let lm = LineMap::new("let a = 1;\nlet b = a + 1;\nnope");
        assert_eq!(lm.line_of(err.span.start), 3);
    }
}