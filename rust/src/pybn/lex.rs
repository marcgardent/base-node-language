//! The tokens of a `.pybn` text: Python's, with its indentation, and its comments set apart.

use crate::ast::{goes_on_name, starts_name};
use crate::errors::BnError;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(String),
    /// An integer as written: its digits, perhaps a base prefix and `_`
    Int(String),
    Float(f64),
    Imaginary,
    Str(String, StrKind),
    Op(&'static str),
    Newline,
    Indent,
    Dedent,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrKind {
    Text,
    Bytes,
    Format,
}

#[derive(Clone, Debug)]
pub struct T {
    pub tok: Tok,
    pub line: usize,
    pub col: usize,
    /// The line the token ends on: a triple-quoted string may span several
    pub end_line: usize,
    /// The characters of the source it takes: a string's prefix, quotes and escapes too
    pub width: usize,
}

/// A comment, as the `.bn` lexer gives one: `//` and what follows the `#`.
#[derive(Clone, Debug)]
pub struct Comment {
    pub text: String,
    pub line: usize,
    pub col: usize,
}

const OPS: [&str; 47] = [
    "**=", "//=", ">>=", "<<=", "...", "->", "**", "//", "<<", ">>", "<=", ">=", "==", "!=", ":=",
    "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", "(", ")", "[", "]", "{", "}", ",", ":",
    ".", ";", "@", "=", "+", "-", "*", "/", "%", "&", "|", "^", "~", "<", ">",
];

pub struct Lexed {
    pub tokens: Vec<T>,
    pub comments: Vec<Comment>,
}

struct Lexer<'a> {
    chars: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
    filename: &'a str,
    out: Vec<T>,
    comments: Vec<Comment>,
    indents: Vec<usize>,
    depth: usize,
    /// Where each bracket open stands
    open: Vec<(char, usize, usize)>,
}

pub fn lex(source: &str, filename: &str) -> Result<Lexed, BnError> {
    let mut l = Lexer {
        chars: source.chars().collect(),
        i: 0,
        line: 1,
        col: 1,
        filename,
        out: Vec::new(),
        comments: Vec::new(),
        indents: vec![0],
        depth: 0,
        open: Vec::new(),
    };
    l.run()?;
    Ok(Lexed {
        tokens: l.out,
        comments: l.comments,
    })
}

