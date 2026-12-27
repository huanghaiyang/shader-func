//! shaderFunc 抽象语法树。

use crate::lexer::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Pow => "**",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }

    /// 比较 / 逻辑运算返回 0 或 1 的数字。
    pub fn is_logic(self) -> bool {
        matches!(
            self,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne | BinOp::And | BinOp::Or
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f32, Span),
    Color([f32; 3], Span),
    Var(String, Span),
    List(Vec<Expr>, Span),
    Unary {
        op: UnOp,
        inner: Box<Expr>,
        span: Span,
    },
    Bin {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
    },
    Ternary {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
        span: Span,
    },
    Call {
        name: String,
        name_span: Span,
        args: Vec<Expr>,
        span: Span,
    },
    Method {
        recv: Box<Expr>,
        name: String,
        name_span: Span,
        args: Vec<Expr>,
        span: Span,
    },
    Swizzle {
        recv: Box<Expr>,
        mask: String,
        span: Span,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Num(_, s)
            | Expr::Color(_, s)
            | Expr::Var(_, s)
            | Expr::List(_, s)
            | Expr::Unary { span: s, .. }
            | Expr::Bin { span: s, .. }
            | Expr::Ternary { span: s, .. }
            | Expr::Call { span: s, .. }
            | Expr::Method { span: s, .. }
            | Expr::Swizzle { span: s, .. } => *s,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    /// `let 名字 = 表达式;`
    Let {
        name: String,
        name_span: Span,
        value: Expr,
        span: Span,
    },
    /// `def 名字(参数...) = 表达式;`
    Def {
        name: String,
        name_span: Span,
        params: Vec<Param>,
        body: Expr,
        span: Span,
    },
    /// 表达式语句（只有程序最后一条语句可以是表达式，其值就是输出颜色）。
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}