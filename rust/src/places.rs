//! Where a source writes what its tree keeps no line of: the bracket that closes a list, the names
//! of a `use`, the entries of `@look` and `@frame` (python/base_node/places.py, the same).
//!
//! The formatter puts a comment back before the printed line whose code came after it: it needs the
//! source line of every line it prints, those of a closing bracket included. A host builds trees
//! with no source, so these lines are read from the tokens, not kept in the tree. A place asked for
//! that the source does not hold is None, or missing.
//!
//! It also needs the lists that hold a comment, which are not printed on one line.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::tokens::{Punct, Token, TokenKind};

/// The place of a list: the index of its opening bracket among the tokens. None for one the source
/// does not hold.
pub(crate) type List = Option<usize>;

/// A node with a position: the line and the column of its first token.
pub(crate) trait Placed {
    fn at(&self) -> (usize, usize);
}

macro_rules! placed {
    ($($node:ty),*) => {
        $(impl Placed for $node {
            fn at(&self) -> (usize, usize) {
                (self.line, self.col)
            }
        })*
    };
}

placed!(
    Annotation,
    Arg,
    BodyCall,
    Call,
    EnumCase,
    Frame,
    Graph,
    Look,
    MatchCase,
    NamelessGraph,
    Panel,
    Param,
    Record,
    Setting,
    Tuple,
    Use,
    With
);

impl Placed for ParamTreeItem {
    fn at(&self) -> (usize, usize) {
        match self {
            ParamTreeItem::Param(p) => p.at(),
            ParamTreeItem::Panel(p) => p.at(),
        }
    }
}

