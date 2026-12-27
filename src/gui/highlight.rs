//! shaderFunc 语法高亮：把源码切成首尾相接、覆盖全文的带色区段，交给 egui 的 layouter 生成 Galley。
//!
//! 这里做的是轻量的词法级着色（不依赖解析结果）：
//! 注释、颜色字面量、数字、关键字 `let`/`def`、uniform、常量、内置函数、用户函数名、运算符与标点。

use eframe::egui::text::{ByteIndex, LayoutJob, LayoutSection};
use eframe::egui::{self, Color32, FontFamily, FontId, TextFormat, Ui};
use fragforge::builtins;
use std::sync::Arc;

use super::theme;

/// 供 `TextEdit::layouter` 调用：按源码内容生成带语法高亮的 Galley（不自动折行）。
pub fn layout(ui: &Ui, text: &str, font_size: f32) -> Arc<egui::Galley> {
    ui.painter().layout_job(build_job(text, font_size))
}

/// 纯函数：生成语法高亮的 [`LayoutJob`]（方便单元测试）。
pub fn build_job(text: &str, font_size: f32) -> LayoutJob {
    let font = FontId::new(font_size, FontFamily::Monospace);
    let mut job = LayoutJob::simple(
        text.to_owned(),
        font.clone(),
        theme::syn_ident(),
        f32::INFINITY,
    );
    job.sections.clear();

    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut expect_def_name = false;

    let push = |job: &mut LayoutJob, start: usize, end: usize, color: Color32| {
        if end > start {
            job.sections.push(LayoutSection::new(
                ByteIndex(start)..ByteIndex(end),
                TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            ));
        }
    };

    while i < n {
        let b = bytes[i];
        let c = b as char;

        // 行注释 // ...
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            push(&mut job, start, i, theme::syn_comment());
            continue;
        }
        // 块注释 /* ... */
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            push(&mut job, start, i, theme::syn_comment());
            continue;
        }
        // 颜色字面量 #RGB / #RGBA / #RRGGBB / #RRGGBBAA
        if b == b'#' && i + 1 < n && (bytes[i + 1] as char).is_ascii_hexdigit() {
            let start = i;
            i += 1;
            while i < n && (bytes[i] as char).is_ascii_hexdigit() {
                i += 1;
            }
            push(&mut job, start, i, theme::syn_color());
            continue;
        }
        // 数字（含小数与科学计数法）
        if c.is_ascii_digit()
            || (b == b'.' && i + 1 < n && (bytes[i + 1] as char).is_ascii_digit())
        {
            let start = i;
            while i < n && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < n && (bytes[i] == b'e' || bytes[i] == b'E') {
                let mut j = i + 1;
                if j < n && (bytes[j] == b'+' || bytes[j] == b'-') {
                    j += 1;
                }
                if j < n && bytes[j].is_ascii_digit() {
                    i = j;
                    while i < n && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            push(&mut job, start, i, theme::syn_number());
            continue;
        }
        // 标识符 / 关键字
        if c.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < n && ((bytes[i] as char).is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let color = if word == "let" || word == "def" {
                expect_def_name = word == "def";
                theme::syn_keyword()
            } else if expect_def_name {
                expect_def_name = false;
                theme::syn_userfn()
            } else if matches!(word, "pi" | "tau" | "e") {
                theme::syn_const()
            } else if matches!(word, "uv" | "res" | "t" | "mouse" | "px") {
                theme::syn_uniform()
            } else if builtins::lookup(word).is_some() && followed_by_paren(bytes, i) {
                // 内置函数与内置方法（x.rot(a) 里的 rot 也带括号）
                theme::syn_builtin()
            } else if followed_by_paren(bytes, i) {
                // 用户函数调用或方法调用（不校验是否已定义，着色是词法级的）
                theme::syn_userfn()
            } else {
                theme::syn_ident()
            };
            push(&mut job, start, i, color);
            continue;
        }
        // 运算符
        if matches!(
            c,
            '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '!' | '&' | '|' | '?' | ':' | '.'
        ) {
            push(&mut job, i, i + 1, theme::syn_operator());
            i += 1;
            continue;
        }
        // 括号与标点
        if matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';') {
            push(&mut job, i, i + 1, theme::syn_punct());
            i += 1;
            continue;
        }
        // 空白与其它字符：连续的一段
        let start = i;
        while i < n {
            let nb = bytes[i];
            let ws = nb == b' ' || nb == b'\t' || nb == b'\n' || nb == b'\r';
            if !ws {
                break;
            }
            i += 1;
        }
        if i == start {
            // 单个无法识别的字符（如源码里的中文或非法字符）：按完整 UTF-8 字符前进，保证区段边界落在字符边界上
            i = (i + utf8_len(b)).min(n);
        }
        push(&mut job, start, i, theme::syn_ident());
    }

    job
}

