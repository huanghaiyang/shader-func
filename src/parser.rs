//! shaderFunc 语法分析器：把词法单元解析为抽象语法树。
//!
//! 文法（优先级从低到高）：
//! ```text
//! program   := (let | def | expr ';'?)* EOF
//! let       := 'let' IDENT '=' expr ';'
//! def       := 'def' IDENT '(' (IDENT (',' IDENT)*)? ')' '=' expr ';'
//! expr      := ternary
//! ternary   := or ('?' expr ':' ternary)?
//! or        := and ('||' and)*
//! and       := equality ('&&' equality)*
//! equality  := compare (('==' | '!=') compare)*
//! compare   := additive (('<' | '<=' | '>' | '>=') additive)*
//! additive  := mul (('+' | '-') mul)*
//! mul       := unary (('*' | '/' | '%') unary)*
//! unary     := ('-' | '!') unary | power
//! power     := postfix ('**' unary)?
//! postfix   := primary ('.' IDENT ('(' args ')')?)*
//! primary   := NUM | COLOR | IDENT | IDENT '(' args ')' | '(' expr ')' | '[' list ']'
//! ```

use crate::ast::{BinOp, Expr, Param, Program, Stmt, UnOp};
use crate::lexer::{Span, Tok, Token, tokenize};

#[derive(Clone, Debug)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl ParseError {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }
}

