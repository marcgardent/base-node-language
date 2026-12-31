//! The blocks of a .bny text: its tokens made into those of the .bn text it spells.
//!
//! A .bny text is .bn with Python's layout (docs/proposals/bny.md): a line ending with `:` opens a
//! block, its body is the lines indented further, and it ends where a line comes back. Inside
//! brackets, lines and indentation mean nothing; outside them, a line indented further than the
//! statement it follows, when that statement opened no block, goes on with it when it starts with
//! an operator. This module reads that layout into the braces, arrows and colors of a .bn text,
//! each token at its place in the .bny text: the parser reads the result as it reads a .bn, and its
//! errors point into the .bny. python/base_node/bny.py does the same.

use crate::colors::is_css_name;
use crate::errors::{BnError, SYNTAX};
use crate::tokens::{Punct, Token, TokenKind};

const LOOK_FLAGS: [&str; 2] = ["hide", "mute"];
const OPEN: [Punct; 3] = [Punct::LParen, Punct::LBracket, Punct::LBrace];
const CLOSE: [Punct; 3] = [Punct::RParen, Punct::RBracket, Punct::RBrace];
/// What a line that goes on with the statement above starts with: a pipe, an operator, the
/// branches of a ternary, a look. Any other line indented further is an error, as in Python.
const CONTINUES: [Punct; 15] = [
    Punct::Pipe,
    Punct::Plus,
    Punct::Minus,
    Punct::Star,
    Punct::Slash,
    Punct::DotOp,
    Punct::MiddleDot,
    Punct::Times,
    Punct::Lt,
    Punct::Le,
    Punct::Gt,
    Punct::Ge,
    Punct::EqEq,
    Punct::Ne,
    Punct::At,
];
const CONTINUING_WORDS: [&str; 7] = ["and", "or", "xor", "if", "else", "dot", "cross"];
const DOCSTRING_PLACE: &str =
    r#"a docstring """…""" is the first line of a graph's body, and only that"#;

/// The .bn tokens of a .bny text, from its `lexer::lex(…, Syntax::Bny)` tokens.
pub(crate) fn blocks(tokens: &[Token], filename: &str) -> Result<Vec<Token>, BnError> {
    Blocks::new(tokens, filename).run()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Graph,
    Frame,
    Body,
}

/// A block open: the indent of its body, what opened it, how many statements it holds, and the
/// `pass` it holds when it is empty.
struct Block {
    indent: usize,
    kind: Kind,
    count: usize,
    pass: Option<Token>,
}

struct Blocks<'a> {
    tokens: &'a [Token],
    filename: &'a str,
    comments: Vec<&'a Token>,
    out: Vec<Token>,
    stack: Vec<Block>,
    last_line: usize,
}

fn is_word(t: &Token, kind: TokenKind, words: &[&str]) -> bool {
    t.is(kind) && words.contains(&t.text.as_str())
}

fn is_pass(t: &Token) -> bool {
    t.is_with_text(TokenKind::Keyword, "pass")
}

/// Whether a statement's tokens end with the `:` of a block (and not `: pass`).
fn opens(toks: &[Token]) -> bool {
    toks.last().is_some_and(|t| t.is(Punct::Colon))
}

/// Whether a line starting with `t` goes on with the statement above it.
fn continues(t: &Token) -> bool {
    matches!(t.kind, TokenKind::Punct(p) if CONTINUES.contains(&p))
        || is_word(t, TokenKind::Keyword, &CONTINUING_WORDS)
        || is_word(t, TokenKind::Ident, &CONTINUING_WORDS)
}

/// A .bny token as .bn writes it: `True` is `true`.
fn spell(t: Token) -> Token {
    if is_word(&t, TokenKind::Keyword, &["True", "False"]) {
        let text = t.text.to_lowercase();
        Token::new(TokenKind::Keyword, text, t.line, t.col, t.width)
    } else {
        t
    }
}

/// The end of a block: width 0, as nothing is written there.
fn block_end(line: usize, col: usize) -> Token {
    Token::new(TokenKind::BlockEnd, "}", line, col, 0)
}

fn color(t: &Token) -> Token {
    Token::new(
        TokenKind::Color,
        format!("#{}", t.text),
        t.line,
        t.col,
        t.width,
    )
}

