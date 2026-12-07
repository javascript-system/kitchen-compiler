use crate::diagnostics::Span;
use std::collections::HashSet;

/// Name of the file-level setting that limits how deep calls can nest.
pub const MAX_CALL_DEPTH_SETTING: &str = "__MAX_CALL_DEPTH";

/// Call depth limit used when the main file does not set `__MAX_CALL_DEPTH`.
pub const DEFAULT_MAX_CALL_DEPTH: i64 = 10_000;

#[derive(Clone, Debug)]
pub struct CallDepthSetting {
    pub value: i64,
    pub span: Span,
}

/// File-level settings written at the top of a file, next to the directives.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub max_call_depth: Option<CallDepthSetting>,
}

/// Names that appear in `watch` statements anywhere in a file. The code
/// generator only instruments assignments and reads of these names.
#[derive(Clone, Debug, Default)]
pub struct WatchNames {
    /// `watch x { ... }`: runs after every assignment to `x`.
    pub assigned: HashSet<String>,
    /// `watch x usage(Function<auto> f) { ... }`: runs every time `x` is read.
    pub used: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub directives: Vec<Directive>,
    pub settings: Settings,
    pub watch: WatchNames,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectiveKind {
    Use,
    Require,
}

#[derive(Clone, Debug)]
pub enum Target {
    System(String),
    File(String),
}

#[derive(Clone, Debug)]
pub struct Import {
    pub ty: TypeExpr,
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Directive {
    pub kind: DirectiveKind,
    pub target: Target,
    pub getting: Option<Vec<Import>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub give: bool,
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Func(FuncDecl),
    Recipe(RecipeDecl),
    Module(ModuleDecl),
    Decl(Stmt),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuncRole {
    Main,
    AutoExec,
    Exit,
    Plain,
}

#[derive(Clone, Debug)]
pub struct FuncDecl {
    pub role: FuncRole,
    pub name: Option<String>,
    pub params: Vec<Param>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct RecipeDecl {
    pub name: String,
    pub out_ty: TypeExpr,
    pub out_name: String,
    pub params: Vec<Param>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ModuleDecl {
    pub name: String,
    pub is_main: bool,
    pub public: Vec<Field>,
    pub local: Vec<Field>,
    pub funcs: Vec<FuncDecl>,
    pub recipes: Vec<RecipeDecl>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub ty: TypeExpr,
    pub name: String,
    pub value: Expr,
    pub span: Span,
}

/// A function parameter. For a variadic parameter (`String ...msg`) `ty` is the
/// type of each collected argument; an untyped `...msg` uses `TypeKind::Auto`.
#[derive(Clone, Debug)]
pub struct Param {
    pub ty: TypeExpr,
    pub name: String,
    pub variadic: bool,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Lambda {
    pub ret: TypeExpr,
    pub params: Vec<Param>,
    pub body: Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    Private,
    Public,
}

#[derive(Clone, Debug)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub is_ref: bool,
    pub span: Span,
}

impl TypeExpr {
    pub fn contains_auto(&self) -> bool {
        match &self.kind {
            TypeKind::Auto => true,
            TypeKind::Array(inner, _)
            | TypeKind::Vector(inner)
            | TypeKind::Preparing(inner)
            | TypeKind::Unsigned(inner) => inner.contains_auto(),
            TypeKind::Union(members) => members.iter().any(TypeExpr::contains_auto),
            _ => false,
        }
    }

    pub fn int_bounds(&self) -> Option<(i64, i64)> {
        match &self.kind {
            TypeKind::Int { min, max } => match (min, max) {
                (None, None) => None,
                _ => Some((min.unwrap_or(i64::MIN), max.unwrap_or(i64::MAX))),
            },
            TypeKind::Unsigned(inner) => match &inner.kind {
                TypeKind::Int { min, max } => Some((min.unwrap_or(0), max.unwrap_or(i64::MAX))),
                _ => None,
            },
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum TypeKind {
    Int {
        min: Option<i64>,
        max: Option<i64>,
    },
    Float {
        min: Option<f64>,
        max: Option<f64>,
    },
    Unsigned(Box<TypeExpr>),
    Bool,
    Char,
    Str {
        min: Option<i64>,
        max: Option<i64>,
    },
    Array(Box<TypeExpr>, usize),
    Vector(Box<TypeExpr>),
    Union(Vec<TypeExpr>),
    Preparing(Box<TypeExpr>),
    Function(Box<TypeExpr>),
    Object,
    Void,
    Auto,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub test: Expr,
    pub body: Block,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropTarget {
    Scope,
    Count(usize),
    Func,
    Label(String),
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    Define {
        name: String,
        name_span: Span,
        ty: TypeExpr,
        init: Expr,
        is_const: bool,
        vis: Vis,
    },
    DefineLambda {
        name: String,
        name_span: Span,
        lambda: Lambda,
    },
    Prepare {
        name: String,
        name_span: Span,
        ty: TypeExpr,
        vis: Vis,
    },
    Assign {
        target: Expr,
        value: Expr,
    },
    Expr(Expr),
    If {
        branches: Vec<(Expr, Block)>,
        otherwise: Option<Block>,
        label: Option<String>,
    },
    While {
        cond: Expr,
        body: Block,
        label: Option<String>,
    },
    For {
        var: String,
        var_span: Span,
        is_const: bool,
        iter: Expr,
        body: Block,
        label: Option<String>,
    },
    Repeat {
        count: Option<Expr>,
        alias: Option<String>,
        body: Block,
        until: Option<Expr>,
    },
    Select {
        is_match: bool,
        value: Expr,
        cases: Vec<Case>,
        default: Option<Block>,
        label: Option<String>,
    },
    Drop(DropTarget),
    /// `watch x { ... }` or `watch x usage(Function<auto> f) { ... }`. The body is
    /// a `Void` lambda; for `usage` it takes one parameter (the function that
    /// read the variable).
    Watch {
        var: String,
        var_span: Span,
        on_use: bool,
        lambda: Lambda,
    },
    Skip,
    Return(Expr),
    Deliver,
    Await {
        amount: Expr,
        unit: Option<Expr>,
    },
    End(Option<Expr>),
    EndError(Expr),
    EndSuccess,
    TypeTsf {
        value: Expr,
        ty: TypeExpr,
        name: String,
        name_span: Span,
    },
    CouldTsf {
        value: Expr,
        ty: TypeExpr,
        name: String,
        name_span: Span,
    },
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { kind, span }
    }
}

#[derive(Clone, Debug)]
pub enum InterpPart {
    Text(String),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct ObjField {
    pub ty: TypeExpr,
    pub name: String,
    pub value: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Same,
    Lt,
    Gt,
    Le,
    Ge,
    NLt,
    NGt,
    NLe,
    NGe,
    In,
    Has,
    NIn,
    NHas,
    And,
    Or,
}

impl BinOp {
    pub fn is_negated(self) -> bool {
        matches!(
            self,
            BinOp::Ne
                | BinOp::NLt
                | BinOp::NGt
                | BinOp::NLe
                | BinOp::NGe
                | BinOp::NIn
                | BinOp::NHas
        )
    }

    /// Operators that work on integers bit by bit.
    pub fn is_bitwise(self) -> bool {
        matches!(
            self,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        )
    }

    /// Operators that can be used with the `?([...])?` shortcut.
    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            BinOp::Eq
                | BinOp::Ne
                | BinOp::Same
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::Le
                | BinOp::Ge
                | BinOp::NLt
                | BinOp::NGt
                | BinOp::NLe
                | BinOp::NGe
                | BinOp::In
                | BinOp::Has
                | BinOp::NIn
                | BinOp::NHas
        )
    }
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Char(char),
    Str(String),
    Interp(Vec<InterpPart>),
    Ident(String),
    Path(Vec<String>),
    Local(String),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `lhs <op> ?([a, b, c])?`: the left side is evaluated once and tested
    /// against every item (joined with `||`, or `&&` for negated operators).
    AnyOf {
        op: BinOp,
        lhs: Box<Expr>,
        items: Vec<Expr>,
    },
    Call(Box<Expr>, Vec<Expr>),
    Member(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Array(Vec<Expr>),
    Object(Vec<ObjField>),
    Lambda(Box<Lambda>),
    InlineIf {
        conds: Vec<Expr>,
        otherwise: Option<Box<Expr>>,
    },
    Pipe(Vec<Expr>),
    Group(Vec<Expr>),
    DropFlag,
}
