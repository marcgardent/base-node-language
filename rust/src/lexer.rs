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
    let bny = syntax == Syntax::Bny;
    let keywords = if bny { BNY_KEYWORDS } else { KEYWORDS };
    let chars: Vec<char> = source.chars().collect();
    let n = chars.len();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let mut col = 1;

    let starts_with = |idx: usize, pat: &str| -> bool {
        let pat_chars: Vec<char> = pat.chars().collect();
        if idx + pat_chars.len() > n {
            return false;
        }
        for (j, &pc) in pat_chars.iter().enumerate() {
            if chars[idx + j] != pc {
                return false;
            }
        }
        true
    };

    while i < n {
        let c = chars[i];
        if c == '\n' {
            if bny {
                tokens.push(Token::new(
                    TokenKind::Punct(NEWLINE.into()),
                    "",
                    line,
                    col,
                    0,
                ));
            }
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if c == '\t' && bny && strict && chars[i + 1 - col..i].iter().all(|c| c.is_whitespace()) {
            return Err(BnError::new(
                filename,
                line,
                col,
                "indent with spaces: a tab is no indentation in .bny",
            ));
        }
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            col += 1;
            continue;
        }
        if bny && c == '#' {
            let start = i;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            tokens.push(Token::new(TokenKind::Comment, text, line, col, i - start));
            col += i - start;
            continue;
        }
        if bny && strict {
            if let Some(word) = ["//", "|>", "?"].into_iter().find(|w| starts_with(i, w)) {
                return Err(BnError::new(
                    filename,
                    line,
                    col,
                    format!("'{word}' is not .bny: {}", bny_refused(word).unwrap_or("")),
                ));
            }
        }
        if bny && starts_with(i, DOCSTRING) {
            let (start, start_line, start_col) = (i, line, col);
            i += 3;
            let mut value = String::new();
            while i < n && !starts_with(i, DOCSTRING) {
                if chars[i] == '\\' && i + 1 < n && chars[i + 1] != '\n' {
                    let (read, end) = escape(&chars, i);
                    match read {
                        Some(c) => value.push(c),
                        None if strict => {
                            let written: String = chars[i..end].iter().collect();
                            return Err(BnError::new(
                                filename,
                                line,
                                col,
                                format!("unknown escape '{written}': {ESCAPES_TOLD}"),
                            ));
                        }
                        None => value.extend(&chars[i..end]),
                    }
                    col += end - i;
                    i = end;
                    continue;
                }
                if chars[i] == '\n' {
                    line += 1;
                    col = 0;
                }
                value.push(chars[i]);
                i += 1;
                col += 1;
            }
            if i >= n {
                if strict {
                    return Err(BnError::new(
                        filename,
                        start_line,
                        start_col,
                        r#"unclosed docstring: end it with """"#,
                    ));
                }
            } else {
                i += 3;
                col += 3;
            }
            tokens.push(Token::new(
                TokenKind::Punct(DOCSTRING.into()),
                docstring(&value, start_col - 1),
                start_line,
                start_col,
                i - start,
            ));
            continue;
        }
        if bny && (starts_with(i, "0x") || starts_with(i, "0X")) {
            // A frame's or a look's color: its hex digits after 0x, kept as .bn writes them
            let start = i;
            i += 2;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let digits: String = chars[start + 2..i].iter().collect();
            if strict
                && !((digits.chars().count() == 3 || digits.chars().count() == 6)
                    && digits.chars().all(|d| d.is_ascii_hexdigit()))
            {
                return Err(BnError::new(
                    filename,
                    line,
                    col,
                    "a color is 0x and 3 or 6 hex digits: 0xe07030, 0xe73",
                ));
            }
            tokens.push(Token::new(
                TokenKind::Color,
                format!("#{digits}"),
                line,
                col,
                i - start,
            ));
            col += i - start;
            continue;
        }
        if bny && starts_with(i, ">>") {
            tokens.push(Token::new(
                TokenKind::Punct("|>".into()),
                ">>",
                line,
                col,
                2,
            ));
            i += 2;
            col += 2;
            continue;
        }
        if starts_with(i, "//") {
            let start = i;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            if !strict {
                let text: String = chars[start..i].iter().collect();
                tokens.push(Token::new(TokenKind::Comment, text, line, col, i - start));
                col += i - start;
            }
            continue;
        }

        let start = i;
        let (kind, text);
        if starts_name(c) {
            // One rule with the printer's: ast::is_identifier
            while i < n && goes_on_name(chars[i]) {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            if bny && strict {
                if let Some(hint) = bny_refused(&s) {
                    return Err(BnError::new(
                        filename,
                        line,
                        col,
                        format!("'{s}' is not .bny: {hint}"),
                    ));
                }
            }
            let k = if keywords.contains(&s.as_str()) {
                TokenKind::Keyword
            } else if WORD_NUMBERS.contains(&s.as_str()) {
                TokenKind::Number
            } else {
                TokenKind::Ident
            };
            text = s;
            kind = k;
        } else if c.is_ascii_digit() {
            while i < n && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < n && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < n && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < n && chars[j].is_ascii_digit() {
                    i = j;
                    while i < n && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            text = chars[start..i].iter().collect();
            kind = TokenKind::Number;
        } else if c == '#' && !bny {
            i += 1;
            while i < n && goes_on_name(chars[i]) {
                i += 1;
            }
            text = chars[start..i].iter().collect();
            kind = TokenKind::Color;
        } else if c == '"' {
            i += 1;
            let mut value = String::new();
            while i < n && chars[i] != '"' && chars[i] != '\n' {
                if chars[i] == '\\' && i + 1 < n && chars[i + 1] != '\n' {
                    let (read, end) = escape(&chars, i);
                    match read {
                        Some(c) => value.push(c),
                        None if strict => {
                            let written: String = chars[i..end].iter().collect();
                            return Err(BnError::new(
                                filename,
                                line,
                                col + i - start,
                                format!("unknown escape '{written}': {ESCAPES_TOLD}"),
                            ));
                        }
                        None => value.extend(&chars[i..end]),
                    }
                    i = end;
                } else {
                    value.push(chars[i]);
                    i += 1;
                }
            }
            if i < n && chars[i] == '"' {
                i += 1;
                kind = TokenKind::String;
            } else if strict {
                return Err(BnError::new(filename, line, col, "unclosed string"));
            } else {
                kind = TokenKind::OpenString;
            }
            text = value;
        } else {
            let mut matched_p = None;
            for &p in PUNCT {
                if starts_with(i, p) {
                    matched_p = Some(p);
                    break;
                }
            }
            if let Some(p) = matched_p {
                let p_len = p.chars().count();
                i += p_len;
                text = p.to_string();
                kind = TokenKind::Punct(p.to_string());
            } else if strict {
                return Err(BnError::new(
                    filename,
                    line,
                    col,
                    format!("unexpected character '{}'", c),
                ));
            } else {
                i += 1;
                col += 1;
                continue;
            }
        }

        tokens.push(Token::new(kind, text, line, col, i - start));
        col += i - start;
    }

    tokens.push(Token::new(TokenKind::Eof, "", line, col, 0));
    Ok(tokens)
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
