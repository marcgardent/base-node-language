//! The two spellings of a Base Node text: `.bn`, and `.bny`, its Pythonic layout
//! (docs/proposals/bny.md). Both read to the same tree and print from it.
//!
//! What the two write differently is said once, in a [`Spelling`] each: the lexer, the parser and
//! the printer read it there (python/base_node/syntax.py, the same).

use crate::tokens::{Punct, TokenKind};

/// Which spelling a text is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Syntax {
    /// `.bn`: braces, `|>`, `c ? a : b`, `//` comments.
    #[default]
    Bn,
    /// `.bny`: indentation, `>>`, `a if c else b`, `#` comments.
    Bny,
}

impl Syntax {
    /// The syntax a file is written in, by its extension: `Bny` for a `.bny`, else `Bn`.
    pub fn of(filename: &str) -> Self {
        if filename.ends_with(".bny") {
            Syntax::Bny
        } else {
            Syntax::Bn
        }
    }

    /// What starts a comment, and so a directive of the head: `//`, or `#`.
    pub fn comment(self) -> &'static str {
        self.spelling().comment
    }

    pub(crate) fn spelling(self) -> &'static Spelling {
        match self {
            Syntax::Bn => &BN,
            Syntax::Bny => &BNY,
        }
    }
}

/// Says of a name after `@target`, as written, why it is refused (what follows `@target '<name>': `),
/// or none. A name is written `name`, `name@version` or either with words after it, spaces apart:
/// what the version and the words mean is the caller's.
pub type Refuse<'a> = &'a dyn Fn(&str) -> Option<String>;

/// How a source is read. The default reads a `.bn` and accepts any target:
/// `ReadOptions { syntax: Syntax::Bny, ..Default::default() }` reads a `.bny`.
///
/// `targets`, `refuse` and `extra` are about the head: only [`header`](crate::header()) and
/// [`read_head`](crate::read_head) look at them.
#[derive(Clone, Copy, Default)]
pub struct ReadOptions<'a> {
    pub syntax: Syntax,
    /// The names accepted after `@target`: with none, any name is read.
    pub targets: &'a [&'a str],
    /// In place of `targets`, for a caller whose targets are more than a list of names.
    pub refuse: Option<Refuse<'a>>,
    /// The directives of the caller: each is checked to be written once, with a value, and
    /// [`Head::get`](crate::header::Head::get) gives it as written.
    pub extra: &'a [&'a str],
}

/// How a syntax writes what the two write differently.
pub(crate) struct Spelling {
    /// What starts a comment.
    pub(crate) comment: &'static str,
    pub(crate) keywords: &'static [&'static str],
    /// The words no name is written as, beside `ast::RESERVED`.
    pub(crate) reserved: &'static [&'static str],
    /// What the other syntax writes and this one refuses, and what to write in its place.
    pub(crate) refused: &'static [(&'static str, &'static str)],
    pub(crate) indent: &'static str,
    /// Whether a `}` ends a block, else the indentation: a block with no statement holds a `pass`.
    pub(crate) braces: bool,
    /// What opens the block of a graph, and that of a call with a body.
    pub(crate) opens: &'static str,
    pub(crate) body_opens: &'static str,
    /// Whether a graph's description is a `"""` docstring, else a string.
    pub(crate) docstrings: bool,
    /// False, then true.
    pub(crate) booleans: [&'static str; 2],
    /// What comes before the digits of a color, and before the name of one.
    pub(crate) hex_color: &'static str,
    pub(crate) named_color: &'static str,
    pub(crate) pipe: &'static str,
    /// The operator as strong as the pipe to who reads it: what binds looser takes parentheses
    /// before a pipe. Python binds `>>` tighter than a comparison, `not`, `and` and `or`: `.bny`
    /// writes `(a < b) >> f()`, so that none reads it the other way.
    pub(crate) pipe_as: &'static str,
    /// The two operators of a ternary.
    pub(crate) ternary: [(TokenKind, &'static str); 2],
    /// Whether the value comes first in a ternary, then the condition.
    pub(crate) value_first: bool,
}

static BN: Spelling = Spelling {
    comment: "//",
    keywords: &[
        "graph", "return", "true", "false", "and", "or", "xor", "not",
    ],
    reserved: &[],
    refused: &[],
    indent: "  ",
    braces: true,
    opens: " {",
    body_opens: " -> {",
    docstrings: false,
    booleans: ["false", "true"],
    hex_color: "#",
    named_color: "#",
    pipe: "|>",
    pipe_as: "|>",
    ternary: [
        (TokenKind::Punct(Punct::Question), "?"),
        (TokenKind::Punct(Punct::Colon), ":"),
    ],
    value_first: false,
};

static BNY: Spelling = Spelling {
    comment: "#",
    keywords: &[
        "graph", "return", "True", "False", "and", "or", "xor", "not", "if", "else", "pass",
    ],
    reserved: &["True", "False", "if", "else", "pass"],
    refused: &[
        ("true", "write True"),
        ("false", "write False"),
        ("|>", "write >> for the pipe"),
        ("?", "write a if condition else b"),
        ("//", "write # for a comment"),
    ],
    indent: "    ",
    braces: false,
    opens: ":",
    body_opens: ":",
    docstrings: true,
    booleans: ["False", "True"],
    hex_color: "0x",
    named_color: "",
    pipe: ">>",
    pipe_as: "+",
    ternary: [(TokenKind::Keyword, "if"), (TokenKind::Keyword, "else")],
    value_first: true,
};