/// The places of a source. The default ones, of no source, are those of a tree printed alone: none.
#[derive(Default)]
pub(crate) struct Places {
    /// The tokens of the source, comments left out.
    tokens: Vec<Token>,
    /// The (line, col) of the comments.
    comments: Vec<(usize, usize)>,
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
    pub(crate) fn new(tokens: Vec<Token>, comments: &[Token], alone: HashSet<usize>) -> Self {
        let mut at = HashMap::new();
        let mut around = Vec::with_capacity(tokens.len());
        let mut closing = HashMap::new();
        let mut opened: Vec<(usize, Punct)> = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            at.insert((t.line, t.col), i);
            if let Some(&(open, close)) = opened.last() {
                if t.is(close) {
                    closing.insert(open, i);
                    opened.pop();
                }
            }
            around.push(opened.last().map(|&(open, _)| open));
            match t.kind {
                TokenKind::Punct(Punct::LParen) => opened.push((i, Punct::RParen)),
                TokenKind::Punct(Punct::LBracket) => opened.push((i, Punct::RBracket)),
                TokenKind::Punct(Punct::LBrace) => opened.push((i, Punct::RBrace)),
                _ => {}
            }
        }
        Places {
            tokens,
            comments: comments.iter().map(|c| (c.line, c.col)).collect(),
            alone,
            at,
            around,
            closing,
        }
    }

    fn index(&self, node: &impl Placed) -> Option<usize> {
        self.at.get(&node.at()).copied()
    }

    /// Whether the token `i` is of `kind`; past the end is the end of the file.
    fn is(&self, i: usize, kind: impl Into<TokenKind>) -> bool {
        let kind = kind.into();
        self.tokens
            .get(i)
            .map_or(kind == TokenKind::Eof, |t| t.is(kind))
    }

    /// The index after the token `i`, or after its closing bracket when it opens one.
    fn past(&self, i: usize) -> usize {
        self.closing.get(&i).copied().unwrap_or(i) + 1
    }

    /// The list the token `i` opens, or None.
    fn opened(&self, i: usize) -> List {
        self.closing.contains_key(&i).then_some(i)
    }

    /// The index of the bracket closing a list.
    fn close(&self, list: List) -> Option<usize> {
        self.closing.get(&list?).copied()
    }

    /// The line of the bracket closing a list, or None.
    pub(crate) fn end(&self, list: List) -> Option<usize> {
        self.close(list).map(|c| self.tokens[c].line)
    }

    /// The list `items` are written in, that of the last one.
    pub(crate) fn list_of<T: Placed>(&self, items: &[T]) -> List {
        self.around[self.index(items.last()?)?]
    }

    /// The list opened by the first token of `node`: a tuple.
    pub(crate) fn list_at(&self, node: &impl Placed) -> List {
        self.opened(self.index(node)?)
    }

    /// The list opened after the first word of `node`: `return (`, `with (`.
    pub(crate) fn list_after(&self, node: &impl Placed) -> List {
        self.opened(self.index(node)? + 1)
    }

    /// The list of a call's arguments: after its name, its types and its settings.
    pub(crate) fn arguments(&self, call: &impl Placed) -> List {
        let mut i = self.index(call)? + 1;
        while self.is(i, Punct::DoubleColon) {
            i += 2;
        }
        i = self.after_types(i);
        self.opened(if self.is(i, Punct::LBracket) {
            self.past(i)
        } else {
            i
        })
    }

    /// The list of the parameters of a graph, named or not: after `graph`, its name and its types.
    pub(crate) fn parameters(&self, graph: &impl Placed) -> List {
        let mut i = self.index(graph)?;
        if !self.is(i, TokenKind::Keyword) {
            // Its kind, and the settings of its kind
            i = self.closing.get(&(i + 1)).copied().unwrap_or(i) + 1;
        }
        i += 1;
        self.opened(if self.is(i, Punct::LParen) {
            i
        } else {
            self.after_types(i + 1)
        })
    }

    /// The index after the types `<…>` at `i`, `i` when there is none.
    fn after_types(&self, mut i: usize) -> usize {
        if !self.is(i, Punct::Lt) {
            return i;
        }
        while !(self.is(i, Punct::Gt) || self.is(i, TokenKind::Eof)) {
            i += 1;
        }
        i + 1
    }

    /// The list of the outputs written after another list: `) -> (`.
    pub(crate) fn outputs(&self, list: List) -> List {
        let close = self.close(list)?;
        if !self.is(close + 1, Punct::Arrow) {
            return None;
        }
        self.opened(close + 2)
    }

    /// The list of a panel: `{` after its title and its options.
    pub(crate) fn panel_items(&self, panel: &Panel) -> List {
        let i = self.index(panel)? + 1;
        self.opened(if self.is(i, Punct::LParen) {
            self.past(i)
        } else {
            i
        })
    }

    /// The lines of the comments in a list, those in its items included.
    pub(crate) fn inside(&self, list: List) -> &[(usize, usize)] {
        let (Some(open), Some(close)) = (list, self.close(list)) else {
            return &[];
        };
        let before = |i: usize| {
            let t = &self.tokens[i];
            self.comments.partition_point(|c| *c < (t.line, t.col))
        };
        &self.comments[before(open)..before(close)]
    }

    /// Whether a list holds a comment.
    pub(crate) fn commented(&self, list: List) -> bool {
        !self.comments.is_empty() && !self.inside(list).is_empty()
    }

    /// Whether a comment of a list goes after the last of the lines printed for it, or at its end:
    /// out of the list, if that line closed it.
    pub(crate) fn leaves(&self, list: List, lines: &[(usize, String)]) -> bool {
        let origins: HashSet<usize> = lines.iter().map(|(o, _)| *o).collect();
        let (Some(&(last, _)), Some(&highest)) = (lines.last(), origins.iter().max()) else {
            return false;
        };
        self.inside(list).iter().any(|(n, _)| {
            if self.alone.contains(n) {
                *n >= highest
            } else {
                *n == last || *n > last && !origins.contains(n)
            }
        })
    }

    /// The indices of the first token of each item of the list opened at `opening`.
    fn items(&self, opening: usize) -> Vec<usize> {
        let (end, mut i) = (self.closing[&opening], opening + 1);
        let mut starts = if i < end { vec![i] } else { Vec::new() };
        while i < end {
            if self.is(i, Punct::Comma) && i + 1 < end {
                starts.push(i + 1);
            }
            i = self.past(i);
        }
        starts
    }

    /// The lines of the names of a `use` and that of its `)`: `use m as a (b, c)`.
    pub(crate) fn use_names(&self, u: &Use) -> Option<(Vec<usize>, usize)> {
        let list = self.use_list(u);
        let names = self.items(list?);
        let names = names.iter().map(|&k| self.tokens[k].line).collect();
        Some((names, self.end(list)?))
    }

    /// The list of the names of a `use`.
    pub(crate) fn use_list(&self, u: &Use) -> List {
        self.opened(self.index(u)? + if u.alias.is_some() { 4 } else { 2 })
    }

    /// The list of the entries of the `@name(…)` whose `@` is the token `at`; None for one with no
    /// parentheses.
    fn entry_list(&self, at: usize) -> List {
        self.parenthesized(at).then_some(at + 2)
    }

    /// The same for a look or an annotation of a host, which start at their `@`.
    pub(crate) fn annotation_list(&self, a: &impl Placed) -> List {
        self.entry_list(self.index(a)?)
    }

    /// Name -> line of the entries of an annotation; none for one with no parentheses, all on the
    /// line of its `@`.
    pub(crate) fn entries(&self, list: List) -> HashMap<&str, usize> {
        let items = list.map(|open| self.items(open)).unwrap_or_default();
        items
            .iter()
            .map(|&k| (self.tokens[k].text.as_str(), self.tokens[k].line))
            .collect()
    }

    /// Whether the annotation whose `@` is the token `at` has its entries in parentheses.
    fn parenthesized(&self, at: usize) -> bool {
        self.is(at + 2, Punct::LParen) && self.tokens[at + 2].line == self.tokens[at].line
    }

    /// The list of the entries of the `@frame` that makes the frame `f`: after its `}`, or after the
    /// one statement it is around. None for a frame whose title and color come before its `{`.
    pub(crate) fn frame_list(&self, f: &Frame) -> List {
        let mut i = self.index(f)?;
        let head = |i: usize| {
            self.is(i, TokenKind::String)
                || self.is(i, TokenKind::Color)
                || self.is(i, Punct::DotDot)
        };
        let block = head(i) || self.is(i, Punct::LBrace);
        if block {
            while head(i) {
                i += 1;
            }
            // A frame of a .bny is closed by its indentation: no annotation after it
            i = self.closing.get(&i)? + 1;
        }
        // After a block, annotations alone; else up to the end of the statement
        while !self.is(i, TokenKind::Eof)
            && if block {
                self.is(i, Punct::At)
            } else {
                self.tokens[i].line <= f.end
            }
        {
            if self.is(i, Punct::At) {
                if self.tokens[i + 1].is_with_text(TokenKind::Ident, "frame") {
                    return self.entry_list(i);
                }
                if block {
                    i = self.after(i);
                    continue;
                }
            }
            i = self.past(i);
        }
        None
    }

    /// The index after the annotation whose `@` is the token `at`: its `)`, or its line.
    fn after(&self, at: usize) -> usize {
        if self.parenthesized(at) {
            return self.past(at + 2);
        }
        let mut i = at + 1;
        while !(self.is(i, Punct::At) || self.is(i, TokenKind::Eof))
            && self.tokens[i].line == self.tokens[at].line
        {
            i = self.past(i);
        }
        i
    }
}
