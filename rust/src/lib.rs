/// The version of the crate, as Cargo.toml says it
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The latest edition: that of a text that names none.
pub const EDITION: &str = header::EDITIONS[header::EDITIONS.len() - 1];

pub mod ast;
mod bny;
mod colors;
pub mod errors;
pub mod format;
pub mod header;
mod identifiers;
pub mod lexer;
pub mod parser;
mod places;
pub mod syntax;
pub mod tokens;
mod turn;

pub use ast::File;
pub use errors::{BnError, Diagnostic};
pub use format::{format_file, format_source};
pub use header::{header, read_head, Header, Written, EDITIONS};
pub use identifiers::UNICODE_VERSION;
pub use lexer::tokenize;
pub use parser::{parse, MAX_HEIGHT, MAX_NESTING, MAX_SOURCE_BYTES, ZONE_NAMES};
pub use syntax::{ReadOptions, Refuse, Syntax};
pub use tokens::{Punct, Token, TokenKind};
