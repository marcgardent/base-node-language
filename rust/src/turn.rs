//! A source with its ternaries turned to the order of the other syntax: `c ? a : b` reads
//! `a if c else b` (python/base_node/turn.py, the same).
//!
//! The formatter puts a comment back by the source line of the code after it, which wants the lines
//! of the source in the order they are printed in. The other syntax writes the first two parts of a
//! ternary the other way round: the tokens are put in that order first, each part with its comments
//! and its line breaks, on lines numbered anew, and the comments are then put back as in any text.
//!
//! A comment in a part goes with it, and so does one after its code, at the end of its line. One on
//! a line of its own between two parts stays between them: `x = a if c else b` starts with `a`, and
//! has no line above it that is not above the whole statement.

use std::collections::{HashMap, HashSet};

use crate::tokens::{Punct, Token, TokenKind};

/// The ternaries of a source: the index of the first token of each -> those of its two operators and
/// of the token after it.
pub(crate) type Ternaries = HashMap<usize, (usize, usize, usize)>;

/// A source as the formatter reads it.
pub(crate) struct Source<'a> {
    pub(crate) rows: Vec<&'a str>,
    /// Comments left out.
    pub(crate) tokens: Vec<Token>,
    pub(crate) comments: Vec<Token>,
    /// The lines of the comments with a line of their own.
    pub(crate) alone: HashSet<usize>,
}

/// `source` turned, each of its rows that of the source it comes from; `tokens` are those the parser
/// read, `bny` whether they are of a .bny.
pub(crate) fn turned<'a>(
    source: Source<'a>,
    tokens: &[Token],
    ternaries: &Ternaries,
    bny: bool,
) -> Source<'a> {
    let mut before = vec![Vec::new(); tokens.len()];
    let mut comments = source.comments.iter().peekable();
    for (i, t) in tokens.iter().enumerate() {
        while let Some(c) = comments.next_if(|c| (c.line, c.col) < (t.line, t.col)) {
            before[i].push(c);
        }
    }
    let mut rows = source.rows.clone();
    // A .bny block that ends the text ends under its last line
    rows.push("");
    let mut turner = Turner {
        tokens,
        ternaries,
        before,
        rows,
        alone: &source.alone,
        bny,
        out: Source {
            rows: Vec::new(),
            tokens: Vec::with_capacity(tokens.len()),
            comments: Vec::with_capacity(source.comments.len()),
            alone: HashSet::new(),
        },
        at: 0,
        commented: false,
    };
    turner.lay(0, true);
    turner.write(0, tokens.len());
    turner.out
}

struct Turner<'t, 'a> {
    tokens: &'t [Token],
    ternaries: &'t Ternaries,
    /// Index of a token -> the comments between the one before and it.
    before: Vec<Vec<&'t Token>>,
    rows: Vec<&'a str>,
    alone: &'t HashSet<usize>,
    bny: bool,
    out: Source<'a>,
    /// The line of the source of the last token written: the next one is as far from it.
    at: usize,
    /// Whether that was a comment, which ends its line.
    commented: bool,
}

impl Turner<'_, '_> {
    /// The tokens from `start` to before `end`, with the comments between them.
    fn write(&mut self, start: usize, end: usize) {
        let mut i = start;
        while i < end {
            if i > start {
                self.lay(i, true);
            }
            match self.ternaries.get(&i) {
                Some(&(op, other, after)) if after <= end => {
                    self.ternary(i, op, other, after);
                    i = after;
                }
                _ => {
                    self.put(&self.tokens[i]);
                    i += 1;
                }
            }
        }
    }

    /// The ternary of the tokens from `start` to before `end`, its second part first.
    fn ternary(&mut self, start: usize, op: usize, other: usize, end: usize) {
        let line = |i: usize| self.tokens[i].line;
        let (first, second, third) = (line(start), line(op + 1), line(other + 1));
        // The second part starts where the first one did
        self.at = (second + self.at).saturating_sub(first);
        // The second part of a .bn is a whole expression, that of a .bny a pipe
        let nested = self.ternaries.contains_key(&(op + 1));
        if nested {
            self.put(&Token::punct(Punct::LParen, second, 0, 1));
        }
        self.write(op + 1, other);
        if nested {
            self.put(&Token::punct(Punct::RParen, self.at, 0, 1));
        }
        self.lay(other, false);
        self.lay(other + 1, false);
        let turned = if self.bny {
            (Punct::Question.into(), "?")
        } else {
            (TokenKind::Keyword, "if")
        };
        self.operator(op, turned, first);
        self.write(start, op);
        self.lay(op, false);
        self.lay(op + 1, false);
        let turned = if self.bny {
            (Punct::Colon.into(), ":")
        } else {
            (TokenKind::Keyword, "else")
        };
        self.operator(other, turned, third);
        self.write(other + 1, end);
    }

    /// The comments on lines of their own around the operator `i` of a ternary, then the token `kind`, `text` in its
    /// place, on a line of its own where the source has a line break there, the part of the line
    /// `part` after it.
    fn operator(&mut self, i: usize, (kind, text): (TokenKind, &str), part: usize) {
        let (before, op, after) = (
            self.tokens[i - 1].line,
            self.tokens[i].line,
            self.tokens[i + 1].line,
        );
        for (k, mut above) in [(i, before), (i + 1, op)] {
            for j in 0..self.before[k].len() {
                let c = self.before[k][j];
                if self.alone.contains(&c.line) {
                    self.at = above;
                    self.put(c);
                }
                above = c.line;
            }
        }
        self.at = part - usize::from(self.commented || after > before);
        self.put(&Token::new(kind, text, part, 0, text.len()));
    }

    /// Writes the comments between the token `i` and the one before; those after code only, unless
    /// `alone`.
    fn lay(&mut self, i: usize, alone: bool) {
        for j in 0..self.before[i].len() {
            let c = self.before[i][j];
            if alone || !self.alone.contains(&c.line) {
                self.put(c);
            }
        }
    }

    /// Writes a token or a comment, as far under the one before as in the source.
    fn put(&mut self, t: &Token) {
        // Of the lines between two, blank or in a docstring, the rows are those above `t`
        let to = t.line.min(self.rows.len());
        if self.at < to {
            self.out.rows.extend_from_slice(&self.rows[self.at..to]);
        }
        self.at = t.line;
        self.commented = t.kind == TokenKind::Comment;
        // No two tokens have the same column: the formatter finds a token by its line and its column
        let (line, col) = (
            self.out.rows.len(),
            self.out.tokens.len() + self.out.comments.len() + 1,
        );
        let written = Token::new(t.kind, t.text.as_str(), line, col, t.width);
        if self.commented {
            if self.alone.contains(&t.line) {
                self.out.alone.insert(line);
            }
            self.out.comments.push(written);
        } else {
            self.out.tokens.push(written);
        }
    }
}