impl Lexer<'_> {
    fn fail(&self, line: usize, col: usize, message: &str) -> BnError {
        BnError::new(
            self.filename,
            line,
            col,
            format!("not Python's syntax: {}", message),
        )
    }

    fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.i + k).copied()
    }

    fn bump(&mut self) -> char {
        let c = self.chars[self.i];
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        c
    }

    fn push(&mut self, tok: Tok, line: usize, col: usize) {
        let end_line = self.line;
        self.out.push(T {
            tok,
            line,
            col,
            end_line,
            width: 0,
        });
    }

    fn run(&mut self) -> Result<(), BnError> {
        let mut at_line_start = true;
        loop {
            if at_line_start && self.depth == 0 {
                // Indentation of a logical line; a blank line or one of a comment counts for none
                let mut width = 0;
                let (line, col0) = (self.line, self.col);
                while let Some(c) = self.peek(0) {
                    match c {
                        ' ' => width += 1,
                        '\t' => width = (width / 8 + 1) * 8,
                        '\x0c' => width = 0,
                        _ => break,
                    }
                    self.bump();
                }
                match self.peek(0) {
                    None => break,
                    Some('#') => {
                        self.comment();
                        continue;
                    }
                    Some('\n') => {
                        self.bump();
                        continue;
                    }
                    Some('\r') if self.peek(1) == Some('\n') => {
                        self.bump();
                        self.bump();
                        continue;
                    }
                    Some('\\') if matches!(self.peek(1), Some('\n')) => {
                        self.bump();
                        self.bump();
                        continue;
                    }
                    _ => {}
                }
                let top = *self.indents.last().unwrap();
                if width > top {
                    self.indents.push(width);
                    self.push(Tok::Indent, line, col0);
                } else {
                    while width < *self.indents.last().unwrap() {
                        self.indents.pop();
                        self.push(Tok::Dedent, self.line, self.col);
                    }
                    if width != *self.indents.last().unwrap() {
                        return Err(self.fail(
                            self.line,
                            self.col,
                            "unindent does not match any outer indentation level",
                        ));
                    }
                }
                at_line_start = false;
            }
            let Some(c) = self.peek(0) else { break };
            let (line, col) = (self.line, self.col);
            let (start, count) = (self.i, self.out.len());
            self.token(c, line, col, &mut at_line_start)?;
            if self.out.len() > count {
                if let Some(t) = self.out.last_mut() {
                    t.width = self.i - start;
                }
            }
        }
        self.finish()
    }

    /// The token that starts with `c`, if any: a blank or a line continuation gives none
    fn token(
        &mut self,
        c: char,
        line: usize,
        col: usize,
        at_line_start: &mut bool,
    ) -> Result<(), BnError> {
        {
            match c {
                ' ' | '\t' | '\x0c' | '\r' => {
                    self.bump();
                }
                '#' => self.comment(),
                '\n' => {
                    self.bump();
                    if self.depth == 0 {
                        self.push(Tok::Newline, line, col);
                        *at_line_start = true;
                    }
                }
                '\\' => {
                    self.bump();
                    if self.peek(0) == Some('\r') {
                        self.bump();
                    }
                    if self.peek(0) != Some('\n') {
                        return Err(self.fail(
                            line,
                            col,
                            "unexpected character after line continuation character",
                        ));
                    }
                    self.bump();
                }
                '"' | '\'' => self.string("", line, col)?,
                c if c.is_ascii_digit()
                    || (c == '.' && self.peek(1).is_some_and(|d| d.is_ascii_digit())) =>
                {
                    self.number(line, col)?
                }
                c if starts_name(c) => {
                    let mut name = String::new();
                    while let Some(c) = self.peek(0) {
                        if !goes_on_name(c) {
                            break;
                        }
                        name.push(self.bump());
                    }
                    let prefix = name.to_lowercase();
                    if matches!(self.peek(0), Some('"') | Some('\''))
                        && matches!(
                            prefix.as_str(),
                            "r" | "u" | "b" | "f" | "br" | "rb" | "fr" | "rf"
                        )
                    {
                        self.string(&prefix, line, col)?;
                    } else {
                        self.push(Tok::Name(name), line, col);
                    }
                }
                _ => {
                    let rest: String = self.chars[self.i..(self.i + 3).min(self.chars.len())]
                        .iter()
                        .collect();
                    let Some(op) = OPS.iter().find(|o| rest.starts_with(**o)) else {
                        return Err(self.fail(line, col, &format!("invalid character '{}'", c)));
                    };
                    for _ in 0..op.chars().count() {
                        self.bump();
                    }
                    match *op {
                        "(" | "[" | "{" => {
                            self.depth += 1;
                            self.open.push((op.chars().next().unwrap(), line, col));
                        }
                        ")" | "]" | "}" => {
                            if self.depth == 0 {
                                return Err(self.fail(line, col, &format!("unmatched '{}'", op)));
                            }
                            self.depth -= 1;
                            self.open.pop();
                        }
                        _ => {}
                    }
                    self.push(Tok::Op(op), line, col);
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), BnError> {
        if let Some((c, line, col)) = self.open.last() {
            return Err(self.fail(*line, *col, &format!("'{}' was never closed", c)));
        }
        if !matches!(self.out.last().map(|t| &t.tok), None | Some(Tok::Newline)) {
            self.push(Tok::Newline, self.line, self.col);
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.push(Tok::Dedent, self.line, self.col);
        }
        self.push(Tok::End, self.line, self.col);
        Ok(())
    }

    fn comment(&mut self) {
        let (line, col) = (self.line, self.col);
        self.bump();
        let mut text = String::from("//");
        while let Some(c) = self.peek(0) {
            if c == '\n' || (c == '\r' && self.peek(1) == Some('\n')) {
                break;
            }
            text.push(self.bump());
        }
        self.comments.push(Comment { text, line, col });
    }

    fn number(&mut self, line: usize, col: usize) -> Result<(), BnError> {
        let mut s = String::new();
        let based = self.peek(0) == Some('0')
            && matches!(self.peek(1), Some('x' | 'X' | 'o' | 'O' | 'b' | 'B'));
        if based {
            s.push(self.bump());
            s.push(self.bump().to_ascii_lowercase());
            while let Some(c) = self.peek(0) {
                if c.is_ascii_alphanumeric() || c == '_' {
                    s.push(self.bump());
                } else {
                    break;
                }
            }
            return self.int(s, line, col);
        }
        let mut float = false;
        let digits = |l: &mut Self, s: &mut String| {
            while let Some(c) = l.peek(0) {
                if c.is_ascii_digit() || c == '_' {
                    s.push(l.bump());
                } else {
                    break;
                }
            }
        };
        digits(self, &mut s);
        if self.peek(0) == Some('.') {
            float = true;
            s.push(self.bump());
            digits(self, &mut s);
        }
        if matches!(self.peek(0), Some('e' | 'E'))
            && (self.peek(1).is_some_and(|c| c.is_ascii_digit())
                || (matches!(self.peek(1), Some('+' | '-'))
                    && self.peek(2).is_some_and(|c| c.is_ascii_digit())))
        {
            float = true;
            s.push(self.bump());
            if matches!(self.peek(0), Some('+' | '-')) {
                s.push(self.bump());
            }
            digits(self, &mut s);
        }
        if matches!(self.peek(0), Some('j' | 'J')) {
            self.bump();
            self.push(Tok::Imaginary, line, col);
            return Ok(());
        }
        if self.peek(0).is_some_and(starts_name) {
            return Err(self.fail(line, col, "invalid decimal literal"));
        }
        if s.contains("__") || s.ends_with('_') || s.contains("_.") || s.contains("._") {
            return Err(self.fail(line, col, "invalid decimal literal"));
        }
        if float {
            let v: f64 = s
                .replace('_', "")
                .parse()
                .map_err(|_| self.fail(line, col, "invalid decimal literal"))?;
            self.push(Tok::Float(v), line, col);
            Ok(())
        } else {
            if s.len() > 1
                && s.starts_with('0')
                && s.chars().any(|c| c.is_ascii_digit() && c != '0')
            {
                return Err(self.fail(
                    line,
                    col,
                    "leading zeros in decimal integer literals are not permitted; use an 0o prefix for octal integers",
                ));
            }
            self.int(s, line, col)
        }
    }

    fn int(&mut self, s: String, line: usize, col: usize) -> Result<(), BnError> {
        let ok = if let Some(rest) = s
            .get(2..)
            .filter(|_| s.len() > 1 && s.as_bytes()[1].is_ascii_alphabetic())
        {
            let radix = match &s[1..2] {
                "x" => 16,
                "o" => 8,
                _ => 2,
            };
            let rest = rest.strip_prefix('_').unwrap_or(rest);
            !rest.is_empty()
                && !rest.contains("__")
                && !rest.ends_with('_')
                && rest.chars().all(|c| c == '_' || c.is_digit(radix))
        } else {
            true
        };
        if !ok {
            return Err(self.fail(line, col, "invalid integer literal"));
        }
        self.push(Tok::Int(s), line, col);
        Ok(())
    }

    fn string(&mut self, prefix: &str, line: usize, col: usize) -> Result<(), BnError> {
        let raw = prefix.contains('r');
        let kind = if prefix.contains('b') {
            StrKind::Bytes
        } else if prefix.contains('f') {
            StrKind::Format
        } else {
            StrKind::Text
        };
        let q = self.bump();
        let triple = self.peek(0) == Some(q) && self.peek(1) == Some(q);
        if triple {
            self.bump();
            self.bump();
        }
        let mut value = String::new();
        loop {
            let Some(c) = self.peek(0) else {
                return Err(self.fail(line, col, "unterminated string literal"));
            };
            if c == q {
                if !triple {
                    self.bump();
                    break;
                }
                if self.peek(1) == Some(q) && self.peek(2) == Some(q) {
                    self.bump();
                    self.bump();
                    self.bump();
                    break;
                }
                value.push(self.bump());
                continue;
            }
            if c == '\n' && !triple {
                return Err(self.fail(line, col, "unterminated string literal"));
            }
            if c == '\\' {
                self.bump();
                let Some(e) = self.peek(0) else {
                    return Err(self.fail(line, col, "unterminated string literal"));
                };
                if raw {
                    value.push('\\');
                    value.push(self.bump());
                    continue;
                }
                let (el, ec) = (self.line, self.col - 1);
                self.bump();
                match e {
                    '\n' => {}
                    '\\' => value.push('\\'),
                    '\'' => value.push('\''),
                    '"' => value.push('"'),
                    'a' => value.push('\x07'),
                    'b' => value.push('\x08'),
                    'f' => value.push('\x0c'),
                    'n' => value.push('\n'),
                    'r' => value.push('\r'),
                    't' => value.push('\t'),
                    'v' => value.push('\x0b'),
                    '0'..='7' => {
                        let mut v = e.to_digit(8).unwrap();
                        for _ in 0..2 {
                            match self.peek(0).and_then(|c| c.to_digit(8)) {
                                Some(d) => {
                                    v = v * 8 + d;
                                    self.bump();
                                }
                                None => break,
                            }
                        }
                        value.push(char::from_u32(v).unwrap_or('\u{fffd}'));
                    }
                    'x' | 'u' | 'U' if kind != StrKind::Bytes || e == 'x' => {
                        let n = match e {
                            'x' => 2,
                            'u' => 4,
                            _ => 8,
                        };
                        let mut v = 0u32;
                        for _ in 0..n {
                            match self.peek(0).and_then(|c| c.to_digit(16)) {
                                Some(d) => {
                                    v = v.wrapping_mul(16).wrapping_add(d);
                                    self.bump();
                                }
                                None => {
                                    return Err(self.fail(el, ec, "truncated escape in a string"))
                                }
                            }
                        }
                        match char::from_u32(v) {
                            Some(c) => value.push(c),
                            None => {
                                return Err(self.fail(
                                    el,
                                    ec,
                                    "illegal Unicode character in a string",
                                ))
                            }
                        }
                    }
                    'N' if kind != StrKind::Bytes => {
                        return Err(BnError::new(
                            self.filename,
                            el,
                            ec,
                            "\\N{…}: write the character, or \\u and its code",
                        ))
                    }
                    other => {
                        value.push('\\');
                        value.push(other);
                    }
                }
                continue;
            }
            value.push(self.bump());
        }
        let end_line = self.line;
        self.out.push(T {
            tok: Tok::Str(value, kind),
            line,
            col,
            end_line,
            width: 0,
        });
        Ok(())
    }
}
