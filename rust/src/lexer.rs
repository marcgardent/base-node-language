use crate::ast::{goes_on_name, starts_name};
use crate::errors::BnError;
use crate::syntax::Syntax;
use crate::tokens::{Token, TokenKind, KEYWORDS, PUNCT, WORD_NUMBERS};

/// The keywords of a .bny text: Python's booleans, its conditional, its empty block.
pub const BNY_KEYWORDS: &[&str] = &[
    "graph", "return", "True", "False", "and", "or", "xor", "not", "if", "else", "pass",
];

/// What a .bny text refuses, and what it writes in its place.
fn bny_refused(word: &str) -> Option<&'static str> {
    match word {
        "true" => Some("write True"),
        "false" => Some("write False"),
        "|>" => Some("write >> for the pipe"),
        "?" => Some("write a if condition else b"),
        "//" => Some("write # for a comment"),
        _ => None,
    }
}

/// The end of a line of a .bny text, a token [`lex`] gives and [`crate::bny::blocks`] reads.
pub(crate) const NEWLINE: &str = "\n";
/// A .bny docstring as [`lex`] gives it, its text its value: a string where it is no longer told
/// apart from one.
pub(crate) const DOCSTRING: &str = "\"\"\"";

/// What the error of an unknown escape lists.
const ESCAPES_TOLD: &str = r#"a string's escapes are \", \\, \n, \t, \r and \u{…}, a character's code in 1 to 6 hex digits"#;

pub fn tokenize(source: &str, filename: &str, strict: bool) -> Result<Vec<Token>, BnError> {
    tokenize_with(source, filename, strict, Syntax::Bn)
}

/// The tokens of a text in `syntax`: a .bny's are as written, `#` comments, `0x` colors, `>>`, its
/// keywords, a docstring a string; [`crate::bny::blocks`] makes those of the .bn text out of them.
pub fn tokenize_with(
    source: &str,
    filename: &str,
    strict: bool,
    syntax: Syntax,
) -> Result<Vec<Token>, BnError> {
    Ok(lex(source, filename, strict, syntax)?
        .into_iter()
        .filter(|t| !t.is(NEWLINE) && !(strict && t.is("COMMENT")))
        .map(|t| {
            if t.is(DOCSTRING) {
                Token::new(TokenKind::String, t.text, t.line, t.col, t.width)
            } else {
                t
            }
        })
        .collect())
}

/// [`tokenize_with`]'s tokens; a .bny text's also hold a [`NEWLINE`] at the end of each line, its
/// comments even when strict, and its docstrings as [`DOCSTRING`]: what its blocks are read from.
pub(crate) fn lex(
    source: &str,
    filename: &str,
    strict: bool,
    syntax: Syntax,
) -> Result<Vec<Token>, BnError> {
    Lexer::new(source, filename, strict, syntax == Syntax::Bny).run()
}