/// 由首字节推断 UTF-8 字符的字节数（非法首字节按 1 处理）。
fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else if b >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

/// 跳过空白后下一个字节是否为 `(`。
fn followed_by_paren(bytes: &[u8], mut i: usize) -> bool {
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    i < bytes.len() && bytes[i] == b'('
}

#[cfg(test)]
mod tests {
    use super::*;
    use fragforge::examples;

    fn assert_covers(text: &str) {
        let job = build_job(text, 14.0);
        assert_eq!(job.text, text);
        let mut pos = 0usize;
        for sec in &job.sections {
            assert_eq!(sec.byte_range.start.0, pos, "区段之间出现缝隙或重叠");
            assert!(sec.byte_range.end.0 > pos, "出现空区段");
            pos = sec.byte_range.end.0;
        }
        assert_eq!(pos, text.len(), "区段没有覆盖全文");
        // 每个区段的边界都必须落在字符边界上（UTF-8 安全）
        for sec in &job.sections {
            assert!(text.is_char_boundary(sec.byte_range.start.0));
            assert!(text.is_char_boundary(sec.byte_range.end.0));
        }
    }

    #[test]
    fn sections_cover_all_examples_without_gaps() {
        for e in examples::EXAMPLES {
            assert_covers(e.source);
        }
    }

    #[test]
    fn sections_cover_tricky_inputs() {
        for src in [
            "",
            "   ",
            "\n\n",
            "let a = 1.5e-3; // 注释 #fff\n/* 块注释\n跨行 */ #ff00aa",
            "def f(x) = sin(x) + f(x - 1);",
            "p.rot(1.0).xy + 未识别的中文 + @",
            "#",
            "#zz",
            "1.",
            ".5",
            "x.e",
        ] {
            assert_covers(src);
        }
    }

    #[test]
    fn colors_classify_basic_tokens() {
        let src = "let c = #ff0000; sin(uv.x) % t";
        let job = build_job(src, 14.0);
        let color_at = |start: usize| {
            job.sections
                .iter()
                .find(|s| s.byte_range.start.0 <= start && start < s.byte_range.end.0)
                .map(|s| s.format.color)
                .unwrap()
        };
        let at = |needle: &str| color_at(src.find(needle).unwrap());
        assert_eq!(at("let"), theme::syn_keyword());
        assert_eq!(at("#ff0000"), theme::syn_color());
        assert_eq!(at("sin"), theme::syn_builtin());
        assert_eq!(at("uv"), theme::syn_uniform());
        assert_eq!(at("x"), theme::syn_ident());
        assert_eq!(at("%"), theme::syn_operator());
        // 末尾的 t（uniform）——用 rfind 避开 "let" 里的 t
        assert_eq!(color_at(src.rfind('t').unwrap()), theme::syn_uniform());
        // 未知标识符按普通标识符着色
        let job2 = build_job("foo(1)", 14.0);
        assert_eq!(job2.sections[0].format.color, theme::syn_userfn());
    }
}