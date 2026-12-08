use crate::ast::*;
use crate::diagnostics::{codes, Diagnostic, Diagnostics, Severity, Span};
use crate::modules::{Unit, UnitKind};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const MAX_PASSES: usize = 8;
const TIME_UNITS: &[&str] = &[
    "milliseconds",
    "ms",
    "centiseconds",
    "centeseconds",
    "deciseconds",
    "seconds",
    "minutes",
];

pub type Key = (usize, Span);

/// Constants every program can read: `(name, C++ text, value when it fits in Int)`.
/// `__MAX_UINT64` does not fit in the 64-bit signed `Int`, so it has no value
/// range for the checker.
pub const BUILTIN_CONSTANTS: &[(&str, &str, Option<i64>)] = &[
    ("__MAX_UINT8", "255LL", Some(255)),
    ("__MAX_UINT16", "65535LL", Some(65_535)),
    ("__MAX_UINT32", "4294967295LL", Some(4_294_967_295)),
    ("__MAX_UINT64", "18446744073709551615ULL", None),
    ("__MAX_INT8", "127LL", Some(127)),
    ("__MAX_INT16", "32767LL", Some(32_767)),
    ("__MAX_INT32", "2147483647LL", Some(2_147_483_647)),
    ("__MAX_INT64", "9223372036854775807LL", Some(i64::MAX)),
    ("__MIN_INT8", "(-128LL)", Some(-128)),
    ("__MIN_INT16", "(-32768LL)", Some(-32_768)),
    ("__MIN_INT32", "(-2147483647LL - 1)", Some(-2_147_483_648)),
    ("__MIN_INT64", "(-9223372036854775807LL - 1)", Some(i64::MIN)),
];

pub fn builtin_constant(name: &str) -> Option<(&'static str, Option<i64>)> {
    BUILTIN_CONSTANTS
        .iter()
        .find(|(constant, _, _)| *constant == name)
        .map(|(_, text, value)| (*text, *value))
}

/// Types that can be written in a C++ `std::function` signature.
fn nameable(ty: &TypeExpr) -> bool {
    match &ty.kind {
        TypeKind::Auto | TypeKind::Function(_) | TypeKind::Object => false,
        TypeKind::Array(inner, _)
        | TypeKind::Vector(inner)
        | TypeKind::Preparing(inner)
        | TypeKind::Unsigned(inner) => nameable(inner),
        TypeKind::Union(members) => members.iter().all(nameable),
        _ => true,
    }
}

fn float_of(expr: &Expr) -> Option<f64> {
    match &expr.kind {
        ExprKind::Float(value) => Some(*value),
        ExprKind::Int(value) => Some(*value as f64),
        ExprKind::Unary(UnOp::Neg, inner) => float_of(inner).map(|value| -value),
        _ => None,
    }
}

fn float_bound_text(bound: Option<f64>, infinite: &str) -> String {
    bound.map_or_else(|| infinite.to_string(), |value| value.to_string())
}

fn strip_preparing(ty: TypeExpr) -> TypeExpr {
    match ty.kind {
        TypeKind::Preparing(inner) => strip_preparing(*inner),
        _ => ty,
    }
}

/// A function's return types match when both are `Void`, or neither is and
/// the value could be assigned.
fn function_return_matches(want: &Ty, have: &Ty) -> bool {
    match (want, have) {
        (Ty::Unknown, _) | (_, Ty::Unknown) => true,
        (Ty::Void, Ty::Void) => true,
        (Ty::Void, _) | (_, Ty::Void) => false,
        _ => assignable(want, have),
    }
}

const ITERATION_TIP: &str = "Iterate over a copy ('define Vector<Int> copy = list;') or collect the changes and apply them after the loop.";

/// What a user function does to containers it does not own: which reference
/// parameters it resizes or replaces, and which globals it does.
#[derive(Clone, Default, PartialEq)]
struct Summary {
    params: Vec<bool>,
    globals: HashSet<(usize, String)>,
    /// Globals (including `public` variables declared inside functions) that
    /// the function walks over with a `for` loop.
    iterates: HashSet<(usize, String)>,
}

/// Identifies the lambda a function value came from. Two function types are
/// equal whatever lambda they came from, so this never affects `==`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FnId(pub Option<Key>);

impl PartialEq for FnId {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Char,
    Str,
    Void,
    Unknown,
    Array(Box<Ty>, usize),
    Vector(Box<Ty>),
    Union(Vec<Ty>),
    Object(Vec<(String, Ty)>),
    Function(Box<Ty>, FnId),
}

impl Ty {
    pub fn name(&self) -> String {
        match self {
            Ty::Int => "Int".to_string(),
            Ty::Float => "Float".to_string(),
            Ty::Bool => "Bool".to_string(),
            Ty::Char => "Char".to_string(),
            Ty::Str => "String".to_string(),
            Ty::Void => "Void".to_string(),
            Ty::Unknown => "auto".to_string(),
            Ty::Array(inner, size) => format!("Array<{}, {}>", inner.name(), size),
            Ty::Vector(inner) => format!("Vector<{}>", inner.name()),
            Ty::Union(members) => {
                let names: Vec<String> = members.iter().map(Ty::name).collect();
                format!("Union<[{}]>", names.join(", "))
            }
            Ty::Object(_) => "Object".to_string(),
            Ty::Function(ret, _) => format!("Function<{}>", ret.name()),
        }
    }

    fn is_numeric(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float | Ty::Unknown)
    }

    fn is_open_object(&self) -> bool {
        match self {
            Ty::Object(fields) => fields.is_empty(),
            Ty::Array(inner, _) | Ty::Vector(inner) => inner.is_open_object(),
            Ty::Union(members) => members.iter().any(Ty::is_open_object),
            _ => false,
        }
    }
}

fn join(a: &Ty, b: &Ty) -> Option<Ty> {
    match (a, b) {
        (x, y) if x == y => Some(x.clone()),
        (Ty::Unknown, other) | (other, Ty::Unknown) => Some(other.clone()),
        (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => Some(Ty::Float),
        (Ty::Vector(x), Ty::Vector(y)) => join(x, y).map(|t| Ty::Vector(Box::new(t))),
        _ => None,
    }
}

fn assignable(target: &Ty, source: &Ty) -> bool {
    match (target, source) {
        (Ty::Unknown, _) | (_, Ty::Unknown) => true,
        (Ty::Union(members), Ty::Union(sources)) => sources
            .iter()
            .all(|s| members.iter().any(|m| assignable(m, s))),
        (Ty::Union(members), s) => members.iter().any(|m| assignable(m, s)),
        (Ty::Float, Ty::Int) => true,
        (Ty::Vector(a), Ty::Vector(b))
        | (Ty::Array(a, _), Ty::Vector(b))
        | (Ty::Vector(a), Ty::Array(b, _)) => assignable(a, b),
        (Ty::Array(a, n), Ty::Array(b, m)) => n == m && assignable(a, b),
        (Ty::Function(a, _), Ty::Function(b, _)) => function_return_matches(a, b),
        (Ty::Object(want), Ty::Object(have)) => {
            want.is_empty()
                || want.iter().all(|(name, ty)| {
                    have.iter()
                        .any(|(other, found)| other == name && assignable(ty, found))
                })
        }
        (a, b) => a == b,
    }
}

fn comparable(a: &Ty, b: &Ty) -> bool {
    (a.is_numeric() && b.is_numeric()) || assignable(a, b) || assignable(b, a)
}

#[derive(Default)]
pub struct SemaResult {
    pub auto_types: HashMap<Key, Ty>,
    pub object_types: HashMap<Key, Ty>,
    pub object_iterations: HashSet<Key>,
    pub range_checks: HashMap<Key, (i64, i64)>,
    pub call_defaults: HashMap<Key, Vec<Expr>>,
    /// Every lambda that was analyzed, by the key stored in `Ty::Function`.
    pub lambdas: HashMap<Key, Lambda>,
    /// Identifiers that name a function and are compared with `*=`: the key of
    /// the identifier maps to the key of the function declaration.
    pub fn_refs: HashMap<Key, Key>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SymKind {
    Var,
    Func,
    Recipe,
    Lambda,
}

#[derive(Clone)]
struct ParamSig {
    ty: Ty,
    variadic: bool,
    default: Option<Expr>,
    bounds: Option<(i64, i64)>,
    generic: bool,
    plain_auto: bool,
    is_ref: bool,
    type_expr: TypeExpr,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RetRule {
    Fixed,
    Element,
    Common,
    SameAsFirst,
    VectorOfFirst,
}

#[derive(Clone)]
struct Sig {
    params: Vec<ParamSig>,
    ret: Ty,
    rule: RetRule,
}

fn rule_for(out: &TypeExpr, params: &[Param]) -> RetRule {
    match &out.kind {
        TypeKind::Auto => {
            let first_is_vector = params
                .first()
                .map_or(false, |p| matches!(p.ty.kind, TypeKind::Vector(_)) && p.ty.contains_auto());
            if first_is_vector {
                RetRule::Element
            } else if params.iter().any(|p| p.ty.contains_auto() && !p.variadic) {
                RetRule::Common
            } else {
                RetRule::Fixed
            }
        }
        TypeKind::Vector(inner) if matches!(inner.kind, TypeKind::Auto) => {
            let first_is_vector = params
                .first()
                .map_or(false, |p| matches!(p.ty.kind, TypeKind::Vector(_)));
            if first_is_vector {
                RetRule::SameAsFirst
            } else {
                RetRule::VectorOfFirst
            }
        }
        _ => RetRule::Fixed,
    }
}

fn is_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Char(_) | ExprKind::Str(_) => true,
        ExprKind::Unary(UnOp::Neg, inner) => matches!(inner.kind, ExprKind::Int(_) | ExprKind::Float(_)),
        ExprKind::Array(items) => items.iter().all(is_literal),
        _ => false,
    }
}

fn bound_text(value: i64) -> String {
    match value {
        i64::MAX => "inf".to_string(),
        i64::MIN => "-inf".to_string(),
        other => other.to_string(),
    }
}

struct Symbol {
    kind: SymKind,
    ty: Ty,
    auto_key: Option<Key>,
    is_const: bool,
    prepared: bool,
    track: bool,
    last_write: Option<Span>,
    sig: Option<Sig>,
    bounds: Option<(i64, i64)>,
    decl: Option<(Span, String)>,
    used: bool,
    fn_key: Option<Key>,
    /// The declared type, kept so bounds inside lists can be checked later.
    type_expr: Option<TypeExpr>,
}

#[derive(Default)]
struct ModuleInfo {
    public: HashMap<String, usize>,
    local: HashMap<String, usize>,
}

#[derive(Clone, Default)]
struct InitState {
    set: HashSet<usize>,
    unreachable: bool,
}

impl InitState {
    fn merge(a: Option<InitState>, b: InitState) -> InitState {
        match a {
            None => b,
            Some(a) if a.unreachable => b,
            Some(a) if b.unreachable => a,
            Some(a) => InitState {
                set: a.set.intersection(&b.set).copied().collect(),
                unreachable: false,
            },
        }
    }
}

#[derive(Clone, PartialEq)]
enum FnKind {
    Global,
    Plain,
    Recipe,
    Lambda(Ty),
}

#[derive(Clone)]
struct Ctrl {
    label: Option<String>,
    is_loop: bool,
}

struct FnContext {
    kind: FnKind,
    name: String,
    out_var: Option<usize>,
    ctrl: Vec<Ctrl>,
    repeat_depth: Vec<bool>,
    /// Places (variable + member path) of the `for` loops currently running.
    iterating: Vec<(usize, Vec<String>)>,
    /// For each running loop: the global it walks over, if any.
    iterating_global: Vec<Option<(usize, String)>>,
    key: Option<Key>,
    param_ids: Vec<(usize, bool)>,
    mutated_params: Vec<bool>,
    mutated_globals: HashSet<(usize, String)>,
    iterated_globals: HashSet<(usize, String)>,
}

struct Analyzer<'a> {
    units: &'a [Unit],
    res: SemaResult,
    found: Vec<Diagnostic>,
    changed: bool,
    syms: Vec<Symbol>,
    scopes: Vec<HashMap<String, usize>>,
    hoisted: HashMap<String, usize>,
    hoisted_keys: HashMap<Key, usize>,
    modules: HashMap<String, ModuleInfo>,
    exports: HashMap<usize, HashMap<String, usize>>,
    visible: HashSet<String>,
    current_module: Option<String>,
    file: usize,
    unit_index: usize,
    /// Module names reached with `module::member` in the unit being checked.
    used_modules: HashSet<String>,
    /// Symbols looked up by name in the unit being checked (any read, call or write).
    touched: RefCell<HashSet<usize>>,
    system: bool,
    expose: Vec<String>,
    mutates: Vec<String>,
    mutating: HashSet<usize>,
    summaries: HashMap<Key, Summary>,
    init: InitState,
    ctx: FnContext,
    /// Declared return types of the lambdas being checked (innermost last).
    ret_types: Vec<TypeExpr>,
}

pub fn analyze(units: &[Unit], diags: &mut Diagnostics) -> SemaResult {
    let mut analyzer = Analyzer::new(units);
    for _ in 0..MAX_PASSES {
        analyzer.begin_pass();
        analyzer.run();
        if !analyzer.changed {
            break;
        }
    }
    diags.items.extend(analyzer.found);
    analyzer.res
}

