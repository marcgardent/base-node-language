//! The two spellings of a Base Node text: `.bn`, and `.bny`, its Pythonic layout
//! (docs/proposals/bny.md). Both read to the same tree and print from it.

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
        match self {
            Syntax::Bn => "//",
            Syntax::Bny => "#",
        }
    }
}