pub fn parse_program(src: &str) -> Result<Program, ParseError> {
    let tokens = tokenize(src).map_err(|e| ParseError::new(e.span, e.message))?;
    let mut p = Parser { tokens, pos: 0 };
    p.parse_program()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_tok(&self) -> &Tok {
        &self.peek().tok
    }

    fn advance(&mut self) -> Token {
        let t = self.peek().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek_tok(), Tok::Eof)
    }

    fn err_here<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError::new(self.peek().span, message))
    }

    fn expect(&mut self, want: &Tok, what: &str) -> Result<Token, ParseError> {
        if self.peek_tok() == want {
            Ok(self.advance())
        } else {
            self.err_here(format!(
                "这里需要{what}，却遇到了{}",
                self.peek_tok().describe()
            ))
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<(String, Span), ParseError> {
        match self.peek_tok().clone() {
            Tok::Ident(name) => {
                let t = self.advance();
                Ok((name, t.span))
            }
            other => Err(ParseError::new(
                self.peek().span,
                format!("这里需要{what}，却遇到了{}", other.describe()),
            )),
        }
    }

    fn is_keyword(&self, word: &str) -> bool {
        matches!(self.peek_tok(), Tok::Ident(s) if s == word)
    }

    fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut stmts = Vec::new();
        while !self.at_eof() {
            if self.is_keyword("let") {
                stmts.push(self.parse_let()?);
            } else if self.is_keyword("def") {
                stmts.push(self.parse_def()?);
            } else {
                let e = self.parse_expr()?;
                let span = e.span();
                stmts.push(Stmt::Expr(e));
                if *self.peek_tok() == Tok::Semicolon {
                    self.advance();
                } else if !self.at_eof() {
                    return Err(ParseError::new(
                        self.peek().span,
                        format!(
                            "语句之间缺少分号 `;`（或这里的{}是多余的）",
                            self.peek_tok().describe()
                        ),
                    ));
                }
                let _ = span;
            }
        }
        if stmts.is_empty() {
            return Err(ParseError::new(
                Span::new(0, 0),
                "程序是空的：至少需要一条输出表达式",
            ));
        }
        Ok(Program { stmts })
    }

    fn parse_let(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.advance();
        let (name, name_span) = self.expect_ident("let 后面的变量名")?;
        if name == "let" || name == "def" {
            return Err(ParseError::new(
                name_span,
                format!("`{name}` 是关键字，不能用作变量名"),
            ));
        }
        self.expect(&Tok::Eq, "`=`")?;
        let value = self.parse_expr()?;
        let semi = self.expect(&Tok::Semicolon, "`;`（let 语句必须以分号结束）")?;
        Ok(Stmt::Let {
            name,
            name_span,
            value,
            span: kw.span.join(semi.span),
        })
    }

    fn parse_def(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.advance();
        let (name, name_span) = self.expect_ident("def 后面的函数名")?;
        if name == "let" || name == "def" {
            return Err(ParseError::new(
                name_span,
                format!("`{name}` 是关键字，不能用作函数名"),
            ));
        }
        self.expect(&Tok::LParen, "`(`（函数参数列表）")?;
        let mut params = Vec::new();
        if *self.peek_tok() != Tok::RParen {
            loop {
                let (pname, pspan) = self.expect_ident("参数名")?;
                params.push(Param {
                    name: pname,
                    span: pspan,
                });
                if *self.peek_tok() == Tok::Comma {
                    self.advance();
                    if *self.peek_tok() == Tok::RParen {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        self.expect(&Tok::RParen, "`)`（函数参数列表的结尾）")?;
        self.expect(&Tok::Eq, "`=`（函数体）")?;
        let body = self.parse_expr()?;
        let semi = self.expect(&Tok::Semicolon, "`;`（def 语句必须以分号结束）")?;
        Ok(Stmt::Def {
            name,
            name_span,
            params,
            body,
            span: kw.span.join(semi.span),
        })
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_ternary()
    }

    fn parse_ternary(&mut self) -> Result<Expr, ParseError> {
        let cond = self.parse_or()?;
        if *self.peek_tok() == Tok::Question {
            self.advance();
            let then = self.parse_expr()?;
            self.expect(&Tok::Colon, "`:`（三元表达式 `条件 ? 值1 : 值2` 缺少冒号）")?;
            let els = self.parse_ternary()?;
            let span = cond.span().join(els.span());
            return Ok(Expr::Ternary {
                cond: Box::new(cond),
                then: Box::new(then),
                els: Box::new(els),
                span,
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_and()?;
        while *self.peek_tok() == Tok::PipePipe {
            self.advance();
            let rhs = self.parse_and()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_equality()?;
        while *self.peek_tok() == Tok::AmpAmp {
            self.advance();
            let rhs = self.parse_equality()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_compare()?;
        loop {
            let op = match self.peek_tok() {
                Tok::EqEq => BinOp::Eq,
                Tok::BangEq => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_compare()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_compare(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek_tok() {
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_add()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek_tok() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_mul()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek_tok() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Rem,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_unary()?;
            let span = lhs.span().join(rhs.span());
            lhs = Expr::Bin {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        match self.peek_tok() {
            Tok::Minus => {
                let t = self.advance();
                let inner = self.parse_unary()?;
                let span = t.span.join(inner.span());
                Ok(Expr::Unary {
                    op: UnOp::Neg,
                    inner: Box::new(inner),
                    span,
                })
            }
            Tok::Bang => {
                let t = self.advance();
                let inner = self.parse_unary()?;
                let span = t.span.join(inner.span());
                Ok(Expr::Unary {
                    op: UnOp::Not,
                    inner: Box::new(inner),
                    span,
                })
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_postfix()?;
        if *self.peek_tok() == Tok::StarStar {
            self.advance();
            let exp = self.parse_unary()?;
            let span = base.span().join(exp.span());
            return Ok(Expr::Bin {
                op: BinOp::Pow,
                lhs: Box::new(base),
                rhs: Box::new(exp),
                span,
            });
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            if *self.peek_tok() != Tok::Dot {
                break;
            }
            self.advance();
            let (name, name_span) = self.expect_ident("`.` 后面的成员名（分量或方法）")?;
            if *self.peek_tok() == Tok::LParen {
                let (args, rp) = self.parse_args()?;
                let span = expr.span().join(rp.span);
                expr = Expr::Method {
                    recv: Box::new(expr),
                    name,
                    name_span,
                    args,
                    span,
                };
            } else {
                let span = expr.span().join(name_span);
                expr = Expr::Swizzle {
                    recv: Box::new(expr),
                    mask: name,
                    span,
                };
            }
        }
        Ok(expr)
    }

    /// 当前词法单元必须是 `(`；解析并吃掉参数列表（含右括号）。
    fn parse_args(&mut self) -> Result<(Vec<Expr>, Token), ParseError> {
        self.expect(&Tok::LParen, "`(`")?;
        let mut args = Vec::new();
        if *self.peek_tok() != Tok::RParen {
            loop {
                args.push(self.parse_expr()?);
                if *self.peek_tok() == Tok::Comma {
                    self.advance();
                    if *self.peek_tok() == Tok::RParen {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        let rp = self.expect(&Tok::RParen, "`)`（用于结束参数列表）")?;
        Ok((args, rp))
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        match self.peek_tok().clone() {
            Tok::Num(v) => {
                let t = self.advance();
                Ok(Expr::Num(v, t.span))
            }
            Tok::Color(c) => {
                let t = self.advance();
                Ok(Expr::Color(c, t.span))
            }
            Tok::Ident(name) => {
                if name == "let" || name == "def" {
                    return self.err_here(format!(
                        "关键字 `{name}` 不能出现在表达式里（语句需要单独一行，以分号结尾）"
                    ));
                }
                let t = self.advance();
                if *self.peek_tok() == Tok::LParen {
                    let (args, rp) = self.parse_args()?;
                    let span = t.span.join(rp.span);
                    Ok(Expr::Call {
                        name,
                        name_span: t.span,
                        args,
                        span,
                    })
                } else {
                    Ok(Expr::Var(name, t.span))
                }
            }
            Tok::LParen => {
                self.advance();
                let e = self.parse_expr()?;
                self.expect(&Tok::RParen, "`)`（用于闭合左括号）")?;
                Ok(e)
            }
            Tok::LBracket => {
                let lb = self.advance();
                let mut items = Vec::new();
                if *self.peek_tok() != Tok::RBracket {
                    loop {
                        items.push(self.parse_expr()?);
                        if *self.peek_tok() == Tok::Comma {
                            self.advance();
                            if *self.peek_tok() == Tok::RBracket {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                let rb = self.expect(&Tok::RBracket, "`]`（用于闭合 `[`）")?;
                Ok(Expr::List(items, lb.span.join(rb.span)))
            }
            other => Err(ParseError::new(
                self.peek().span,
                format!("这里需要一个表达式，却遇到了{}", other.describe()),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_let_def_and_output() {
        let p = parse_program(
            "let a = 1 + 2;\ndef f(x, y) = x * y;\nlet b = f(a, 3);\nvec3(b, a, 0)",
        )
        .unwrap();
        assert_eq!(p.stmts.len(), 4);
        assert!(matches!(p.stmts[0], Stmt::Let { .. }));
        assert!(matches!(p.stmts[1], Stmt::Def { .. }));
        assert!(matches!(p.stmts[3], Stmt::Expr(_)));
    }

    #[test]
    fn precedence_and_power() {
        // 1 + 2 * 3 ** 2 → 1 + 2 * 9
        let p = parse_program("1 + 2 * 3 ** 2").unwrap();
        let Stmt::Expr(e) = &p.stmts[0] else { panic!() };
        match e {
            Expr::Bin { op: BinOp::Add, rhs, .. } => match &**rhs {
                Expr::Bin { op: BinOp::Mul, lhs, rhs, .. } => {
                    assert!(matches!(**lhs, Expr::Num(2.0, _)));
                    assert!(matches!(&**rhs, Expr::Bin { op: BinOp::Pow, .. }));
                }
                _ => panic!("乘法应当位于加法右侧"),
            },
            _ => panic!("顶层应当是加法"),
        }
    }

    #[test]
    fn unary_minus_binds_looser_than_power() {
        // -2 ** 2 → -(2 ** 2)
        let p = parse_program("-2 ** 2").unwrap();
        let Stmt::Expr(e) = &p.stmts[0] else { panic!() };
        assert!(matches!(e, Expr::Unary { op: UnOp::Neg, .. }));
    }

    #[test]
    fn parses_ternary_swizzle_method() {
        let p = parse_program("let a = uv.x > 0.5 ? #ff0000 : #0000ff;\nlet b = (a).rgb;\nlet c = b.length();\nb.xy.mix(c)").unwrap();
        assert_eq!(p.stmts.len(), 4);
        assert!(matches!(p.stmts[1], Stmt::Let { .. }));
        let Stmt::Expr(e) = &p.stmts[3] else { panic!() };
        match e {
            Expr::Method { recv, name, args, .. } => {
                assert_eq!(name, "mix");
                assert_eq!(args.len(), 1);
                assert!(matches!(&**recv, Expr::Swizzle { .. }));
            }
            _ => panic!("应当是方法调用"),
        }
    }

    #[test]
    fn errors_are_reported_with_spans() {
        let err = parse_program("let a = 1\nlet b = 2;").unwrap_err();
        assert!(err.message.contains("分号"), "{}", err.message);
        let err = parse_program("vec3(1, 2").unwrap_err();
        assert!(err.message.contains(')'), "{}", err.message);
        let err = parse_program("f(1, 2,)").unwrap();
        assert_eq!(err.stmts.len(), 1);
    }

    #[test]
    fn empty_program_is_an_error() {
        assert!(parse_program("  // 只有注释\n").is_err());
    }
}