/// One pass over a source: `run` reads the token at the cursor until the end
/// (python/base_node/lexer.py, the same).
struct Lexer<'a> {
    chars: Vec<char>,
    filename: &'a str,
    strict: bool,
    bny: bool,
    keywords: &'static [&'static str],
    tokens: Vec<Token>,
    i: usize,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    fn new(source: &str, filename: &'a str, strict: bool, bny: bool) -> Self {
        Lexer {
            chars: source.chars().collect(),
            filename,
            strict,
            bny,
            keywords: if bny { BNY_KEYWORDS } else { KEYWORDS },
            tokens: Vec::new(),
            i: 0,
            line: 1,
            col: 1,
        }
    }

    fn fail(&self, message: impl Into<String>) -> BnError {
        BnError::new(self.filename, self.line, self.col, message)
    }

    /// Whether the source goes on with `pattern` at the cursor.
    fn at(&self, pattern: &str) -> bool {
        pattern
            .chars()
            .enumerate()
            .all(|(j, c)| self.chars.get(self.i + j) == Some(&c))
    }

    /// The source from `start` to the cursor.
    fn read_from(&self, start: usize) -> String {
        self.chars[start..self.i].iter().collect()
    }

    /// Moves the cursor past the characters `goes_on` takes.
    fn skip_while(&mut self, goes_on: impl Fn(char) -> bool) {
        while self.i < self.chars.len() && goes_on(self.chars[self.i]) {
            self.i += 1;
        }
    }

    /// Adds the token read from `start` to the cursor, and moves the column past it.
    fn emit(&mut self, kind: TokenKind, text: impl Into<String>, start: usize) {
        let width = self.i - start;
        self.tokens
            .push(Token::new(kind, text, self.line, self.col, width));
        self.col += width;
    }

    fn run(mut self) -> Result<Vec<Token>, BnError> {
        while self.i < self.chars.len() {
            self.step(self.chars[self.i])?;
        }
        self.tokens
            .push(Token::new(TokenKind::Eof, "", self.line, self.col, 0));
        Ok(self.tokens)
    }

    fn step(&mut self, c: char) -> Result<(), BnError> {
        if c == '\n' {
            self.newline();
            return Ok(());
        }
        if c == ' ' || c == '\t' || c == '\r' {
            return self.blank(c);
        }
        if self.bny && c == '#' {
            self.comment(true);
            return Ok(());
        }
        if self.bny && self.strict {
            if let Some(word) = ["//", "|>", "?"].into_iter().find(|w| self.at(w)) {
                let hint = bny_refused(word).unwrap_or("");
                return Err(self.fail(format!("'{word}' is not .bny: {hint}")));
            }
        }
        if self.bny && self.at(DOCSTRING) {
            return self.docstring();
        }
        if self.bny && (self.at("0x") || self.at("0X")) {
            return self.hex_color();
        }
        if self.bny && self.at(">>") {
            self.tokens.push(Token::new(
                TokenKind::Punct("|>".into()),
                ">>",
                self.line,
                self.col,
                2,
            ));
            self.i += 2;
            self.col += 2;
            return Ok(());
        }
        if self.at("//") {
            self.comment(!self.strict);
            return Ok(());
        }
        if starts_name(c) {
            return self.word();
        }
        if c.is_ascii_digit() {
            self.number();
            return Ok(());
        }
        if c == '#' && !self.bny {
            self.frame_color();
            return Ok(());
        }
        if c == '"' {
            return self.string();
        }
        self.punctuation(c)
    }

    fn newline(&mut self) {
        if self.bny {
            self.tokens.push(Token::new(
                TokenKind::Punct(NEWLINE.into()),
                "",
                self.line,
                self.col,
                0,
            ));
        }
        self.i += 1;
        self.line += 1;
        self.col = 1;
    }

    fn blank(&mut self, c: char) -> Result<(), BnError> {
        if c == '\t' && self.bny && self.strict && self.in_indent() {
            return Err(self.fail("indent with spaces: a tab is no indentation in .bny"));
        }
        self.i += 1;
        self.col += 1;
        Ok(())
    }

    /// Whether only blanks come before the cursor on its line.
    fn in_indent(&self) -> bool {
        self.chars[self.i + 1 - self.col..self.i]
            .iter()
            .all(|c| c.is_whitespace())
    }

    /// A comment up to the end of its line, a token when it is kept.
    fn comment(&mut self, keep: bool) {
        let start = self.i;
        self.skip_while(|c| c != '\n');
        if keep {
            let text = self.read_from(start);
            self.emit(TokenKind::Comment, text, start);
        }
    }

    fn docstring(&mut self) -> Result<(), BnError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        let n = self.chars.len();
        self.i += 3;
        let mut value = String::new();
        while self.i < n && !self.at(DOCSTRING) {
            if self.at_escape() {
                let before = self.i;
                let (line, col) = (self.line, self.col);
                self.escaped(&mut value, line, col)?;
                self.col += self.i - before;
                continue;
            }
            if self.chars[self.i] == '\n' {
                self.line += 1;
                self.col = 0;
            }
            value.push(self.chars[self.i]);
            self.i += 1;
            self.col += 1;
        }
        if self.i < n {
            self.i += 3;
            self.col += 3;
        } else if self.strict {
            return Err(BnError::new(
                self.filename,
                start_line,
                start_col,
                r#"unclosed docstring: end it with """"#,
            ));
        }
        self.tokens.push(Token::new(
            TokenKind::Punct(DOCSTRING.into()),
            docstring(&value, start_col - 1),
            start_line,
            start_col,
            self.i - start,
        ));
        Ok(())
    }

    /// A `\` with something after it on its line.
    fn at_escape(&self) -> bool {
        self.chars[self.i] == '\\'
            && self.i + 1 < self.chars.len()
            && self.chars[self.i + 1] != '\n'
    }

    /// Adds to `value` the character of the escape at the cursor, which moves past it. An unknown
    /// escape is an error at (`line`, `col`) when strict, else stays as written.
    fn escaped(&mut self, value: &mut String, line: usize, col: usize) -> Result<(), BnError> {
        let (read, end) = escape(&self.chars, self.i);
        match read {
            Some(c) => value.push(c),
            None if self.strict => {
                let written: String = self.chars[self.i..end].iter().collect();
                return Err(BnError::new(
                    self.filename,
                    line,
                    col,
                    format!("unknown escape '{written}': {ESCAPES_TOLD}"),
                ));
            }
            None => value.extend(&self.chars[self.i..end]),
        }
        self.i = end;
        Ok(())
    }

    /// A frame's or a look's color in .bny, `0xe07030`: kept as .bn writes it, `#e07030`.
    fn hex_color(&mut self) -> Result<(), BnError> {
        let start = self.i;
        self.i += 2;
        self.skip_while(|c| c.is_ascii_alphanumeric() || c == '_');
        let digits: String = self.chars[start + 2..self.i].iter().collect();
        let count = digits.chars().count();
        if self.strict
            && !((count == 3 || count == 6) && digits.chars().all(|d| d.is_ascii_hexdigit()))
        {
            return Err(self.fail("a color is 0x and 3 or 6 hex digits: 0xe07030, 0xe73"));
        }
        self.emit(TokenKind::Color, format!("#{digits}"), start);
        Ok(())
    }

    /// An identifier, a keyword, or `inf` and `nan`: one rule with the printer's,
    /// ast::is_identifier.
    fn word(&mut self) -> Result<(), BnError> {
        let start = self.i;
        self.skip_while(goes_on_name);
        let text = self.read_from(start);
        if self.bny && self.strict {
            if let Some(hint) = bny_refused(&text) {
                return Err(self.fail(format!("'{text}' is not .bny: {hint}")));
            }
        }
        let kind = if self.keywords.contains(&text.as_str()) {
            TokenKind::Keyword
        } else if WORD_NUMBERS.contains(&text.as_str()) {
            TokenKind::Number
        } else {
            TokenKind::Ident
        };
        self.emit(kind, text, start);
        Ok(())
    }

    /// ASCII digits only: `٣` and `²` are no number.
    fn number(&mut self) {
        let start = self.i;
        let n = self.chars.len();
        self.skip_while(|c| c.is_ascii_digit());
        if self.i + 1 < n && self.chars[self.i] == '.' && self.chars[self.i + 1].is_ascii_digit() {
            self.i += 1;
            self.skip_while(|c| c.is_ascii_digit());
        }
        if self.i < n && (self.chars[self.i] == 'e' || self.chars[self.i] == 'E') {
            let mut j = self.i + 1;
            if j < n && (self.chars[j] == '+' || self.chars[j] == '-') {
                j += 1;
            }
            if j < n && self.chars[j].is_ascii_digit() {
                self.i = j;
                self.skip_while(|c| c.is_ascii_digit());
            }
        }
        let text = self.read_from(start);
        self.emit(TokenKind::Number, text, start);
    }

    /// `#e07030` or `#teal`, with its `#`: checked by the reader, so `#nope` gets a clear error.
    fn frame_color(&mut self) {
        let start = self.i;
        self.i += 1;
        self.skip_while(goes_on_name);
        let text = self.read_from(start);
        self.emit(TokenKind::Color, text, start);
    }

    fn string(&mut self) -> Result<(), BnError> {
        let start = self.i;
        let n = self.chars.len();
        self.i += 1;
        let mut value = String::new();
        while self.i < n && self.chars[self.i] != '"' && self.chars[self.i] != '\n' {
            if self.at_escape() {
                let (line, col) = (self.line, self.col + self.i - start);
                self.escaped(&mut value, line, col)?;
            } else {
                value.push(self.chars[self.i]);
                self.i += 1;
            }
        }
        let kind = if self.i < n && self.chars[self.i] == '"' {
            self.i += 1;
            TokenKind::String
        } else if self.strict {
            return Err(self.fail("unclosed string"));
        } else {
            TokenKind::OpenString
        };
        self.emit(kind, value, start);
        Ok(())
    }

    fn punctuation(&mut self, c: char) -> Result<(), BnError> {
        let start = self.i;
        match PUNCT.iter().find(|p| self.at(p)) {
            Some(p) => {
                self.i += p.chars().count();
                self.emit(TokenKind::Punct(p.to_string()), *p, start);
            }
            None if self.strict => {
                return Err(self.fail(format!("unexpected character '{}'", c)));
            }
            None => {
                self.i += 1;
                self.col += 1;
            }
        }
        Ok(())
    }
}