impl<'a> Blocks<'a> {
    fn new(tokens: &'a [Token], filename: &'a str) -> Self {
        Self {
            tokens,
            filename,
            comments: tokens.iter().filter(|t| t.is(TokenKind::Comment)).collect(),
            out: Vec::new(),
            stack: vec![Block {
                indent: 0,
                kind: Kind::File,
                count: 0,
                pass: None,
            }],
            last_line: 0,
        }
    }

    fn fail(&self, message: impl Into<String>, tok: &Token) -> BnError {
        BnError::new(self.filename, tok.line, tok.col, SYNTAX, message)
    }

    /// (indent, tokens) of each statement: its lines, continued ones and bracketed ones too.
    fn statements(&self) -> Vec<(usize, Vec<Token>)> {
        let mut out = Vec::new();
        let mut current: Option<Vec<Token>> = None;
        let mut indent = 0;
        let mut depth = 0usize;
        let mut line_start = true;
        for t in self.tokens {
            if t.is(TokenKind::Comment) || t.is(TokenKind::Eof) {
                continue;
            }
            if t.is(TokenKind::Newline) {
                line_start = line_start || depth == 0;
                continue;
            }
            if line_start {
                line_start = false;
                let goes_on = current
                    .as_ref()
                    .is_some_and(|c| !opens(c) && t.col - 1 > indent && continues(t));
                if !goes_on {
                    if let Some(c) = current.take() {
                        out.push((indent, c));
                    }
                    current = Some(Vec::new());
                    indent = t.col - 1;
                }
            }
            if let Some(c) = current.as_mut() {
                c.push(t.clone());
            }
            if OPEN.iter().any(|&p| t.is(p)) {
                depth += 1;
            } else if CLOSE.iter().any(|&p| t.is(p)) {
                depth = depth.saturating_sub(1);
            }
        }
        if let Some(c) = current {
            if !c.is_empty() {
                out.push((indent, c));
            }
        }
        out
    }

    fn top(&self) -> &Block {
        self.stack.last().expect("the file's block stays open")
    }

    fn run(mut self) -> Result<Vec<Token>, BnError> {
        let mut pending: Option<Kind> = None;
        for (indent, toks) in self.statements() {
            let first = &toks[0];
            if let Some(kind) = pending.take() {
                if indent <= self.top().indent {
                    return Err(self.fail("expected an indented block after ':'", first));
                }
                self.stack.push(Block {
                    indent,
                    kind,
                    count: 0,
                    pass: None,
                });
            } else {
                if indent > self.top().indent {
                    return Err(self.fail("unexpected indent", first));
                }
                while indent < self.top().indent {
                    self.close(first.line);
                }
                if indent != self.top().indent {
                    return Err(self.fail("unindent does not match any outer level", first));
                }
            }
            pending = self.statement(toks)?;
        }
        let eof = self.tokens[self.tokens.len() - 1].clone();
        if pending.is_some() {
            return Err(self.fail("expected an indented block after ':'", &eof));
        }
        while self.stack.len() > 1 {
            self.close(eof.line);
        }
        self.out.push(eof);
        Ok(self.out)
    }

    /// Ends the innermost block with a `}` after its last line, its comments indented within it
    /// included: those of the block stay in it, those before the next line at its level do not.
    fn close(&mut self, next_line: usize) {
        self.stack.pop();
        let outer = self.top().indent;
        let mut last = self.last_line;
        for c in &self.comments {
            if last < c.line && c.line < next_line && c.col - 1 > outer {
                last = c.line;
            }
        }
        // Width 0: no brace is written there (Token::describe)
        self.out.push(block_end(last + 1, 1));
    }