impl<'a> Analyzer<'a> {
    fn new(units: &'a [Unit]) -> Self {
        Analyzer {
            units,
            res: SemaResult::default(),
            found: Vec::new(),
            changed: false,
            syms: Vec::new(),
            scopes: Vec::new(),
            hoisted: HashMap::new(),
            hoisted_keys: HashMap::new(),
            modules: HashMap::new(),
            exports: HashMap::new(),
            visible: HashSet::new(),
            current_module: None,
            file: 0,
            unit_index: 0,
            used_modules: HashSet::new(),
            touched: RefCell::new(HashSet::new()),
            system: false,
            expose: Vec::new(),
            mutates: Vec::new(),
            mutating: HashSet::new(),
            summaries: HashMap::new(),
            init: InitState::default(),
            ctx: FnContext::global(),
            ret_types: Vec::new(),
        }
    }

    fn begin_pass(&mut self) {
        self.found.clear();
        self.changed = false;
        self.syms.clear();
        self.mutating.clear();
        self.modules.clear();
        self.exports.clear();
        self.res.object_types.clear();
        self.res.object_iterations.clear();
        self.res.range_checks.clear();
        self.res.call_defaults.clear();
        self.res.lambdas.clear();
        self.res.fn_refs.clear();
    }

    fn error(&mut self, span: Span, code: &'static str, message: String, tip: &str) {
        if self.already_reported(span, code, &message) {
            return;
        }
        self.found.push(Diagnostic {
            severity: Severity::Error,
            code,
            message,
            tip: tip.to_string(),
            file: self.file,
            span,
        });
    }

    fn already_reported(&self, span: Span, code: &'static str, message: &str) -> bool {
        self.found
            .iter()
            .any(|d| d.file == self.file && d.span == span && d.code == code && d.message == message)
    }

    fn warning(&mut self, span: Span, code: &'static str, message: String, tip: &str) {
        if self.already_reported(span, code, &message) {
            return;
        }
        self.found.push(Diagnostic {
            severity: Severity::Warning,
            code,
            message,
            tip: tip.to_string(),
            file: self.file,
            span,
        });
    }

    fn run(&mut self) {
        let units = self.units;
        for (index, unit) in units.iter().enumerate() {
            self.begin_unit(index, unit);
            self.declare_items(unit);
            self.apply_imports(unit);
            self.check_items(unit);
            self.check_entry(unit);
            self.report_unused_imports(index, unit);
            if let Some(exports) = self.collect_exports(unit) {
                self.exports.insert(index, exports);
            }
        }
    }

    fn begin_unit(&mut self, index: usize, unit: &Unit) {
        self.file = unit.file;
        self.unit_index = index;
        self.system = matches!(unit.kind, UnitKind::Sys { .. });
        self.expose = match &unit.kind {
            UnitKind::Sys { expose, .. } => expose.clone(),
            _ => Vec::new(),
        };
        self.mutates = match &unit.kind {
            UnitKind::Sys { mutates, .. } => mutates.clone(),
            _ => Vec::new(),
        };
        self.scopes = vec![HashMap::new()];
        self.hoisted.clear();
        self.hoisted_keys.clear();
        self.current_module = None;
        self.init = InitState::default();
        self.ctx = FnContext::global();
        self.visible.clear();
        self.used_modules.clear();
        self.touched.borrow_mut().clear();
        for import in &unit.imports {
            let target = &self.units[import.unit];
            match &target.kind {
                UnitKind::Module(name) | UnitKind::Sys { name, .. } => {
                    self.visible.insert(name.clone());
                }
                _ => {}
            }
        }
        for item in &unit.program.items {
            if let ItemKind::Module(module) = &item.kind {
                self.visible.insert(module.name.clone());
            }
        }
    }

