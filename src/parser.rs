use crate::ast::*;
use crate::diagnostics::{codes, Diagnostics, Span};
use crate::lexer::{StrPart, Tok, Token};
use std::collections::HashMap;

type PResult<T> = Result<T, ()>;

/// What a name means in the parser's lexical scopes. `using` aliases are
/// expanded while parsing, so later stages never see them.
#[derive(Clone, Debug)]
enum Binding {
    /// `using short as a::b;` - `target` is already fully expanded and
    /// `depth` is the scope the alias was declared in.
    Value { target: Vec<String>, depth: usize },
    /// `using Short as Union<[Int, Float]>;`
    Type(TypeExpr),
    /// A variable, parameter, function, loop variable... (it can hide an alias).
    Var,
}

const RESERVED_NAMES: &[&str] = &[
    "int", "float", "unsigned", "bool", "char", "string", "array", "vector", "preparing",
    "function", "object", "union", "void", "err", "error", "enum", "Enum", "struct", "Struct",
    "with", "With", "interface", "trait", "async", "yield", "macro",
];

const TYPE_NAMES: &[&str] = &[
    "Int", "Float", "Unsigned", "Bool", "Char", "String", "Array", "Vector", "Union", "Preparing",
    "Function", "Object",
];

pub fn parse(
    tokens: Vec<Token>,
    file: usize,
    system: bool,
    diags: &mut Diagnostics,
) -> Option<Program> {
    let mut parser = Parser {
        tokens,
        pos: 0,
        file,
        system,
        diags,
        scopes: vec![HashMap::new()],
        watch: WatchNames::default(),
    };
    parser.program().ok()
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    file: usize,
    system: bool,
    diags: &'a mut Diagnostics,
    scopes: Vec<HashMap<String, Binding>>,
    watch: WatchNames,
}

