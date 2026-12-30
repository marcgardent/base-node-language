//! Where a source writes what its tree keeps no line of: the bracket that closes a list, the names
//! of a `use`, the entries of `@look` and `@frame` (python/base_node/places.py, the same).
//!
//! The formatter puts a comment back before the printed line whose code came after it: it needs the
//! source line of every line it prints, those of a closing bracket included. A host builds trees
//! with no source, so these lines are read from the tokens, not kept in the tree. A place asked for
//! that the source does not hold is None, or missing.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::tokens::Token;

/// The places of a source. The default ones, of no source, are those of a tree printed alone: none.
#[derive(Default)]
pub(crate) struct Places {
    /// The tokens of the source, comments left out.
    tokens: Vec<Token>,
    /// The lines of the comments with a line of their own.
    alone: HashSet<usize>,
    /// (line, col) of a token -> its index.
    at: HashMap<(usize, usize), usize>,
    /// Index of a token -> that of the bracket it is in.
    around: Vec<Option<usize>>,
    /// Index of an opening bracket -> that of its closing one.
    closing: HashMap<usize, usize>,
}

impl Places {
    pub(crate) fn new(tokens: Vec<Token>, alone: HashSet<usize>) -> Self {
        let mut at = HashMap::new();
        let mut around = Vec::with_capacity(tokens.len());
        let mut closing = HashMap::new();
        let mut opened: Vec<(usize, &str)> = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            at.insert((t.line, t.col), i);
            if let Some(&(open, close)) = opened.last() {
                if t.is(close) {
                    closing.insert(open, i);
                    opened.pop();
                }
            }
            around.push(opened.last().map(|&(open, _)| open));
            match t.kind_str() {
                "(" => opened.push((i, ")")),
                "[" => opened.push((i, "]")),
                "{" => opened.push((i, "}")),
                _ => {}
            }
        }
        Places {
            tokens,
            alone,
            at,
            around,
            closing,
        }
    }

    fn index(&self, line: usize, col: usize) -> Option<usize> {
        self.at.get(&(line, col)).copied()
    }

    fn kind(&self, i: usize) -> &str {
        self.tokens.get(i).map_or("EOF", Token::kind_str)
    }

    /// The index after the token `i`, or after its closing bracket when it opens one.
    fn past(&self, i: usize) -> usize {
        self.closing.get(&i).copied().unwrap_or(i) + 1
    }

    /// The line of the bracket closing the list the item at (line, col) is written in: `)` for a
    /// param, `}` for one of a panel.
    pub(crate) fn list_end(&self, line: usize, col: usize) -> Option<usize> {
        let open = self.around[self.index(line, col)?]?;
        self.closing.get(&open).map(|&c| self.tokens[c].line)
    }

    /// The indices of the first token of each item of the list opened at `opening`.
    fn items(&self, opening: usize) -> Vec<usize> {
        let (end, mut i) = (self.closing[&opening], opening + 1);
        let mut starts = if i < end { vec![i] } else { Vec::new() };
        while i < end {
            if self.kind(i) == "," && i + 1 < end {
                starts.push(i + 1);
            }
            i = self.past(i);
        }
        starts
    }

    /// The lines of the names of a `use` and that of its `)`: `use m as a (b, c)`.
    pub(crate) fn use_names(&self, u: &Use) -> Option<(Vec<usize>, usize)> {
        let i = self.index(u.line, u.col)? + if u.alias.is_some() { 4 } else { 2 };
        if self.kind(i) != "(" {
            return None;
        }
        let names = self.items(i).iter().map(|&k| self.tokens[k].line).collect();
        Some((names, self.tokens[self.closing[&i]].line))
    }

    /// Name -> line of the entries of the `@name(…)` whose `@` is the token `at`; none for one with
    /// no parentheses, all on the line of its `@`.
    fn entries(&self, at: usize) -> HashMap<&str, usize> {
        if !self.parenthesized(at) {
            return HashMap::new();
        }
        self.items(at + 2)
            .iter()
            .map(|&k| (self.tokens[k].text.as_str(), self.tokens[k].line))
            .collect()
    }

    /// Whether the annotation whose `@` is the token `at` has its entries in parentheses.
    fn parenthesized(&self, at: usize) -> bool {
        self.kind(at + 2) == "(" && self.tokens[at + 2].line == self.tokens[at].line
    }

    pub(crate) fn look_entries(&self, look: &Look) -> HashMap<&str, usize> {
        self.index(look.line, look.col)
            .map(|at| self.entries(at))
            .unwrap_or_default()
    }

    /// The entries of the `@frame` that makes the frame `f`: after its `}`, or after the one
    /// statement it is around. None of them for a frame whose title and color come before its `{`.
    pub(crate) fn frame_entries(&self, f: &Frame) -> HashMap<&str, usize> {
        let Some(mut i) = self.index(f.line, f.col) else {
            return HashMap::new();
        };
        let head = |i: usize| matches!(self.kind(i), "STRING" | "COLOR" | "..");
        let block = head(i) || self.kind(i) == "{";
        if block {
            while head(i) {
                i += 1;
            }
            // A frame of a .bny is closed by its indentation: no annotation after it
            let Some(&close) = self.closing.get(&i) else {
                return HashMap::new();
            };
            i = close + 1;
        }
        // After a block, annotations alone; else up to the end of the statement
        while self.kind(i) != "EOF"
            && if block {
                self.kind(i) == "@"
            } else {
                self.tokens[i].line <= f.end
            }
        {
            if self.kind(i) == "@" {
                if self.tokens[i + 1].is_with_text("IDENT", "frame") {
                    return self.entries(i);
                }
                if block {
                    i = self.after(i);
                    continue;
                }
            }
            i = self.past(i);
        }
        HashMap::new()
    }

    /// The index after the annotation whose `@` is the token `at`: its `)`, or its line.
    fn after(&self, at: usize) -> usize {
        if self.parenthesized(at) {
            return self.past(at + 2);
        }
        let mut i = at + 1;
        while !matches!(self.kind(i), "@" | "EOF") && self.tokens[i].line == self.tokens[at].line {
            i = self.past(i);
        }
        i
    }

    /// Whether the braces of a panel hold a comment on a line of its own.
    pub(crate) fn commented(&self, panel: &Panel) -> bool {
        let Some(mut i) = self.index(panel.line, panel.col).map(|i| i + 1) else {
            return false;
        };
        if self.kind(i) == "(" {
            i = self.past(i);
        }
        let Some(&close) = self.closing.get(&i) else {
            return false;
        };
        let (first, last) = (self.tokens[i].line, self.tokens[close].line);
        (first + 1..last).any(|n| self.alone.contains(&n))
    }
}
