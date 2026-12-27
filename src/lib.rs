//! FragForge 核心库：片元着色语言 **shaderFunc** 的词法 / 语法 / 编译 / 字节码虚拟机，
//! 以及逐像素软件渲染管线。
//!
//! 流水线：源码 → 词法分析 → 语法分析 → 编译为栈式字节码（含常量折叠）→
//! 每个像素在值栈上执行字节码 → RGBA 图像。渲染与 CPU / 显卡编程模型无关，纯 CPU 逐像素求值。
//!
//! 对外主要入口：
//! - [`check`]：语法 / 类型检查 + 几次探测求值（提前发现运行时类型错误），不渲染整图
//! - [`compile`]：编译为 [`CompiledShader`]
//! - [`render`] / [`render_compiled`]：按 [`RenderOptions`] 渲染为 RGBA 图像
//! - [`builtins::BUILTINS`]：内置函数速查表（GUI 速查面板与文档都由它生成）
//!
//! 语言要点（完整参考见 `docs/语言参考.md`）：
//! - 程序是一串语句，最后一条表达式的值就是像素颜色；没有循环、赋值与闭包
//! - `let 名 = 表达式;` 绑定局部变量，`def 名(参数...) = 表达式;` 定义函数（可递归、可互相调用）
//! - 值只有 number / vec2 / vec3 / vec4；标量会自动广播到向量分量
//! - uniform：`uv` `res` `t` `mouse` `px`；常量：`pi` `tau` `e`
//! - 输出：number → 灰度，vec3 → RGB，vec4 → RGBA

pub mod ast;
pub mod builtins;
pub mod bytecode;
pub mod compiler;
pub mod examples;
pub mod icon;
pub mod lexer;
pub mod parser;
pub mod procedural;
pub mod render;
pub mod value;

use std::time::Instant;

use crate::bytecode::{CompiledShader, Evaluator, Uniforms};
use crate::lexer::{LineMap, Span};
use crate::value::output_rgba;

pub use bytecode::ExecError;
pub use compiler::CompileError;
pub use parser::ParseError;
pub use render::{RenderError, RenderOptions, Rendered};

/// 一条面向用户的错误诊断：中文消息 + 可选的源码位置（行、列与高亮范围）。
#[derive(Clone, Debug)]
pub struct Diag {
    pub message: String,
    pub span: Option<Span>,
    /// 1 起始行号
    pub line: Option<usize>,
    /// 1 起始列号（按字符计）
    pub col: Option<usize>,
}

impl Diag {
    /// 没有位置的纯文本错误。
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span: None,
            line: None,
            col: None,
        }
    }

    /// 渲染成带行号、源码行与 `^^^` 指示的完整文本，例如：
    ///
    /// ```text
    /// 错误（第 2 行，第 12 列）：未定义的变量 `foo`
    ///   |
    /// 2 | let a = foo + 1;
    ///   |         ^^^
    /// ```
    pub fn render(&self, source: &str) -> String {
        let (Some(line), Some(col)) = (self.line, self.col) else {
            return format!("错误：{}", self.message);
        };
        let lm = LineMap::new(source);
        if line == 0 || line > lm.line_count() {
            return format!("错误（第 {line} 行）：{}", self.message);
        }
        let (ls, le) = lm.line_range(source, line - 1);
        let line_text = source[ls..le].trim_end_matches(['\n', '\r']);
        let line_no = line.to_string();
        let pad = " ".repeat(line_no.len());
        let mut out = format!(
            "错误（第 {line} 行，第 {col} 列）：{}\n{pad} |\n{line_no} | {line_text}\n{pad} | ",
            self.message
        );
        let (caret_start, caret_len) = match self.span {
            Some(sp) => {
                let a = sp.start.clamp(ls, le);
                let b = sp.end.clamp(a, le);
                let start = source[ls..a].chars().count();
                let len = source[a..b].chars().count().max(1);
                (start, len)
            }
            None => (col.saturating_sub(1), 1),
        };
        out.push_str(&" ".repeat(caret_start));
        out.push_str(&"^".repeat(caret_len));
        out
    }
}

