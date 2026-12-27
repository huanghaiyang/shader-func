//! shaderFunc 词法分析器：把源码切成带位置区间的词法单元。
//!
//! 语言中的词法：
//! - 数字：`1`、`0.5`、`.25`、`1.5e-3`
//! - 颜色：`#RGB` / `#RGBA` / `#RRGGBB` / `#RRGGBBAA`（透明度分量会被忽略，只取 RGB）
//! - 标识符：`[A-Za-z_][A-Za-z0-9_]*`（`let` / `def` 由语法分析器识别为关键字）
//! - 注释：`// 行注释` 与 `/* 块注释 */`
//! - 运算符与分隔符：`+ - * / % ** == != <= >= < > && || ! ? : . , ; ( ) [ ]`

/// 源码字节区间 `[start, end)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 合并两个区间（取并集）。
    pub fn join(self, other: Span) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

/// 词法单元类型。
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f32),
    /// `#RRGGBB` 颜色字面量，sRGB 分量（0..1）。
    Color([f32; 3]),
    Ident(String),

    Plus,
    Minus,
    Star,
    StarStar,
    Slash,
    Percent,

    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Semicolon,
    Colon,
    Question,
    Dot,

    Eq,
    EqEq,
    BangEq,
    Bang,
    Lt,
    Le,
    Gt,
    Ge,
    AmpAmp,
    PipePipe,

    Eof,
}

