use std::io::IsTerminal;

pub mod codes {
    pub const UNEXPECTED_CHAR: &str = "E1001";
    pub const UNTERMINATED_STRING: &str = "E1002";
    pub const UNTERMINATED_COMMENT: &str = "E1003";
    pub const INVALID_NUMBER: &str = "E1004";
    pub const UNEXPECTED_TOKEN: &str = "E1010";
    pub const MISPLACED_DIRECTIVE: &str = "E1011";
    pub const RESERVED_NAME: &str = "E1012";
    pub const INVALID_TYPE: &str = "E1013";
    pub const INVALID_STATEMENT: &str = "E1014";
    pub const MODULE_NAME_MISMATCH: &str = "E1015";
    pub const GIVE_IN_MODULE: &str = "E1016";
    pub const INVALID_FUNCTION: &str = "E1017";
    pub const INVALID_SHORTCUT: &str = "E1018";
    pub const INVALID_LABEL: &str = "E1019";
    pub const INVALID_SETTING: &str = "E1020";
    pub const DUPLICATE_SETTING: &str = "E1021";
    pub const INVALID_USING: &str = "E1022";
    pub const DUPLICATE_ALIAS: &str = "E1023";
    pub const NO_POINTERS: &str = "E1024";
    pub const INVALID_WATCH: &str = "E1025";
    pub const DUPLICATE_DEFINITION: &str = "E2001";
    pub const TYPE_MISMATCH: &str = "E2002";
    pub const CONST_ASSIGNMENT: &str = "E2003";
    pub const UNDEFINED_NAME: &str = "E2004";
    pub const NOT_INITIALIZED: &str = "E2005";
    pub const ARGUMENT_COUNT: &str = "E2006";
    pub const INCOMPATIBLE_AUTO: &str = "E2007";
    pub const INVALID_RETURN: &str = "E2008";
    pub const INVALID_DELIVER: &str = "E2009";
    pub const OUT_OF_RANGE: &str = "E2010";
    pub const INVALID_DROP: &str = "E2012";
    pub const UNKNOWN_LABEL: &str = "E2013";
    pub const UNDEFINED_MEMBER: &str = "E2014";
    pub const PRIVATE_ACCESS: &str = "E2015";
    pub const MISSING_MAIN: &str = "E2016";
    pub const DUPLICATE_MAIN: &str = "E2017";
    pub const INVALID_UNION: &str = "E2018";
    pub const NOT_CALLABLE: &str = "E2019";
    pub const INVALID_TIME_UNIT: &str = "E2021";
    pub const OPEN_OBJECT: &str = "E2022";
    pub const INVALID_INDEX_USE: &str = "E2023";
    pub const DIVISION_BY_ZERO: &str = "E2024";
    pub const INDEX_OUT_OF_BOUNDS: &str = "E2025";
    pub const INVALID_DEFAULT: &str = "E2026";
    pub const ITERATION_MUTATION: &str = "E2027";
    pub const ALIASED_ARGUMENT: &str = "E2028";
    pub const INVALID_WATCH_TARGET: &str = "E2029";
    pub const INVALID_BOUNDS: &str = "E2030";
    pub const DUPLICATE_FIELD: &str = "E2031";
    pub const UNTYPED_FUNCTION_FIELD: &str = "E2032";
    pub const FUNCTION_FIELD_NOT_LAMBDA: &str = "E2033";
    pub const FILE_NOT_FOUND: &str = "E3001";
    pub const CIRCULAR_DEPENDENCY: &str = "E3002";
    pub const UNKNOWN_SYS_MODULE: &str = "E3003";
    pub const MISSING_REQUIRED_USE: &str = "E3004";
    pub const INVALID_MANIFEST: &str = "E3005";
    pub const MODULE_CONFLICT: &str = "E3006";
    pub const MISSING_EXPORT: &str = "E3007";
    pub const INVALID_FILE_KIND: &str = "E3008";
    pub const INVALID_REQUIRE: &str = "E3009";
    pub const UNUSED_ASSIGNMENT: &str = "W2001";
    pub const IGNORED_SKIP: &str = "W2002";
    pub const UNUSED_VARIABLE: &str = "W2003";
    pub const UNREACHABLE_CODE: &str = "W2004";
    pub const UNUSED_USE: &str = "W2005";
    pub const UNUSED_IMPORT: &str = "W2006";
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub line: u32,
    pub col: u32,
    pub len: u32,
}