    fn check_entry(&mut self, unit: &Unit) {
        let mains: Vec<Span> = unit
            .program
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Func(func) if func.role == FuncRole::Main => Some(func.span),
                _ => None,
            })
            .collect();
        let is_entry = matches!(unit.kind, UnitKind::Main);
        if is_entry && mains.is_empty() {
            self.error(
                Span::new(1, 1, 1),
                codes::MISSING_MAIN,
                "The main file has no 'main func'.".to_string(),
                "Add 'main func { ... }' as the program entry point.",
            );
        }
        if is_entry && mains.len() > 1 {
            self.error(
                mains[1],
                codes::DUPLICATE_MAIN,
                "The program has more than one 'main func'.".to_string(),
                "",
            );
        }
        if !is_entry {
            if let Some(span) = mains.first() {
                self.error(
                    *span,
                    codes::DUPLICATE_MAIN,
                    "'main func' is only allowed in the main file.".to_string(),
                    "",
                );
            }
        }
    }

    fn collect_exports(&self, unit: &Unit) -> Option<HashMap<String, usize>> {
        if !matches!(unit.kind, UnitKind::Resource) {
            return None;
        }
        let mut exports = HashMap::new();
        for item in unit.program.items.iter().filter(|item| item.give) {
            let name = match &item.kind {
                ItemKind::Func(func) => func.name.clone(),
                ItemKind::Recipe(recipe) => Some(recipe.name.clone()),
                ItemKind::Decl(stmt) => match &stmt.kind {
                    StmtKind::Define { name, .. }
                    | StmtKind::DefineLambda { name, .. }
                    | StmtKind::Prepare { name, .. } => Some(name.clone()),
                    _ => None,
                },
                ItemKind::Module(_) => None,
            };
            if let Some(name) = name {
                if let Some(&id) = self.scopes[0].get(&name) {
                    exports.insert(name, id);
                }
            }
        }
        Some(exports)
    }

    fn apply_imports(&mut self, unit: &Unit) {
        for import in &unit.imports {
            let Some(getting) = &import.getting else {
                continue;
            };
            let exported = self.exports.get(&import.unit).cloned().unwrap_or_default();
            for wanted in getting {
                let Some(&id) = exported.get(&wanted.name) else {
                    self.error(
                        wanted.span,
                        codes::MISSING_EXPORT,
                        format!("'{}' is not exported with 'give' by the imported file.", wanted.name),
                        "Check the name or add 'give' in the source file.",
                    );
                    continue;
                };
                if !self.import_matches(id, &wanted.ty) {
                    self.error(
                        wanted.span,
                        codes::MISSING_EXPORT,
                        format!("'{}' was imported with an incompatible type.", wanted.name),
                        "Match the type used in the 'give' declaration.",
                    );
                    continue;
                }
                self.declare_symbol_id(&wanted.name, id, wanted.span);
            }
        }
    }

    fn import_matches(&mut self, id: usize, ty: &TypeExpr) -> bool {
        let kind = self.syms[id].kind;
        let callable = matches!(kind, SymKind::Func | SymKind::Recipe | SymKind::Lambda);
        match &ty.kind {
            TypeKind::Function(_) => callable,
            _ => {
                let wanted = self.resolve(ty);
                !callable && assignable(&wanted, &self.sym_ty(id))
            }
        }
    }

    fn declare_symbol_id(&mut self, name: &str, id: usize, span: Span) {
        let scope = self.scopes.last_mut().expect("scope stack is never empty");
        if scope.contains_key(name) {
            self.error(
                span,
                codes::DUPLICATE_DEFINITION,
                format!("'{}' is already defined in this scope.", name),
                "Rename one of the definitions.",
            );
            return;
        }
        scope.insert(name.to_string(), id);
    }

    fn add_symbol(&mut self, symbol: Symbol) -> usize {
        self.syms.push(symbol);
        self.syms.len() - 1
    }

    fn new_var(&mut self, ty: Ty, is_const: bool) -> Symbol {
        Symbol {
            kind: SymKind::Var,
            ty,
            auto_key: None,
            is_const,
            prepared: false,
            track: false,
            last_write: None,
            sig: None,
            bounds: None,
            decl: None,
            used: false,
            fn_key: None,
            type_expr: None,
        }
    }

    fn declare_var(&mut self, name: &str, span: Span, symbol: Symbol) -> usize {
        let id = self.add_symbol(symbol);
        self.declare_symbol_id(name, id, span);
        self.init.set.insert(id);
        id
    }

    fn sym_ty(&self, id: usize) -> Ty {
        let symbol = &self.syms[id];
        match symbol.auto_key {
            Some(key) => self
                .res
                .auto_types
                .get(&key)
                .cloned()
                .unwrap_or(Ty::Unknown),
            None => symbol.ty.clone(),
        }
    }

    fn lookup(&self, name: &str) -> Option<usize> {
        let found = self.lookup_untracked(name);
        if let Some(id) = found {
            self.touched.borrow_mut().insert(id);
        }
        found
    }

    fn lookup_untracked(&self, name: &str) -> Option<usize> {
        for scope in self.scopes.iter().rev() {
            if let Some(&id) = scope.get(name) {
                return Some(id);
            }
        }
        if let Some(&id) = self.hoisted.get(name) {
            return Some(id);
        }
        let module = self.current_module.as_ref()?;
        self.modules.get(module)?.public.get(name).copied()
    }

    /// Warns about `use` directives whose module or imported names the unit never touches.
    fn report_unused_imports(&mut self, index: usize, unit: &Unit) {
        if self.system {
            return;
        }
        // A module's `require` forces the main file to `use` the target, even
        // when the main file itself never touches it.
        let required: HashSet<usize> = self
            .units
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .flat_map(|(_, other)| other.imports.iter())
            .filter(|import| import.kind == DirectiveKind::Require)
            .map(|import| import.unit)
            .collect();
        let units = self.units;
        for import in &unit.imports {
            if import.kind != DirectiveKind::Use {
                continue;
            }
            let target = &units[import.unit];
            match &target.kind {
                UnitKind::Module(name) | UnitKind::Sys { name, .. } => {
                    if self.used_modules.contains(name) || required.contains(&import.unit) {
                        continue;
                    }
                    self.warning(
                        import.span,
                        codes::UNUSED_USE,
                        format!("Module '{}' is imported but never used.", name),
                        &format!(
                            "Remove this 'use', or call something from it, like '{}::name'.",
                            name
                        ),
                    );
                }
                UnitKind::Resource => {
                    let Some(getting) = &import.getting else {
                        continue;
                    };
                    let exported = self.exports.get(&import.unit).cloned().unwrap_or_default();
                    // Names that failed to import already have an error.
                    let known: Vec<&Import> = getting
                        .iter()
                        .filter(|wanted| exported.contains_key(&wanted.name))
                        .collect();
                    let unused: Vec<&Import> = known
                        .iter()
                        .copied()
                        .filter(|wanted| {
                            let id = exported[&wanted.name];
                            !self.touched.borrow().contains(&id) && !wanted.name.starts_with('_')
                        })
                        .collect();
                    if unused.is_empty() {
                        continue;
                    }
                    if unused.len() == known.len() && !required.contains(&import.unit) {
                        self.warning(
                            import.span,
                            codes::UNUSED_USE,
                            format!("Nothing imported from '{}' is ever used.", target.stem),
                            "Remove this 'use' directive.",
                        );
                    } else {
                        for wanted in unused {
                            self.warning(
                                wanted.span,
                                codes::UNUSED_IMPORT,
                                format!("Imported name '{}' is never used.", wanted.name),
                                &format!(
                                    "Remove it from 'getting', or rename it to '_{}' to silence this warning.",
                                    wanted.name
                                ),
                            );
                        }
                    }
                }
                UnitKind::Main => {}
            }
        }
    }

    fn check_declared_bounds(&mut self, ty: &TypeExpr) {
        let problem = match &ty.kind {
            TypeKind::Int { min: Some(a), max: Some(b) } | TypeKind::Str { min: Some(a), max: Some(b) }
                if a > b =>
            {
                Some(format!("The minimum {} is greater than the maximum {}.", a, b))
            }
            TypeKind::Float { min: Some(a), max: Some(b) } if a > b => {
                Some(format!("The minimum {} is greater than the maximum {}.", a, b))
            }
            TypeKind::Str { min: Some(a), .. } if *a < 0 => {
                Some(format!("A string length cannot be negative (minimum {}).", a))
            }
            TypeKind::Str { max: Some(b), .. } if *b < 0 => {
                Some(format!("A string length cannot be negative (maximum {}).", b))
            }
            TypeKind::Unsigned(inner) => match &inner.kind {
                TypeKind::Int { min: Some(a), .. } if *a < 0 => {
                    Some(format!("'Unsigned' cannot have a negative minimum ({}).", a))
                }
                TypeKind::Float { min: Some(a), .. } if *a < 0.0 => {
                    Some(format!("'Unsigned' cannot have a negative minimum ({}).", a))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(message) = problem {
            self.error(
                ty.span,
                codes::INVALID_BOUNDS,
                message,
                "Write the bounds as <min, max> with min <= max.",
            );
        }
    }

    fn resolve(&mut self, ty: &TypeExpr) -> Ty {
        self.check_declared_bounds(ty);
        match &ty.kind {
            TypeKind::Int { .. } => Ty::Int,
            TypeKind::Float { .. } => Ty::Float,
            TypeKind::Unsigned(inner) => self.resolve(inner),
            TypeKind::Bool => Ty::Bool,
            TypeKind::Char => Ty::Char,
            TypeKind::Str { .. } => Ty::Str,
            TypeKind::Array(inner, size) => {
                let inner = self.resolve_closed(inner);
                Ty::Array(Box::new(inner), *size)
            }
            TypeKind::Vector(inner) => Ty::Vector(Box::new(self.resolve_closed(inner))),
            TypeKind::Union(members) => {
                Ty::Union(members.iter().map(|m| self.resolve_closed(m)).collect())
            }
            TypeKind::Preparing(inner) => self.resolve(inner),
            TypeKind::Function(ret) => Ty::Function(Box::new(self.resolve(ret)), FnId::default()),
            TypeKind::Object => Ty::Object(Vec::new()),
            TypeKind::Void => Ty::Void,
            TypeKind::Auto => Ty::Unknown,
        }
    }

    fn resolve_closed(&mut self, ty: &TypeExpr) -> Ty {
        let resolved = self.resolve(ty);
        if resolved.is_open_object() {
            self.error(
                ty.span,
                codes::OPEN_OBJECT,
                "'Object' cannot be used as a type argument.".to_string(),
                "Declare the object with a literal initializer instead.",
            );
            return Ty::Unknown;
        }
        resolved
    }

    fn hoist_block(&mut self, block: &Block) {
        for stmt in &block.stmts {
            match &stmt.kind {
                StmtKind::Define {
                    name,
                    name_span,
                    ty,
                    vis: Vis::Public,
                    is_const,
                    ..
                } => {
                    self.hoist_symbol(name, *name_span, ty, *is_const, false);
                }
                StmtKind::Prepare {
                    name,
                    name_span,
                    ty,
                    vis: Vis::Public,
                } => {
                    self.hoist_symbol(name, *name_span, ty, false, true);
                }
                StmtKind::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for (_, body) in branches {
                        self.hoist_block(body);
                    }
                    if let Some(body) = otherwise {
                        self.hoist_block(body);
                    }
                }
                StmtKind::While { body, .. }
                | StmtKind::For { body, .. }
                | StmtKind::Repeat { body, .. } => self.hoist_block(body),
                StmtKind::Select { cases, default, .. } => {
                    for case in cases {
                        self.hoist_block(&case.body);
                    }
                    if let Some(body) = default {
                        self.hoist_block(body);
                    }
                }
                _ => {}
            }
        }
    }

    fn hoist_symbol(&mut self, name: &str, span: Span, ty: &TypeExpr, is_const: bool, prepared: bool) {
        if self.hoisted.contains_key(name) {
            self.error(
                span,
                codes::DUPLICATE_DEFINITION,
                format!("Public variable '{}' is already defined.", name),
                "Public variables share a single namespace in the file.",
            );
            return;
        }
        let is_auto = matches!(ty.kind, TypeKind::Auto | TypeKind::Object);
        let resolved = self.resolve(ty);
        let mut symbol = self.new_var(resolved, is_const);
        symbol.prepared = prepared;
        symbol.bounds = ty.int_bounds();
        if is_auto {
            symbol.auto_key = Some((self.file, span));
        }
        let id = self.add_symbol(symbol);
        self.hoisted.insert(name.to_string(), id);
        self.hoisted_keys.insert((self.file, span), id);
    }

    fn declare_items(&mut self, unit: &Unit) {
        for item in &unit.program.items {
            match &item.kind {
                ItemKind::Func(func) => {
                    self.hoist_block(&func.body);
                    if let (FuncRole::Plain, Some(name)) = (func.role, &func.name) {
                        let sig = self.sig_of(&func.params, Ty::Void, RetRule::Fixed);
                        self.declare_callable(name, SymKind::Func, sig, func.span);
                    }
                }
                ItemKind::Recipe(recipe) => {
                    self.hoist_block(&recipe.body);
                    let ret = self.resolve_closed(&recipe.out_ty);
                    let rule = rule_for(&recipe.out_ty, &recipe.params);
                    let sig = self.sig_of(&recipe.params, ret, rule);
                    self.declare_callable(&recipe.name, SymKind::Recipe, sig, recipe.span);
                }
                ItemKind::Module(module) => self.declare_module(module),
                ItemKind::Decl(stmt) => self.declare_global(stmt),
            }
        }
    }

    fn sig_of(&mut self, params: &[Param], ret: Ty, rule: RetRule) -> Sig {
        let params = params
            .iter()
            .map(|p| ParamSig {
                ty: self.resolve(&p.ty),
                variadic: p.variadic,
                default: p.default.clone(),
                bounds: p.ty.int_bounds(),
                generic: p.ty.contains_auto(),
                plain_auto: matches!(p.ty.kind, TypeKind::Auto) && !p.variadic,
                is_ref: p.ty.is_ref && !p.variadic,
                type_expr: p.ty.clone(),
            })
            .collect();
        Sig { params, ret, rule }
    }

    fn declare_callable(&mut self, name: &str, kind: SymKind, sig: Sig, span: Span) -> usize {
        let mut symbol = self.new_var(Ty::Function(Box::new(sig.ret.clone()), FnId::default()), true);
        symbol.kind = kind;
        symbol.sig = Some(sig);
        symbol.fn_key = Some((self.file, span));
        let id = self.add_symbol(symbol);
        self.declare_symbol_id(name, id, span);
        id
    }

    fn declare_module(&mut self, module: &ModuleDecl) {
        let mut info = ModuleInfo::default();
        for (fields, is_public) in [(&module.public, true), (&module.local, false)] {
            for field in fields {
                let is_auto = matches!(field.ty.kind, TypeKind::Auto | TypeKind::Object);
                let ty = self.resolve(&field.ty);
                let mut symbol = self.new_var(ty, false);
                symbol.bounds = field.ty.int_bounds();
                if is_auto {
                    symbol.auto_key = Some((self.file, field.span));
                }
                // A field holding a lambda keeps its signature, so calls can
                // fill in default arguments (C++ lambdas have no defaults).
                if let ExprKind::Lambda(lambda) = &field.value.kind {
                    let ret = self.resolve(&lambda.ret);
                    let sig = self.sig_of(&lambda.params, ret, RetRule::Fixed);
                    symbol.sig = Some(sig);
                }
                let id = self.add_symbol(symbol);
                let target = if is_public { &mut info.public } else { &mut info.local };
                if target.insert(field.name.clone(), id).is_some() {
                    self.error(
                        field.span,
                        codes::DUPLICATE_DEFINITION,
                        format!("'{}' is already defined in module '{}'.", field.name, module.name),
                        "",
                    );
                }
            }
        }
        for func in &module.funcs {
            self.hoist_block(&func.body);
            let Some(name) = &func.name else { continue };
            let sig = self.sig_of(&func.params, Ty::Void, RetRule::Fixed);
            self.declare_member(&mut info, name, SymKind::Func, sig, func.span);
        }
        for recipe in &module.recipes {
            self.hoist_block(&recipe.body);
            let ret = self.resolve_closed(&recipe.out_ty);
            let rule = rule_for(&recipe.out_ty, &recipe.params);
            let sig = self.sig_of(&recipe.params, ret, rule);
            self.declare_member(&mut info, &recipe.name, SymKind::Recipe, sig, recipe.span);
        }
        for name in &self.mutates {
            if let Some(&id) = info.public.get(name) {
                self.mutating.insert(id);
            }
        }
        if self.modules.insert(module.name.clone(), info).is_some() {
            self.error(
                module.span,
                codes::DUPLICATE_DEFINITION,
                format!("Module '{}' is already defined.", module.name),
                "",
            );
        }
    }

    fn declare_member(
        &mut self,
        info: &mut ModuleInfo,
        name: &str,
        kind: SymKind,
        sig: Sig,
        span: Span,
    ) -> usize {
        let mut symbol = self.new_var(Ty::Function(Box::new(sig.ret.clone()), FnId::default()), true);
        symbol.kind = kind;
        symbol.sig = Some(sig);
        symbol.fn_key = Some((self.file, span));
        let id = self.add_symbol(symbol);
        if info.public.insert(name.to_string(), id).is_some() {
            self.error(
                span,
                codes::DUPLICATE_DEFINITION,
                format!("'{}' is already defined in this module.", name),
                "",
            );
        }
        id
    }

    fn declare_global(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Define {
                name,
                name_span,
                ty,
                is_const,
                ..
            } => {
                let is_auto = matches!(ty.kind, TypeKind::Auto | TypeKind::Object);
                let resolved = self.resolve(ty);
                let mut symbol = self.new_var(resolved, *is_const);
                symbol.bounds = ty.int_bounds();
                if is_auto {
                    symbol.auto_key = Some((self.file, *name_span));
                }
                let id = self.add_symbol(symbol);
                self.declare_symbol_id(name, id, *name_span);
                self.init.set.insert(id);
            }
            StmtKind::Prepare {
                name,
                name_span,
                ty,
                ..
            } => {
                let resolved = self.resolve(ty);
                let mut symbol = self.new_var(resolved, false);
                symbol.prepared = true;
                let id = self.add_symbol(symbol);
                self.declare_symbol_id(name, id, *name_span);
            }
            StmtKind::DefineLambda {
                name,
                name_span,
                lambda,
            } => {
                let ret = self.resolve(&lambda.ret);
                let sig = self.sig_of(&lambda.params, ret, RetRule::Fixed);
                self.declare_callable(name, SymKind::Lambda, sig, *name_span);
            }
            _ => {}
        }
    }

    fn check_items(&mut self, unit: &Unit) {
        for item in &unit.program.items {
            match &item.kind {
                ItemKind::Func(func) => self.check_func(func),
                ItemKind::Recipe(recipe) => self.check_recipe(recipe),
                ItemKind::Module(module) => self.check_module(module),
                ItemKind::Decl(stmt) => {
                    self.ctx = FnContext::global();
                    self.stmt(stmt);
                }
            }
        }
    }

    fn check_module(&mut self, module: &ModuleDecl) {
        self.current_module = Some(module.name.clone());
        self.ctx = FnContext::named(FnKind::Global, &module.name);
        for field in module.public.iter().chain(module.local.iter()) {
            let found = self.expr(&field.value);
            let is_auto = matches!(field.ty.kind, TypeKind::Auto | TypeKind::Object);
            let ids = self.modules.get(&module.name).map(|info| {
                info.public
                    .get(&field.name)
                    .or_else(|| info.local.get(&field.name))
                    .copied()
            });
            let Some(Some(id)) = ids else { continue };
            if is_auto {
                self.widen_auto(id, &found, field.span);
            } else {
                let wanted = self.sym_ty(id);
                self.expect_assignable(&wanted, &found, field.value.span);
                self.syms[id].type_expr = Some(field.ty.clone());
                self.check_array_length(&wanted, &field.value);
                self.check_value(&field.ty, &field.value);
            }
        }
        for func in &module.funcs {
            self.check_func(func);
        }
        for recipe in &module.recipes {
            self.check_recipe(recipe);
        }
        self.current_module = None;
    }

    fn check_func(&mut self, func: &FuncDecl) {
        let name = match func.role {
            FuncRole::Main => "main_entry".to_string(),
            FuncRole::Exit => "exit_handler".to_string(),
            _ => func.name.clone().unwrap_or_else(|| "autoExec".to_string()),
        };
        self.function(FnKind::Plain, &name, &func.params, &func.body, None, Some((self.file, func.span)));
    }

    fn check_recipe(&mut self, recipe: &RecipeDecl) {
        let out_ty = self.resolve_closed(&recipe.out_ty);
        let out = (recipe.out_name.clone(), out_ty, recipe.span);
        self.function(
            FnKind::Recipe,
            &recipe.name,
            &recipe.params,
            &recipe.body,
            Some(out),
            Some((self.file, recipe.span)),
        );
    }

    fn function(
        &mut self,
        kind: FnKind,
        name: &str,
        params: &[Param],
        body: &Block,
        out: Option<(String, Ty, Span)>,
        key: Option<Key>,
    ) {
        let saved_ctx = std::mem::replace(&mut self.ctx, FnContext::named(kind.clone(), name));
        self.ctx.key = key;
        self.ctx.mutated_params = vec![false; params.len()];
        let saved_init = std::mem::take(&mut self.init);
        let first_symbol = self.syms.len();
        self.scopes.push(HashMap::new());
        for param in params {
            let ty = if param.variadic {
                if matches!(param.ty.kind, TypeKind::Auto) {
                    Ty::Unknown
                } else {
                    Ty::Vector(Box::new(self.resolve(&param.ty)))
                }
            } else {
                self.resolve(&param.ty)
            };
            let mut symbol = self.new_var(ty.clone(), false);
            symbol.bounds = if param.variadic {
                None
            } else {
                param.ty.int_bounds()
            };
            if !param.variadic {
                symbol.type_expr = Some(param.ty.clone());
            }
            let bounds = symbol.bounds;
            let param_id = self.declare_var(&param.name, param.span, symbol);
            self.ctx.param_ids.push((param_id, param.ty.is_ref && !param.variadic));
            if let Some(default) = &param.default {
                self.check_default(&ty, bounds, default);
            }
        }
        if let Some((out_name, out_ty, span)) = &out {
            let mut symbol = self.new_var(out_ty.clone(), false);
            symbol.prepared = true;
            symbol.track = true;
            let id = self.add_symbol(symbol);
            self.declare_symbol_id(out_name, id, *span);
            self.ctx.out_var = Some(id);
        }
        self.block_in_scope(body);
        if let Some(id) = self.ctx.out_var {
            if !self.init.unreachable && !self.init.set.contains(&id) {
                self.error(
                    Span::new(1, 1, 1),
                    codes::NOT_INITIALIZED,
                    format!("Recipe '{}' can finish without assigning its result.", name),
                    "Assign the result variable on every path before the recipe ends.",
                );
            }
        }
        self.report_unused(first_symbol);
        if let Some(key) = self.ctx.key {
            let mut before = self.summaries.get(&key).cloned().unwrap_or_default();
            before.params.resize(params.len(), false);
            let mut merged = before.clone();
            for (index, flag) in self.ctx.mutated_params.iter().enumerate() {
                if *flag {
                    merged.params[index] = true;
                }
            }
            merged.globals.extend(self.ctx.mutated_globals.iter().cloned());
            merged.iterates.extend(self.ctx.iterated_globals.iter().cloned());
            if merged != before {
                self.changed = true;
            }
            self.summaries.insert(key, merged);
        }
        self.scopes.pop();
        self.ctx = saved_ctx;
        self.init = saved_init;
    }

    fn check_default(&mut self, ty: &Ty, bounds: Option<(i64, i64)>, default: &Expr) {
        if !is_literal(default) {
            self.error(
                default.span,
                codes::INVALID_DEFAULT,
                "Default values must be literals.".to_string(),
                "Use a number, string, character, boolean or a list of literals.",
            );
            return;
        }
        let found = self.expr(default);
        self.expect_assignable(ty, &found, default.span);
        self.check_fit(bounds, default);
    }

    fn report_unused(&mut self, first_symbol: usize) {
        for id in first_symbol..self.syms.len() {
            let Some((span, name)) = self.syms[id].decl.take() else {
                continue;
            };
            if !self.syms[id].used && !name.starts_with('_') {
                self.warning(
                    span,
                    codes::UNUSED_VARIABLE,
                    format!("Variable '{}' is declared but never read.", name),
                    &format!("Remove it, or rename it to '_{}' to silence this warning.", name),
                );
            }
        }
    }

    fn block(&mut self, block: &Block) {
        self.scopes.push(HashMap::new());
        self.block_in_scope(block);
        self.scopes.pop();
    }

    fn block_in_scope(&mut self, block: &Block) {
        let mut diverged = false;
        let mut warned = false;
        for stmt in &block.stmts {
            if diverged && !warned {
                warned = true;
                self.warning(
                    stmt.span,
                    codes::UNREACHABLE_CODE,
                    "This code is unreachable.".to_string(),
                    "Remove it, or move it before the statement that leaves the scope.",
                );
            }
            self.stmt(stmt);
            diverged = matches!(
                stmt.kind,
                StmtKind::Drop(_)
                    | StmtKind::Skip
                    | StmtKind::Return(_)
                    | StmtKind::Deliver
                    | StmtKind::End(_)
                    | StmtKind::EndError(_)
                    | StmtKind::EndSuccess
            );
        }
    }

    fn reset_tracking(&mut self) {
        for symbol in &mut self.syms {
            symbol.last_write = None;
        }
    }

    fn diverge(&mut self) {
        self.init.unreachable = true;
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Define {
                name,
                name_span,
                ty,
                init,
                is_const,
                vis,
            } => self.define(name, *name_span, ty, init, *is_const, *vis),
            StmtKind::DefineLambda {
                name,
                name_span,
                lambda,
            } => self.define_lambda(name, *name_span, lambda),
            StmtKind::Prepare {
                name,
                name_span,
                ty,
                vis,
            } => {
                let resolved = self.resolve_closed(ty);
                if *vis == Vis::Public && self.ctx.kind != FnKind::Global {
                    return;
                }
                let mut symbol = self.new_var(resolved, false);
                symbol.prepared = true;
                if self.ctx.kind == FnKind::Global {
                    if let Some(&id) = self.scopes[0].get(name) {
                        self.init.set.remove(&id);
                        return;
                    }
                }
                if self.ctx.kind != FnKind::Global {
                    symbol.decl = Some((*name_span, name.clone()));
                }
                let id = self.add_symbol(symbol);
                self.declare_symbol_id(name, id, *name_span);
            }
            StmtKind::Assign { target, value } => self.assign(target, value),
            StmtKind::Expr(expr) => {
                self.expr(expr);
            }
            StmtKind::If {
                branches,
                otherwise,
                label,
            } => self.if_stmt(branches, otherwise, label),
            StmtKind::While { cond, body, label } => {
                self.reset_tracking();
                self.expr(cond);
                let before = self.init.clone();
                self.ctx.ctrl.push(Ctrl {
                    label: label.clone(),
                    is_loop: true,
                });
                self.block(body);
                self.ctx.ctrl.pop();
                self.init = before;
                self.reset_tracking();
            }
            StmtKind::For {
                var,
                var_span,
                is_const,
                iter,
                body,
                label,
            } => self.for_stmt(stmt.span, var, *var_span, *is_const, iter, body, label),
            StmtKind::Repeat {
                count,
                alias,
                body,
                until,
            } => self.repeat_stmt(count, alias, body, until),
            StmtKind::Select {
                is_match,
                value,
                cases,
                default,
                label,
            } => self.select_stmt(*is_match, value, cases, default, label),
            StmtKind::Drop(target) => self.drop_stmt(stmt.span, target),
            StmtKind::Watch {
                var,
                var_span,
                on_use,
                lambda,
            } => self.watch_stmt(var, *var_span, *on_use, lambda),
            StmtKind::Skip => {
                if !self.ctx.ctrl.iter().any(|c| c.is_loop) {
                    self.warning(
                        stmt.span,
                        codes::IGNORED_SKIP,
                        "'skip' outside of a loop has no effect.".to_string(),
                        "Remove the 'skip' or move it inside a loop.",
                    );
                }
            }
            StmtKind::Return(value) => {
                let found = self.expr(value);
                match self.ctx.kind.clone() {
                    FnKind::Lambda(ret) => {
                        if ret == Ty::Void {
                            self.error(
                                stmt.span,
                                codes::INVALID_RETURN,
                                "'return' is not allowed in a lambda that returns Void.".to_string(),
                                "Change the lambda's return type.",
                            );
                        } else {
                            self.expect_assignable(&ret, &found, value.span);
                            if let Some(declared) = self.ret_types.last().cloned() {
                                self.check_value(&declared, value);
                            }
                        }
                    }
                    _ => self.error(
                        stmt.span,
                        codes::INVALID_RETURN,
                        "'return' is only allowed inside lambdas.".to_string(),
                        "Recipes use 'deliver' to give their result back.",
                    ),
                }
                self.diverge();
            }
            StmtKind::Deliver => {
                match self.ctx.out_var {
                    Some(id) if self.ctx.kind == FnKind::Recipe => {
                        if !self.init.unreachable && !self.init.set.contains(&id) {
                            self.error(
                                stmt.span,
                                codes::NOT_INITIALIZED,
                                "The recipe result is not initialized at 'deliver'.".to_string(),
                                "Assign the result variable before delivering.",
                            );
                        }
                    }
                    _ => self.error(
                        stmt.span,
                        codes::INVALID_DELIVER,
                        "'deliver' is only allowed inside recipes.".to_string(),
                        "",
                    ),
                }
                self.diverge();
            }
            StmtKind::Await { amount, unit } => {
                let found = self.expr(amount);
                if !found.is_numeric() {
                    self.expect_assignable(&Ty::Int, &found, amount.span);
                }
                if let Some(unit) = unit {
                    let found = self.expr(unit);
                    self.expect_assignable(&Ty::Str, &found, unit.span);
                    if let ExprKind::Str(text) = &unit.kind {
                        if !TIME_UNITS.contains(&text.as_str()) {
                            self.error(
                                unit.span,
                                codes::INVALID_TIME_UNIT,
                                format!("Unknown time unit '{}'.", text),
                                "Use milliseconds, centiseconds, deciseconds, seconds or minutes.",
                            );
                        }
                    }
                }
            }
            StmtKind::End(code) => {
                if let Some(code) = code {
                    let found = self.expr(code);
                    self.expect_assignable(&Ty::Int, &found, code.span);
                }
                self.diverge();
            }
            StmtKind::EndError(message) => {
                let found = self.expr(message);
                self.expect_assignable(&Ty::Str, &found, message.span);
                self.diverge();
            }
            StmtKind::EndSuccess => self.diverge(),
            StmtKind::TypeTsf {
                value,
                ty,
                name,
                name_span,
            } => {
                let found = self.expr(value);
                let target = self.resolve_closed(ty);
                if !self.convertible(&found, &target) {
                    self.error(
                        value.span,
                        codes::TYPE_MISMATCH,
                        format!("Cannot convert {} to {}.", found.name(), target.name()),
                        "Use 'couldtsf' to check whether a conversion is possible.",
                    );
                }
                let symbol = self.new_var(target, false);
                self.declare_var(name, *name_span, symbol);
            }
            StmtKind::CouldTsf {
                value,
                ty,
                name,
                name_span,
            } => {
                self.expr(value);
                self.resolve_closed(ty);
                let symbol = self.new_var(Ty::Bool, false);
                self.declare_var(name, *name_span, symbol);
            }
        }
    }

    fn convertible(&self, from: &Ty, to: &Ty) -> bool {
        let scalar = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool | Ty::Char | Ty::Str | Ty::Unknown);
        (scalar(from) && scalar(to)) || assignable(to, from) || matches!(to, Ty::Bool)
    }

    fn define(&mut self, name: &str, name_span: Span, ty: &TypeExpr, init: &Expr, is_const: bool, vis: Vis) {
        if is_const && matches!(ty.kind, TypeKind::Union(_)) {
            self.error(
                ty.span,
                codes::INVALID_UNION,
                "'Union' variables must be mutable.".to_string(),
                "Remove 'const' from the declaration.",
            );
        }
        let found = self.expr(init);
        let is_auto = matches!(ty.kind, TypeKind::Auto | TypeKind::Object);
        let hoisted = if vis == Vis::Public && self.ctx.kind != FnKind::Global {
            self.hoisted_keys.get(&(self.file, name_span)).copied()
        } else {
            None
        };
        let global = if self.ctx.kind == FnKind::Global {
            self.scopes[0].get(name).copied()
        } else {
            None
        };
        let id = match hoisted.or(global) {
            Some(id) => id,
            None => {
                // A plain 'Object' variable takes its shape from the initializer.
                let resolved = if matches!(ty.kind, TypeKind::Object) {
                    self.resolve(ty)
                } else {
                    self.resolve_closed(ty)
                };
                let mut symbol = self.new_var(resolved, is_const);
                symbol.track = self.ctx.kind != FnKind::Global;
                symbol.bounds = ty.int_bounds();
                if symbol.track {
                    symbol.decl = Some((name_span, name.to_string()));
                }
                if is_auto {
                    symbol.auto_key = Some((self.file, name_span));
                }
                let id = self.add_symbol(symbol);
                self.declare_symbol_id(name, id, name_span);
                id
            }
        };
        if is_auto {
            if matches!(ty.kind, TypeKind::Object) && !matches!(found, Ty::Object(_)) && found != Ty::Unknown {
                self.expect_assignable(&Ty::Object(Vec::new()), &found, init.span);
            }
            if matches!(ty.kind, TypeKind::Object) {
                self.res.auto_types.insert((self.file, name_span), found.clone());
            } else {
                self.widen_auto(id, &found, name_span);
            }
        } else {
            let wanted = self.sym_ty(id);
            self.expect_assignable(&wanted, &found, init.span);
            self.syms[id].type_expr = Some(ty.clone());
            self.check_array_length(&wanted, init);
            self.check_value(ty, init);
        }
        if is_const && self.syms[id].bounds.is_none() && self.syms[id].auto_key.is_none() {
            if let Some((low, high)) = self.range_of(init) {
                if low == high {
                    self.syms[id].bounds = Some((low, high));
                }
            }
        }
        if let ExprKind::Lambda(lambda) = &init.kind {
            if is_const && self.syms[id].sig.is_none() && self.syms[id].kind == SymKind::Var {
                let ret = self.resolve(&lambda.ret);
                let sig = self.sig_of(&lambda.params, ret, RetRule::Fixed);
                self.syms[id].sig = Some(sig);
            }
        }
        self.init.set.insert(id);
        if self.syms[id].track && hoisted.is_none() {
            self.syms[id].last_write = Some(name_span);
        }
    }

    fn define_lambda(&mut self, name: &str, name_span: Span, lambda: &Lambda) {
        let id = if self.ctx.kind == FnKind::Global {
            self.scopes[0].get(name).copied()
        } else {
            None
        };
        if id.is_none() {
            let ret = self.resolve(&lambda.ret);
            let sig = self.sig_of(&lambda.params, ret, RetRule::Fixed);
            self.declare_callable(name, SymKind::Lambda, sig, name_span);
        }
        self.lambda_body(lambda, name_span);
    }

    fn watch_stmt(&mut self, var: &str, var_span: Span, on_use: bool, lambda: &Lambda) {
        match self.lookup(var) {
            None => self.undefined(var, var_span),
            Some(id) => {
                if self.syms[id].kind != SymKind::Var {
                    self.error(
                        var_span,
                        codes::INVALID_WATCH_TARGET,
                        format!("Cannot watch '{}': only variables can be watched.", var),
                        "Functions, recipes and modules never change.",
                    );
                } else if !on_use && self.syms[id].is_const {
                    self.error(
                        var_span,
                        codes::INVALID_WATCH_TARGET,
                        format!("'{}' is a constant, so it is never assigned.", var),
                        &format!("Use 'watch {} usage(Function<auto> caller) {{ ... }}' to see where it is read.", var),
                    );
                }
                // The watcher reads the variable after every assignment, so earlier
                // assignments are not dead and the variable counts as used.
                self.syms[id].used = true;
                self.syms[id].track = false;
            }
        }
        self.lambda_body(lambda, var_span);
    }

    /// `f *= g` compares functions by declaration, so the code generator needs to
    /// know which identifiers are functions.
    fn note_fn_operand(&mut self, expr: &Expr) {
        let ExprKind::Ident(name) = &expr.kind else {
            return;
        };
        let Some(id) = self.lookup(name) else {
            return;
        };
        if matches!(self.syms[id].kind, SymKind::Func | SymKind::Recipe | SymKind::Lambda) {
            if let Some(key) = self.syms[id].fn_key {
                self.res.fn_refs.insert((self.file, expr.span), key);
            }
        }
    }

    fn lambda_body(&mut self, lambda: &Lambda, span: Span) -> Ty {
        let key = (self.file, span);
        self.res.lambdas.insert(key, lambda.clone());
        let ret = self.resolve(&lambda.ret);
        let saved = self.ctx.ctrl.clone();
        let name = self.ctx.name.clone();
        self.ret_types.push(lambda.ret.clone());
        self.function(FnKind::Lambda(ret.clone()), &name, &lambda.params, &lambda.body, None, None);
        self.ret_types.pop();
        self.ctx.ctrl = saved;
        Ty::Function(Box::new(ret), FnId(Some(key)))
    }

    fn widen_auto(&mut self, id: usize, found: &Ty, span: Span) {
        let Some(key) = self.syms[id].auto_key else {
            return;
        };
        let current = self.res.auto_types.get(&key).cloned();
        match current {
            None => {
                self.res.auto_types.insert(key, found.clone());
                self.changed = true;
            }
            Some(current) => match join(&current, found) {
                Some(next) => {
                    if next != current {
                        self.res.auto_types.insert(key, next);
                        self.changed = true;
                    }
                }
                None => self.error(
                    span,
                    codes::INCOMPATIBLE_AUTO,
                    format!(
                        "Type {} is incompatible with the inferred type {}.",
                        found.name(),
                        current.name()
                    ),
                    "Assign values of the same type, or declare the type explicitly.",
                ),
            },
        }
    }

    fn expect_assignable(&mut self, target: &Ty, found: &Ty, span: Span) {
        if !assignable(target, found) {
            self.error(
                span,
                codes::TYPE_MISMATCH,
                format!("Expected {}, found {}.", target.name(), found.name()),
                if matches!((target, found), (Ty::Function(..), Ty::Function(..))) {
                    "The function's return type must match the declared 'Function<...>' type."
                } else {
                    ""
                },
            );
        }
    }

    fn check_array_length(&mut self, target: &Ty, init: &Expr) {
        if let (Ty::Array(_, size), ExprKind::Array(items)) = (target, &init.kind) {
            if items.len() != *size {
                self.error(
                    init.span,
                    codes::OUT_OF_RANGE,
                    format!("Array<_, {}> expects {} elements, found {}.", size, size, items.len()),
                    "Use 'Vector' for lists with a variable length.",
                );
            }
        }
    }

    fn check_literal_range(&mut self, ty: &TypeExpr, init: &Expr) {
        match (&ty.kind, &init.kind) {
            (TypeKind::Str { min, max }, ExprKind::Str(text)) => {
                let length = text.chars().count() as i64;
                let below = min.map_or(false, |m| length < m);
                let above = max.map_or(false, |m| length > m);
                if below || above {
                    self.error(
                        init.span,
                        codes::OUT_OF_RANGE,
                        format!(
                            "String length {} is outside the allowed bounds [{}, {}].",
                            length,
                            min.unwrap_or(0),
                            max.map_or("inf".to_string(), |m| m.to_string())
                        ),
                        "Shorten or lengthen the text, or change the String<min, max> bounds.",
                    );
                }
            }
            _ => {}
        }
    }

    fn range_of(&self, expr: &Expr) -> Option<(i64, i64)> {
        match &expr.kind {
            ExprKind::Int(value) => Some((*value, *value)),
            ExprKind::Ident(name) => match builtin_constant(name) {
                Some((_, value)) => value.map(|v| (v, v)),
                None => self.lookup(name).and_then(|id| self.syms[id].bounds),
            },
            ExprKind::Unary(UnOp::Neg, inner) => {
                let (low, high) = self.range_of(inner)?;
                Some((high.checked_neg()?, low.checked_neg()?))
            }
            ExprKind::Binary(op, lhs, rhs) => {
                let (a, b) = self.range_of(lhs)?;
                let (c, d) = self.range_of(rhs)?;
                match op {
                    BinOp::Add => Some((a.checked_add(c)?, b.checked_add(d)?)),
                    BinOp::Sub => Some((a.checked_sub(d)?, b.checked_sub(c)?)),
                    BinOp::Mul => {
                        let products = [
                            a.checked_mul(c)?,
                            a.checked_mul(d)?,
                            b.checked_mul(c)?,
                            b.checked_mul(d)?,
                        ];
                        Some((*products.iter().min()?, *products.iter().max()?))
                    }
                    BinOp::Div if c > 0 || d < 0 => {
                        let quotients = [
                            a.checked_div(c)?,
                            a.checked_div(d)?,
                            b.checked_div(c)?,
                            b.checked_div(d)?,
                        ];
                        Some((*quotients.iter().min()?, *quotients.iter().max()?))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn check_index(&mut self, base: &Ty, index: &Expr) {
        let Some((low, high)) = self.range_of(index) else {
            return;
        };
        let limit = match base {
            Ty::Array(_, size) => *size as i64,
            _ => i64::MAX,
        };
        if low < 0 || high >= limit {
            let allowed = if limit == i64::MAX {
                "0..inf".to_string()
            } else {
                format!("0..{}", limit - 1)
            };
            self.error(
                index.span,
                codes::INDEX_OUT_OF_BOUNDS,
                format!(
                    "Index range [{}, {}] is outside the valid indices {}.",
                    bound_text(low),
                    bound_text(high),
                    allowed
                ),
                "Check the index before using it.",
            );
        }
    }

    /// Checks a value against every bound its declared type carries, looking
    /// inside lists: `Vector<Int<1, 2>>` checks each element, `Float<0, 1>`
    /// checks float literals and `String<min, max>` checks text literals.
    fn check_value(&mut self, ty: &TypeExpr, value: &Expr) {
        match (&ty.kind, &value.kind) {
            (TypeKind::Unsigned(inner), _) => match &inner.kind {
                TypeKind::Float { min, max } => {
                    self.check_float(Some(min.unwrap_or(0.0)), *max, value)
                }
                _ => self.check_fit(ty.int_bounds(), value),
            },
            (TypeKind::Int { .. }, _) => self.check_fit(ty.int_bounds(), value),
            (TypeKind::Float { min, max }, _) => self.check_float(*min, *max, value),
            (TypeKind::Str { .. }, _) => self.check_literal_range(ty, value),
            (TypeKind::Array(inner, size), ExprKind::Array(items)) => {
                if items.len() != *size {
                    self.error(
                        value.span,
                        codes::OUT_OF_RANGE,
                        format!("Array<_, {}> expects {} elements, found {}.", size, size, items.len()),
                        "Use 'Vector' for lists with a variable length.",
                    );
                }
                for item in items {
                    self.check_value(inner, item);
                }
            }
            (TypeKind::Vector(inner), ExprKind::Array(items)) => {
                for item in items {
                    self.check_value(inner, item);
                }
            }
            (TypeKind::Preparing(inner), _) => self.check_value(inner, value),
            _ => {}
        }
    }

    /// Functions stored in an object become C++ `std::function` members, so
    /// they must be lambdas with fully written types.
    fn check_function_field(&mut self, field: &ObjField) {
        match &field.value.kind {
            ExprKind::Lambda(lambda) => {
                let mut problems: Vec<String> = Vec::new();
                if !nameable(&lambda.ret) {
                    problems.push("its return type is 'auto', 'Function' or 'Object'".to_string());
                }
                for param in &lambda.params {
                    if param.variadic {
                        problems.push(format!("parameter '{}' is variadic ('...')", param.name));
                    } else if !nameable(&param.ty) {
                        problems.push(format!(
                            "parameter '{}' has an 'auto', 'Function' or 'Object' type",
                            param.name
                        ));
                    }
                }
                if !problems.is_empty() {
                    self.error(
                        field.value.span,
                        codes::UNTYPED_FUNCTION_FIELD,
                        format!(
                            "Function field '{}' cannot be stored in an object: {}.",
                            field.name,
                            problems.join("; ")
                        ),
                        "Functions inside an object cannot use 'auto' types, 'Function' types, 'Object' types or variadic parameters ('...'); write concrete types instead, e.g. Function<Void>(Int n). If you need any of these, move the function into a module, where signatures with 'auto' are allowed.",
                    );
                }
            }
            _ => self.error(
                field.value.span,
                codes::FUNCTION_FIELD_NOT_LAMBDA,
                format!("Function field '{}' must be written as a lambda.", field.name),
                "Write the function in place: Function<Void> run: Function<Void>() { ... }.",
            ),
        }
    }

    /// `vector::push(items, value)` and friends: the value must respect the
    /// bounds of the list's element type.
    fn check_vector_call(&mut self, callee: &Expr, arg_exprs: &[Option<&Expr>]) {
        let ExprKind::Path(parts) = &callee.kind else {
            return;
        };
        if parts.len() != 2 || parts[0] != "vector" {
            return;
        }
        let Some(Some(target)) = arg_exprs.first() else {
            return;
        };
        let Some(declared) = self.type_of_place(target) else {
            return;
        };
        let element = match strip_preparing(declared).kind {
            TypeKind::Array(inner, _) | TypeKind::Vector(inner) => strip_preparing(*inner),
            _ => return,
        };
        match parts[1].as_str() {
            "push" | "insert" => {
                let index = if parts[1] == "push" { 1 } else { 2 };
                if let Some(Some(item)) = arg_exprs.get(index) {
                    self.check_value(&element, item);
                }
            }
            "extend" => {
                if let Some(Some(other)) = arg_exprs.get(1) {
                    if let ExprKind::Array(items) = &other.kind {
                        for item in items {
                            self.check_value(&element, item);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn check_float(&mut self, min: Option<f64>, max: Option<f64>, value: &Expr) {
        let Some(found) = float_of(value) else {
            return;
        };
        let below = min.map_or(false, |m| found < m);
        let above = max.map_or(false, |m| found > m);
        if below || above {
            self.error(
                value.span,
                codes::OUT_OF_RANGE,
                format!(
                    "Value {} is outside the allowed range [{}, {}].",
                    found,
                    float_bound_text(min, "-inf"),
                    float_bound_text(max, "inf")
                ),
                "Use a value inside the declared bounds or widen the type bounds.",
            );
        }
    }

    /// The declared type of what an assignment target holds, when it is a
    /// variable or an element of a list variable.
    fn type_of_place(&self, target: &Expr) -> Option<TypeExpr> {
        match &target.kind {
            ExprKind::Ident(name) => {
                let id = self.lookup(name)?;
                self.syms[id].type_expr.clone().map(strip_preparing)
            }
            ExprKind::Index(base, _) => {
                let base_ty = strip_preparing(self.type_of_place(base)?);
                match base_ty.kind {
                    TypeKind::Array(inner, _) | TypeKind::Vector(inner) => Some(strip_preparing(*inner)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn check_fit(&mut self, target: Option<(i64, i64)>, value: &Expr) {
        let Some((low, high)) = target else {
            return;
        };
        match self.range_of(value) {
            Some((a, b)) if a >= low && b <= high => {}
            Some((a, b)) => self.error(
                value.span,
                codes::OUT_OF_RANGE,
                format!(
                    "Value range [{}, {}] does not fit in the allowed range [{}, {}].",
                    bound_text(a),
                    bound_text(b),
                    bound_text(low),
                    bound_text(high)
                ),
                "Narrow the expression or widen the type bounds.",
            ),
            None => {
                self.res.range_checks.insert((self.file, value.span), (low, high));
            }
        }
    }

    fn assign(&mut self, target: &Expr, value: &Expr) {
        let found = self.expr(value);
        self.forbid_while_iterating(target, None);
        self.note_mutation(target);
        match &target.kind {
            ExprKind::Ident(name) => {
                let Some(id) = self.lookup(name) else {
                    self.undefined(name, target.span);
                    return;
                };
                self.assign_symbol(id, name, &found, target.span, value);
            }
            ExprKind::Local(name) => {
                let id = self
                    .current_module
                    .as_ref()
                    .and_then(|m| self.modules.get(m))
                    .and_then(|info| info.local.get(name).copied());
                match id {
                    Some(id) => self.assign_symbol(id, name, &found, target.span, value),
                    None => self.undefined(name, target.span),
                }
            }
            ExprKind::Path(_) => {
                if let Some(id) = self.resolve_path(target) {
                    self.assign_symbol(id, "member", &found, target.span, value);
                }
            }
            _ => {
                let wanted = self.expr(target);
                self.expect_assignable(&wanted, &found, value.span);
                if let Some(declared) = self.type_of_place(target) {
                    self.check_value(&declared, value);
                }
                if let Some(id) = self.root_symbol(target) {
                    if self.syms[id].is_const {
                        self.error(
                            target.span,
                            codes::CONST_ASSIGNMENT,
                            "Cannot modify the contents of a constant.".to_string(),
                            "Remove 'const' from the declaration.",
                        );
                    }
                }
            }
        }
    }

    fn assign_symbol(&mut self, id: usize, name: &str, found: &Ty, span: Span, value: &Expr) {
        let value_span = value.span;
        let kind = self.syms[id].kind;
        if kind != SymKind::Var || self.syms[id].is_const {
            self.error(
                span,
                codes::CONST_ASSIGNMENT,
                format!("Cannot assign to '{}': constants, functions and modules are immutable.", name),
                "Declare it with 'define' (without 'const') if it must change.",
            );
            return;
        }
        if self.syms[id].auto_key.is_some() {
            self.widen_auto(id, found, value_span);
        } else {
            let wanted = self.sym_ty(id);
            self.expect_assignable(&wanted, found, value_span);
            match self.syms[id].type_expr.clone() {
                Some(declared) => self.check_value(&declared, value),
                None => {
                    let bounds = self.syms[id].bounds;
                    self.check_fit(bounds, value);
                }
            }
        }
        self.init.set.insert(id);
        if self.syms[id].track {
            if let Some(previous) = self.syms[id].last_write {
                self.warning(
                    previous,
                    codes::UNUSED_ASSIGNMENT,
                    format!("Value assigned to '{}' is never read before being overwritten.", name),
                    &format!("Remove the unused assignment or read '{}' before reassigning.", name),
                );
            }
            self.syms[id].last_write = Some(span);
        }
    }

    fn root_symbol(&self, expr: &Expr) -> Option<usize> {
        match &expr.kind {
            ExprKind::Ident(name) => self.lookup(name),
            ExprKind::Member(base, _) | ExprKind::Index(base, _) => self.root_symbol(base),
            _ => None,
        }
    }

    fn undefined(&mut self, name: &str, span: Span) {
        let scope = self.ctx.name.clone();
        self.error(
            span,
            codes::UNDEFINED_NAME,
            format!("Constant or variable '{}' is not defined at scope '{}'.", name, scope),
            &format!("Make sure '{}' is defined before this line.", name),
        );
    }

    fn if_stmt(&mut self, branches: &[(Expr, Block)], otherwise: &Option<Block>, label: &Option<String>) {
        self.reset_tracking();
        if label.is_some() {
            self.ctx.ctrl.push(Ctrl {
                label: label.clone(),
                is_loop: false,
            });
        }
        let before = self.init.clone();
        let mut result: Option<InitState> = None;
        for (cond, body) in branches {
            self.init = before.clone();
            // Branches exclude each other: a write in one never gets overwritten by the next.
            self.reset_tracking();
            self.expr(cond);
            self.block(body);
            result = Some(InitState::merge(result, self.init.clone()));
        }
        match otherwise {
            Some(body) => {
                self.init = before.clone();
                self.reset_tracking();
                self.block(body);
                result = Some(InitState::merge(result, self.init.clone()));
            }
            None => result = Some(InitState::merge(result, before)),
        }
        if label.is_some() {
            self.ctx.ctrl.pop();
        }
        self.init = result.unwrap_or_default();
        self.reset_tracking();
    }

    #[allow(clippy::too_many_arguments)]
    fn for_stmt(
        &mut self,
        span: Span,
        var: &str,
        var_span: Span,
        is_const: bool,
        iter: &Expr,
        body: &Block,
        label: &Option<String>,
    ) {
        self.reset_tracking();
        let found = self.expr(iter);
        let element = match &found {
            Ty::Vector(inner) | Ty::Array(inner, _) => (**inner).clone(),
            Ty::Str => Ty::Char,
            Ty::Object(_) => {
                self.res.object_iterations.insert((self.file, span));
                Ty::Str
            }
            Ty::Unknown => Ty::Unknown,
            other => {
                self.error(
                    iter.span,
                    codes::TYPE_MISMATCH,
                    format!("Cannot iterate over {}.", other.name()),
                    "'for ... of' accepts Vector, Array, String and Object.",
                );
                Ty::Unknown
            }
        };
        let before = self.init.clone();
        self.scopes.push(HashMap::new());
        let symbol = self.new_var(element, is_const);
        self.declare_var(var, var_span, symbol);
        self.ctx.ctrl.push(Ctrl {
            label: label.clone(),
            is_loop: true,
        });
        // Object loops walk a copy of the keys, so changing the object is harmless.
        let place = if matches!(found, Ty::Object(_)) {
            None
        } else {
            self.place_key(iter)
        };
        let global = place.as_ref().and_then(|key| self.global_of(iter, key.0));
        if let Some(global) = &global {
            self.ctx.iterated_globals.insert(global.clone());
        }
        if let Some(place) = &place {
            self.ctx.iterating.push(place.clone());
            self.ctx.iterating_global.push(global);
        }
        self.block_in_scope(body);
        if place.is_some() {
            self.ctx.iterating.pop();
            self.ctx.iterating_global.pop();
        }
        self.ctx.ctrl.pop();
        self.scopes.pop();
        self.init = before;
        self.reset_tracking();
    }

    /// The variable and member path an expression names, e.g. `world.enemies`.
    fn place_key(&self, expr: &Expr) -> Option<(usize, Vec<String>)> {
        match &expr.kind {
            ExprKind::Ident(name) => Some((self.lookup(name)?, Vec::new())),
            ExprKind::Member(base, field) => {
                let (id, mut path) = self.place_key(base)?;
                path.push(field.clone());
                Some((id, path))
            }
            _ => None,
        }
    }

    /// Resizing or replacing a container that a running `for` loop walks over
    /// invalidates the loop's references, so it is rejected at compile time.
    /// `via` is the function the container is being passed to, when indirect.
    fn forbid_while_iterating(&mut self, target: &Expr, via: Option<&str>) {
        if self.ctx.iterating.is_empty() {
            return;
        }
        let Some(key) = self.place_key(target) else {
            return;
        };
        let conflict = self.ctx.iterating.iter().any(|running| {
            running.0 == key.0 && (running.1.starts_with(&key.1) || key.1.starts_with(&running.1))
        });
        if conflict {
            let name = place_text(target);
            let message = match via {
                Some(callee) => format!(
                    "Cannot pass '{}' to '{}' while iterating over it: '{}' changes its size.",
                    name, callee, callee
                ),
                None => format!("Cannot change '{}' while iterating over it.", name),
            };
            self.error(target.span, codes::ITERATION_MUTATION, message, ITERATION_TIP);
        }
    }

    /// The global an expression is rooted in, if any. `public` variables
    /// declared inside a function (`define ... as public`) live in the global
    /// namespace too, so they count as globals.
    fn global_of(&self, expr: &Expr, id: usize) -> Option<(usize, String)> {
        let name = root_ident(expr)?;
        let in_file_scope = self.scopes.first().and_then(|scope| scope.get(name)).copied() == Some(id);
        let hoisted = self.hoisted.get(name).copied() == Some(id);
        if in_file_scope || hoisted {
            Some((self.unit_index, name.to_string()))
        } else {
            None
        }
    }

    /// A global handed to a reference parameter is reachable under two names
    /// inside the callee. That breaks when the callee resizes the global
    /// directly, or walks over it while resizing the parameter.
    fn forbid_global_aliasing(
        &mut self,
        callee: &Expr,
        args: &[Option<&Expr>],
        sig: Option<&Sig>,
        summary: &Summary,
    ) {
        for (index, arg) in args.iter().enumerate() {
            let Some(arg) = arg else {
                continue;
            };
            let by_reference = sig
                .and_then(|sig| sig.params.get(index))
                .map_or(false, |param| param.is_ref);
            if !by_reference {
                continue;
            }
            let Some((id, _)) = self.place_key(arg) else {
                continue;
            };
            let Some(global) = self.global_of(arg, id) else {
                continue;
            };
            let resized_param = summary.params.get(index).copied().unwrap_or(false);
            let message = if summary.globals.contains(&global) {
                format!(
                    "'{}' is passed by reference to '{}', which also changes it directly.",
                    global.1,
                    callee_text(callee)
                )
            } else if resized_param && summary.iterates.contains(&global) {
                format!(
                    "'{}' is passed to '{}', which loops over it while changing its size.",
                    global.1,
                    callee_text(callee)
                )
            } else {
                continue;
            };
            self.error(
                arg.span,
                codes::ALIASED_ARGUMENT,
                message,
                "Pass a copy ('define Vector<Int> copy = list;') or stop using the variable directly inside the function.",
            );
            return;
        }
    }

    /// Passing the same container to a reference parameter that the function
    /// resizes and to another reference parameter leaves the second one
    /// pointing at freed memory (e.g. `copy_all(list, list)` while the callee
    /// loops over one and pushes to the other).
    fn forbid_aliased_arguments(
        &mut self,
        callee: &Expr,
        target: &Expr,
        index: usize,
        args: &[Option<&Expr>],
        sig: Option<&Sig>,
    ) {
        let Some(key) = self.place_key(target) else {
            return;
        };
        for (other, arg) in args.iter().enumerate() {
            let Some(arg) = arg else {
                continue;
            };
            let by_reference = sig
                .and_then(|sig| sig.params.get(other))
                .map_or(false, |param| param.is_ref);
            if other == index || !by_reference {
                continue;
            }
            let Some(other_key) = self.place_key(arg) else {
                continue;
            };
            let overlaps = other_key.0 == key.0
                && (other_key.1.starts_with(&key.1) || key.1.starts_with(&other_key.1));
            if overlaps {
                let message = format!(
                    "'{}' is passed to two reference parameters of '{}', which changes its size.",
                    place_text(arg),
                    callee_text(callee)
                );
                self.error(
                    arg.span,
                    codes::ALIASED_ARGUMENT,
                    message,
                    "Use two different variables, or pass a copy ('define Vector<Int> copy = list;') for the read-only argument.",
                );
                return;
            }
        }
    }

    /// Records that the current function resizes or replaces `target`, so its
    /// callers can be checked too (`Summary`).
    fn note_mutation(&mut self, target: &Expr) {
        if self.ctx.key.is_none() {
            return;
        }
        let Some((id, _)) = self.place_key(target) else {
            return;
        };
        if let Some(index) = self
            .ctx
            .param_ids
            .iter()
            .position(|(param, is_ref)| *param == id && *is_ref)
        {
            self.ctx.mutated_params[index] = true;
            return;
        }
        if let Some(global) = self.global_of(target, id) {
            self.ctx.mutated_globals.insert(global);
        }
    }

    /// Looks at what a call can do to containers: system functions listed in
    /// `mutates`, and user functions whose summary says they resize a
    /// reference parameter or a global.
    fn check_call_effects(&mut self, callee: &Expr, args: &[Option<&Expr>], span: Span) {
        let id = match &callee.kind {
            ExprKind::Path(parts) if parts.len() == 2 => self
                .modules
                .get(&parts[0])
                .and_then(|module| module.public.get(&parts[1]))
                .copied(),
            ExprKind::Ident(name) => self.lookup(name),
            _ => None,
        };
        let Some(id) = id else {
            return;
        };
        let mut targets: Vec<&Expr> = Vec::new();
        let mut globals: Vec<(usize, String)> = Vec::new();
        let mut direct = false;
        if self.mutating.contains(&id) {
            direct = true;
            if let Some(Some(first)) = args.first() {
                targets.push(*first);
            }
        } else if let Some(summary) = self.syms[id]
            .fn_key
            .and_then(|key| self.summaries.get(&key))
            .cloned()
        {
            let sig = self.syms[id].sig.clone();
            for (index, flag) in summary.params.iter().enumerate() {
                if *flag {
                    if let Some(Some(arg)) = args.get(index) {
                        targets.push(*arg);
                        self.forbid_aliased_arguments(callee, arg, index, args, sig.as_ref());
                    }
                }
            }
            self.forbid_global_aliasing(callee, args, sig.as_ref(), &summary);
            globals = summary.globals.into_iter().collect();
        }
        if targets.is_empty() && globals.is_empty() {
            return;
        }
        let name = callee_text(callee);
        let via = if direct { None } else { Some(name.as_str()) };
        for target in targets {
            self.forbid_while_iterating(target, via);
            self.note_mutation(target);
        }
        for global in globals {
            let running = self
                .ctx
                .iterating_global
                .iter()
                .any(|known| known.as_ref() == Some(&global));
            if running {
                self.error(
                    span,
                    codes::ITERATION_MUTATION,
                    format!(
                        "Cannot call '{}' while iterating over '{}': it changes that container.",
                        name, global.1
                    ),
                    ITERATION_TIP,
                );
            }
            if self.ctx.key.is_some() {
                self.ctx.mutated_globals.insert(global);
            }
        }
    }

    fn repeat_stmt(&mut self, count: &Option<Expr>, alias: &Option<String>, body: &Block, until: &Option<Expr>) {
        self.reset_tracking();
        if let Some(count) = count {
            let found = self.expr(count);
            self.expect_assignable(&Ty::Int, &found, count.span);
        }
        let before = self.init.clone();
        self.scopes.push(HashMap::new());
        let alias_bounds = match count.as_ref().and_then(|c| self.range_of(c)) {
            Some((_, high)) if high > 0 => Some((0, high - 1)),
            _ => None,
        };
        if let Some(alias) = alias {
            let mut symbol = self.new_var(Ty::Int, true);
            symbol.bounds = alias_bounds;
            self.declare_var(alias, body_span(body), symbol);
        }
        self.ctx.repeat_depth.push(alias.is_none());
        self.ctx.ctrl.push(Ctrl {
            label: None,
            is_loop: true,
        });
        self.block_in_scope(body);
        if let Some(cond) = until {
            self.init.unreachable = false;
            self.expr(cond);
        }
        self.ctx.ctrl.pop();
        self.ctx.repeat_depth.pop();
        self.scopes.pop();
        if until.is_some() && !self.init.unreachable {
            self.reset_tracking();
        } else {
            self.init = before;
            self.reset_tracking();
        }
    }

    fn select_stmt(
        &mut self,
        is_match: bool,
        value: &Expr,
        cases: &[Case],
        default: &Option<Block>,
        label: &Option<String>,
    ) {
        self.reset_tracking();
        let subject = self.expr(value);
        if !is_match
            && !matches!(
                subject,
                Ty::Int | Ty::Float | Ty::Bool | Ty::Char | Ty::Str | Ty::Unknown
            )
        {
            self.error(
                value.span,
                codes::TYPE_MISMATCH,
                format!("'switch' only supports primitive values, found {}.", subject.name()),
                "Use 'match' to test properties of complex values.",
            );
        }
        self.ctx.ctrl.push(Ctrl {
            label: label.clone(),
            is_loop: false,
        });
        let before = self.init.clone();
        let mut result: Option<InitState> = None;
        for case in cases {
            self.init = before.clone();
            // Cases exclude each other: a write in one never gets overwritten by the next.
            self.reset_tracking();
            let test = self.expr(&case.test);
            if !is_match && !comparable(&subject, &test) {
                self.error(
                    case.test.span,
                    codes::TYPE_MISMATCH,
                    format!("Cannot compare {} with {}.", subject.name(), test.name()),
                    "",
                );
            }
            self.ctx.ctrl.push(Ctrl {
                label: case.label.clone(),
                is_loop: false,
            });
            self.block(&case.body);
            self.ctx.ctrl.pop();
            result = Some(InitState::merge(result, self.init.clone()));
        }
        match default {
            Some(body) => {
                self.init = before.clone();
                self.reset_tracking();
                self.block(body);
                result = Some(InitState::merge(result, self.init.clone()));
            }
            None => result = Some(InitState::merge(result, before)),
        }
        self.ctx.ctrl.pop();
        self.init = result.unwrap_or_default();
        self.reset_tracking();
    }

    fn drop_stmt(&mut self, span: Span, target: &DropTarget) {
        let depth = self.ctx.ctrl.len();
        match target {
            DropTarget::Count(count) if *count > depth + 1 => self.error(
                span,
                codes::INVALID_DROP,
                format!("Cannot drop {} scopes; only {} enclosing scope(s) exist.", count, depth + 1),
                "Use 'drop func;' to leave the whole function.",
            ),
            DropTarget::Label(name) => {
                if !self.ctx.ctrl.iter().any(|c| c.label.as_deref() == Some(name.as_str())) {
                    self.error(
                        span,
                        codes::UNKNOWN_LABEL,
                        format!("Label '{}' is not defined in an enclosing scope.", name),
                        "Labels are declared with 'as <name>' on loops, ifs, switches and cases.",
                    );
                }
            }
            _ => {}
        }
        self.diverge();
    }

    fn expr(&mut self, expr: &Expr) -> Ty {
        match &expr.kind {
            ExprKind::Int(_) => Ty::Int,
            ExprKind::Float(_) => Ty::Float,
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Char(_) => Ty::Char,
            ExprKind::Str(_) => Ty::Str,
            ExprKind::Interp(parts) => {
                for part in parts {
                    if let InterpPart::Expr(inner) = part {
                        self.expr(inner);
                    }
                }
                Ty::Str
            }
            ExprKind::Ident(name) => self.ident(name, expr.span),
            ExprKind::Path(_) => match self.resolve_path(expr) {
                Some(id) => self.sym_ty(id),
                None => Ty::Unknown,
            },
            ExprKind::Local(name) => {
                let id = self
                    .current_module
                    .as_ref()
                    .and_then(|m| self.modules.get(m))
                    .and_then(|info| info.local.get(name).copied());
                match id {
                    Some(id) => self.sym_ty(id),
                    None => {
                        self.error(
                            expr.span,
                            codes::UNDEFINED_NAME,
                            format!("'local {}' is not defined in this module.", name),
                            "'local' can only be used inside a module with a 'local' block.",
                        );
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Unary(op, inner) => self.unary(*op, inner, expr.span),
            ExprKind::Binary(op, lhs, rhs) => self.binary(*op, lhs, rhs, expr.span),
            ExprKind::AnyOf { op, lhs, items } => {
                let a = self.expr(lhs);
                for item in items {
                    let b = self.expr(item);
                    if *op == BinOp::Same {
                        self.note_fn_operand(lhs);
                        self.note_fn_operand(item);
                    }
                    self.binary_types(*op, a.clone(), b, lhs, item, expr.span);
                }
                Ty::Bool
            }
            ExprKind::Call(callee, args) => {
                let mut tys = Vec::new();
                for arg in args {
                    let ty = self.expr(arg);
                    tys.push((ty, arg.span, self.range_of(arg)));
                }
                let places: Vec<Option<&Expr>> = args.iter().map(Some).collect();
                self.check_call_effects(callee, &places, expr.span);
                self.call(callee, tys, &places, expr.span)
            }
            ExprKind::Member(base, name) => self.member(base, name, expr.span),
            ExprKind::Index(base, index) => {
                let base_ty = self.expr(base);
                let index_ty = self.expr(index);
                self.expect_assignable(&Ty::Int, &index_ty, index.span);
                self.check_index(&base_ty, index);
                match base_ty {
                    Ty::Vector(inner) | Ty::Array(inner, _) => *inner,
                    Ty::Str => Ty::Char,
                    Ty::Unknown => Ty::Unknown,
                    other => {
                        self.error(
                            expr.span,
                            codes::TYPE_MISMATCH,
                            format!("{} cannot be indexed.", other.name()),
                            "",
                        );
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Array(items) => {
                let mut element = Ty::Unknown;
                for item in items {
                    let found = self.expr(item);
                    match join(&element, &found) {
                        Some(next) => element = next,
                        None => {
                            self.error(
                                item.span,
                                codes::TYPE_MISMATCH,
                                format!("Array element has type {}, expected {}.", found.name(), element.name()),
                                "All elements of a list must share one type.",
                            );
                        }
                    }
                }
                Ty::Vector(Box::new(element))
            }
            ExprKind::Object(fields) => {
                let mut resolved = Vec::new();
                let mut seen: HashSet<&str> = HashSet::new();
                for field in fields {
                    if !seen.insert(field.name.as_str()) {
                        self.error(
                            field.value.span,
                            codes::DUPLICATE_FIELD,
                            format!("Object field '{}' is declared twice.", field.name),
                            "Remove or rename one of the fields.",
                        );
                    }
                    let found = self.expr(&field.value);
                    let declared = self.resolve_closed(&field.ty);
                    let ty = if matches!(field.ty.kind, TypeKind::Auto) {
                        found
                    } else {
                        self.expect_assignable(&declared, &found, field.value.span);
                        self.check_value(&field.ty, &field.value);
                        match (&declared, &found) {
                            (Ty::Function(ret, _), Ty::Function(_, id)) => Ty::Function(ret.clone(), *id),
                            _ => declared,
                        }
                    };
                    if matches!(ty, Ty::Function(..)) {
                        self.check_function_field(field);
                    }
                    resolved.push((field.name.clone(), ty));
                }
                let ty = Ty::Object(resolved);
                self.res.object_types.insert((self.file, expr.span), ty.clone());
                ty
            }
            ExprKind::Lambda(lambda) => self.lambda_body(lambda, expr.span),
            ExprKind::InlineIf { conds, otherwise } => {
                for cond in conds {
                    self.expr(cond);
                }
                if let Some(otherwise) = otherwise {
                    self.expr(otherwise);
                }
                Ty::Bool
            }
            ExprKind::Pipe(stages) => self.pipe(stages),
            ExprKind::Group(items) => {
                for item in items {
                    self.expr(item);
                }
                self.error(
                    expr.span,
                    codes::INVALID_STATEMENT,
                    "A parenthesized group is only valid as a pipe stage.".to_string(),
                    "Example: a |> (f, extra) |> g(x)",
                );
                Ty::Unknown
            }
            ExprKind::DropFlag => {
                if !self.ctx.ctrl.iter().any(|c| c.is_loop) {
                    self.error(
                        expr.span,
                        codes::INVALID_DROP,
                        "'&drop' can only be used inside a loop.".to_string(),
                        "",
                    );
                }
                Ty::Bool
            }
        }
    }

    fn ident(&mut self, name: &str, span: Span) -> Ty {
        if name == "__index" {
            if !self.ctx.repeat_depth.iter().any(|unaliased| *unaliased) {
                self.error(
                    span,
                    codes::INVALID_INDEX_USE,
                    "'__index' is only available inside a 'repeat' without an alias.".to_string(),
                    "Use the alias name given with 'repeat ... as <name>'.",
                );
            }
            return Ty::Int;
        }
        if builtin_constant(name).is_some() {
            return Ty::Int;
        }
        let Some(id) = self.lookup(name) else {
            self.undefined(name, span);
            return Ty::Unknown;
        };
        self.mark_read(id, name, span);
        self.sym_ty(id)
    }

    fn mark_read(&mut self, id: usize, name: &str, span: Span) {
        let symbol = &mut self.syms[id];
        symbol.last_write = None;
        symbol.used = true;
        let uninitialized = symbol.prepared && !self.init.unreachable && !self.init.set.contains(&id);
        if uninitialized {
            self.error(
                span,
                codes::NOT_INITIALIZED,
                format!("'{}' is not initialized.", name),
                "Assign a value before reading it.",
            );
        }
    }

    fn resolve_path(&mut self, expr: &Expr) -> Option<usize> {
        let ExprKind::Path(parts) = &expr.kind else {
            return None;
        };
        if parts.len() != 2 {
            self.error(
                expr.span,
                codes::UNDEFINED_MEMBER,
                format!("'{}' is not a valid module path.", parts.join("::")),
                "Use 'module::member'.",
            );
            return None;
        }
        let (module, member) = (&parts[0], &parts[1]);
        self.used_modules.insert(module.clone());
        if !self.visible.contains(module) || !self.modules.contains_key(module) {
            self.error(
                expr.span,
                codes::UNDEFINED_NAME,
                format!("Module '{}' is not defined or not imported.", module),
                &format!("Add 'use <{}>' or 'use \"./{}.k\"' at the top of the file.", module, module),
            );
            return None;
        }
        let info = &self.modules[module];
        if let Some(&id) = info.public.get(member) {
            return Some(id);
        }
        let is_local = info.local.contains_key(member);
        if is_local {
            self.error(
                expr.span,
                codes::PRIVATE_ACCESS,
                format!("'{}' is private to module '{}'.", member, module),
                "Only public members are accessible from outside the module.",
            );
        } else {
            self.error(
                expr.span,
                codes::UNDEFINED_MEMBER,
                format!("Module '{}' has no member '{}'.", module, member),
                "",
            );
        }
        None
    }

    fn unary(&mut self, op: UnOp, inner: &Expr, span: Span) -> Ty {
        let found = self.expr(inner);
        match op {
            UnOp::Neg => {
                if !found.is_numeric() {
                    self.error(
                        span,
                        codes::TYPE_MISMATCH,
                        format!("Cannot negate {}.", found.name()),
                        "",
                    );
                }
                found
            }
            UnOp::Not => Ty::Bool,
            UnOp::BitNot => {
                if !matches!(found, Ty::Int | Ty::Unknown) {
                    self.error(
                        span,
                        codes::TYPE_MISMATCH,
                        format!("Cannot apply '~' to {}.", found.name()),
                        "Bitwise operators only accept Int operands.",
                    );
                }
                found
            }
        }
    }

    fn binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr, span: Span) -> Ty {
        let a = self.expr(lhs);
        let b = self.expr(rhs);
        if op == BinOp::Same {
            self.note_fn_operand(lhs);
            self.note_fn_operand(rhs);
        }
        self.binary_types(op, a, b, lhs, rhs, span)
    }

    fn binary_types(&mut self, op: BinOp, a: Ty, b: Ty, lhs: &Expr, rhs: &Expr, span: Span) -> Ty {
        if matches!(op, BinOp::Div | BinOp::Rem) && self.range_of(rhs) == Some((0, 0)) {
            self.error(
                rhs.span,
                codes::DIVISION_BY_ZERO,
                "Division by zero.".to_string(),
                "The divisor is always zero here.",
            );
        }
        if op == BinOp::Rem && (a == Ty::Float || b == Ty::Float) {
            self.error(
                span,
                codes::TYPE_MISMATCH,
                format!("Operator '%' only accepts Int operands, found {} and {}.", a.name(), b.name()),
                "Convert the operands to Int first, e.g. with 'typetsf'.",
            );
            return Ty::Int;
        }
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                if a.is_numeric() && b.is_numeric() {
                    if a == Ty::Float || b == Ty::Float {
                        Ty::Float
                    } else if a == Ty::Unknown || b == Ty::Unknown {
                        Ty::Unknown
                    } else {
                        Ty::Int
                    }
                } else if op == BinOp::Add && a == Ty::Str && b == Ty::Str {
                    Ty::Str
                } else {
                    self.error(
                        span,
                        codes::TYPE_MISMATCH,
                        format!("Operator cannot be applied to {} and {}.", a.name(), b.name()),
                        "",
                    );
                    Ty::Unknown
                }
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                let integer = |ty: &Ty| matches!(ty, Ty::Int | Ty::Unknown);
                if integer(&a) && integer(&b) {
                    if a == Ty::Unknown || b == Ty::Unknown {
                        Ty::Unknown
                    } else {
                        Ty::Int
                    }
                } else {
                    self.error(
                        span,
                        codes::TYPE_MISMATCH,
                        format!(
                            "Bitwise operators only accept Int operands, found {} and {}.",
                            a.name(),
                            b.name()
                        ),
                        "Convert the operands to Int first, e.g. with 'typetsf'.",
                    );
                    Ty::Int
                }
            }
            BinOp::And | BinOp::Or | BinOp::Same => Ty::Bool,
            BinOp::In | BinOp::NIn => {
                self.check_membership(&b, rhs.span);
                Ty::Bool
            }
            BinOp::Has | BinOp::NHas => {
                self.check_membership(&a, lhs.span);
                Ty::Bool
            }
            _ => {
                if !comparable(&a, &b) {
                    self.error(
                        span,
                        codes::TYPE_MISMATCH,
                        format!("Cannot compare {} with {}.", a.name(), b.name()),
                        "",
                    );
                }
                Ty::Bool
            }
        }
    }

    fn check_membership(&mut self, collection: &Ty, span: Span) {
        let valid = matches!(
            collection,
            Ty::Vector(_) | Ty::Array(_, _) | Ty::Object(_) | Ty::Str | Ty::Unknown
        );
        if !valid {
            self.error(
                span,
                codes::TYPE_MISMATCH,
                format!("{} is not a collection.", collection.name()),
                "Membership operators accept Array, Vector, Object and String.",
            );
        }
    }

    fn member(&mut self, base: &Expr, name: &str, span: Span) -> Ty {
        if let ExprKind::Ident(root) = &base.kind {
            if root == "__exposed" {
                return self.exposed(name, span);
            }
        }
        match self.expr(base) {
            Ty::Object(fields) => match fields.iter().find(|(field, _)| field == name) {
                Some((_, ty)) => ty.clone(),
                None if fields.is_empty() => Ty::Unknown,
                None => {
                    self.error(
                        span,
                        codes::UNDEFINED_MEMBER,
                        format!("The object has no property '{}'.", name),
                        "",
                    );
                    Ty::Unknown
                }
            },
            Ty::Unknown => Ty::Unknown,
            other => {
                self.error(
                    span,
                    codes::UNDEFINED_MEMBER,
                    format!("{} has no property '{}'.", other.name(), name),
                    "",
                );
                Ty::Unknown
            }
        }
    }

    fn exposed(&mut self, name: &str, span: Span) -> Ty {
        if !self.system {
            self.error(
                span,
                codes::UNDEFINED_NAME,
                "'__exposed' is only available inside system modules.".to_string(),
                "",
            );
        } else if !self.expose.iter().any(|exposed| exposed == name) {
            self.error(
                span,
                codes::UNDEFINED_MEMBER,
                format!("'{}' is not listed in 'expose' in module.toml.", name),
                "",
            );
        }
        Ty::Unknown
    }

    fn callee_symbol(&mut self, callee: &Expr) -> Option<usize> {
        match &callee.kind {
            ExprKind::Ident(name) => match self.lookup(name) {
                Some(id) => {
                    self.mark_read(id, name, callee.span);
                    Some(id)
                }
                None => {
                    self.undefined(name, callee.span);
                    None
                }
            },
            ExprKind::Path(_) => self.resolve_path(callee),
            ExprKind::Local(name) => {
                let id = self
                    .current_module
                    .as_ref()
                    .and_then(|m| self.modules.get(m))
                    .and_then(|info| info.local.get(name).copied());
                if id.is_none() {
                    self.error(
                        callee.span,
                        codes::UNDEFINED_NAME,
                        format!("'local {}' is not defined in this module.", name),
                        "'local' can only be used inside a module with a 'local' block.",
                    );
                }
                id
            }
            _ => None,
        }
    }

    fn call(
        &mut self,
        callee: &Expr,
        args: Vec<(Ty, Span, Option<(i64, i64)>)>,
        arg_exprs: &[Option<&Expr>],
        span: Span,
    ) -> Ty {
        if let ExprKind::Member(base, name) = &callee.kind {
            if matches!(&base.kind, ExprKind::Ident(root) if root == "__exposed") {
                self.exposed(name, callee.span);
                return Ty::Unknown;
            }
        }
        self.check_vector_call(callee, arg_exprs);
        let is_named = matches!(
            callee.kind,
            ExprKind::Ident(_) | ExprKind::Path(_) | ExprKind::Local(_)
        );
        if !is_named {
            let found = self.expr(callee);
            return self.call_value(found, args, arg_exprs, span);
        }
        let Some(id) = self.callee_symbol(callee) else {
            return Ty::Unknown;
        };
        let Some(sig) = self.syms[id].sig.clone() else {
            let found = self.sym_ty(id);
            return self.call_value(found, args, arg_exprs, span);
        };
        self.call_with_sig(sig, args, arg_exprs, span)
    }

    /// Calls something that is only known as a value: a function stored in an
    /// object or a variable. When it came from a lambda, the lambda's
    /// parameters are checked like those of a declared function.
    fn call_value(
        &mut self,
        found: Ty,
        args: Vec<(Ty, Span, Option<(i64, i64)>)>,
        arg_exprs: &[Option<&Expr>],
        span: Span,
    ) -> Ty {
        match found {
            Ty::Function(ret, id) => {
                let lambda = id.0.and_then(|key| self.res.lambdas.get(&key).cloned());
                match lambda {
                    Some(lambda) => {
                        let sig = self.sig_of(&lambda.params, (*ret).clone(), RetRule::Fixed);
                        self.call_with_sig(sig, args, arg_exprs, span);
                        *ret
                    }
                    None => *ret,
                }
            }
            Ty::Unknown => Ty::Unknown,
            other => {
                self.error(
                    span,
                    codes::NOT_CALLABLE,
                    format!("{} is not callable.", other.name()),
                    "",
                );
                Ty::Unknown
            }
        }
    }

    fn call_with_sig(
        &mut self,
        sig: Sig,
        args: Vec<(Ty, Span, Option<(i64, i64)>)>,
        arg_exprs: &[Option<&Expr>],
        span: Span,
    ) -> Ty {
        let variadic = sig.params.last().map_or(false, |p| p.variadic);
        let fixed = sig.params.len() - usize::from(variadic);
        let required = sig.params[..fixed]
            .iter()
            .filter(|p| p.default.is_none())
            .count();
        let too_few = args.len() < required;
        let too_many = !variadic && args.len() > fixed;
        if too_few || too_many {
            let expected = if required == fixed {
                fixed.to_string()
            } else {
                format!("{} to {}", required, fixed)
            };
            self.error(
                span,
                codes::ARGUMENT_COUNT,
                format!("Expected {} argument(s), found {}.", expected, args.len()),
                "",
            );
            return sig.ret;
        }
        let element = match args.first() {
            Some((Ty::Vector(inner), _, _)) | Some((Ty::Array(inner, _), _, _)) => (**inner).clone(),
            _ => Ty::Unknown,
        };
        let vector_first = sig.params.first().map_or(false, |p| p.generic && matches!(p.ty, Ty::Vector(_)));
        for (index, param) in sig.params.iter().take(fixed.min(args.len())).enumerate() {
            let (found, arg_span, range) = &args[index];
            if vector_first && index > 0 && param.plain_auto {
                self.expect_assignable(&element, found, *arg_span);
            } else {
                self.expect_assignable(&param.ty, found, *arg_span);
            }
            if let (Some((low, high)), Some((a, b))) = (param.bounds, range) {
                if *a < low || *b > high {
                    self.error(
                        *arg_span,
                        codes::OUT_OF_RANGE,
                        format!(
                            "Argument range [{}, {}] does not fit in the parameter range [{}, {}].",
                            bound_text(*a),
                            bound_text(*b),
                            bound_text(low),
                            bound_text(high)
                        ),
                        "Narrow the argument or widen the parameter bounds.",
                    );
                }
            }
            if param.bounds.is_none() {
                if let Some(Some(arg_expr)) = arg_exprs.get(index) {
                    self.check_value(&param.type_expr, arg_expr);
                }
            }
        }
        if variadic {
            if let Some(last) = sig.params.last() {
                if !matches!(last.ty, Ty::Unknown) {
                    for (found, arg_span, range) in args.iter().skip(fixed) {
                        self.expect_assignable(&last.ty, found, *arg_span);
                        if let (Some((low, high)), Some((a, b))) = (last.bounds, range) {
                            if *a < low || *b > high {
                                self.error(
                                    *arg_span,
                                    codes::OUT_OF_RANGE,
                                    format!(
                                        "Argument range [{}, {}] does not fit in the parameter range [{}, {}].",
                                        bound_text(*a),
                                        bound_text(*b),
                                        bound_text(low),
                                        bound_text(high)
                                    ),
                                    "Narrow the argument or widen the parameter bounds.",
                                );
                            }
                        }
                    }
                }
            }
        }
        if args.len() < fixed {
            let defaults: Vec<Expr> = sig.params[args.len()..fixed]
                .iter()
                .filter_map(|p| p.default.clone())
                .collect();
            self.res.call_defaults.insert((self.file, span), defaults);
        }
        match sig.rule {
            RetRule::Fixed => sig.ret,
            RetRule::Element => element,
            RetRule::SameAsFirst => args.first().map_or(Ty::Unknown, |a| a.0.clone()),
            RetRule::VectorOfFirst => args
                .first()
                .map_or(Ty::Unknown, |a| Ty::Vector(Box::new(a.0.clone()))),
            RetRule::Common => {
                let mut common = Ty::Unknown;
                for (index, param) in sig.params.iter().take(fixed.min(args.len())).enumerate() {
                    if param.generic {
                        common = join(&common, &args[index].0).unwrap_or(Ty::Unknown);
                    }
                }
                common
            }
        }
    }

    fn pipe(&mut self, stages: &[Expr]) -> Ty {
        let Some((last, rest)) = stages.split_last() else {
            return Ty::Unknown;
        };
        let mut acc = self.expr(last);
        let mut first_stage = true;
        for stage in rest.iter().rev() {
            let none: &[Expr] = &[];
            let (callee, extra): (&Expr, &[Expr]) = match &stage.kind {
                ExprKind::Group(items) if !items.is_empty() => (&items[0], &items[1..]),
                ExprKind::Call(callee, args) => (&**callee, args.as_slice()),
                _ => (stage, none),
            };
            let mut places: Vec<Option<&Expr>> = vec![if first_stage { Some(last) } else { None }];
            places.extend(extra.iter().map(Some));
            first_stage = false;
            self.check_call_effects(callee, &places, stage.span);
            let mut tys = vec![(acc.clone(), last.span, None)];
            for arg in extra {
                let ty = self.expr(arg);
                tys.push((ty, arg.span, self.range_of(arg)));
            }
            acc = self.call(callee, tys, &places, stage.span);
        }
        acc
    }
}

fn root_ident(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(name.as_str()),
        ExprKind::Member(base, _) => root_ident(base),
        _ => None,
    }
}

fn callee_text(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Ident(name) => name.clone(),
        ExprKind::Path(parts) => parts.join("::"),
        _ => "function".to_string(),
    }
}

fn place_text(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Ident(name) => name.clone(),
        ExprKind::Member(base, field) => format!("{}.{}", place_text(base), field),
        _ => "value".to_string(),
    }
}

fn body_span(block: &Block) -> Span {
    block.stmts.first().map_or(Span::new(1, 1, 1), |s| s.span)
}

impl FnContext {
    fn global() -> Self {
        FnContext::named(FnKind::Global, "global")
    }

    fn named(kind: FnKind, name: &str) -> Self {
        FnContext {
            kind,
            name: name.to_string(),
            out_var: None,
            ctrl: Vec::new(),
            repeat_depth: Vec::new(),
            iterating: Vec::new(),
            iterating_global: Vec::new(),
            key: None,
            param_ids: Vec::new(),
            mutated_params: Vec::new(),
            mutated_globals: HashSet::new(),
            iterated_globals: HashSet::new(),
        }
    }
}
