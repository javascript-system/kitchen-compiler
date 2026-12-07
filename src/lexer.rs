use crate::diagnostics::{codes, Diagnostics, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Text(String),
    Code(Vec<Token>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Char(char),
    Str(Vec<StrPart>),
    Define,
    Const,
    Prepare,
    As,
    Func,
    Recipe,
    Deliver,
    Return,
    Main,
    AutoExec,
    Exit,
    Module,
    Local,
    Use,
    Using,
    Require,
    Give,
    If,
    Elif,
    Else,
    While,
    For,
    Repeat,
    Switch,
    Match,
    Case,
    Default,
    Drop,
    Skip,
    Await,
    Watch,
    End,
    Ende,
    Ends,
    Typetsf,
    Couldtsf,
    True,
    False,
    Auto,
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Colon,
    ColonColon,
    Dot,
    Ellipsis,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Bang,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    PlusPlus,
    MinusMinus,
    Eq,
    Same,
    Ne,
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
    AndAnd,
    OrOr,
    Pipe,
    ShortOpen,
    ShortClose,
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Tok::Ident(name) => format!("identifier '{}'", name),
            Tok::Int(_) | Tok::Float(_) => "number".to_string(),
            Tok::Char(_) => "character literal".to_string(),
            Tok::Str(_) => "string literal".to_string(),
            Tok::Eof => "end of file".to_string(),
            Tok::AutoExec => "'autoExec'".to_string(),
            other => match symbol(other) {
                Some(text) => format!("'{}'", text),
                None => format!("'{}'", format!("{:?}", other).to_lowercase()),
            },
        }
    }
}

fn symbol(tok: &Tok) -> Option<&'static str> {
    let text = match tok {
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::Semi => ";",
        Tok::Comma => ",",
        Tok::Colon => ":",
        Tok::ColonColon => "::",
        Tok::Dot => ".",
        Tok::Ellipsis => "...",
        Tok::Assign => "=",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Percent => "%",
        Tok::Amp => "&",
        Tok::Bang => "!",
        Tok::BitOr => "|",
        Tok::BitXor => "^",
        Tok::BitNot => "~",
        Tok::Shl => "<<",
        Tok::PlusEq => "+=",
        Tok::MinusEq => "-=",
        Tok::StarEq => "*=",
        Tok::SlashEq => "/=",
        Tok::PercentEq => "%=",
        Tok::PlusPlus => "++",
        Tok::MinusMinus => "--",
        Tok::Eq => "==",
        Tok::Same => "=*",
        Tok::Ne => "!=",
        Tok::Lt => "<",
        Tok::Gt => ">",
        Tok::Le => "<=",
        Tok::Ge => ">=",
        Tok::NLt => "!<",
        Tok::NGt => "!>",
        Tok::NLe => "!<=",
        Tok::NGe => "!>=",
        Tok::In => "->",
        Tok::Has => "<-",
        Tok::NIn => "!->",
        Tok::NHas => "!<-",
        Tok::AndAnd => "&&",
        Tok::OrOr => "||",
        Tok::Pipe => "|>",
        Tok::ShortOpen => "?(",
        Tok::ShortClose => ")?",
        _ => return None,
    };
    Some(text)
}

fn keyword(word: &str) -> Option<Tok> {
    let tok = match word {
        "define" => Tok::Define,
        "const" => Tok::Const,
        "prepare" => Tok::Prepare,
        "as" => Tok::As,
        "func" => Tok::Func,
        "recipe" => Tok::Recipe,
        "deliver" => Tok::Deliver,
        "return" => Tok::Return,
        "main" => Tok::Main,
        "autoExec" => Tok::AutoExec,
        "exit" => Tok::Exit,
        "module" => Tok::Module,
        "local" => Tok::Local,
        "use" => Tok::Use,
        "using" => Tok::Using,
        "require" => Tok::Require,
        "give" => Tok::Give,
        "if" => Tok::If,
        "elif" => Tok::Elif,
        "else" => Tok::Else,
        "while" => Tok::While,
        "for" => Tok::For,
        "repeat" => Tok::Repeat,
        "switch" => Tok::Switch,
        "match" => Tok::Match,
        "case" => Tok::Case,
        "default" => Tok::Default,
        "drop" => Tok::Drop,
        "skip" => Tok::Skip,
        "await" => Tok::Await,
        "watch" => Tok::Watch,
        "end" => Tok::End,
        "ende" => Tok::Ende,
        "ends" => Tok::Ends,
        "typetsf" => Tok::Typetsf,
        "couldtsf" => Tok::Couldtsf,
        "true" => Tok::True,
        "false" => Tok::False,
        "auto" => Tok::Auto,
        _ => return None,
    };
    Some(tok)
}

