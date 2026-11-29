//! Abstract syntax tree for Messy, following the grammar in Section 3 of the
//! proposal.
//!
//! ```text
//! Terminals:
//!     n   integer literals
//!     x   variables
//!     p   process names
//!
//! Nonterminals:
//!     e   integer expressions
//!     c   conditions
//!     S   statements
//!     L   a sequence of one or more statements
//!     T   processes
//!     P   programs
//! ```
//!
//! Arithmetic is on integers, with `*` binding tighter than `+` and `-`, and
//! all three left-associative.
//!
//! ```text
//! e ::= n | x | e + e | e - e | e * e | (e)
//!
//! c ::= e < e | e == e | e != e
//!
//! S ::= let x = e;
//!     | send(p, e);
//!     | receive(x);
//!     | print(e);
//!     | while (c) { L }
//!     | if (c) { L }
//!     | if (c) { L } else { L }
//!
//! L ::= S | S L
//!
//! T ::= process p { L }
//!
//! P ::= T | T P
//! ```
//!
//! Parentheses in expressions only group, so they have no node of their own.
//! Statements and processes carry a [`Span`] so later stages can point at the
//! source in error messages (an unbound variable, a `receive` stuck in a
//! deadlock). Expressions and conditions don't: an error inside one is
//! reported at the statement that contains it.

/// Byte offsets `start..end` into the source text.
///
/// Hand-built ASTs (tests, or code written before the parser exists) can use
/// `Span::default()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
}

/// `P ::= T | T P`: one or more processes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub processes: Vec<Process>,
}

/// `T ::= process p { L }`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub name: String,
    /// `L`: never empty when produced by the parser.
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `S`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StmtKind {
    /// `let x = e;`
    Let { var: String, value: Expr },
    /// `send(p, e);` appends the value to the end of process `to`'s queue.
    /// The parser accepts any name here; `check` verifies that `to` names a
    /// process defined in the program.
    Send { to: String, value: Expr },
    /// `receive(x);` takes the first message from this process's queue into `var`.
    Receive { var: String },
    /// `print(e);`
    Print(Expr),
    /// `while (c) { L }`
    While { cond: Cond, body: Vec<Stmt> },
    /// `if (c) { L }` has `else_branch: None`; `if (c) { L } else { L }` has `Some`.
    If {
        cond: Cond,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },
}

/// `e`
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// `n`
    Lit(Literal),
    /// `x`
    Var(String),
    /// `e + e`, `e - e`, `e * e`. The operands are boxed because `Expr`
    /// contains itself here, which would otherwise make its size infinite.
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
}

/// Literal values. Only integers for now; the target goal adds strings and pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
    Int(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
}

/// `c ::= e < e | e == e | e != e`. Conditions appear only in `while` and `if`,
/// never as values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    pub op: CmpOp,
    pub lhs: Expr,
    pub rhs: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Lt,
    Eq,
    Ne,
}
