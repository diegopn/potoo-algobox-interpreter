use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeclaredType {
    Number,
    Text,
    Boolean,
    List,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub(crate) declarations: HashMap<String, DeclaredType>,
    pub(crate) functions: Arc<HashMap<String, Arc<Function>>>,
    pub(crate) statements: Vec<Stmt>,
    pub(crate) columns: Vec<usize>,
}

impl Program {
    /// Whether the main block contains neither declarations nor statements.
    pub fn has_empty_main(&self) -> bool {
        self.declarations.is_empty() && self.statements.is_empty()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub(crate) source_line: usize,
    pub(crate) name: String,
    pub(crate) parameters: Vec<String>,
    pub(crate) declarations: HashMap<String, DeclaredType>,
    pub(crate) body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub(crate) enum Stmt {
    Located(usize, Box<Stmt>),
    Assign {
        name: String,
        index: Option<Expr>,
        value: Expr,
    },
    Read {
        name: String,
        index: Option<Expr>,
    },
    Display(Expr, bool),
    DisplayCalculation(Expr, bool),
    Evaluate(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    For(String, Expr, Expr, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    Return(Expr),
    Pause,
    Draw(String, Vec<Expr>),
}

#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Number(f64),
    Text(String),
    Boolean(bool),
    Variable(String),
    Index(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Call(String, Vec<Expr>),
    Unary(Unary, Box<Expr>),
    Binary(Box<Expr>, Op, Box<Expr>),
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Unary {
    Negate,
    Not,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