pub fn tokenize(text: &str, file: usize, diags: &mut Diagnostics) -> Option<Vec<Token>> {
    Lexer::new(text, 1, 1, file, diags).run()
}

struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    line: u32,
    col: u32,
    file: usize,
    diags: &'a mut Diagnostics,
}

impl<'a> Lexer<'a> {
    fn new(text: &str, line: u32, col: u32, file: usize, diags: &'a mut Diagnostics) -> Self {
        Lexer {
            chars: text.chars().collect(),
            pos: 0,
            line,
            col,
            file,
            diags,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn mark(&self) -> (u32, u32) {
        (self.line, self.col)
    }

    fn span_from(&self, start: (u32, u32)) -> Span {
        let len = if self.line == start.0 {
            self.col.saturating_sub(start.1).max(1)
        } else {
            1
        };
        Span::new(start.0, start.1, len)
    }

    fn error(&mut self, span: Span, code: &'static str, message: &str, tip: &str) {
        self.diags.error(self.file, span, code, message, tip);
    }

    fn run(&mut self) -> Option<Vec<Token>> {
        let mut tokens = Vec::new();
        loop {
            self.skip_trivia()?;
            let Some(c) = self.peek() else { break };
            let start = self.mark();
            let tok = self.next_token(c, start)?;
            tokens.push(Token {
                tok,
                span: self.span_from(start),
            });
        }
        tokens.push(Token {
            tok: Tok::Eof,
            span: Span::new(self.line, self.col, 1),
        });
        Some(tokens)
    }

    fn skip_trivia(&mut self) -> Option<()> {
        loop {
            match (self.peek(), self.peek_at(1)) {
                (Some(c), _) if c.is_whitespace() => {
                    self.bump();
                }
                (Some('/'), Some('/')) => {
                    while self.peek().map_or(false, |c| c != '\n') {
                        self.bump();
                    }
                }
                (Some('/'), Some('*')) => {
                    let start = self.mark();
                    self.bump();
                    self.bump();
                    loop {
                        match (self.peek(), self.peek_at(1)) {
                            (Some('*'), Some('/')) => {
                                self.bump();
                                self.bump();
                                break;
                            }
                            (Some(_), _) => {
                                self.bump();
                            }
                            (None, _) => {
                                let span = self.span_from(start);
                                self.error(
                                    span,
                                    codes::UNTERMINATED_COMMENT,
                                    "Unterminated block comment.",
                                    "Close the comment with '*/'.",
                                );
                                return None;
                            }
                        }
                    }
                }
                _ => return Some(()),
            }
        }
    }

    fn next_token(&mut self, c: char, start: (u32, u32)) -> Option<Tok> {
        if c.is_alphabetic() || c == '_' {
            return Some(self.word());
        }
        if c.is_ascii_digit() {
            return self.number(start);
        }
        match c {
            '"' => return self.string(start),
            '\'' => return self.character(start),
            _ => {}
        }
        match self.operator() {
            Some((len, tok)) => {
                for _ in 0..len {
                    self.bump();
                }
                Some(tok)
            }
            None => {
                self.bump();
                let span = self.span_from(start);
                self.error(
                    span,
                    codes::UNEXPECTED_CHAR,
                    &format!("Unexpected character '{}'.", c),
                    "Remove the character or check the operator spelling.",
                );
                None
            }
        }
    }

    fn word(&mut self) -> Tok {
        let mut text = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                text.push(c);
                self.bump();
            } else {
                break;
            }
        }
        keyword(&text).unwrap_or(Tok::Ident(text))
    }