impl std::fmt::Display for Diag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.line, self.col) {
            (Some(line), Some(col)) => write!(f, "第 {line} 行第 {col} 列：{}", self.message),
            (Some(line), None) => write!(f, "第 {line} 行：{}", self.message),
            _ => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for Diag {}

/// 检查通过后的统计信息（界面底部状态栏与 `fragforge-cli check` 会显示）。
#[derive(Clone, Debug)]
pub struct CheckInfo {
    /// 字节码指令总数（含用户函数与 `<main>`）
    pub instructions: usize,
    pub user_functions: usize,
    /// 顶层全局槽位数
    pub globals: u16,
    /// 求值栈峰值深度
    pub max_depth: u32,
    /// poly 多边形常量顶点表个数
    pub poly_lists: usize,
    /// 探测求值耗时（毫秒）
    pub probe_ms: f32,
}

fn diag_from_span(source: &str, lm: &LineMap, span: Span, message: String) -> Diag {
    let (line, col) = lm.line_col(source, span.start);
    Diag {
        message,
        span: Some(span),
        line: Some(line),
        col: Some(col),
    }
}

/// 编译源码为字节码。只报第一个语法 / 编译错误。
pub fn compile(source: &str) -> Result<CompiledShader, Diag> {
    let lm = LineMap::new(source);
    let program =
        parser::parse_program(source).map_err(|e| diag_from_span(source, &lm, e.span, e.message))?;
    compiler::compile_program(&program, &lm).map_err(|e| diag_from_span(source, &lm, e.span, e.message))
}

/// 把渲染期错误转成带源码位置的 [`Diag`]（运行时错误只有行号，插入符标在该行首个非空白字符处）。
pub fn diag_from_render_error(source: &str, err: &RenderError) -> Diag {
    let lm = LineMap::new(source);
    let mut message = err.message.clone();
    if let Some((x, y)) = err.pixel {
        message.push_str(&format!("（出错像素 x={x}, y={y}）"));
    }
    if let Some(line) = err.line {
        if line > 0 && (line as usize) <= lm.line_count() {
            let (ls, le) = lm.line_range(source, line as usize - 1);
            let indent = source[ls..le].chars().take_while(|c| c.is_whitespace()).count();
            return Diag {
                message,
                span: None,
                line: Some(line as usize),
                col: Some(indent + 1),
            };
        }
    }
    Diag {
        message,
        span: None,
        line: None,
        col: None,
    }
}

/// 在几个固定的像素 / 时间上试跑程序，提前发现运行时类型错误（例如把 vec2 传给了需要 number 的参数）。
/// 只求值不写图，耗时约等于渲染 3 个像素。
pub fn probe(compiled: &CompiledShader) -> Result<(), RenderError> {
    let w = 640.0f32;
    let h = 360.0f32;
    let probes = [
        Uniforms {
            uv: [0.5, 0.5],
            res: [w, h],
            t: 0.0,
            mouse: [0.5, 0.5],
            px: [1.0 / w, 1.0 / h],
        },
        Uniforms {
            uv: [0.13, 0.87],
            res: [w, h],
            t: 1.37,
            mouse: [0.2, 0.8],
            px: [1.0 / w, 1.0 / h],
        },
        Uniforms {
            uv: [0.91, 0.08],
            res: [w, h],
            t: 12.5,
            mouse: [0.9, 0.1],
            px: [1.0 / w, 1.0 / h],
        },
    ];
    let mut ev = Evaluator::new(compiled);
    for u in probes {
        let v = ev.run(u).map_err(|e| RenderError {
            message: e.message,
            line: e.line,
            pixel: None,
        })?;
        output_rgba(&v).map_err(|m| RenderError {
            message: m,
            line: None,
            pixel: None,
        })?;
    }
    Ok(())
}

/// 检查源码：编译 + 探测求值，并返回统计信息。不渲染整图，适合「改一行看一眼」的快速反馈。
pub fn check(source: &str) -> Result<CheckInfo, Diag> {
    let compiled = compile(source)?;
    let t0 = Instant::now();
    probe(&compiled).map_err(|e| diag_from_render_error(source, &e))?;
    let probe_ms = t0.elapsed().as_secs_f32() * 1000.0;
    Ok(CheckInfo {
        instructions: compiled.instruction_count(),
        user_functions: compiled.user_function_count(),
        globals: compiled.globals,
        max_depth: compiled.max_depth as u32,
        poly_lists: compiled.lists.len(),
        probe_ms,
    })
}

/// 编译并渲染整幅图像（渲染期错误会映射回源码行）。
pub fn render(source: &str, opts: &RenderOptions) -> Result<Rendered, Diag> {
    let compiled = compile(source)?;
    render::render_pixels(&compiled, opts).map_err(|e| diag_from_render_error(source, &e))
}

/// 用已编译的程序渲染整幅图像（逐像素并行求值）。
/// 适合动画预览 / 基准测试这种「编译一次、渲染很多帧」的场景；出错时用
/// [`diag_from_render_error`] 把 [`RenderError`] 转成带源码行的 [`Diag`]。
pub fn render_compiled(
    compiled: &CompiledShader,
    opts: &RenderOptions,
) -> Result<Rendered, RenderError> {
    render::render_pixels(compiled, opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_ok_reports_stats() {
        let info = check("let a = uv.x + 1.0;\nvec3(a, 0.5, 0.2)").unwrap();
        assert!(info.instructions >= 3);
        assert_eq!(info.user_functions, 0);
        assert_eq!(info.globals, 1);
    }

    #[test]
    fn diag_render_points_at_span() {
        let src = "let a = 1.0;\nlet b = foo + a;\nvec3(b, 0, 0)";
        let diag = check(src).unwrap_err();
        assert_eq!(diag.line, Some(2));
        assert_eq!(diag.col, Some(9));
        assert!(diag.message.contains("foo"), "{}", diag.message);
        let text = diag.render(src);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{text}");
        assert!(lines[0].starts_with("错误（第 2 行，第 9 列）"), "{text}");
        assert!(lines[2].starts_with("2 | let b = foo + a;"), "{text}");
        assert_eq!(lines[3], "  |         ^^^");
    }

    #[test]
    fn diag_render_for_runtime_type_error_shows_line() {
        let src = "let p = uv;\nlet d = circle(p, p);\nvec3(d, 0, 0)";
        let diag = check(src).unwrap_err();
        assert_eq!(diag.line, Some(2));
        let text = diag.render(src);
        assert!(text.contains("circle"), "{text}");
        assert!(text.contains("2 | let d = circle(p, p);"), "{text}");
    }

    #[test]
    fn output_type_errors_are_reported_by_check() {
        let diag = check("uv").unwrap_err();
        assert!(diag.message.contains("vec2"), "{}", diag.message);
        let diag = check("let a = 1.0;").unwrap_err();
        assert!(diag.message.contains("输出"), "{}", diag.message);
    }

    #[test]
    fn render_end_to_end() {
        let img = render(
            "let c = hsv(uv.x, 0.6, 1.0);\nc * (0.5 + 0.5 * uv.y)",
            &RenderOptions {
                width: 24,
                height: 16,
                ss: 2,
                time: 0.0,
                mouse: [0.5, 0.5],
            },
        )
        .unwrap();
        assert_eq!((img.width, img.height), (24, 16));
        assert_eq!(img.rgba.len(), 24 * 16 * 4);
    }

    #[test]
    fn runtime_error_inside_render_has_line_and_pixel() {
        let diag = render(
            "let p = uv;\nlet d = circle(p, p);\nvec3(d, 0, 0)",
            &RenderOptions {
                width: 8,
                height: 6,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(diag.line, Some(2));
        assert!(diag.message.contains("像素"), "{}", diag.message);
    }
}