    /// Writes one statement's .bn tokens; what kind of block it opens, if any.
    fn statement(&mut self, toks: Vec<Token>) -> Result<Option<Kind>, BnError> {
        if self.lone_pass(&toks)? {
            return Ok(None);
        }
        let block_kind = self.top().kind;
        let count = {
            let b = self.stack.last_mut().expect("a block");
            b.count += 1;
            b.count
        };
        self.last_line = self.last_line.max(toks[toks.len() - 1].line);

        let n = toks.len();
        let empty = n >= 2 && toks[n - 2].is(Punct::Colon) && is_pass(&toks[n - 1]);
        let toks = if empty { &toks[..n - 1] } else { &toks[..] };
        let opener = toks[toks.len() - 1].is(Punct::Colon);
        if !opener && empty {
            return Err(self.fail("pass is the body of an empty block", &toks[toks.len() - 1]));
        }
        let colon = toks[toks.len() - 1].clone();
        let mut body: Vec<Token> = if opener {
            toks[..toks.len() - 1].to_vec()
        } else {
            toks.to_vec()
        };
        let kind = if block_kind == Kind::File {
            Kind::Graph
        } else if opener && body[0].is(TokenKind::String) {
            body = frame_head(body);
            Kind::Frame
        } else {
            Kind::Body
        };
        let mut body = self.description(body, opener, block_kind == Kind::Graph && count == 1)?;
        if opener
            && kind == Kind::Body
            && body.len() > 2
            && body[1].is(Punct::Assign)
            && !body[2].is_with_text(TokenKind::Keyword, "graph")
        {
            // `r = repeat(n, v: 0.0):` is `r = repeat(n, v: 0.0) -> {`
            body.push(Token::punct(Punct::Arrow, colon.line, colon.col, 1));
        }
        self.out.extend(look(body).into_iter().map(spell));
        if !opener {
            return Ok(None);
        }
        self.out
            .push(Token::punct(Punct::LBrace, colon.line, colon.col, 1));
        if empty {
            self.out.push(block_end(colon.line, colon.col));
            return Ok(None);
        }
        Ok(Some(kind))
    }

    /// Whether `toks` is a `pass` alone, then kept as its block's body: an error where a `pass` does
    /// not stand alone in its block.
    fn lone_pass(&mut self, toks: &[Token]) -> Result<bool, BnError> {
        let alone = "pass stands alone in its block, for a block with no statement";
        if let Some(p) = &self.top().pass {
            return Err(self.fail(alone, p));
        }
        if is_pass(&toks[0]) && self.top().count > 0 {
            return Err(self.fail(alone, &toks[0]));
        }
        if !(toks.len() == 1 && is_pass(&toks[0])) {
            return Ok(false);
        }
        if self.top().kind == Kind::File {
            return Err(self.fail("pass is the body of an empty block", &toks[0]));
        }
        self.stack.last_mut().expect("a block").pass = Some(toks[0].clone());
        Ok(true)
    }

    /// A statement's tokens, a docstring as the string of a graph's description: only the `first`
    /// line of a graph's body, alone, holds one, and a string there is written as a docstring.
    fn description(
        &self,
        body: Vec<Token>,
        opener: bool,
        first: bool,
    ) -> Result<Vec<Token>, BnError> {
        if let Some(d) = body.iter().find(|t| t.is(TokenKind::Docstring)) {
            if body.len() > 1 || opener || !first {
                return Err(self.fail(DOCSTRING_PLACE, d));
            }
            return Ok(vec![Token::new(
                TokenKind::String,
                d.text.clone(),
                d.line,
                d.col,
                d.width,
            )]);
        }
        if body.len() == 1 && body[0].is(TokenKind::String) && !opener && first {
            return Err(self.fail(r#"a graph's description is written """…""""#, &body[0]));
        }
        Ok(body)
    }
}

/// `"Title" teal`, `"Title" 0xe73`, `"Title" ..` or `""` before a frame's `:`: its color a COLOR,
/// as .bn writes it, and an empty title none, a frame with no title.
fn frame_head(body: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::new();
    if !body[0].text.is_empty() {
        out.push(body[0].clone());
    }
    let rest = &body[1..];
    if rest.len() == 1 && rest[0].is(TokenKind::Ident) {
        out.push(color(&rest[0]));
    } else {
        out.extend(rest.iter().cloned());
    }
    out
}

/// `@ "Label" teal hide`: the word after the label, when no flag, is the look's color; so is a CSS
/// name right after `@`, `@ teal`. Any other word right after `@` names an annotation, `@look hide`,
/// `@frame title: "A", color: teal`: its entries are read as written.
fn look(mut body: Vec<Token>) -> Vec<Token> {
    let mut depth = 0i64;
    for i in 0..body.len() {
        let t = &body[i];
        if OPEN.iter().any(|&p| t.is(p)) {
            depth += 1;
        } else if CLOSE.iter().any(|&p| t.is(p)) {
            depth -= 1;
        } else if t.is(Punct::At) && depth == 0 {
            let mut j = i + 1;
            if j < body.len() && body[j].is(TokenKind::String) {
                j += 1;
            } else if !(j < body.len()
                && body[j].is(TokenKind::Ident)
                && is_css_name(&body[j].text))
            {
                continue;
            }
            if j < body.len()
                && body[j].is(TokenKind::Ident)
                && !LOOK_FLAGS.contains(&body[j].text.as_str())
            {
                body[j] = color(&body[j]);
            }
        }
    }
    body
}