    fn digits(&mut self, into: &mut String) {
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                into.push(c);
                self.bump();
            } else {
                break;
            }
        }
    }

    fn number(&mut self, start: (u32, u32)) -> Option<Tok> {
        let mut text = String::new();
        self.digits(&mut text);
        let mut is_float = false;
        if self.peek() == Some('.') && self.peek_at(1).map_or(false, |c| c.is_ascii_digit()) {
            is_float = true;
            text.push('.');
            self.bump();
            self.digits(&mut text);
        }
        let mut suffix: Option<String> = None;
        if self.peek() == Some('_') {
            let word: String = self.chars[self.pos + 1..]
                .iter()
                .take_while(|c| c.is_alphanumeric())
                .collect();
            if word == "Int" || word == "Float" {
                for _ in 0..=word.len() {
                    self.bump();
                }
                suffix = Some(word);
            }
        }
        let span = self.span_from(start);
        let as_float = match (suffix.as_deref(), is_float) {
            (Some("Int"), true) => {
                self.error(
                    span,
                    codes::INVALID_NUMBER,
                    "A decimal literal cannot carry the '_Int' suffix.",
                    "Use '_Float' or remove the fractional part.",
                );
                return None;
            }
            (Some("Float"), _) | (None, true) => true,
            _ => false,
        };
        if as_float {
            match text.parse::<f64>() {
                Ok(value) => Some(Tok::Float(value)),
                Err(_) => {
                    self.error(span, codes::INVALID_NUMBER, "Invalid number.", "");
                    None
                }
            }
        } else {
            match text.parse::<i64>() {
                Ok(value) => Some(Tok::Int(value)),
                Err(_) => {
                    self.error(
                        span,
                        codes::INVALID_NUMBER,
                        "Integer literal is too large.",
                        "Integer literals must fit in 64 bits.",
                    );
                    None
                }
            }
        }
    }

    fn escape(&mut self, start: (u32, u32)) -> Option<char> {
        self.bump();
        let Some(c) = self.bump() else {
            let span = self.span_from(start);
            self.error(
                span,
                codes::UNTERMINATED_STRING,
                "Unterminated literal.",
                "Close the literal before the end of the file.",
            );
            return None;
        };
        match c {
            'n' => Some('\n'),
            't' => Some('\t'),
            'r' => Some('\r'),
            '0' => Some('\0'),
            '\\' | '"' | '\'' | '$' => Some(c),
            other => {
                let span = Span::new(self.line, self.col.saturating_sub(2), 2);
                self.error(
                    span,
                    codes::UNEXPECTED_CHAR,
                    &format!("Unknown escape sequence '\\{}'.", other),
                    "Valid escapes are \\n, \\t, \\r, \\0, \\\\, \\\", \\' and \\$.",
                );
                None
            }
        }
    }

    fn string(&mut self, start: (u32, u32)) -> Option<Tok> {
        self.bump();
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek() {
                None => {
                    let span = self.span_from(start);
                    self.error(
                        span,
                        codes::UNTERMINATED_STRING,
                        "Unterminated string literal.",
                        "Close the string with '\"'.",
                    );
                    return None;
                }
                Some('"') => {
                    self.bump();
                    break;
                }
                Some('\\') => text.push(self.escape(start)?),
                Some('$') if self.peek_at(1) == Some('{') => {
                    if !text.is_empty() {
                        parts.push(StrPart::Text(std::mem::take(&mut text)));
                    }
                    self.bump();
                    self.bump();
                    parts.push(StrPart::Code(self.interpolation(start)?));
                }
                Some(c) => {
                    text.push(c);
                    self.bump();
                }
            }
        }
        if !text.is_empty() || parts.is_empty() {
            parts.push(StrPart::Text(text));
        }
        Some(Tok::Str(parts))
    }

    fn interpolation(&mut self, start: (u32, u32)) -> Option<Vec<Token>> {
        let (line, col) = self.mark();
        let mut code = String::new();
        loop {
            match (self.peek(), self.peek_at(1)) {
                (Some('}'), Some('$')) => {
                    self.bump();
                    self.bump();
                    break;
                }
                (Some(c), _) => {
                    code.push(c);
                    self.bump();
                }
                (None, _) => {
                    let span = self.span_from(start);
                    self.error(
                        span,
                        codes::UNTERMINATED_STRING,
                        "Unterminated string interpolation.",
                        "Close the interpolation with '}$'.",
                    );
                    return None;
                }
            }
        }
        let mut sub = Lexer::new(&code, line, col, self.file, &mut *self.diags);
        sub.run()
    }

    fn character(&mut self, start: (u32, u32)) -> Option<Tok> {
        self.bump();
        let value = match self.peek() {
            Some('\\') => self.escape(start)?,
            Some(c) if c != '\'' => {
                self.bump();
                c
            }
            _ => {
                let span = self.span_from(start);
                self.error(
                    span,
                    codes::UNEXPECTED_CHAR,
                    "Invalid character literal.",
                    "A character literal holds exactly one character, e.g. 'a'.",
                );
                return None;
            }
        };
        if self.peek() == Some('\'') {
            self.bump();
            Some(Tok::Char(value))
        } else {
            let span = self.span_from(start);
            self.error(
                span,
                codes::UNTERMINATED_STRING,
                "Unterminated character literal.",
                "Close the literal with '\\''.",
            );
            None
        }
    }

    fn operator(&self) -> Option<(usize, Tok)> {
        let rest: String = self.chars[self.pos..].iter().take(3).collect();
        let three = match rest.as_str() {
            "!->" => Some(Tok::NIn),
            "!<-" => Some(Tok::NHas),
            "!>=" => Some(Tok::NGe),
            "!<=" => Some(Tok::NLe),
            "..." => Some(Tok::Ellipsis),
            _ => None,
        };
        if let Some(tok) = three {
            return Some((3, tok));
        }
        let two: String = rest.chars().take(2).collect();
        let two_tok = match two.as_str() {
            "!>" => Some(Tok::NGt),
            "!<" => Some(Tok::NLt),
            "!=" => Some(Tok::Ne),
            "==" => Some(Tok::Eq),
            "=*" => Some(Tok::Same),
            "->" => Some(Tok::In),
            "<-" => Some(Tok::Has),
            ">=" => Some(Tok::Ge),
            "<=" => Some(Tok::Le),
            "&&" => Some(Tok::AndAnd),
            "||" => Some(Tok::OrOr),
            "|>" => Some(Tok::Pipe),
            "<<" => Some(Tok::Shl),
            "+=" => Some(Tok::PlusEq),
            "-=" => Some(Tok::MinusEq),
            "*=" => Some(Tok::StarEq),
            "/=" => Some(Tok::SlashEq),
            "%=" => Some(Tok::PercentEq),
            "++" => Some(Tok::PlusPlus),
            "--" => Some(Tok::MinusMinus),
            "::" => Some(Tok::ColonColon),
            "?(" => Some(Tok::ShortOpen),
            ")?" => Some(Tok::ShortClose),
            _ => None,
        };
        if let Some(tok) = two_tok {
            return Some((2, tok));
        }
        let one = match rest.chars().next()? {
            '{' => Tok::LBrace,
            '}' => Tok::RBrace,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '[' => Tok::LBracket,
            ']' => Tok::RBracket,
            ';' => Tok::Semi,
            ',' => Tok::Comma,
            ':' => Tok::Colon,
            '.' => Tok::Dot,
            '=' => Tok::Assign,
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' => Tok::Star,
            '/' => Tok::Slash,
            '%' => Tok::Percent,
            '&' => Tok::Amp,
            '!' => Tok::Bang,
            '|' => Tok::BitOr,
            '^' => Tok::BitXor,
            '~' => Tok::BitNot,
            '<' => Tok::Lt,
            '>' => Tok::Gt,
            _ => return None,
        };
        Some((1, one))
    }
}