impl Span {
    pub fn new(line: u32, col: u32, len: u32) -> Self {
        Span { line, col, len }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Main,
    Module,
    System,
}

pub struct SourceFile {
    pub display: String,
    pub text: String,
    pub origin: Origin,
}

#[derive(Default)]
pub struct SourceMap {
    pub files: Vec<SourceFile>,
}

impl SourceMap {
    pub fn add(&mut self, display: String, text: String, origin: Origin) -> usize {
        self.files.push(SourceFile {
            display,
            text,
            origin,
        });
        self.files.len() - 1
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    pub tip: String,
    pub file: usize,
    pub span: Span,
}

#[derive(Default)]
pub struct Diagnostics {
    pub items: Vec<Diagnostic>,
}

impl Diagnostics {
    fn report(
        &mut self,
        severity: Severity,
        file: usize,
        span: Span,
        code: &'static str,
        message: String,
        tip: &str,
    ) {
        self.items.push(Diagnostic {
            severity,
            code,
            message,
            tip: tip.to_string(),
            file,
            span,
        });
    }

    pub fn error(
        &mut self,
        file: usize,
        span: Span,
        code: &'static str,
        message: impl Into<String>,
        tip: &str,
    ) {
        self.report(Severity::Error, file, span, code, message.into(), tip);
    }

    pub fn error_count(&self) -> usize {
        self.count(Severity::Error)
    }

    pub fn warning_count(&self) -> usize {
        self.count(Severity::Warning)
    }

    pub fn has_errors(&self) -> bool {
        self.error_count() > 0
    }

    fn count(&self, severity: Severity) -> usize {
        self.items.iter().filter(|d| d.severity == severity).count()
    }
}

pub fn supports_color() -> bool {
    let term_is_dumb = std::env::var("TERM").map_or(false, |term| term == "dumb");
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() && !term_is_dumb
}

fn paint(text: &str, ansi: &str, color: bool) -> String {
    if color {
        format!("\x1b[{}m{}\x1b[0m", ansi, text)
    } else {
        text.to_string()
    }
}

pub fn render(diagnostic: &Diagnostic, sources: &SourceMap, color: bool) -> String {
    let file = &sources.files[diagnostic.file];
    let span = diagnostic.span;
    let ansi = match diagnostic.severity {
        Severity::Error => "1;31",
        Severity::Warning => "1;33",
    };
    let code = paint(&format!("[{}]", diagnostic.code), ansi, color);
    let mut out = format!(
        "{}:{}:{} {} {}\n",
        file.display, span.line, span.col, code, diagnostic.message
    );
    match file.origin {
        Origin::Main => {}
        Origin::Module => out.push_str("  = in user module\n"),
        Origin::System => out.push_str("  = in system module\n"),
    }
    if let Some(text) = file.text.lines().nth(span.line.saturating_sub(1) as usize) {
        let number = span.line.to_string();
        let gutter = " ".repeat(number.len());
        let padding: String = text
            .chars()
            .take(span.col.saturating_sub(1) as usize)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let line_end = text.chars().count() as u32;
        let available = line_end.saturating_sub(span.col.saturating_sub(1)).max(1);
        let width = span.len.clamp(1, available) as usize;
        let marker = format!("^{}", "~".repeat(width - 1));
        out.push_str(&format!("  {} | {}\n", number, text));
        out.push_str(&format!("  {} | {}{}\n", gutter, padding, marker));
    }
    if !diagnostic.tip.is_empty() {
        out.push_str(&format!("{} {}\n", paint("Tip:", "36", color), diagnostic.tip));
    }
    out
}

pub fn print_all(diagnostics: &Diagnostics, sources: &SourceMap, color: bool) {
    for diagnostic in &diagnostics.items {
        eprintln!("{}", render(diagnostic, sources, color));
    }
    let errors = diagnostics.error_count();
    let warnings = diagnostics.warning_count();
    if errors > 0 {
        eprintln!(
            "{}: aborting due to {} error(s) and {} warning(s)",
            paint("error", "1;31", color),
            errors,
            warnings
        );
    } else if warnings > 0 {
        eprintln!(
            "{}: finished with {} warning(s)",
            paint("warning", "1;33", color),
            warnings
        );
    }
}
