use serde::{Deserialize, Serialize};

pub const KEYWORDS: &[&str] = &[
    "graph", "return", "true", "false", "and", "or", "xor", "not",
];

/// The numbers written as words: floats no digits write.
pub const WORD_NUMBERS: &[&str] = &["inf", "nan"];

/// Declares [`Punct`] from each mark and its text, which is also how it serializes.
macro_rules! puncts {
    ($($variant:ident => $text:literal,)*) => {
        /// A mark of punctuation or an operator.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Punct {
            $(#[serde(rename = $text)] $variant,)*
        }

        impl Punct {
            /// Every mark, one that starts another before it: the order the lexer tries them in.
            pub const ALL: &'static [Punct] = &[$(Punct::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Punct::$variant => $text,)*
                }
            }
        }
    };
}

puncts! {
    DoubleColon => "::",
    Pipe => "|>",
    Bar => "|",
    Arrow => "->",
    Le => "<=",
    Ge => ">=",
    EqEq => "==",
    Ne => "!=",
    Lt => "<",
    Gt => ">",
    LParen => "(",
    RParen => ")",
    LBracket => "[",
    RBracket => "]",
    LBrace => "{",
    RBrace => "}",
    Comma => ",",
    Colon => ":",
    DotDot => "..",
    Dot => ".",
    Assign => "=",
    Plus => "+",
    Minus => "-",
    Star => "*",
    Slash => "/",
    DotOp => "⋅",
    MiddleDot => "·",
    Times => "×",
    At => "@",
    Question => "?",
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenKind {
    Ident,
    Keyword,
    Number,
    String,
    OpenString,
    Color,
    Comment,
    Punct(Punct),
    /// The end of a line of a .bny text: its blocks are read from these, and no tokenizer of the
    /// public interface gives one.
    Newline,
    /// A .bny docstring, its text its value, before it is read as a string.
    Docstring,
    /// The end of a block of a .bny text, which writes no brace there: it closes what a `}` closes.
    BlockEnd,
    Eof,
}

impl From<Punct> for TokenKind {
    fn from(punct: Punct) -> Self {
        TokenKind::Punct(punct)
    }
}

impl TokenKind {
    /// What the kind is called, a mark by its own text.
    pub fn name(self) -> &'static str {
        match self {
            TokenKind::Ident => "IDENT",
            TokenKind::Keyword => "KEYWORD",
            TokenKind::Number => "NUMBER",
            TokenKind::String => "STRING",
            TokenKind::OpenString => "OPEN_STRING",
            TokenKind::Color => "COLOR",
            TokenKind::Comment => "COMMENT",
            TokenKind::Punct(p) => p.as_str(),
            TokenKind::Newline => "NEWLINE",
            TokenKind::Docstring => "DOCSTRING",
            TokenKind::BlockEnd => "BLOCK_END",
            TokenKind::Eof => "EOF",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub kind: TokenKind,
    /// Of a string, its value: the escapes read.
    pub text: String,
    pub line: usize,
    pub col: usize,
    /// The characters of the source it takes: a string's quotes and escapes too.
    pub width: usize,
}

impl Token {
    pub fn new(
        kind: TokenKind,
        text: impl Into<String>,
        line: usize,
        col: usize,
        width: usize,
    ) -> Self {
        Self {
            kind,
            text: text.into(),
            line,
            col,
            width,
        }
    }

    /// A word the language keeps, never a name: a keyword, or `inf` and `nan`, which are numbers.
    pub fn is_reserved(&self) -> bool {
        match self.kind {
            TokenKind::Keyword => true,
            TokenKind::Number => WORD_NUMBERS.contains(&self.text.as_str()),
            _ => false,
        }
    }

    /// The token of a mark, its text the mark's.
    pub(crate) fn punct(punct: Punct, line: usize, col: usize, width: usize) -> Self {
        Self::new(punct.into(), punct.as_str(), line, col, width)
    }

    /// Whether the token is of `kind`: a [`TokenKind::BlockEnd`] is also the `}` it stands for.
    pub fn is(&self, kind: impl Into<TokenKind>) -> bool {
        match (self.kind, kind.into()) {
            (TokenKind::BlockEnd, TokenKind::Punct(Punct::RBrace)) => true,
            (own, asked) => own == asked,
        }
    }

    pub fn is_with_text(&self, kind: impl Into<TokenKind>, text: &str) -> bool {
        self.is(kind) && self.text == text
    }

    pub fn kind_str(&self) -> &str {
        self.kind.name()
    }

    pub fn describe(&self) -> String {
        match self.kind {
            TokenKind::Eof => "end of file".to_string(),
            // Of a .bny, which writes no brace: crate::bny
            TokenKind::BlockEnd => "the end of the block".to_string(),
            _ => format!("'{}'", self.text),
        }
    }
}