fn binary_op(tok: &Tok) -> Option<(u8, BinOp)> {
    let entry = match tok {
        Tok::OrOr => (1, BinOp::Or),
        Tok::AndAnd => (2, BinOp::And),
        Tok::Eq => (3, BinOp::Eq),
        Tok::Same => (3, BinOp::Same),
        Tok::Ne => (3, BinOp::Ne),
        Tok::Lt => (4, BinOp::Lt),
        Tok::Gt => (4, BinOp::Gt),
        Tok::Le => (4, BinOp::Le),
        Tok::Ge => (4, BinOp::Ge),
        Tok::NLt => (4, BinOp::NLt),
        Tok::NGt => (4, BinOp::NGt),
        Tok::NLe => (4, BinOp::NLe),
        Tok::NGe => (4, BinOp::NGe),
        Tok::In => (4, BinOp::In),
        Tok::Has => (4, BinOp::Has),
        Tok::NIn => (4, BinOp::NIn),
        Tok::NHas => (4, BinOp::NHas),
        Tok::BitOr => (5, BinOp::BitOr),
        Tok::BitXor => (6, BinOp::BitXor),
        Tok::Amp => (7, BinOp::BitAnd),
        Tok::Shl => (8, BinOp::Shl),
        Tok::Plus => (9, BinOp::Add),
        Tok::Minus => (9, BinOp::Sub),
        Tok::Star => (10, BinOp::Mul),
        Tok::Slash => (10, BinOp::Div),
        Tok::Percent => (10, BinOp::Rem),
        _ => return None,
    };
    Some(entry)
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        let index = (self.pos + offset).min(self.tokens.len() - 1);
        &self.tokens[index].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if token.tok != Tok::Eof {
            self.pos += 1;
        }
        token
    }

    fn at(&self, tok: &Tok) -> bool {
        self.peek() == tok
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.at(tok) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Ident(text) if text == word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn fail<T>(&mut self, code: &'static str, span: Span, message: &str, tip: &str) -> PResult<T> {
        self.diags.error(self.file, span, code, message, tip);
        Err(())
    }

    fn unexpected<T>(&mut self, span: Span, found: &Tok, expected: &str) -> PResult<T> {
        let message = format!("Expected {}, found {}.", expected, found.describe());
        self.fail(codes::UNEXPECTED_TOKEN, span, &message, "")
    }

    fn expect(&mut self, tok: Tok, expected: &str) -> PResult<Span> {
        if self.at(&tok) {
            Ok(self.advance().span)
        } else {
            let found = self.peek().clone();
            let span = self.span();
            self.unexpected(span, &found, expected)
        }
    }

    fn expect_word(&mut self, word: &str) -> PResult<Span> {
        if self.at_word(word) {
            Ok(self.advance().span)
        } else {
            let found = self.peek().clone();
            let span = self.span();
            self.unexpected(span, &found, &format!("'{}'", word))
        }
    }

    fn expect_ident(&mut self, expected: &str) -> PResult<(String, Span)> {
        let token = self.advance();
        match token.tok {
            Tok::Ident(name) => Ok((name, token.span)),
            other => self.unexpected(token.span, &other, expected),
        }
    }

    fn declare_name(&mut self, expected: &str) -> PResult<(String, Span)> {
        let (name, span) = self.expect_ident(expected)?;
        let reserved = RESERVED_NAMES.contains(&name.as_str()) || name.starts_with("__");
        if reserved && !self.system {
            let message = format!("'{}' is a reserved word and cannot be used as a name.", name);
            return self.fail(
                codes::RESERVED_NAME,
                span,
                &message,
                "Choose a different name.",
            );
        }
        Ok((name, span))
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// The innermost meaning of `name` and the depth of the scope that holds it.
    fn lookup(&self, name: &str) -> Option<(&Binding, usize)> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(depth, scope)| scope.get(name).map(|binding| (binding, depth)))
    }

    /// Registers a variable, parameter or function name in the current scope,
    /// so it hides any outer alias with the same name.
    fn bind_var(&mut self, name: &str, span: Span) -> PResult<()> {
        let clashes = matches!(
            self.scopes.last().and_then(|scope| scope.get(name)),
            Some(Binding::Value { .. } | Binding::Type(_))
        );
        if clashes {
            let message = format!("'{}' is already defined as a 'using' alias in this scope.", name);
            return self.fail(
                codes::DUPLICATE_ALIAS,
                span,
                &message,
                "Rename the alias or the declaration.",
            );
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), Binding::Var);
        }
        Ok(())
    }

    fn bind_alias(&mut self, name: String, binding: Binding, span: Span) -> PResult<()> {
        if self.scopes.last().map_or(false, |scope| scope.contains_key(&name)) {
            let message = format!("'{}' is already defined in this scope.", name);
            return self.fail(
                codes::DUPLICATE_ALIAS,
                span,
                &message,
                "Choose a different alias name.",
            );
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, binding);
        }
        Ok(())
    }

    fn at_type_start(&self) -> bool {
        match self.peek() {
            Tok::Ident(name) => {
                TYPE_NAMES.contains(&name.as_str())
                    || name == "Void"
                    || matches!(self.lookup(name), Some((Binding::Type(_), _)))
            }
            _ => false,
        }
    }

    fn at_function_alias(&self) -> bool {
        match self.peek() {
            Tok::Ident(name) => matches!(
                self.lookup(name),
                Some((Binding::Type(ty), _)) if matches!(ty.kind, TypeKind::Function(_))
            ),
            _ => false,
        }
    }

    /// `using <name> as <type>;` or `using <name> as <a::b::c>;`
    fn using_decl(&mut self) -> PResult<()> {
        self.advance();
        let (name, name_span) = self.declare_name("an alias name")?;
        if TYPE_NAMES.contains(&name.as_str()) || name == "Void" {
            let message = format!("'{}' is a built-in type and cannot be used as an alias name.", name);
            return self.fail(codes::INVALID_USING, name_span, &message, "Choose a different name.");
        }
        self.expect(Tok::As, "'as'")?;
        let binding = if self.at_type_start() {
            Binding::Type(self.parse_type()?)
        } else {
            let (first, first_span) = self.expect_ident("a name, a path or a type")?;
            let mut parts = vec![first];
            while self.eat(&Tok::ColonColon) {
                parts.push(self.expect_ident("a member name")?.0);
            }
            let target = self.expand_alias(parts, first_span)?;
            Binding::Value {
                target,
                depth: self.scopes.len() - 1,
            }
        };
        self.expect(Tok::Semi, "';'")?;
        self.bind_alias(name, binding, name_span)
    }

    /// Replaces the first segment of a path when it names a value alias.
    fn expand_alias(&mut self, parts: Vec<String>, span: Span) -> PResult<Vec<String>> {
        let found = self.lookup(&parts[0]).map(|(binding, _)| binding.clone());
        match found {
            Some(Binding::Value { target, depth }) => {
                let hidden = matches!(
                    self.lookup(&target[0]),
                    Some((Binding::Var, at)) if at > depth
                );
                if hidden {
                    let message = format!(
                        "'{}' is hidden here by another declaration, so the alias '{}' cannot reach it.",
                        target[0], parts[0]
                    );
                    return self.fail(
                        codes::INVALID_USING,
                        span,
                        &message,
                        "Rename the local declaration that hides it.",
                    );
                }
                let mut expanded = target;
                expanded.extend(parts.into_iter().skip(1));
                Ok(expanded)
            }
            Some(Binding::Type(_)) => {
                let message = format!("'{}' is a type alias and cannot be used as a value.", parts[0]);
                self.fail(codes::INVALID_USING, span, &message, "")
            }
            _ => Ok(parts),
        }
    }

    fn program(&mut self) -> PResult<Program> {
        let mut directives = Vec::new();
        let mut settings = Settings::default();
        loop {
            if matches!(self.peek(), Tok::Use | Tok::Require) {
                directives.push(self.directive()?);
            } else if self.at(&Tok::Using) {
                self.using_decl()?;
            } else if self.at_setting() {
                self.max_call_depth_setting(&mut settings)?;
            } else {
                break;
            }
        }
        let mut items = Vec::new();
        while !self.at(&Tok::Eof) {
            if self.at(&Tok::Using) {
                self.using_decl()?;
                continue;
            }
            items.push(self.item()?);
        }
        Ok(Program {
            directives,
            settings,
            watch: std::mem::take(&mut self.watch),
            items,
        })
    }

    fn at_setting(&self) -> bool {
        matches!(self.peek(), Tok::Ident(name) if name.as_str() == MAX_CALL_DEPTH_SETTING)
    }

    /// `__MAX_CALL_DEPTH = 10000;` - only valid in the header of the file, once.
    fn max_call_depth_setting(&mut self, settings: &mut Settings) -> PResult<()> {
        let name = self.advance();
        if settings.max_call_depth.is_some() {
            let message = format!("'{}' is already set in this file.", MAX_CALL_DEPTH_SETTING);
            return self.fail(
                codes::DUPLICATE_SETTING,
                name.span,
                &message,
                "Keep a single definition at the top of the file.",
            );
        }
        self.expect(Tok::Assign, "'='")?;
        let token = self.advance();
        let value = match token.tok {
            Tok::Int(n) if n >= 1 => n,
            Tok::Int(_) => {
                let message = format!("'{}' must be at least 1.", MAX_CALL_DEPTH_SETTING);
                return self.fail(
                    codes::INVALID_SETTING,
                    token.span,
                    &message,
                    "Use a positive integer, for example 10000.",
                );
            }
            other => return self.unexpected(token.span, &other, "a positive integer"),
        };
        self.eat(&Tok::Semi);
        settings.max_call_depth = Some(CallDepthSetting {
            value,
            span: name.span,
        });
        Ok(())
    }

    fn directive(&mut self) -> PResult<Directive> {
        let token = self.advance();
        let kind = if token.tok == Tok::Use {
            DirectiveKind::Use
        } else {
            DirectiveKind::Require
        };
        let target = if self.eat(&Tok::Lt) {
            let (name, _) = self.expect_ident("a system module name")?;
            self.expect(Tok::Gt, "'>'")?;
            Target::System(name)
        } else {
            let next = self.advance();
            match next.tok {
                Tok::Str(parts) => match parts.as_slice() {
                    [StrPart::Text(path)] => Target::File(path.clone()),
                    _ => {
                        return self.fail(
                            codes::UNEXPECTED_TOKEN,
                            next.span,
                            "Import paths cannot contain interpolation.",
                            "",
                        )
                    }
                },
                other => return self.unexpected(next.span, &other, "'<module>' or a file path"),
            }
        };
        let mut getting = None;
        if self.eat_word("getting") {
            self.expect(Tok::LBrace, "'{'")?;
            let mut imports = Vec::new();
            while !self.at(&Tok::RBrace) {
                let ty = self.parse_type()?;
                let (name, span) = self.declare_name("an imported name")?;
                self.bind_var(&name, span)?;
                imports.push(Import { ty, name, span });
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::RBrace, "'}'")?;
            getting = Some(imports);
        }
        self.eat(&Tok::Semi);
        Ok(Directive {
            kind,
            target,
            getting,
            span: token.span,
        })
    }

    fn item(&mut self) -> PResult<Item> {
        let span = self.span();
        let give = self.eat(&Tok::Give);
        let kind = match self.peek().clone() {
            Tok::Main => {
                self.advance();
                if self.at(&Tok::Module) {
                    ItemKind::Module(self.module(true)?)
                } else if self.at(&Tok::Func) {
                    ItemKind::Func(self.func(FuncRole::Main)?)
                } else {
                    let found = self.peek().clone();
                    let at = self.span();
                    return self.unexpected(at, &found, "'func' or 'module' after 'main'");
                }
            }
            Tok::AutoExec => {
                self.advance();
                ItemKind::Func(self.func(FuncRole::AutoExec)?)
            }
            Tok::Exit => {
                self.advance();
                ItemKind::Func(self.func(FuncRole::Exit)?)
            }
            Tok::Func => ItemKind::Func(self.func(FuncRole::Plain)?),
            Tok::Recipe => ItemKind::Recipe(self.recipe()?),
            Tok::Module => {
                if give {
                    return self.fail(
                        codes::GIVE_IN_MODULE,
                        span,
                        "'give' cannot be applied to a module.",
                        "Use 'give' only on define, func and recipe.",
                    );
                }
                ItemKind::Module(self.module(false)?)
            }
            Tok::Define | Tok::Prepare => ItemKind::Decl(self.stmt()?),
            Tok::Ident(name) if name == MAX_CALL_DEPTH_SETTING => {
                let message = format!("'{}' must appear at the top of the file.", name);
                return self.fail(
                    codes::INVALID_SETTING,
                    span,
                    &message,
                    "Move it above every declaration, next to the 'use' directives. It can only be set once.",
                );
            }
            Tok::Using => {
                return self.fail(
                    codes::INVALID_USING,
                    span,
                    "'give' cannot be applied to 'using'.",
                    "An alias is private to the file that declares it.",
                );
            }
            Tok::Use | Tok::Require => {
                return self.fail(
                    codes::MISPLACED_DIRECTIVE,
                    span,
                    "'use' and 'require' must appear at the top of the file.",
                    "Move the directive above every declaration.",
                )
            }
            other => {
                return self.fail(
                    codes::INVALID_STATEMENT,
                    span,
                    &format!("Unexpected {} at top level.", other.describe()),
                    "Only define, prepare, func, recipe and module are allowed here.",
                )
            }
        };
        match &kind {
            ItemKind::Func(func) if func.role == FuncRole::Plain => {
                if let Some(name) = &func.name {
                    self.bind_var(name, func.span)?;
                }
            }
            ItemKind::Recipe(recipe) => self.bind_var(&recipe.name, recipe.span)?,
            _ => {}
        }
        Ok(Item { give, kind, span })
    }

    fn func(&mut self, role: FuncRole) -> PResult<FuncDecl> {
        let span = self.expect(Tok::Func, "'func'")?;
        let mut name = None;
        if matches!(self.peek(), Tok::Ident(_)) {
            name = Some(self.declare_name("a function name")?.0);
        }
        self.push_scope();
        let mut params = Vec::new();
        if self.at(&Tok::LParen) {
            params = self.params()?;
        }
        match role {
            FuncRole::Main if name.is_some() || !params.is_empty() => {
                return self.fail(
                    codes::INVALID_FUNCTION,
                    span,
                    "'main func' cannot have a name or parameters.",
                    "Write 'main func { ... }'.",
                )
            }
            FuncRole::Exit if params.len() != 1 => {
                return self.fail(
                    codes::INVALID_FUNCTION,
                    span,
                    "'exit func' must receive exactly one parameter: (String& reason).",
                    "",
                )
            }
            FuncRole::Plain if name.is_none() => {
                return self.fail(
                    codes::INVALID_FUNCTION,
                    span,
                    "A function needs a name.",
                    "",
                )
            }
            _ => {}
        }
        let body = self.block()?;
        self.pop_scope();
        Ok(FuncDecl {
            role,
            name,
            params,
            body,
            span,
        })
    }

    fn recipe(&mut self) -> PResult<RecipeDecl> {
        let span = self.expect(Tok::Recipe, "'recipe'")?;
        let (name, _) = self.declare_name("a recipe name")?;
        self.push_scope();
        self.expect(Tok::LBracket, "'[' with the result variable")?;
        let out_ty = self.parse_type()?;
        let (out_name, out_span) = self.declare_name("a result variable name")?;
        self.bind_var(&out_name, out_span)?;
        self.expect(Tok::RBracket, "']'")?;
        let params = if self.at(&Tok::LParen) {
            self.params()?
        } else {
            Vec::new()
        };
        let body = self.block()?;
        self.pop_scope();
        Ok(RecipeDecl {
            name,
            out_ty,
            out_name,
            params,
            body,
            span,
        })
    }

    fn module(&mut self, is_main: bool) -> PResult<ModuleDecl> {
        let span = self.expect(Tok::Module, "'module'")?;
        let (name, _) = self.declare_name("a module name")?;
        self.expect(Tok::LBrace, "'{'")?;
        let mut module = ModuleDecl {
            name,
            is_main,
            public: Vec::new(),
            local: Vec::new(),
            funcs: Vec::new(),
            recipes: Vec::new(),
            span,
        };
        while !self.at(&Tok::RBrace) {
            if self.at_word("public") {
                self.advance();
                module.public.extend(self.fields()?);
            } else if self.at(&Tok::Local) {
                self.advance();
                module.local.extend(self.fields()?);
            } else if self.at(&Tok::Func) {
                module.funcs.push(self.func(FuncRole::Plain)?);
            } else if self.at(&Tok::Recipe) {
                module.recipes.push(self.recipe()?);
            } else {
                let found = self.peek().clone();
                let at = self.span();
                return self.unexpected(at, &found, "'public', 'local', 'func' or 'recipe'");
            }
        }
        self.expect(Tok::RBrace, "'}'")?;
        Ok(module)
    }

    fn fields(&mut self) -> PResult<Vec<Field>> {
        self.expect(Tok::LBrace, "'{'")?;
        let mut fields = Vec::new();
        while !self.at(&Tok::RBrace) {
            let span = self.span();
            let ty = self.parse_type()?;
            let (name, _) = self.declare_name("a field name")?;
            self.expect(Tok::Colon, "':'")?;
            let value = self.expr()?;
            fields.push(Field {
                ty,
                name,
                value,
                span,
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RBrace, "'}'")?;
        Ok(fields)
    }

    fn params(&mut self) -> PResult<Vec<Param>> {
        self.expect(Tok::LParen, "'('")?;
        let mut params = Vec::new();
        while !self.at(&Tok::RParen) {
            let span = self.span();
            if self.eat(&Tok::Ellipsis) {
                let (name, name_span) = self.declare_name("a parameter name")?;
                self.bind_var(&name, name_span)?;
                params.push(Param {
                    ty: TypeExpr {
                        kind: TypeKind::Auto,
                        is_ref: false,
                        span,
                    },
                    name,
                    variadic: true,
                    default: None,
                    span,
                });
            } else {
                let ty = self.parse_type()?;
                if self.eat(&Tok::Ellipsis) {
                    let (name, name_span) = self.declare_name("a parameter name")?;
                    self.bind_var(&name, name_span)?;
                    params.push(Param {
                        ty,
                        name,
                        variadic: true,
                        default: None,
                        span,
                    });
                } else {
                    let (name, name_span) = self.declare_name("a parameter name")?;
                    self.bind_var(&name, name_span)?;
                    let default = if self.eat(&Tok::Assign) {
                        Some(self.expr()?)
                    } else {
                        None
                    };
                    params.push(Param {
                        ty,
                        name,
                        variadic: false,
                        default,
                        span,
                    });
                }
            }
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "')'")?;
        self.check_param_order(&params)?;
        Ok(params)
    }

    fn check_param_order(&mut self, params: &[Param]) -> PResult<()> {
        let mut seen_default = false;
        for (index, param) in params.iter().enumerate() {
            if param.variadic && index + 1 != params.len() {
                return self.fail(
                    codes::INVALID_FUNCTION,
                    param.span,
                    "A variadic parameter must be the last one.",
                    "",
                );
            }
            if param.default.is_some() {
                seen_default = true;
            } else if seen_default && !param.variadic {
                return self.fail(
                    codes::INVALID_FUNCTION,
                    param.span,
                    "Parameters without a default value cannot follow parameters with one.",
                    "Move the parameters with defaults to the end of the list.",
                );
            }
        }
        Ok(())
    }

    fn block(&mut self) -> PResult<Block> {
        self.expect(Tok::LBrace, "'{'")?;
        self.push_scope();
        let mut stmts = Vec::new();
        while !self.at(&Tok::RBrace) && !self.at(&Tok::Eof) {
            if self.eat(&Tok::Semi) {
                continue;
            }
            if self.at(&Tok::Using) {
                self.using_decl()?;
                continue;
            }
            stmts.push(self.stmt()?);
        }
        self.expect(Tok::RBrace, "'}'")?;
        self.pop_scope();
        Ok(Block { stmts })
    }

    fn visibility(&mut self) -> PResult<Vis> {
        if !self.eat(&Tok::As) {
            return Ok(Vis::Private);
        }
        let token = self.advance();
        match &token.tok {
            Tok::Ident(word) if word == "public" => Ok(Vis::Public),
            Tok::Ident(word) if word == "private" => Ok(Vis::Private),
            other => self.unexpected(token.span, other, "'public' or 'private'"),
        }
    }

    fn label(&mut self) -> PResult<Option<String>> {
        if self.eat(&Tok::As) {
            Ok(Some(self.declare_name("a label name")?.0))
        } else {
            Ok(None)
        }
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let span = self.span();
        let kind = match self.peek().clone() {
            Tok::Define => return self.define(),
            Tok::Prepare => return self.prepare(),
            Tok::Func => {
                if !matches!(self.peek_at(1), Tok::Ident(_)) {
                    return self.fail(
                        codes::INVALID_FUNCTION,
                        span,
                        "A nested function needs a name.",
                        "Write 'func name(...) { ... }' or use a 'Function' lambda.",
                    );
                }
                let name_span = self.tokens[self.pos + 1].span;
                let decl = self.func(FuncRole::Plain)?;
                if let Some(variadic) = decl.params.iter().find(|p| p.variadic) {
                    let at = variadic.span;
                    return self.fail(
                        codes::INVALID_FUNCTION,
                        at,
                        "Nested functions cannot have variadic parameters.",
                        "Declare the function at the top level instead.",
                    );
                }
                let ret = TypeExpr {
                    kind: TypeKind::Void,
                    is_ref: false,
                    span,
                };
                let name = decl.name.expect("plain functions are named");
                self.bind_var(&name, name_span)?;
                StmtKind::DefineLambda {
                    name,
                    name_span,
                    lambda: Lambda {
                        ret,
                        params: decl.params,
                        body: decl.body,
                    },
                }
            }
            Tok::Auto | Tok::Const => {
                let message = format!(
                    "A declaration must start with 'define', found {}.",
                    self.peek().describe()
                );
                return self.fail(
                    codes::INVALID_STATEMENT,
                    span,
                    &message,
                    "Write 'define auto name = value;' or 'define const Int name = 1;'.",
                );
            }
            Tok::Recipe | Tok::Module | Tok::Give => {
                let message = format!("{} is only allowed at the top level.", self.peek().describe());
                return self.fail(
                    codes::INVALID_STATEMENT,
                    span,
                    &message,
                    "Move it outside of the function body.",
                );
            }
            Tok::If => self.if_stmt()?,
            Tok::While => {
                self.advance();
                let cond = self.expr()?;
                let label = self.label()?;
                let body = self.block()?;
                self.eat(&Tok::Semi);
                StmtKind::While { cond, body, label }
            }
            Tok::For => self.for_stmt()?,
            Tok::Repeat => self.repeat_stmt()?,
            Tok::Switch => self.select_stmt(false)?,
            Tok::Match => self.select_stmt(true)?,
            Tok::Drop => self.drop_stmt()?,
            Tok::Watch => self.watch_stmt()?,
            Tok::Skip => {
                self.advance();
                self.expect(Tok::Semi, "';'")?;
                StmtKind::Skip
            }
            Tok::Return => {
                self.advance();
                let value = self.expr()?;
                self.expect(Tok::Semi, "';'")?;
                StmtKind::Return(value)
            }
            Tok::Deliver => {
                self.advance();
                self.expect(Tok::Semi, "';'")?;
                StmtKind::Deliver
            }
            Tok::Await => {
                self.advance();
                let first = self.expr()?;
                self.eat(&Tok::Comma);
                let second = if self.at(&Tok::Semi) {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.expect(Tok::Semi, "';'")?;
                let (amount, unit) = match second {
                    Some(value) => (value, Some(first)),
                    None => (first, None),
                };
                StmtKind::Await { amount, unit }
            }
            Tok::End => {
                self.advance();
                let code = if self.at(&Tok::Semi) {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.expect(Tok::Semi, "';'")?;
                StmtKind::End(code)
            }
            Tok::Ende => {
                self.advance();
                let message = self.expr()?;
                self.expect(Tok::Semi, "';'")?;
                StmtKind::EndError(message)
            }
            Tok::Ends => {
                self.advance();
                self.expect(Tok::Semi, "';'")?;
                StmtKind::EndSuccess
            }
            Tok::Typetsf => {
                self.advance();
                let value = self.expr()?;
                self.expect(Tok::As, "'as'")?;
                let ty = self.parse_type()?;
                let (name, name_span) = self.declare_name("a variable name")?;
                self.bind_var(&name, name_span)?;
                self.expect(Tok::Semi, "';'")?;
                StmtKind::TypeTsf {
                    value,
                    ty,
                    name,
                    name_span,
                }
            }
            Tok::Couldtsf => {
                self.advance();
                let value = self.expr()?;
                self.expect(Tok::As, "'as'")?;
                let ty = self.parse_type()?;
                self.expect_word("saving")?;
                let (name, name_span) = self.declare_name("a variable name")?;
                self.bind_var(&name, name_span)?;
                self.expect(Tok::Semi, "';'")?;
                StmtKind::CouldTsf {
                    value,
                    ty,
                    name,
                    name_span,
                }
            }
            Tok::PlusPlus | Tok::MinusMinus => {
                let op = if self.advance().tok == Tok::PlusPlus {
                    BinOp::Add
                } else {
                    BinOp::Sub
                };
                let target = self.unary()?;
                self.expect(Tok::Semi, "';'")?;
                self.compound(target, op, None)
            }
            _ => {
                let target = self.expr()?;
                match self.peek().clone() {
                    Tok::Assign => {
                        self.advance();
                        let value = self.expr()?;
                        self.expect(Tok::Semi, "';'")?;
                        StmtKind::Assign { target, value }
                    }
                    Tok::PlusEq
                    | Tok::MinusEq
                    | Tok::StarEq
                    | Tok::SlashEq
                    | Tok::PercentEq => {
                        let op = match self.advance().tok {
                            Tok::PlusEq => BinOp::Add,
                            Tok::MinusEq => BinOp::Sub,
                            Tok::StarEq => BinOp::Mul,
                            Tok::SlashEq => BinOp::Div,
                            _ => BinOp::Rem,
                        };
                        let value = self.expr()?;
                        self.expect(Tok::Semi, "';'")?;
                        self.compound(target, op, Some(value))
                    }
                    Tok::PlusPlus | Tok::MinusMinus => {
                        let op = if self.advance().tok == Tok::PlusPlus {
                            BinOp::Add
                        } else {
                            BinOp::Sub
                        };
                        self.expect(Tok::Semi, "';'")?;
                        self.compound(target, op, None)
                    }
                    _ => {
                        self.expect(Tok::Semi, "';'")?;
                        StmtKind::Expr(target)
                    }
                }
            }
        };
        Ok(Stmt { kind, span })
    }

    fn compound(&mut self, target: Expr, op: BinOp, operand: Option<Expr>) -> StmtKind {
        let span = target.span;
        let rhs = operand.unwrap_or_else(|| Expr::new(ExprKind::Int(1), span));
        let value = Expr::new(
            ExprKind::Binary(op, Box::new(target.clone()), Box::new(rhs)),
            span,
        );
        StmtKind::Assign { target, value }
    }

    fn define(&mut self) -> PResult<Stmt> {
        let span = self.advance().span;
        let is_const = self.eat(&Tok::Const);
        let ty = self.parse_type()?;
        if matches!(ty.kind, TypeKind::Preparing(_)) {
            return self.fail(
                codes::INVALID_TYPE,
                ty.span,
                "'Preparing' cannot be used with 'define'.",
                "Use 'prepare' for variables without an initial value.",
            );
        }
        let (name, name_span) = self.declare_name("a variable name")?;
        self.bind_var(&name, name_span)?;
        if self.at(&Tok::LParen) {
            let ret = match &ty.kind {
                TypeKind::Function(ret) => (**ret).clone(),
                _ => {
                    return self.fail(
                        codes::INVALID_TYPE,
                        ty.span,
                        "Only 'Function' declarations can have a parameter list.",
                        "",
                    )
                }
            };
            self.push_scope();
            let params = self.params()?;
            if let Some(variadic) = params.iter().find(|p| p.variadic) {
                let at = variadic.span;
                return self.fail(
                    codes::INVALID_FUNCTION,
                    at,
                    "Lambdas cannot have variadic parameters.",
                    "Declare a top-level 'func' instead.",
                );
            }
            let body = self.block()?;
            self.pop_scope();
            self.eat(&Tok::Semi);
            let lambda = Lambda { ret, params, body };
            let kind = StmtKind::DefineLambda {
                name,
                name_span,
                lambda,
            };
            return Ok(Stmt { kind, span });
        }
        self.expect(Tok::Assign, "'='")?;
        let init = self.expr()?;
        let vis = self.visibility()?;
        self.expect(Tok::Semi, "';'")?;
        let kind = StmtKind::Define {
            name,
            name_span,
            ty,
            init,
            is_const,
            vis,
        };
        Ok(Stmt { kind, span })
    }

    fn prepare(&mut self) -> PResult<Stmt> {
        let span = self.advance().span;
        let mut ty = self.parse_type()?;
        if let TypeKind::Preparing(inner) = ty.kind {
            ty = *inner;
        }
        if matches!(ty.kind, TypeKind::Auto) {
            return self.fail(
                codes::INVALID_TYPE,
                ty.span,
                "'auto' needs an initial value.",
                "Declare the type explicitly or use 'define'.",
            );
        }
        let (name, name_span) = self.declare_name("a variable name")?;
        self.bind_var(&name, name_span)?;
        let vis = self.visibility()?;
        self.expect(Tok::Semi, "';'")?;
        let kind = StmtKind::Prepare {
            name,
            name_span,
            ty,
            vis,
        };
        Ok(Stmt { kind, span })
    }

    fn if_stmt(&mut self) -> PResult<StmtKind> {
        self.advance();
        let mut branches = Vec::new();
        let cond = self.expr()?;
        let label = self.label()?;
        branches.push((cond, self.block()?));
        let mut otherwise = None;
        loop {
            if self.at(&Tok::Elif) {
                self.advance();
                let cond = self.expr()?;
                self.reject_label("elif")?;
                branches.push((cond, self.block()?));
            } else if self.at(&Tok::Else) {
                self.advance();
                self.reject_label("else")?;
                otherwise = Some(self.block()?);
                break;
            } else {
                break;
            }
        }
        self.eat(&Tok::Semi);
        Ok(StmtKind::If {
            branches,
            otherwise,
            label,
        })
    }

    fn reject_label(&mut self, what: &str) -> PResult<()> {
        if self.at(&Tok::As) {
            let span = self.span();
            let message = format!("Labels are not allowed on '{}'.", what);
            return self.fail(
                codes::INVALID_LABEL,
                span,
                &message,
                "Put the label on the opening 'if'.",
            );
        }
        Ok(())
    }

    fn for_stmt(&mut self) -> PResult<StmtKind> {
        self.advance();
        self.push_scope();
        let parenthesized = self.eat(&Tok::LParen);
        let is_const = self.eat(&Tok::Const);
        let (var, var_span) = self.declare_name("a loop variable")?;
        self.expect_word("of")?;
        let type_prefix = matches!(self.peek(), Tok::Ident(name) if TYPE_NAMES.contains(&name.as_str()))
            && self.peek_at(1) == &Tok::Amp;
        if type_prefix {
            self.advance();
            self.advance();
        }
        let iter = self.expr()?;
        self.eat(&Tok::Amp);
        if parenthesized {
            self.expect(Tok::RParen, "')'")?;
        }
        self.bind_var(&var, var_span)?;
        let label = self.label()?;
        let body = self.block()?;
        self.pop_scope();
        self.eat(&Tok::Semi);
        Ok(StmtKind::For {
            var,
            var_span,
            is_const,
            iter,
            body,
            label,
        })
    }

    /// `as name` after `repeat`: the counter variable of the loop.
    fn loop_alias(&mut self) -> PResult<Option<String>> {
        let at = self.span();
        let alias = self.label()?;
        if let Some(name) = &alias {
            self.bind_var(name, at)?;
        }
        Ok(alias)
    }

    fn repeat_stmt(&mut self) -> PResult<StmtKind> {
        self.advance();
        self.push_scope();
        if self.at(&Tok::LBrace) || self.at(&Tok::As) {
            let alias = self.loop_alias()?;
            let body = self.block()?;
            self.expect_word("until")?;
            let cond = self.expr()?;
            self.expect(Tok::Semi, "';'")?;
            self.pop_scope();
            return Ok(StmtKind::Repeat {
                count: None,
                alias,
                body,
                until: Some(cond),
            });
        }
        let count = self.expr()?;
        let alias = self.loop_alias()?;
        let body = self.block()?;
        self.pop_scope();
        self.eat(&Tok::Semi);
        Ok(StmtKind::Repeat {
            count: Some(count),
            alias,
            body,
            until: None,
        })
    }

    fn select_stmt(&mut self, is_match: bool) -> PResult<StmtKind> {
        self.advance();
        let value = self.expr()?;
        let label = self.label()?;
        self.expect(Tok::LBrace, "'{'")?;
        let mut cases = Vec::new();
        let mut default = None;
        while !self.at(&Tok::RBrace) {
            if self.eat(&Tok::Case) {
                let test = self.expr()?;
                let case_label = self.label()?;
                let body = self.block()?;
                cases.push(Case {
                    test,
                    body,
                    label: case_label,
                });
            } else if self.eat(&Tok::Default) {
                default = Some(self.block()?);
            } else {
                let found = self.peek().clone();
                let at = self.span();
                return self.unexpected(at, &found, "'case' or 'default'");
            }
        }
        self.expect(Tok::RBrace, "'}'")?;
        self.eat(&Tok::Semi);
        Ok(StmtKind::Select {
            is_match,
            value,
            cases,
            default,
            label,
        })
    }

    /// `watch x { ... }` or `watch x usage(Function<auto> name) { ... }`.
    /// The variable name may also be wrapped in parentheses: `watch (x) { ... }`.
    fn watch_stmt(&mut self) -> PResult<StmtKind> {
        let keyword = self.advance().span;
        let parens = self.eat(&Tok::LParen);
        let (var, var_span) = self.expect_ident("the name of the variable to watch")?;
        if parens {
            self.expect(Tok::RParen, "')'")?;
        }
        let on_use = self.eat_word("usage");
        let mut params = Vec::new();
        if on_use {
            self.expect(Tok::LParen, "'('")?;
            let ty = self.parse_type()?;
            if !matches!(ty.kind, TypeKind::Function(_)) {
                return self.fail(
                    codes::INVALID_WATCH,
                    ty.span,
                    "The 'usage' parameter must have a 'Function' type.",
                    "Write 'watch x usage(Function<auto> caller) { ... }'.",
                );
            }
            let (name, name_span) = self.declare_name("a parameter name")?;
            self.expect(Tok::RParen, "')'")?;
            params.push(Param {
                ty,
                name,
                variadic: false,
                default: None,
                span: name_span,
            });
        }
        if !self.at(&Tok::LBrace) {
            let found = self.peek().clone();
            let span = self.span();
            return self.unexpected(span, &found, "'{'");
        }
        self.push_scope();
        for param in &params {
            self.bind_var(&param.name, param.span)?;
        }
        let body = self.block()?;
        self.pop_scope();
        self.eat(&Tok::Semi);
        if on_use {
            self.watch.used.insert(var.clone());
        } else {
            self.watch.assigned.insert(var.clone());
        }
        let ret = TypeExpr {
            kind: TypeKind::Void,
            is_ref: false,
            span: keyword,
        };
        Ok(StmtKind::Watch {
            var,
            var_span,
            on_use,
            lambda: Lambda { ret, params, body },
        })
    }

    fn drop_stmt(&mut self) -> PResult<StmtKind> {
        self.advance();
        let token = self.advance();
        let target = match token.tok {
            Tok::Semi => return Ok(StmtKind::Drop(DropTarget::Scope)),
            Tok::Int(count) if count >= 1 => DropTarget::Count(count as usize),
            Tok::Func => DropTarget::Func,
            Tok::Ident(name) => DropTarget::Label(name),
            other => return self.unexpected(token.span, &other, "';', a scope count, 'func' or a label"),
        };
        self.expect(Tok::Semi, "';'")?;
        Ok(StmtKind::Drop(target))
    }

    fn parse_type(&mut self) -> PResult<TypeExpr> {
        let mut ty = self.type_base()?;
        if self.at(&Tok::Star) {
            let at = self.span();
            return self.fail(
                codes::NO_POINTERS,
                at,
                "Pointer types are not supported.",
                "Use a reference type instead, e.g. 'Int& x'.",
            );
        }
        if self.eat(&Tok::Amp) {
            ty.is_ref = true;
        }
        Ok(ty)
    }

    fn type_base(&mut self) -> PResult<TypeExpr> {
        let token = self.advance();
        let span = token.span;
        let kind = match token.tok {
            Tok::Auto => TypeKind::Auto,
            Tok::Ident(name) => match name.as_str() {
                "Int" => {
                    let (min, max) = self.bounds(false)?;
                    TypeKind::Int {
                        min: min.map(|v| v as i64),
                        max: max.map(|v| v as i64),
                    }
                }
                "Float" => {
                    let (min, max) = self.bounds(true)?;
                    TypeKind::Float { min, max }
                }
                "String" => {
                    let (min, max) = self.bounds(false)?;
                    TypeKind::Str {
                        min: min.map(|v| v as i64),
                        max: max.map(|v| v as i64),
                    }
                }
                "Unsigned" => {
                    self.angle_open()?;
                    let inner = self.parse_type()?;
                    self.expect(Tok::Gt, "'>'")?;
                    if !matches!(inner.kind, TypeKind::Int { .. } | TypeKind::Float { .. }) {
                        return self.fail(
                            codes::INVALID_TYPE,
                            inner.span,
                            "'Unsigned' only accepts 'Int' or 'Float'.",
                            "Example: Unsigned<Int<0, 255>>.",
                        );
                    }
                    TypeKind::Unsigned(Box::new(inner))
                }
                "Bool" => TypeKind::Bool,
                "Char" => TypeKind::Char,
                "Object" => TypeKind::Object,
                "Void" => TypeKind::Void,
                "Array" => {
                    self.angle_open()?;
                    let element = self.parse_type()?;
                    self.expect(Tok::Comma, "',' followed by the array size")?;
                    let size_token = self.advance();
                    let size = match size_token.tok {
                        Tok::Int(n) if n >= 0 => n as usize,
                        other => {
                            return self.unexpected(size_token.span, &other, "an array size")
                        }
                    };
                    self.expect(Tok::Gt, "'>'")?;
                    TypeKind::Array(Box::new(element), size)
                }
                "Vector" => {
                    self.angle_open()?;
                    let element = self.parse_type()?;
                    self.expect(Tok::Gt, "'>'")?;
                    TypeKind::Vector(Box::new(element))
                }
                "Preparing" => {
                    self.angle_open()?;
                    let inner = self.parse_type()?;
                    self.expect(Tok::Gt, "'>'")?;
                    TypeKind::Preparing(Box::new(inner))
                }
                "Union" => {
                    self.angle_open()?;
                    self.expect(Tok::LBracket, "'['")?;
                    let mut members = Vec::new();
                    while !self.at(&Tok::RBracket) {
                        members.push(self.parse_type()?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RBracket, "']'")?;
                    self.expect(Tok::Gt, "'>'")?;
                    TypeKind::Union(members)
                }
                "Function" => {
                    let ret = if self.at(&Tok::Lt) {
                        self.advance();
                        if self.at(&Tok::Gt) {
                            self.advance();
                            TypeExpr {
                                kind: TypeKind::Void,
                                is_ref: false,
                                span,
                            }
                        } else {
                            let inner = self.parse_type()?;
                            self.expect(Tok::Gt, "'>'")?;
                            inner
                        }
                    } else {
                        TypeExpr {
                            kind: TypeKind::Auto,
                            is_ref: false,
                            span,
                        }
                    };
                    TypeKind::Function(Box::new(ret))
                }
                other => {
                    if let Some((Binding::Type(alias), _)) = self.lookup(other) {
                        let mut ty = alias.clone();
                        ty.span = span;
                        return Ok(ty);
                    }
                    let tip = if RESERVED_NAMES.contains(&other) {
                        "Types are written with a capital letter, e.g. 'Int', 'String'."
                    } else {
                        ""
                    };
                    let message = format!("Unknown type '{}'.", other);
                    return self.fail(codes::INVALID_TYPE, span, &message, tip);
                }
            },
            other => return self.unexpected(span, &other, "a type"),
        };
        Ok(TypeExpr {
            kind,
            is_ref: false,
            span,
        })
    }

    fn angle_open(&mut self) -> PResult<()> {
        if self.eat(&Tok::Lt) {
            Ok(())
        } else {
            let found = self.peek().clone();
            let span = self.span();
            self.unexpected(span, &found, "'<'")
        }
    }

    fn bounds(&mut self, float: bool) -> PResult<(Option<f64>, Option<f64>)> {
        let mut negative_next = false;
        if self.at(&Tok::Has) {
            self.advance();
            negative_next = true;
        } else if self.at(&Tok::Lt) {
            self.advance();
        } else {
            return Ok((None, None));
        }
        let min = self.bound(negative_next, float)?;
        let mut max = None;
        if self.eat(&Tok::Comma) {
            max = self.bound(false, float)?;
        }
        self.expect(Tok::Gt, "'>'")?;
        Ok((min, max))
    }

    fn bound(&mut self, mut negative: bool, float: bool) -> PResult<Option<f64>> {
        if self.eat(&Tok::Auto) {
            return Ok(None);
        }
        if self.eat(&Tok::Minus) {
            negative = true;
        }
        let token = self.advance();
        let value = match token.tok {
            Tok::Int(n) => n as f64,
            Tok::Float(n) if float => n,
            other => return self.unexpected(token.span, &other, "a numeric bound or 'auto'"),
        };
        Ok(Some(if negative { -value } else { value }))
    }

    fn expr(&mut self) -> PResult<Expr> {
        let first = self.binary(1)?;
        if !self.at(&Tok::Pipe) {
            return Ok(first);
        }
        let span = first.span;
        let mut stages = vec![first];
        while self.eat(&Tok::Pipe) {
            stages.push(self.binary(1)?);
        }
        Ok(Expr::new(ExprKind::Pipe(stages), span))
    }

    fn binary(&mut self, min_prec: u8) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        loop {
            self.split_double_minus();
            let Some((prec, op, width)) = self.binary_here() else {
                break;
            };
            if prec < min_prec {
                break;
            }
            let op_span = self.span();
            for _ in 0..width {
                self.advance();
            }
            let span = lhs.span;
            if self.at(&Tok::ShortOpen) {
                lhs = self.shortcut(op, lhs, op_span)?;
                continue;
            }
            let rhs = self.binary(prec + 1)?;
            lhs = Expr::new(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), span);
        }
        Ok(lhs)
    }

    /// The binary operator at the cursor: (precedence, operator, tokens used).
    /// `>>` is not a token (it would break `Vector<Vector<Int>>`), so two
    /// adjacent `>` are joined here.
    fn binary_here(&self) -> Option<(u8, BinOp, usize)> {
        if self.at(&Tok::Gt) && self.peek_at(1) == &Tok::Gt {
            let first = self.tokens[self.pos].span;
            let second = self.tokens[self.pos + 1].span;
            if first.line == second.line && first.col + 1 == second.col {
                return Some((8, BinOp::Shr, 2));
            }
        }
        // `for x of list& { ... }` ends the iterable with a lone '&'.
        if self.at(&Tok::Amp) && matches!(self.peek_at(1), Tok::LBrace | Tok::RParen | Tok::As) {
            return None;
        }
        binary_op(self.peek()).map(|(prec, op)| (prec, op, 1))
    }

    /// `a--b` is `a - (-b)`: outside of `i--;` the lexer's '--' is two minus signs.
    fn split_double_minus(&mut self) {
        if self.at(&Tok::MinusMinus) && !matches!(self.peek_at(1), Tok::Semi) {
            let span = self.tokens[self.pos].span;
            let first = Span::new(span.line, span.col, 1);
            let second = Span::new(span.line, span.col + 1, 1);
            self.tokens[self.pos] = Token {
                tok: Tok::Minus,
                span: first,
            };
            self.tokens.insert(
                self.pos + 1,
                Token {
                    tok: Tok::Minus,
                    span: second,
                },
            );
        }
    }

    fn shortcut(&mut self, op: BinOp, lhs: Expr, op_span: Span) -> PResult<Expr> {
        if !op.is_comparison() {
            return self.fail(
                codes::INVALID_SHORTCUT,
                op_span,
                "'?()?' can only follow a comparison or membership operator.",
                "Example: x == ?([1, 2, 3])?",
            );
        }
        self.advance();
        let inner = self.expr()?;
        self.expect(Tok::ShortClose, "')?'")?;
        let inner_span = inner.span;
        let ExprKind::Array(items) = inner.kind else {
            return self.fail(
                codes::INVALID_SHORTCUT,
                inner_span,
                "'?()?' expects an array literal.",
                "Example: x == ?([1, 2, 3])?",
            );
        };
        if items.is_empty() {
            return self.fail(
                codes::INVALID_SHORTCUT,
                op_span,
                "'?()?' needs at least one element.",
                "",
            );
        }
        let span = lhs.span;
        Ok(Expr::new(
            ExprKind::AnyOf {
                op,
                lhs: Box::new(lhs),
                items,
            },
            span,
        ))
    }

    fn unary(&mut self) -> PResult<Expr> {
        self.split_double_minus();
        let span = self.span();
        let op = match self.peek() {
            Tok::Minus => UnOp::Neg,
            Tok::Bang => UnOp::Not,
            Tok::BitNot => UnOp::BitNot,
            Tok::Star => {
                return self.fail(
                    codes::NO_POINTERS,
                    span,
                    "Pointer dereference ('*x') is not supported.",
                    "Pointers were removed; use the variable directly or a reference ('Int& x').",
                )
            }
            Tok::Amp => {
                if self.peek_at(1) == &Tok::Drop {
                    self.advance();
                    self.advance();
                    return Ok(Expr::new(ExprKind::DropFlag, span));
                }
                return self.fail(
                    codes::NO_POINTERS,
                    span,
                    "Address-of ('&x') is not supported.",
                    "Pointers were removed; to share a variable declare a reference parameter ('Int& x').",
                );
            }
            _ => return self.postfix(),
        };
        self.advance();
        let operand = self.unary()?;
        Ok(Expr::new(ExprKind::Unary(op, Box::new(operand)), span))
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let mut expr = self.primary()?;
        loop {
            let span = expr.span;
            match self.peek() {
                Tok::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.at(&Tok::RParen) {
                        args.push(self.expr()?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RParen, "')'")?;
                    expr = Expr::new(ExprKind::Call(Box::new(expr), args), span);
                }
                Tok::Dot => {
                    self.advance();
                    let (name, _) = self.expect_ident("a property name")?;
                    expr = Expr::new(ExprKind::Member(Box::new(expr), name), span);
                }
                Tok::LBracket => {
                    self.advance();
                    let index = self.expr()?;
                    self.expect(Tok::RBracket, "']'")?;
                    expr = Expr::new(ExprKind::Index(Box::new(expr), Box::new(index)), span);
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn primary(&mut self) -> PResult<Expr> {
        if self.at_word("Function") || self.at_function_alias() {
            return self.lambda_expr();
        }
        let Token { tok, span } = self.advance();
        let kind = match tok {
            Tok::Int(value) => ExprKind::Int(value),
            Tok::Float(value) => ExprKind::Float(value),
            Tok::True => ExprKind::Bool(true),
            Tok::False => ExprKind::Bool(false),
            Tok::Char(value) => ExprKind::Char(value),
            Tok::Str(parts) => return self.string_expr(parts, span),
            Tok::Local => {
                let (name, _) = self.expect_ident("a module member name")?;
                ExprKind::Local(name)
            }
            Tok::LParen => {
                let first = self.expr()?;
                if self.at(&Tok::Comma) {
                    let mut items = vec![first];
                    while self.eat(&Tok::Comma) {
                        items.push(self.expr()?);
                    }
                    self.expect(Tok::RParen, "')'")?;
                    ExprKind::Group(items)
                } else {
                    self.expect(Tok::RParen, "')'")?;
                    return Ok(first);
                }
            }
            Tok::LBracket => {
                let mut items = Vec::new();
                while !self.at(&Tok::RBracket) {
                    items.push(self.expr()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBracket, "']'")?;
                ExprKind::Array(items)
            }
            Tok::LBrace => {
                let mut fields = Vec::new();
                while !self.at(&Tok::RBrace) {
                    let ty = self.parse_type()?;
                    let (name, _) = self.declare_name("a property name")?;
                    self.expect(Tok::Colon, "':'")?;
                    let value = self.expr()?;
                    fields.push(ObjField { ty, name, value });
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBrace, "'}'")?;
                ExprKind::Object(fields)
            }
            Tok::If => {
                let mut conds = vec![self.expr()?];
                while self.eat(&Tok::Elif) {
                    conds.push(self.expr()?);
                }
                let otherwise = if self.eat(&Tok::Else) {
                    Some(Box::new(self.expr()?))
                } else {
                    None
                };
                ExprKind::InlineIf { conds, otherwise }
            }
            Tok::Ident(first) => {
                let mut parts = vec![first];
                while self.eat(&Tok::ColonColon) {
                    let (next, _) = self.expect_ident("a member name")?;
                    parts.push(next);
                }
                let mut parts = self.expand_alias(parts, span)?;
                if parts.len() == 1 {
                    ExprKind::Ident(parts.remove(0))
                } else {
                    ExprKind::Path(parts)
                }
            }
            other => return self.unexpected(span, &other, "an expression"),
        };
        Ok(Expr::new(kind, span))
    }

    fn lambda_expr(&mut self) -> PResult<Expr> {
        let span = self.span();
        let ty = self.parse_type()?;
        let TypeKind::Function(ret) = ty.kind else {
            return self.fail(codes::INVALID_TYPE, span, "Expected a lambda.", "");
        };
        self.push_scope();
        let params = self.params()?;
        if let Some(variadic) = params.iter().find(|p| p.variadic) {
            let at = variadic.span;
            return self.fail(
                codes::INVALID_FUNCTION,
                at,
                "Lambdas cannot have variadic parameters.",
                "Declare a 'func' instead.",
            );
        }
        let body = self.block()?;
        self.pop_scope();
        let lambda = Lambda {
            ret: *ret,
            params,
            body,
        };
        Ok(Expr::new(ExprKind::Lambda(Box::new(lambda)), span))
    }

    fn string_expr(&mut self, parts: Vec<StrPart>, span: Span) -> PResult<Expr> {
        if let [StrPart::Text(text)] = parts.as_slice() {
            return Ok(Expr::new(ExprKind::Str(text.clone()), span));
        }
        let mut result = Vec::new();
        for part in parts {
            match part {
                StrPart::Text(text) => result.push(InterpPart::Text(text)),
                StrPart::Code(tokens) => {
                    let mut sub = Parser {
                        tokens,
                        pos: 0,
                        file: self.file,
                        system: self.system,
                        diags: &mut *self.diags,
                        scopes: self.scopes.clone(),
                        watch: WatchNames::default(),
                    };
                    let inner = sub.expr()?;
                    sub.expect(Tok::Eof, "the end of the interpolation")?;
                    let found = std::mem::take(&mut sub.watch);
                    self.watch.assigned.extend(found.assigned);
                    self.watch.used.extend(found.used);
                    result.push(InterpPart::Expr(inner));
                }
            }
        }
        Ok(Expr::new(ExprKind::Interp(result), span))
    }
}