/// The value of a docstring whose `"""` stands at column `pad`: its lines after the first lose the
/// spaces of that indentation, as the printer writes them.
fn docstring(text: &str, pad: usize) -> String {
    let mut lines = text.split('\n');
    let mut out = lines.next().unwrap_or("").to_string();
    for r in lines {
        let spaces = r.chars().take_while(|c| *c == ' ').count();
        out.push('\n');
        out.extend(r.chars().skip(spaces.min(pad)));
    }
    out
}

/// The value of `text` when it is one string literal and nothing else, its escapes read as in any
/// string (`"a \"b\""` is `a "b"`), else none: what a quoted value outside the grammar (a
/// directive of the head) reads by.
pub fn string_literal(text: &str) -> Option<String> {
    let tokens = tokenize(text, "", true).ok()?;
    match tokens.as_slice() {
        [t, _] if t.kind == TokenKind::String && t.width == text.chars().count() => {
            Some(t.text.clone())
        }
        _ => None,
    }
}

/// The escape at `chars[i]`, a `\`: (the character it stands for, or None when it is none the
/// language knows, the index after it). An unknown one ends after its letter, or after the hex
/// digits and the `}` of a `\u{…}`.
fn escape(chars: &[char], i: usize) -> (Option<char>, usize) {
    match chars[i + 1] {
        '"' => return (Some('"'), i + 2),
        '\\' => return (Some('\\'), i + 2),
        'n' => return (Some('\n'), i + 2),
        't' => return (Some('\t'), i + 2),
        'r' => return (Some('\r'), i + 2),
        'u' if chars.get(i + 2) == Some(&'{') => {}
        _ => return (None, i + 2),
    }
    let mut j = i + 3;
    while j < chars.len() && chars[j].is_ascii_hexdigit() {
        j += 1;
    }
    if chars.get(j) != Some(&'}') {
        return (None, j);
    }
    let digits: String = chars[i + 3..j].iter().collect();
    let code = if (1..=6).contains(&digits.len()) {
        u32::from_str_radix(&digits, 16)
            .ok()
            .and_then(char::from_u32)
    } else {
        None
    };
    (code, j + 1)
}