impl Tok {
    /// 用于错误提示的简短称呼。
    pub fn describe(&self) -> String {
        match self {
            Tok::Num(v) => format!("数字 `{v}`"),
            Tok::Color(_) => "颜色字面量".to_string(),
            Tok::Ident(name) => format!("`{name}`"),
            Tok::Plus => "`+`".into(),
            Tok::Minus => "`-`".into(),
            Tok::Star => "`*`".into(),
            Tok::StarStar => "`**`".into(),
            Tok::Slash => "`/`".into(),
            Tok::Percent => "`%`".into(),
            Tok::LParen => "`(`".into(),
            Tok::RParen => "`)`".into(),
            Tok::LBracket => "`[`".into(),
            Tok::RBracket => "`]`".into(),
            Tok::Comma => "`,`".into(),
            Tok::Semicolon => "`;`".into(),
            Tok::Colon => "`:`".into(),
            Tok::Question => "`?`".into(),
            Tok::Dot => "`.`".into(),
            Tok::Eq => "`=`".into(),
            Tok::EqEq => "`==`".into(),
            Tok::BangEq => "`!=`".into(),
            Tok::Bang => "`!`".into(),
            Tok::Lt => "`<`".into(),
            Tok::Le => "`<=`".into(),
            Tok::Gt => "`>`".into(),
            Tok::Ge => "`>=`".into(),
            Tok::AmpAmp => "`&&`".into(),
            Tok::PipePipe => "`||`".into(),
            Tok::Eof => "程序末尾".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct LexError {
    pub message: String,
    pub span: Span,
}

impl LexError {
    fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }
}

/// 源码行号 / 列号索引（按字节偏移换算，列号按字符数计，从 1 开始）。
pub struct LineMap {
    starts: Vec<usize>,
}

impl LineMap {
    pub fn new(src: &str) -> Self {
        let mut starts = vec![0usize];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        Self { starts }
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// 返回字节偏移所在的 1 起始行号（不需要源码文本）。
    pub fn line_of(&self, offset: usize) -> usize {
        let last = self.starts.last().copied().unwrap_or(0);
        let offset = offset.min(last.saturating_add(1));
        match self.starts.binary_search(&offset) {
            Ok(i) => i + 1,
            Err(i) => i.max(1),
        }
    }

    /// 返回 1 起始的 `(行, 列)`。
    pub fn line_col(&self, src: &str, offset: usize) -> (usize, usize) {
        let offset = offset.min(src.len());
        let line_idx = match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.starts[line_idx];
        let col = src[line_start..offset].chars().count() + 1;
        (line_idx + 1, col)
    }

    /// 第 `line_idx`（0 起始）行的字节区间（包含行尾换行符之前的部分）。
    pub fn line_range(&self, src: &str, line_idx: usize) -> (usize, usize) {
        let start = self.starts[line_idx.min(self.starts.len() - 1)];
        let end = if line_idx + 1 < self.starts.len() {
            self.starts[line_idx + 1]
        } else {
            src.len()
        };
        (start, end)
    }
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, LexError> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();

    // 跳过 UTF-8 BOM
    if src.starts_with('\u{feff}') {
        i += 3;
    }

    while i < len {
        let b = bytes[i];

        // 空白
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // 非 ASCII 空白（全角空格等）：按字符跳过
        if b >= 0x80 {
            let ch = src[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                i += ch.len_utf8();
                continue;
            }
        }

        // 注释
        if b == b'/' && i + 1 < len {
            if bytes[i + 1] == b'/' {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'*' {
                let start = i;
                i += 2;
                let mut closed = false;
                while i + 1 < len {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return Err(LexError::at(
                        Span::new(start, len),
                        "块注释没有闭合（缺少 `*/`）",
                    ));
                }
                continue;
            }
        }

        // 数字（含 .5 这种前导小数点写法）
        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            let mut seen_dot = false;
            while i < len {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !seen_dot {
                    // `1..2` 这类写法不合法；只把后面紧跟数字或结尾的点当小数点
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            // 指数部分
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                let save = i;
                let mut j = i + 1;
                if j < len && (bytes[j] == b'+' || bytes[j] == b'-') {
                    j += 1;
                }
                let digits_start = j;
                while j < len && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > digits_start {
                    i = j;
                } else {
                    i = save;
                }
            }
            let text = &src[start..i];
            let text = text.strip_suffix('.').unwrap_or(text);
            match text.parse::<f32>() {
                Ok(v) if v.is_finite() => out.push(Token {
                    tok: Tok::Num(v),
                    span: Span::new(start, i),
                }),
                _ => {
                    return Err(LexError::at(
                        Span::new(start, i),
                        format!("无效的数字字面量 `{}`", &src[start..i]),
                    ));
                }
            }
            continue;
        }

        // 颜色字面量 #RGB / #RGBA / #RRGGBB / #RRGGBBAA
        if b == b'#' {
            let start = i;
            let mut j = i + 1;
            while j < len && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            let digits = &src[start + 1..j];
            let n = digits.len();
            if n != 3 && n != 4 && n != 6 && n != 8 {
                return Err(LexError::at(
                    Span::new(start, j.max(start + 1)),
                    "颜色字面量格式应为 `#RGB` 或 `#RRGGBB`",
                ));
            }
            let hex = |k: usize| -> f32 {
                let s = &digits[k..k + 1];
                u8::from_str_radix(s, 16).unwrap_or(0) as f32 / 15.0
            };
            let byte = |k: usize| -> f32 {
                u8::from_str_radix(&digits[k..k + 2], 16).unwrap_or(0) as f32 / 255.0
            };
            let rgb = if n == 3 || n == 4 {
                [hex(0), hex(1), hex(2)]
            } else {
                [byte(0), byte(2), byte(4)]
            };
            out.push(Token {
                tok: Tok::Color(rgb),
                span: Span::new(start, j),
            });
            i = j;
            continue;
        }

        // 标识符
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Token {
                tok: Tok::Ident(src[start..i].to_string()),
                span: Span::new(start, i),
            });
            continue;
        }

        // 运算符 / 分隔符
        let start = i;
        let next = if i + 1 < len { bytes[i + 1] } else { 0 };
        let (tok, width) = match b {
            b'+' => (Tok::Plus, 1),
            b'-' => (Tok::Minus, 1),
            b'*' => {
                if next == b'*' {
                    (Tok::StarStar, 2)
                } else {
                    (Tok::Star, 1)
                }
            }
            b'/' => (Tok::Slash, 1),
            b'%' => (Tok::Percent, 1),
            b'(' => (Tok::LParen, 1),
            b')' => (Tok::RParen, 1),
            b'[' => (Tok::LBracket, 1),
            b']' => (Tok::RBracket, 1),
            b',' => (Tok::Comma, 1),
            b';' => (Tok::Semicolon, 1),
            b':' => (Tok::Colon, 1),
            b'?' => (Tok::Question, 1),
            b'.' => (Tok::Dot, 1),
            b'=' => {
                if next == b'=' {
                    (Tok::EqEq, 2)
                } else {
                    (Tok::Eq, 1)
                }
            }
            b'!' => {
                if next == b'=' {
                    (Tok::BangEq, 2)
                } else {
                    (Tok::Bang, 1)
                }
            }
            b'<' => {
                if next == b'=' {
                    (Tok::Le, 2)
                } else {
                    (Tok::Lt, 1)
                }
            }
            b'>' => {
                if next == b'=' {
                    (Tok::Ge, 2)
                } else {
                    (Tok::Gt, 1)
                }
            }
            b'&' if next == b'&' => (Tok::AmpAmp, 2),
            b'|' if next == b'|' => (Tok::PipePipe, 2),
            _ => {
                let ch = src[i..].chars().next().unwrap();
                return Err(LexError::at(
                    Span::new(start, start + ch.len_utf8()),
                    format!("无法识别的字符 `{ch}`"),
                ));
            }
        };
        i += width;
        out.push(Token {
            tok,
            span: Span::new(start, i),
        });
    }

    out.push(Token {
        tok: Tok::Eof,
        span: Span::new(len, len),
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Tok> {
        tokenize(src).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn numbers_and_colors() {
        let toks = kinds("1 0.5 .25 1.5e-2 #f80 #3366cc");
        assert_eq!(toks[0], Tok::Num(1.0));
        assert_eq!(toks[1], Tok::Num(0.5));
        assert_eq!(toks[2], Tok::Num(0.25));
        assert!((match toks[3] { Tok::Num(v) => v, _ => 0.0 } - 0.015).abs() < 1e-6);
        match toks[4] {
            Tok::Color(c) => {
                assert!((c[0] - 1.0).abs() < 1e-4);
                assert!((c[1] - 0x88 as f32 / 255.0).abs() < 1e-4);
                assert!((c[2] - 0.0).abs() < 1e-4);
            }
            _ => panic!("应当解析为颜色"),
        }
        match toks[5] {
            Tok::Color(c) => {
                assert!((c[0] - 0x33 as f32 / 255.0).abs() < 1e-4);
                assert!((c[1] - 0x66 as f32 / 255.0).abs() < 1e-4);
                assert!((c[2] - 0xcc as f32 / 255.0).abs() < 1e-4);
            }
            _ => panic!("应当解析为颜色"),
        }
    }

    #[test]
    fn comments_are_skipped() {
        let toks = kinds("1 // 注释\n /* 块注释 */ 2");
        assert_eq!(toks[0], Tok::Num(1.0));
        assert_eq!(toks[1], Tok::Num(2.0));
        assert_eq!(toks[2], Tok::Eof);
    }

    #[test]
    fn operators() {
        let toks = kinds("a ** b == c != d <= e >= f && g || !h");
        assert_eq!(toks[1], Tok::StarStar);
        assert_eq!(toks[3], Tok::EqEq);
        assert_eq!(toks[5], Tok::BangEq);
        assert_eq!(toks[7], Tok::Le);
        assert_eq!(toks[9], Tok::Ge);
        assert_eq!(toks[11], Tok::AmpAmp);
        assert_eq!(toks[13], Tok::PipePipe);
        assert_eq!(toks[14], Tok::Bang);
    }

    #[test]
    fn bad_inputs_report_spans() {
        let err = tokenize("1 @ 2").unwrap_err();
        assert_eq!(err.span.start, 2);
        assert!(err.message.contains('@'));
        let err = tokenize("/* 未闭合").unwrap_err();
        assert!(err.message.contains("块注释"));
        let err = tokenize("#12").unwrap_err();
        assert!(err.message.contains("颜色字面量"));
    }

    #[test]
    fn line_map_counts_chars_on_utf8_lines() {
        let src = "let 甲 = 1;\nlet 乙 = 2;\n";
        let lm = LineMap::new(src);
        assert_eq!(lm.line_col(src, 0), (1, 1));
        let off = src.find("乙").unwrap();
        assert_eq!(lm.line_col(src, off), (2, 5));
    }
}