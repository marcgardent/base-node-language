use std::collections::HashSet;

use crate::ast::*;
use crate::colors::is_css_name;
use crate::errors::{BnError, LIMIT, SYNTAX};
use crate::lexer::lex;
use crate::syntax::{ReadOptions, Syntax};
use crate::tokens::{Punct, Token, TokenKind, WORD_NUMBERS};
use crate::turn::Ternaries;

// What a reader accepts, the same in every implementation (spec/reference.md, "Limits"): a .bn text
// may come from anyone, and reading it must end with a tree or an error, never a crash or a hang.

/// The largest source read, in bytes of UTF-8.
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;
/// Brackets, blocks and prefix operators open at once.
///
/// Each one costs the parser its whole descent through the precedences, about 12 kB of stack
/// in a release build: 32 of them stay under 400 kB, where a wasm32 module has 1 MiB in all.
/// The deepest text of the third-party corpora opens 13.
pub const MAX_NESTING: usize = 32;
/// Height of an expression: operators, calls and `.socket`s one inside another.
pub const MAX_HEIGHT: usize = 256;

/// The names each zone gives its body, beside its items: they hold a value there, so
/// `iteration < n` compares (spec/reference.md, 6). The same whatever the version of the host
/// and the settings.
pub const ZONE_NAMES: [(&str, &[&str]); 3] = [
    ("repeat", &["iteration"]),
    ("simulate", &["delta_time"]),
    ("foreach", &["index", "element"]),
];

/// The contextual words that declare a type at the top of a file, followed by its name: each stays
/// a name anywhere else (spec/reference.md, 3.5).
const TYPE_WORDS: [&str; 2] = ["record", "enum"];

/// The words of a node's look after `@`, `@ hide mute`: no annotation takes their name.
const LOOK_FLAGS: [&str; 2] = ["hide", "mute"];

const LOOK_ONCE: &str = "a look is written once: @ … or @look …";

/// What owns the annotations being read: a statement takes a look, a call with a body and a
/// frame's `}` take none.
#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Statement,
    Body,
    Frame,
}

/// What `@frame` says: a frame's title, its color, whether it continues an earlier one.
#[derive(Default)]
struct FrameLook {
    title: Option<String>,
    color: Option<String>,
    continues: bool,
}

/// A statement's look, its `@frame`, and the annotations of a host.
type Annotated = (Option<Look>, Option<FrameLook>, Vec<Annotation>);
/// What the word after `match` may not be, for `match` to open a choice: an operator or a word that
/// goes on with a value named match (`match dot n`, `match in 0.0..1.0`).
const NOT_A_SUBJECT: [&str; 5] = ["dot", "cross", "in", "as", "with"];

/// The syntax tree of a text: a .bn and a .bny read to the same tree.
pub fn parse(source: &str, filename: &str, options: ReadOptions) -> Result<File, BnError> {
    Ok(read(source, filename, options)?.0)
}

/// The syntax tree of a text, the tokens the parser read and the ternaries among them.
pub(crate) fn read(
    source: &str,
    filename: &str,
    options: ReadOptions,
) -> Result<(File, Vec<Token>, Ternaries), BnError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(BnError::new(
            filename,
            1,
            1,
            LIMIT,
            format!(
                "source too large: at most {} MiB",
                MAX_SOURCE_BYTES / (1024 * 1024)
            ),
        ));
    }
    // The edition says which language the text is written in: one this reader does not know is
    // not read
    if let Some(d) = crate::header::edition_error(source, filename, options) {
        return Err(BnError::from_diagnostics(vec![d]));
    }
    let mut tokens = lex(source, filename, true, options.syntax)?;
    if options.syntax == Syntax::Bny {
        tokens = crate::bny::blocks(&tokens, filename)?;
    }
    let spelling = options.syntax.spelling();
    let mut parser = Parser::new(&tokens, filename);
    parser.docstrings = spelling.docstrings;
    parser.value_first = spelling.value_first;
    let file = parser.parse_file()?;
    let ternaries = parser.ternaries;
    Ok((file, tokens, ternaries))
}

/// The syntax tree of the tokens of a text in `syntax` whose ternaries are written as in the other
/// (crate::turn).
pub(crate) fn parse_turned(
    tokens: &[Token],
    filename: &str,
    syntax: Syntax,
) -> Result<File, BnError> {
    let spelling = syntax.spelling();
    let mut parser = Parser::new(tokens, filename);
    parser.docstrings = spelling.docstrings;
    parser.value_first = !spelling.value_first;
    parser.parse_file()
}

pub struct Parser<'a> {
    tokens: &'a [Token],
    filename: &'a str,
    i: usize,
    /// Brackets and blocks open around the current token
    nest: usize,
    /// Of the expression just read: 1 for a name, one more for each node above it
    height: usize,
    /// The names that hold a value where the parser is: the graph's inputs, what the statements
    /// before bound, the items of the bodies around. Such a name is never a template: `a < b`
    values: HashSet<String>,
    /// A graph's description is a docstring
    docstrings: bool,
    /// Its ternary is `a if c else b`, as in a .bny, not `c ? a : b`
    value_first: bool,
    /// Those read so far
    ternaries: Ternaries,
}

impl<'a> Parser<'a> {
    pub fn new(tokens: &'a [Token], filename: &'a str) -> Self {
        Self {
            tokens,
            filename,
            i: 0,
            nest: 0,
            height: 0,
            values: HashSet::new(),
            docstrings: false,
            value_first: false,
            ternaries: Ternaries::new(),
        }
    }

    fn tok(&self) -> &Token {
        if self.i < self.tokens.len() {
            &self.tokens[self.i]
        } else {
            &self.tokens[self.tokens.len() - 1]
        }
    }

    fn peek(&self, offset: usize) -> &Token {
        let idx = (self.i + offset).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn at(&self, kind: impl Into<TokenKind>) -> bool {
        self.tok().is(kind)
    }

    fn at_text(&self, kind: TokenKind, text: &str) -> bool {
        self.tok().is_with_text(kind, text)
    }

    fn advance(&mut self) -> Token {
        let t = self.tok().clone();
        if self.i < self.tokens.len() {
            self.i += 1;
        }
        t
    }

    fn accept(&mut self, kind: impl Into<TokenKind>) -> Option<Token> {
        if self.at(kind) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn accept_text(&mut self, kind: TokenKind, text: &str) -> Option<Token> {
        if self.at_text(kind, text) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn expect(&mut self, kind: impl Into<TokenKind>, what: Option<&str>) -> Result<Token, BnError> {
        let kind = kind.into();
        if self.at(kind) {
            Ok(self.advance())
        } else {
            if kind == TokenKind::Ident {
                self.not_reserved(0)?;
            }
            let desc = what.unwrap_or(kind.name());
            Err(self.fail(
                format!("expected {}, found {}", desc, self.tok().describe()),
                None,
            ))
        }
    }

    fn expect_text(
        &mut self,
        kind: TokenKind,
        text: &str,
        what: Option<&str>,
    ) -> Result<Token, BnError> {
        if self.at_text(kind, text) {
            Ok(self.advance())
        } else {
            let desc = what.unwrap_or(text);
            Err(self.fail(
                format!("expected {}, found {}", desc, self.tok().describe()),
                None,
            ))
        }
    }

    /// Refuses a reserved word where a name is written: `inf = 1.0`, `f(true: x)`; the token
    /// `offset` ahead.
    /// After an item of a list: true when no comma follows, its closing token then consumed.
    fn ends_list(&mut self, close: Punct, what: Option<&str>) -> Result<bool, BnError> {
        if self.accept(Punct::Comma).is_some() {
            return Ok(false);
        }
        self.expect(close, what)?;
        Ok(true)
    }

    fn not_reserved(&self, offset: usize) -> Result<(), BnError> {
        let t = self.peek(offset);
        if t.is_reserved() {
            return Err(self.fail(
                format!("'{}' is a reserved word: choose another name", t.text),
                Some(t),
            ));
        }
        Ok(())
    }

    fn fail(&self, message: impl Into<String>, tok: Option<&Token>) -> BnError {
        let t = tok.unwrap_or_else(|| self.tok());
        BnError::new(self.filename, t.line, t.col, SYNTAX, message)
    }

    // Limits

    fn too_deep(&self, tok: &Token, limit: usize) -> BnError {
        BnError::new(
            self.filename,
            tok.line,
            tok.col,
            LIMIT,
            format!("nested too deeply: at most {} levels", limit),
        )
    }

    /// Inside one more bracket, block or prefix operator: what the parser recurses on.
    fn enter(&mut self) -> Result<(), BnError> {
        self.nest += 1;
        if self.nest > MAX_NESTING {
            return Err(self.too_deep(self.tok(), MAX_NESTING));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.nest -= 1;
    }

    /// The height of the expression just made: what those who walk the tree, or drop it, recurse on.
    fn tall(&mut self, height: usize, tok: &Token) -> Result<usize, BnError> {
        if height > MAX_HEIGHT {
            return Err(self.too_deep(tok, MAX_HEIGHT));
        }
        self.height = height;
        Ok(height)
    }

    /// The token at index `j`, the last one (EOF) past the end.
    fn token(&self, j: usize) -> &Token {
        &self.tokens[j.min(self.tokens.len() - 1)]
    }

    // Grammar

    pub fn parse_file(&mut self) -> Result<File, BnError> {
        let mut uses = Vec::new();
        while self.at_use() {
            uses.push(self.parse_use()?);
        }
        let mut graphs = Vec::new();
        let mut types = Vec::new();
        while !self.at(TokenKind::Eof) {
            if self.at_use() {
                return Err(self.fail(
                    "use declarations must appear at top of file before graphs",
                    None,
                ));
            }
            if self.at_type() {
                types.push(if self.tok().text == "record" {
                    TypeDecl::Record(self.record_type()?)
                } else {
                    TypeDecl::Enum(self.enum_type()?)
                });
            } else {
                graphs.push(self.parse_graph()?);
            }
        }
        if graphs.is_empty() && types.is_empty() {
            return Err(self.fail("empty file: no graphs found", None));
        }
        Ok(File {
            uses,
            graphs,
            types,
        })
    }

    /// `record Name` or `enum Name`: a type declared. `record graph g` is a graph of kind record.
    fn at_type(&self) -> bool {
        self.at(TokenKind::Ident)
            && TYPE_WORDS.contains(&self.tok().text.as_str())
            && self.peek(1).is(TokenKind::Ident)
    }

    /// The word and the name of a type, and the `(` after them: the name.
    fn type_name(&mut self, word: &str) -> Result<Token, BnError> {
        self.values.clear();
        self.advance();
        let name = self.expect(TokenKind::Ident, Some(&format!("{word} name")))?;
        let what = if word == "record" { "fields" } else { "cases" };
        self.expect(
            Punct::LParen,
            Some(&format!("'(' and the {what} after the {word}'s name")),
        )?;
        Ok(name)
    }

    /// `record Player(position: Vector, lives: Int = 3)`: its fields, written as a graph's inputs.
    fn record_type(&mut self) -> Result<RecordType, BnError> {
        let t = self.tok().clone();
        let name = self.type_name("record")?;
        let fields = flatten(&self.typed_list(Punct::RParen, false)?);
        if fields.is_empty() {
            return Err(self.fail(
                format!("a record has fields: record {}(value: Float)", name.text),
                Some(&name),
            ));
        }
        Ok(RecordType {
            name: name.text,
            fields,
            line: t.line,
            col: t.col,
            end: self.tokens[self.i - 1].line,
        })
    }

    /// `enum Mode(Idle, Walk)`, `enum Command(Spawn(at: Vector), Quit)`: its cases, each with its
    /// fields in parentheses when it has some.
    fn enum_type(&mut self) -> Result<EnumType, BnError> {
        let t = self.tok().clone();
        let name = self.type_name("enum")?;
        let mut cases = Vec::new();
        while self.accept(Punct::RParen).is_none() {
            let c = self.expect(TokenKind::Ident, Some("case name"))?;
            let mut fields = None;
            if self.accept(Punct::LParen).is_some() {
                let list = flatten(&self.typed_list(Punct::RParen, false)?);
                if list.is_empty() {
                    return Err(self.fail(
                        format!("a case with no fields writes no parentheses: {}", c.text),
                        Some(&c),
                    ));
                }
                fields = Some(list);
            }
            cases.push(EnumCase {
                name: c.text,
                fields,
                line: c.line,
                col: c.col,
            });
            if self.ends_list(Punct::RParen, None)? {
                break;
            }
        }
        if cases.is_empty() {
            return Err(self.fail(
                format!("an enum has cases: enum {}(A, B)", name.text),
                Some(&name),
            ));
        }
        Ok(EnumType {
            name: name.text,
            cases,
            line: t.line,
            col: t.col,
            end: self.tokens[self.i - 1].line,
        })
    }

    fn at_use(&self) -> bool {
        self.at_text(TokenKind::Ident, "use") && self.peek(1).is(TokenKind::Ident)
    }

    fn parse_use(&mut self) -> Result<Use, BnError> {
        let t = self.advance();
        let name_tok = self.advance();
        let mut alias = None;
        if self.accept_text(TokenKind::Ident, "as").is_some() {
            let a = self.expect(TokenKind::Ident, Some("module alias"))?;
            alias = Some(a.text);
        }
        let mut names = None;
        if self.accept(Punct::LParen).is_some() {
            let mut list = Vec::new();
            while self.accept(Punct::RParen).is_none() {
                let g = self.expect(TokenKind::Ident, Some("graph name"))?;
                list.push(g.text);
                if self.ends_list(Punct::RParen, None)? {
                    break;
                }
            }
            if list.is_empty() {
                return Err(self.fail(
                    format!(
                        "empty list: write 'use {}' to import the entire module",
                        name_tok.text
                    ),
                    Some(&t),
                ));
            }
            names = Some(list);
        }
        let mut source = None;
        if self.accept_text(TokenKind::Ident, "from").is_some() {
            let s = self.expect(TokenKind::String, Some("quoted source"))?;
            source = Some(s.text);
        }
        Ok(Use {
            name: name_tok.text,
            alias,
            names,
            source,
            line: t.line,
            col: t.col,
        })
    }

    fn parse_graph(&mut self) -> Result<Graph, BnError> {
        // A header holds no value: those of the graph before stay there
        self.values.clear();
        let kind = self.expect(TokenKind::Ident, Some("tree kind"))?;
        let settings = if self.accept(Punct::LParen).is_some() {
            self.args(true)?
        } else {
            Vec::new()
        };
        self.expect_text(TokenKind::Keyword, "graph", None)?;
        let name_tok = if let Some(s) = self.accept(TokenKind::String) {
            s
        } else {
            self.expect(TokenKind::Ident, Some("graph name"))?
        };
        let type_params = if self.accept(Punct::Lt).is_some() {
            self.type_params()?
        } else {
            Vec::new()
        };
        self.expect(Punct::LParen, None)?;
        let param_tree = self.typed_list(Punct::RParen, true)?;
        self.expect(Punct::Arrow, None)?;
        let (output_tree, single) = self.output_tree(true)?;
        let params = flatten(&param_tree);
        let outputs = flatten(&output_tree);
        self.values = params.iter().map(Param::key).collect();
        self.expect(Punct::LBrace, None)?;
        let (description, body, end) = self.graph_body()?;
        Ok(Graph {
            kind: kind.text,
            name: name_tok.text,
            params,
            outputs,
            single_output: single,
            body,
            line: kind.line,
            col: kind.col,
            end: end.line,
            description: description.as_ref().map(|d| d.text.clone()),
            description_line: description.map_or(0, |d| d.line),
            settings,
            param_tree: with_panels(param_tree),
            output_tree: with_panels(output_tree),
            type_params,
        })
    }

    /// After a graph's `{`: its description, its statements and its `}`.
    ///
    /// A string first, then a block that `@frame` follows, is the description and a frame: the
    /// frame's title is in its `@frame`, so the string is not.
    fn graph_body(&mut self) -> Result<(Option<Token>, Vec<Stmt>, Token), BnError> {
        let description =
            if self.at_description() || self.before_framed_block() || self.at_docstring() {
                Some(self.advance())
            } else {
                None
            };
        let mut body = Vec::new();
        while !self.at(Punct::RBrace) {
            if self.at(TokenKind::Eof) {
                return Err(self.fail("expected '}' before end of file", None));
            }
            if self.at_description() {
                return Err(self.fail(
                    "graph description must be the first statement in graph body",
                    None,
                ));
            }
            body.push(self.statement()?);
        }
        Ok((description, body, self.advance()))
    }

    /// `T: Float | Vector, U: Int | Float>` after `<`, which is consumed: a template's types.
    fn type_params(&mut self) -> Result<Vec<TypeParam>, BnError> {
        let mut out = Vec::new();
        loop {
            let t = self.expect(TokenKind::Ident, Some("type parameter name, such as T"))?;
            if self.accept(Punct::Colon).is_none() {
                return Err(self.fail(
                    format!(
                        "a type parameter lists its types: <{}: Float | Vector>",
                        t.text
                    ),
                    None,
                ));
            }
            let mut types = vec![self.expect(TokenKind::Ident, Some("type"))?.text];
            while self.accept(Punct::Bar).is_some() {
                types.push(self.expect(TokenKind::Ident, Some("type after '|'"))?.text);
            }
            out.push(TypeParam {
                name: t.text,
                types,
                line: t.line,
                col: t.col,
            });
            if self.ends_list(Punct::Gt, Some("'>' after the type parameters"))? {
                return Ok(out);
            }
        }
    }

    /// `<Vector>(` or `<Float, Color>[` after a call's name: the types of a template.
    ///
    /// A name that holds a value is no template: `max(a < b, c > (d))` compares.
    fn at_type_args(&self, name: &str) -> bool {
        if self.values.contains(name) || !self.at(Punct::Lt) || !self.peek(1).is(TokenKind::Ident) {
            return false;
        }
        let mut i = 2;
        while self.peek(i).is(Punct::Comma) {
            if !self.peek(i + 1).is(TokenKind::Ident) {
                return false;
            }
            i += 2;
        }
        self.peek(i).is(Punct::Gt)
            && (self.peek(i + 1).is(Punct::LParen) || self.peek(i + 1).is(Punct::LBracket))
    }

    /// The docstring of a .bny: a string alone on its line, where a frame's title has its color
    /// or its block after it on the same line.
    fn at_docstring(&self) -> bool {
        self.docstrings && self.at(TokenKind::String) && self.peek(1).line > self.tok().line
    }

    /// A string, then `{ … } @frame` ahead.
    fn before_framed_block(&self) -> bool {
        if !(self.at(TokenKind::String) && self.peek(1).is(Punct::LBrace)) {
            return false;
        }
        let mut depth = 0usize;
        for j in self.i + 1..self.tokens.len() {
            if self.tokens[j].is(Punct::LBrace) {
                depth += 1;
            } else if self.tokens[j].is(Punct::RBrace) {
                depth -= 1;
                if depth == 0 {
                    let (at, name) = (self.token(j + 1), self.token(j + 2));
                    return at.is(Punct::At)
                        && name.is_with_text(TokenKind::Ident, "frame")
                        && name.line == at.line;
                }
            }
        }
        false
    }

    fn at_description(&self) -> bool {
        self.at(TokenKind::String)
            && !self.peek(1).is(Punct::LBrace)
            && !self.peek(1).is(TokenKind::Color)
            && !self.peek(1).is(Punct::DotDot)
    }

    fn typed_list(&mut self, close: Punct, header: bool) -> Result<Vec<ParamTreeItem>, BnError> {
        let mut items = Vec::new();
        while self.accept(close).is_none() {
            if self.at(TokenKind::String)
                && (self.peek(1).is(Punct::LBrace) || self.peek(1).is(Punct::LParen))
            {
                if !header {
                    return Err(self.fail(
                        "panels are only allowed in the header of a named graph",
                        None,
                    ));
                }
                items.push(ParamTreeItem::Panel(self.panel()?));
            } else {
                items.push(ParamTreeItem::Param(self.param(header)?));
            }
            if self.ends_list(close, None)? {
                break;
            }
        }
        Ok(items)
    }

    /// `name as key: Type(options) = default in lo..hi`, all but `name: Type` optional.
    fn param(&mut self, header: bool) -> Result<Param, BnError> {
        let name = match self.accept(TokenKind::String) {
            Some(s) => s,
            None => self.expect(TokenKind::Ident, Some("name"))?,
        };
        let alias = self.param_alias(header)?;
        self.expect(Punct::Colon, None)?;
        let t = self.expect(TokenKind::Ident, Some("type"))?;
        let options = if self.accept(Punct::LParen).is_some() {
            self.args(true)?
        } else {
            Vec::new()
        };
        let default = if self.accept(Punct::Assign).is_some() {
            Some(self.unary()?)
        } else {
            None
        };
        let range = if self.at_text(TokenKind::Ident, "in") && !self.peek(1).is(Punct::Colon) {
            self.advance();
            Some(self.param_range()?)
        } else {
            None
        };
        Ok(Param {
            name: name.text,
            type_name: t.text,
            line: name.line,
            col: name.col,
            default,
            range,
            options,
            alias,
        })
    }

    /// The key after `as`, or none.
    fn param_alias(&mut self, header: bool) -> Result<Option<String>, BnError> {
        if self.at_text(TokenKind::Ident, "as") {
            self.not_reserved(1)?;
        }
        if !(self.at_text(TokenKind::Ident, "as") && self.peek(1).is(TokenKind::Ident)) {
            return Ok(None);
        }
        if !header {
            return Err(self.fail("'as' is only allowed in the header of a named graph", None));
        }
        self.advance();
        Ok(Some(self.advance().text))
    }

    /// `lo..hi` after `in`: either side may be left open, `0.0..`, `..1.0`.
    fn param_range(&mut self) -> Result<(Option<Expr>, Option<Expr>), BnError> {
        let lo = if self.at(Punct::DotDot) {
            None
        } else {
            Some(self.unary()?)
        };
        self.expect(Punct::DotDot, Some("'..' between min and max"))?;
        let hi = if self.tok().is(TokenKind::Number) || self.tok().is(Punct::Minus) {
            Some(self.unary()?)
        } else {
            None
        };
        if lo.is_none() && hi.is_none() {
            return Err(self.fail("empty bounds: specify at least min or max", None));
        }
        Ok((lo, hi))
    }

    fn panel(&mut self) -> Result<Panel, BnError> {
        let t = self.advance();
        let options = if self.accept(Punct::LParen).is_some() {
            self.args(true)?
        } else {
            Vec::new()
        };
        self.expect(Punct::LBrace, Some("'{' after panel name"))?;
        self.enter()?;
        let items = self.typed_list(Punct::RBrace, true)?;
        self.leave();
        let end = self.tokens[self.i - 1].line;
        Ok(Panel {
            name: t.text,
            items,
            line: t.line,
            col: t.col,
            options,
            end,
        })
    }

    fn statement(&mut self) -> Result<Stmt, BnError> {
        let t = self.tok().clone();
        if self.at_frame() {
            return Ok(Stmt::Frame(self.frame()?));
        }
        if self.accept_text(TokenKind::Keyword, "return").is_some() {
            return self.return_statement(&t);
        }
        if self.peek(1).is(Punct::Assign) {
            self.not_reserved(0)?;
        }
        if self.at(TokenKind::Ident) && self.peek(1).is(Punct::Assign) {
            return self.assign(t);
        }
        Err(self.fail(
            format!(
                "expected statement (name = ..., return, or frame \"title\" {{ ... }}), found {}",
                t.describe()
            ),
            Some(&t),
        ))
    }

    /// A frame starts: `{`, a color or `..`, after its title or not.
    fn at_frame(&self) -> bool {
        self.at(Punct::LBrace)
            || self.at(TokenKind::Color)
            || self.at(Punct::DotDot)
            || (self.at(TokenKind::String)
                && (self.peek(1).is(Punct::LBrace)
                    || self.peek(1).is(TokenKind::Color)
                    || self.peek(1).is(Punct::DotDot)))
    }

    /// After `return` at `t`: a record `(name: value, …)` or a value, then its look.
    fn return_statement(&mut self, t: &Token) -> Result<Stmt, BnError> {
        let record = self.at(Punct::LParen)
            && (self.peek(1).is(Punct::RParen)
                || ((self.peek(1).is(TokenKind::Ident) || self.peek(1).is(TokenKind::String))
                    && self.peek(2).is(Punct::Colon)));
        let value = if record {
            self.advance();
            ReturnValue::Record(Record {
                fields: self.args(true)?,
                line: t.line,
                col: t.col,
            })
        } else {
            ReturnValue::Expr(self.expr()?)
        };
        let r = Stmt::Return(Return {
            value,
            line: t.line,
            col: t.col,
            look: None,
            annotations: Vec::new(),
        });
        self.annotated(r, Owner::Statement)
    }

    /// `name = value` at `t`: a nameless graph, a call with a body or an expression.
    fn assign(&mut self, t: Token) -> Result<Stmt, BnError> {
        if t.text == "dot" || t.text == "cross" {
            return Err(self.fail(
                format!(
                    "'{0}' is reserved for {0} product: choose another name",
                    t.text
                ),
                Some(&t),
            ));
        }
        self.advance(); // IDENT
        self.advance(); // =
        let value = if self.at_text(TokenKind::Keyword, "graph") {
            AssignValue::NamelessGraph(self.nameless()?)
        } else if self.at_body_call() {
            AssignValue::BodyCall(self.body_call()?)
        } else {
            AssignValue::Expr(self.expr()?)
        };
        self.values.insert(t.text.clone());
        // What a body makes shows its look on the return of that body
        let owner = match value {
            AssignValue::Expr(_) => Owner::Statement,
            _ => Owner::Body,
        };
        let a = Stmt::Assign(Assign {
            name: t.text,
            value,
            line: t.line,
            col: t.col,
            look: None,
            annotations: Vec::new(),
        });
        self.annotated(a, owner)
    }

    /// A statement `s` given what follows it: its look, its annotations, and a frame around it
    /// when `@frame` follows.
    fn annotated(&mut self, mut s: Stmt, owner: Owner) -> Result<Stmt, BnError> {
        let (look, frame, others) = self.annotations(owner)?;
        let (line, col) = match &mut s {
            Stmt::Assign(a) => {
                a.look = look;
                a.annotations = others;
                (a.line, a.col)
            }
            Stmt::Return(r) => {
                r.look = look;
                r.annotations = others;
                (r.line, r.col)
            }
            Stmt::Frame(f) => (f.line, f.col),
        };
        let Some(frame) = frame else {
            return Ok(s);
        };
        Ok(Stmt::Frame(Frame {
            label: frame.title,
            color: frame.color,
            body: vec![s],
            line,
            col,
            end: self.token(self.i - 1).line,
            continued: frame.continues,
            annotations: Vec::new(),
        }))
    }

    /// `@ …` and `@name …` after a statement or a frame's `}`: its look, its `@frame`, the others.
    /// After a body or a frame, an `@` that is no `@name` is left: the next statement refuses it.
    fn annotations(&mut self, owner: Owner) -> Result<Annotated, BnError> {
        let (mut look, mut frame, mut others) = (None, None, Vec::new());
        while self.at(Punct::At) {
            let name = self.peek(1).clone();
            if !(name.is(TokenKind::Ident)
                && !LOOK_FLAGS.contains(&name.text.as_str())
                && name.line == self.tok().line)
            {
                if owner != Owner::Statement {
                    break;
                }
                if look.is_some() {
                    return Err(self.fail(LOOK_ONCE, None));
                }
                look = self.look()?;
                continue;
            }
            let at = self.advance();
            self.advance();
            let entries = self.annotation_entries(&at)?;
            match name.text.as_str() {
                "look" => {
                    if owner == Owner::Frame {
                        return Err(self.fail(
                            "a frame's look is @frame: { … } @frame title: \"Title\"",
                            Some(&name),
                        ));
                    }
                    if owner == Owner::Body {
                        return Err(self.fail(
                            "a call with a body shows its look on the return of its body",
                            Some(&name),
                        ));
                    }
                    if look.is_some() {
                        return Err(self.fail(LOOK_ONCE, Some(&at)));
                    }
                    look = Some(self.core_look(&at, &entries)?);
                }
                "frame" => {
                    if frame.is_some() {
                        return Err(self.fail("@frame is written once", Some(&at)));
                    }
                    frame = Some(self.core_frame(&entries)?);
                }
                _ => others.push(Annotation {
                    name: name.text.clone(),
                    entries,
                    line: at.line,
                    col: at.col,
                }),
            }
        }
        Ok((look, frame, others))
    }

    /// The entries of `@name` at `at`: in parentheses, where they may spread over lines, or
    /// without, on the line of the `@`, up to its end or the next `@`.
    fn annotation_entries(&mut self, at: &Token) -> Result<Vec<Entry>, BnError> {
        let mut entries = Vec::new();
        if self.at(Punct::LParen) && self.tok().line == at.line {
            self.advance();
            self.enter()?;
            while self.accept(Punct::RParen).is_none() {
                let e = self.annotation_entry(&entries)?;
                entries.push(e);
                if self.ends_list(Punct::RParen, Some("',' or ')' after an entry"))? {
                    break;
                }
            }
            self.leave();
            return Ok(entries);
        }
        while self.at(TokenKind::Ident) && self.tok().line == at.line {
            let e = self.annotation_entry(&entries)?;
            entries.push(e);
            if self.accept(Punct::Comma).is_none() {
                break;
            }
            if !(self.at(TokenKind::Ident) && self.tok().line == at.line) {
                return Err(self.fail(
                    "an entry after ',', on the line of its @: or the entries in parentheses, @name(…)",
                    None,
                ));
            }
        }
        Ok(entries)
    }

    /// `name: value` or `name`, a flag.
    fn annotation_entry(&mut self, entries: &[Entry]) -> Result<Entry, BnError> {
        self.not_reserved(0)?;
        let t = self.expect(TokenKind::Ident, Some("an entry (name, or name: value)"))?;
        if entries.iter().any(|e| e.name == t.text) {
            return Err(self.fail(format!("'{}' given twice", t.text), Some(&t)));
        }
        let value = if self.accept(Punct::Colon).is_none() {
            None
        } else if self.at(TokenKind::Color) {
            Some(EntryValue::Color(self.advance().text))
        } else {
            // An entry holds no wire: a name there is a word, even one that holds a value
            let values = std::mem::take(&mut self.values);
            let value = self.setting_value();
            self.values = values;
            Some(EntryValue::Value(value?))
        };
        Ok(Entry {
            name: t.text,
            value,
            line: t.line,
            col: t.col,
        })
    }

    /// `@look label: "Height", color: teal, hide, mute`: the look `@ "Height" #teal hide mute`
    /// reads to.
    fn core_look(&self, at: &Token, entries: &[Entry]) -> Result<Look, BnError> {
        let mut look = Look {
            flags: Vec::new(),
            line: at.line,
            col: at.col,
            label: None,
            color: None,
        };
        for e in entries {
            match e.name.as_str() {
                "label" => look.label = Some(self.text_entry(e, "@look label: \"Height\"")?),
                "color" => look.color = Some(self.color_entry(e)?),
                "hide" | "mute" => {
                    if self.flag_entry(e)? {
                        look.flags.push(e.name.clone());
                    }
                }
                _ => {
                    return Err(self.fail_at(
                        e.line,
                        e.col,
                        format!("@look takes label, color, hide and mute: '{}'", e.name),
                    ))
                }
            }
        }
        if entries.is_empty() {
            return Err(self.fail("@look with nothing: label, color, hide or mute", Some(at)));
        }
        Ok(look)
    }

    /// `@frame title: "Noise", color: teal, continues`: what a frame's head says.
    fn core_frame(&self, entries: &[Entry]) -> Result<FrameLook, BnError> {
        let mut frame = FrameLook::default();
        for e in entries {
            match e.name.as_str() {
                "title" => frame.title = Some(self.text_entry(e, "@frame title: \"Title\"")?),
                "color" => frame.color = Some(self.color_entry(e)?),
                "continues" => frame.continues = self.flag_entry(e)?,
                _ => {
                    return Err(self.fail_at(
                        e.line,
                        e.col,
                        format!("@frame takes title, color and continues: '{}'", e.name),
                    ))
                }
            }
        }
        if frame.continues && frame.color.is_some() {
            let e = entries.iter().find(|e| e.name == "color").expect("a color");
            return Err(self.fail_at(
                e.line,
                e.col,
                "a continued frame keeps its color: write @frame title: \"Title\", continues",
            ));
        }
        Ok(frame)
    }

    fn text_entry(&self, e: &Entry, example: &str) -> Result<String, BnError> {
        match &e.value {
            Some(EntryValue::Value(Expr::String(s))) => Ok(s.value.clone()),
            _ => Err(self.fail_at(
                e.line,
                e.col,
                format!("{} is a string: {}", e.name, example),
            )),
        }
    }

    /// `color: teal` or `color: #e07030`: the color's text with its `#`, as `#teal` reads.
    fn color_entry(&self, e: &Entry) -> Result<String, BnError> {
        match &e.value {
            Some(EntryValue::Color(c)) => Ok(c.clone()),
            Some(EntryValue::Value(Expr::Ref(r))) => {
                if !is_css_name(&r.name) {
                    return Err(self.fail_at(
                        r.line,
                        r.col,
                        format!(
                            "'{}' is no color: a CSS name, such as teal, or #e07030",
                            r.name
                        ),
                    ));
                }
                Ok(format!("#{}", r.name))
            }
            _ => Err(self.fail_at(e.line, e.col, "color is a CSS name or #e07030: color: teal")),
        }
    }

    /// `hide`, or `hide: true` / `hide: false`.
    fn flag_entry(&self, e: &Entry) -> Result<bool, BnError> {
        match &e.value {
            None => Ok(true),
            Some(EntryValue::Value(Expr::Bool(b))) => Ok(b.value),
            _ => Err(self.fail_at(
                e.line,
                e.col,
                format!("{0} is a flag: {0}, or {0}: true", e.name),
            )),
        }
    }

    fn fail_at(&self, line: usize, col: usize, message: impl Into<String>) -> BnError {
        BnError::new(self.filename, line, col, SYNTAX, message)
    }

    fn look(&mut self) -> Result<Option<Look>, BnError> {
        let at = match self.accept(Punct::At) {
            Some(tok) => tok,
            None => return Ok(None),
        };
        let label = if self.at(TokenKind::String) && self.tok().line == at.line {
            Some(self.advance().text)
        } else {
            None
        };
        let color = if self.at(TokenKind::Color) && self.tok().line == at.line {
            Some(self.advance().text)
        } else {
            None
        };
        let mut flags = Vec::new();
        while self.at(TokenKind::Ident)
            && (self.tok().text == "hide" || self.tok().text == "mute")
            && self.tok().line == at.line
        {
            let f = self.advance().text;
            if flags.contains(&f) {
                return Err(self.fail(format!("duplicate flag '{}'", f), None));
            }
            flags.push(f);
        }
        if label.is_none() && color.is_none() && flags.is_empty() {
            return Err(self.fail(
                "after '@' on the same line: a \"label\", #color, hide, or mute",
                Some(&at),
            ));
        }
        Ok(Some(Look {
            flags,
            line: at.line,
            col: at.col,
            label,
            color,
        }))
    }

    fn frame(&mut self) -> Result<Frame, BnError> {
        let t = self.tok().clone();
        let label = if self.at(TokenKind::String) {
            Some(self.advance().text)
        } else {
            None
        };
        let continued = self.accept(Punct::DotDot).is_some();
        let color = if continued {
            None
        } else if self.at(TokenKind::Color) {
            Some(self.advance().text)
        } else {
            None
        };
        if continued && self.at(TokenKind::Color) {
            return Err(self.fail(
                "continued frame retains its color: write only \"title\" .. {",
                None,
            ));
        }
        self.expect(Punct::LBrace, None)?;
        let (body, end) = self.block(None)?;
        let at = self.tok().clone();
        let (_look, frame, annotations) = self.annotations(Owner::Frame)?;
        let mut f = Frame {
            label,
            color,
            body,
            line: t.line,
            col: t.col,
            end: end.line,
            continued,
            annotations,
        };
        if let Some(frame) = frame {
            if f.label.is_some() || f.color.is_some() || f.continued {
                return Err(self.fail(
                    "a frame's title and color are written once: before its '{' or in @frame after its '}'",
                    Some(&at),
                ));
            }
            f.label = frame.title;
            f.color = frame.color;
            f.continued = frame.continues;
        }
        Ok(f)
    }

    /// `name(…) -> {` or `name[…](…) -> {`, the name qualified or not: a call that takes a body.
    /// The arrow tells it from `x = f(a)` followed by a frame with no title.
    fn at_body_call(&self) -> bool {
        if !self.at(TokenKind::Ident) {
            return false;
        }
        let mut i = self.i + 1;
        while self.token(i).is(Punct::DoubleColon)
            && (self.token(i + 1).is(TokenKind::Ident) || self.token(i + 1).is(TokenKind::String))
        {
            i += 2;
        }
        if self.token(i).is(Punct::LBracket) {
            match self.matching(i, Punct::LBracket, Punct::RBracket) {
                Some(j) => i = j + 1,
                None => return false,
            }
        }
        if !self.token(i).is(Punct::LParen) {
            return false;
        }
        match self.matching(i, Punct::LParen, Punct::RParen) {
            Some(j) => self.token(j + 1).is(Punct::Arrow) && self.token(j + 2).is(Punct::LBrace),
            None => false,
        }
    }

    fn body_call(&mut self) -> Result<BodyCall, BnError> {
        let t = self.advance();
        let mut name = t.text.clone();
        while self.accept(Punct::DoubleColon).is_some() {
            name = format!("{}::{}", name, self.advance().text);
        }
        let settings = if self.at(Punct::LBracket) {
            self.settings()?
        } else {
            Vec::new()
        };
        self.advance(); // "("
        let args = self.args(false)?;
        self.advance(); // "->"
        self.advance(); // "{"

        // Its body sees the names around, its items by their keys and the names its zone gives it:
        // `r = repeat(n, v: 0.0) -> {` sees `v` and `iteration`
        let mut items: HashSet<String> = args
            .iter()
            .filter_map(|a| a.alias.clone().or_else(|| a.name.as_deref().map(key)))
            .collect();
        for (zone, names) in ZONE_NAMES {
            if zone == name {
                items.extend(names.iter().map(|n| n.to_string()));
            }
        }
        let (body, end) = self.block(Some(items))?;
        Ok(BodyCall {
            name,
            args,
            body,
            line: t.line,
            col: t.col,
            end: end.line,
            settings,
        })
    }

    /// With `names`, the body of a call or of a nameless graph: it sees the names around and
    /// those, and its own stay inside. A frame's names are those of the block it is in.
    fn block(&mut self, names: Option<HashSet<String>>) -> Result<(Vec<Stmt>, Token), BnError> {
        self.enter()?;
        let outer = names.map(|n| {
            let outer = self.values.clone();
            self.values.extend(n);
            outer
        });
        let mut body = Vec::new();
        while !self.at(Punct::RBrace) {
            if self.at(TokenKind::Eof) {
                return Err(self.fail("expected '}' before end of file", None));
            }
            body.push(self.statement()?);
        }
        if let Some(outer) = outer {
            self.values = outer;
        }
        self.leave();
        let end = self.advance();
        Ok((body, end))
    }

    /// Index of the `close` closing the `open` at token i, or None.
    fn matching(&self, i: usize, open: Punct, close: Punct) -> Option<usize> {
        let mut depth = 0;
        for (j, token) in self.tokens.iter().enumerate().skip(i) {
            if token.is(open) {
                depth += 1;
            } else if token.is(close) {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            } else if token.is(TokenKind::Eof) {
                return None;
            }
        }
        None
    }

    /// `graph(x: Float, …) -> Float { … }`: `graph` followed by `(` has no name.
    fn nameless(&mut self) -> Result<NamelessGraph, BnError> {
        let t = self.advance();
        self.expect(
            Punct::LParen,
            Some("'(' after graph: a graph with no name is written graph(x: Float) -> Float { … }"),
        )?;
        let params = flatten(&self.typed_list(Punct::RParen, false)?);
        self.expect(Punct::Arrow, None)?;
        let (outputs, single) = self.outputs()?;
        self.expect(Punct::LBrace, Some("'{' after graph(…) -> …"))?;
        let items = params.iter().map(Param::key).collect();
        let (body, end) = self.block(Some(items))?;
        Ok(NamelessGraph {
            params,
            outputs,
            single_output: single,
            body,
            line: t.line,
            col: t.col,
            end: end.line,
        })
    }

    /// After `->`: `(name: Type, …)`, or one Type named as itself.
    fn outputs(&mut self) -> Result<(Vec<Param>, bool), BnError> {
        let (tree, single) = self.output_tree(false)?;
        Ok((flatten(&tree), single))
    }

    /// The same, its panels kept (`header`: those of a graph's header); whether it is one Type.
    fn output_tree(&mut self, header: bool) -> Result<(Vec<ParamTreeItem>, bool), BnError> {
        if self.accept(Punct::LParen).is_some() {
            return Ok((self.typed_list(Punct::RParen, header)?, false));
        }
        let t = self.expect(TokenKind::Ident, Some("return type"))?;
        let output = Param {
            name: t.text.clone(),
            type_name: t.text,
            line: t.line,
            col: t.col,
            default: None,
            range: None,
            options: Vec::new(),
            alias: None,
        };
        Ok((vec![ParamTreeItem::Param(output)], true))
    }

    /// A pipe, or `cond ? then : orelse`, which binds loosest: its branches are whole
    /// expressions, the last one a ternary again without parentheses (`a ? x : b ? y : z`).
    ///
    /// In .bny, `a if c else b`: the value first, then the condition, a pipe, then the other
    /// value, a ternary again without parentheses (`x if a else y if b else z`).
    pub fn expr(&mut self) -> Result<Expr, BnError> {
        if self.value_first {
            return self.python_ternary();
        }
        let start = self.i;
        let cond = self.piped()?;
        if !self.at(Punct::Question) {
            return Ok(cond);
        }
        let mut height = self.height;
        let at = self.i;
        self.advance();
        self.enter()?;
        let then = self.expr()?;
        height = height.max(self.height);
        self.expect(
            Punct::Colon,
            Some("':' and the value when the condition is false, cond ? a : b"),
        )?;
        self.orelse(cond, then, (start, at), height)
    }

    fn python_ternary(&mut self) -> Result<Expr, BnError> {
        let start = self.i;
        let then = self.piped()?;
        if !self.at_text(TokenKind::Keyword, "if") {
            return Ok(then);
        }
        let mut height = self.height;
        let at = self.i;
        self.advance();
        self.enter()?;
        let cond = self.piped()?;
        height = height.max(self.height);
        self.expect_text(
            TokenKind::Keyword,
            "else",
            Some("else and the value when the condition is false, a if c else b"),
        )?;
        self.orelse(cond, then, (start, at), height)
    }

    /// After `:` or `else`: the value when the condition is false, which ends the conditional whose
    /// first token is `start` and first operator `at`, entered, `height` the tallest of its other
    /// parts.
    fn orelse(
        &mut self,
        cond: Expr,
        then: Expr,
        (start, at): (usize, usize),
        height: usize,
    ) -> Result<Expr, BnError> {
        let tokens = self.tokens;
        let (op, other) = (&tokens[at], self.i - 1);
        let orelse = self.expr()?;
        self.ternaries.insert(start, (at, other, self.i));
        self.leave();
        self.tall(height.max(self.height) + 1, op)?;
        Ok(Expr::Cond(Cond {
            cond: Box::new(cond),
            then: Box::new(then),
            orelse: Box::new(orelse),
            line: op.line,
            col: op.col,
        }))
    }

    /// Pipes and `with`s, one strength, left to right: `p with (a: 1) |> f()` pipes the copy.
    fn piped(&mut self) -> Result<Expr, BnError> {
        let mut left = self.disjunction()?;
        let mut height = self.height;
        while self.at(Punct::Pipe) || self.at_with() {
            let op = self.advance();
            if op.is(TokenKind::Ident) {
                left = self.with_fields(left, &op)?;
                height = self.tall(height.max(self.height) + 1, &op)?;
                continue;
            }
            let rhs = self.postfix()?;
            height = self.tall(height.max(self.height) + 1, &op)?;
            let call = match &rhs {
                Expr::Member(m) => m.target.as_ref(),
                _ => &rhs,
            };
            if !matches!(call, Expr::Call(_)) {
                return Err(self.fail("expected node call after |>", Some(&op)));
            }
            left = Expr::Pipe(Pipe {
                left: Box::new(left),
                call: Box::new(rhs),
                line: op.line,
                col: op.col,
            });
        }
        Ok(left)
    }

    /// `with (` after a value: nothing else may follow one, so `with` stays a name elsewhere.
    fn at_with(&self) -> bool {
        self.at_text(TokenKind::Ident, "with") && self.peek(1).is(Punct::LParen)
    }

    /// `(lives: 2, …)` after `with`: the fields changed, by name. Leaves their height.
    fn with_fields(&mut self, target: Expr, op: &Token) -> Result<Expr, BnError> {
        self.advance();
        let fields = self.args(true)?;
        if fields.is_empty() {
            return Err(self.fail("with changes fields: p with (lives: 2)", Some(op)));
        }
        if let Some(f) = fields
            .iter()
            .find(|f| f.type_decl.is_some() || !f.options.is_empty())
        {
            let at = Token {
                line: f.line,
                col: f.col,
                ..op.clone()
            };
            return Err(self.fail("a field of with is written name: value", Some(&at)));
        }
        Ok(Expr::With(With {
            target: Box::new(target),
            fields,
            line: op.line,
            col: op.col,
        }))
    }

    fn disjunction(&mut self) -> Result<Expr, BnError> {
        let mut left = self.conjunction()?;
        let mut height = self.height;
        while self.at_text(TokenKind::Keyword, "or") || self.at_text(TokenKind::Keyword, "xor") {
            let op = self.advance();
            let right = self.conjunction()?;
            height = self.tall(height.max(self.height) + 1, &op)?;
            left = Expr::BinOp(BinOp {
                op: op.text,
                left: Box::new(left),
                right: Box::new(right),
                line: op.line,
                col: op.col,
            });
        }
        Ok(left)
    }

    fn conjunction(&mut self) -> Result<Expr, BnError> {
        let mut left = self.negation()?;
        let mut height = self.height;
        while self.at_text(TokenKind::Keyword, "and") {
            let op = self.advance();
            let right = self.negation()?;
            height = self.tall(height.max(self.height) + 1, &op)?;
            left = Expr::BinOp(BinOp {
                op: "and".to_string(),
                left: Box::new(left),
                right: Box::new(right),
                line: op.line,
                col: op.col,
            });
        }
        Ok(left)
    }

    fn negation(&mut self) -> Result<Expr, BnError> {
        if self.at_text(TokenKind::Keyword, "not") {
            let op = self.advance();
            self.enter()?;
            let val = self.negation()?;
            self.leave();
            self.tall(self.height + 1, &op)?;
            return Ok(Expr::Not(Not {
                value: Box::new(val),
                line: op.line,
                col: op.col,
            }));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expr, BnError> {
        let mut left = self.additive()?;
        let is_cmp = |kind: TokenKind| {
            use Punct::{EqEq, Ge, Gt, Le, Lt, Ne};
            matches!(kind, TokenKind::Punct(Lt | Le | Gt | Ge | EqEq | Ne))
        };
        if is_cmp(self.tok().kind) {
            let height = self.height;
            let op = self.advance();
            let right = self.additive()?;
            self.tall(height.max(self.height) + 1, &op)?;
            left = Expr::BinOp(BinOp {
                op: op.kind_str().to_string(),
                left: Box::new(left),
                right: Box::new(right),
                line: op.line,
                col: op.col,
            });
            if is_cmp(self.tok().kind) {
                return Err(self.fail(
                    "chained comparisons not allowed; assign intermediate result to a variable",
                    None,
                ));
            }
        }
        Ok(left)
    }

    fn additive(&mut self) -> Result<Expr, BnError> {
        let mut left = self.multiplicative()?;
        let mut height = self.height;
        while self.at(Punct::Plus) || self.at(Punct::Minus) {
            let op = self.advance();
            let right = self.multiplicative()?;
            height = self.tall(height.max(self.height) + 1, &op)?;
            left = Expr::BinOp(BinOp {
                op: op.kind_str().to_string(),
                left: Box::new(left),
                right: Box::new(right),
                line: op.line,
                col: op.col,
            });
        }
        Ok(left)
    }

    fn multiplicative(&mut self) -> Result<Expr, BnError> {
        let mut left = self.unary()?;
        let mut height = self.height;
        let is_punct = |kind: TokenKind| {
            use Punct::{DotOp, MiddleDot, Slash, Star, Times};
            matches!(
                kind,
                TokenKind::Punct(Star | Slash | DotOp | MiddleDot | Times)
            )
        };
        let is_word_product = |t: &Token, peek: &Token| {
            t.is(TokenKind::Ident)
                && (t.text == "dot" || t.text == "cross" || t.text == "·")
                && !peek.is(Punct::Assign)
        };

        while is_punct(self.tok().kind) || is_word_product(self.tok(), self.peek(1)) {
            let op = self.advance();
            let canonical_op = match op.text.as_str() {
                "dot" | "·" => "⋅",
                "cross" => "×",
                _ => &op.text,
            };
            let right = self.unary()?;
            height = self.tall(height.max(self.height) + 1, &op)?;
            left = Expr::BinOp(BinOp {
                op: canonical_op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
                line: op.line,
                col: op.col,
            });
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, BnError> {
        if self.at(Punct::Minus) {
            let op = self.advance();
            self.enter()?;
            let val = self.unary()?;
            self.leave();
            if let Expr::Number(num) = val {
                return Ok(Expr::Number(Number {
                    value: -num.value,
                    is_int: num.is_int,
                    line: op.line,
                    col: op.col,
                }));
            }
            self.tall(self.height + 1, &op)?;
            return Ok(Expr::Neg(Neg {
                value: Box::new(val),
                line: op.line,
                col: op.col,
            }));
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, BnError> {
        let mut node = self.primary()?;
        if let Expr::Call(ref mut c) = node {
            if self.at(Punct::Arrow) {
                if self.peek(1).is(Punct::LBrace) {
                    let at = Token {
                        line: c.line,
                        col: c.col,
                        ..self.tok().clone()
                    };
                    return Err(self.fail(
                        format!(
                            "a call with a body is the value of an assignment: r = {}(…) -> {{ … }}",
                            c.name
                        ),
                        Some(&at),
                    ));
                }
                self.advance();
                let (outs, single) = self.outputs()?;
                c.outputs = Some(outs);
                c.single_output = single;
                return Ok(node);
            }
        }
        while self.at(Punct::Dot) {
            let dot = self.advance();
            if self.at(TokenKind::Ident) || self.at(TokenKind::String) {
                let member_tok = self.advance();
                self.tall(self.height + 1, &dot)?;
                node = Expr::Member(Member {
                    target: Box::new(node),
                    socket: member_tok.text,
                    line: dot.line,
                    col: dot.col,
                });
            } else {
                return Err(self.fail("expected output socket name after '.'", None));
            }
        }
        Ok(node)
    }

    fn primary(&mut self) -> Result<Expr, BnError> {
        let t = self.tok().clone();
        self.height = 1;
        if self.at_match() {
            return self.parse_match();
        }
        if self.accept(TokenKind::Number).is_some() {
            return self.number(&t);
        }
        if self.accept(TokenKind::String).is_some() {
            return Ok(Expr::String(StringLit {
                value: t.text,
                line: t.line,
                col: t.col,
            }));
        }
        if self.accept_text(TokenKind::Keyword, "true").is_some()
            || self.accept_text(TokenKind::Keyword, "false").is_some()
        {
            return Ok(Expr::Bool(BoolLit {
                value: t.text == "true",
                line: t.line,
                col: t.col,
            }));
        }
        if self.at_text(TokenKind::Keyword, "graph") {
            return Err(self.fail(
                "a graph with no name is the value of an assignment: f = graph(x: Float) -> Float { … }",
                Some(&t),
            ));
        }
        if self.at_text(TokenKind::Keyword, "xor") && self.peek(1).is(Punct::LParen) {
            // `xor(a, b)`: the function form of the operator
            self.advance();
            self.advance();
            let args = self.args(false)?;
            self.tall(self.height + 1, &t)?;
            return Ok(Expr::Call(Call {
                name: "xor".to_string(),
                args,
                line: t.line,
                col: t.col,
                outputs: None,
                single_output: false,
                type_args: None,
                settings: Vec::new(),
            }));
        }
        if self.accept(TokenKind::Ident).is_some() {
            return self.name_or_call(&t);
        }
        if self.accept(Punct::LParen).is_some() {
            return self.group(&t);
        }
        Err(self.fail(
            format!("expression expected, found {}", t.describe()),
            Some(&t),
        ))
    }

    /// The number `t` holds, read.
    fn number(&self, t: &Token) -> Result<Expr, BnError> {
        let number = |value: f64, is_int: bool| {
            Ok(Expr::Number(Number {
                value,
                is_int,
                line: t.line,
                col: t.col,
            }))
        };
        if WORD_NUMBERS.contains(&t.text.as_str()) {
            let value = if t.text == "inf" {
                f64::INFINITY
            } else {
                f64::NAN
            };
            return number(value, false);
        }
        let is_int = !t.text.contains('.') && !t.text.contains('e') && !t.text.contains('E');
        let too_large = || BnError::new(self.filename, t.line, t.col, LIMIT, "number too large");
        // The lexer gives digits only: what does not parse is out of range
        let value: f64 = if is_int {
            t.text.parse::<i64>().map_err(|_| too_large())? as f64
        } else {
            t.text
                .parse::<f64>()
                .map_err(|_| self.fail("invalid float", Some(t)))?
        };
        if value.is_infinite() {
            return Err(too_large());
        }
        number(value, is_int)
    }

    /// After the name `t`: the rest of a qualified name `a::b`, then a call's types, settings and
    /// inputs, or nothing for a reference to a value.
    fn name_or_call(&mut self, t: &Token) -> Result<Expr, BnError> {
        let mut name = t.text.clone();
        while self.accept(Punct::DoubleColon).is_some() {
            let part = match self.accept(TokenKind::String) {
                Some(s) => s,
                None => self.expect(TokenKind::Ident, Some("identifier or name after '::'"))?,
            };
            name = format!("{}::{}", name, part.text);
        }
        let type_args = if self.at_type_args(&name) {
            Some(self.type_args()?)
        } else {
            None
        };
        let mut settings = Vec::new();
        let mut height = 0;
        if self.at(Punct::LBracket) {
            // Right after a call's name, brackets are its settings: its inputs follow
            settings = self.settings()?;
            height = self.height;
            self.expect(
                Punct::LParen,
                Some("'(' and the inputs after the settings: Name[SETTING](…)"),
            )?;
        } else if self.accept(Punct::LParen).is_none() {
            return Ok(Expr::Ref(Ref {
                name,
                line: t.line,
                col: t.col,
            }));
        }
        let args = self.args(false)?;
        self.tall(height.max(self.height) + 1, t)?;
        Ok(Expr::Call(Call {
            name,
            args,
            line: t.line,
            col: t.col,
            outputs: None,
            single_output: false,
            type_args,
            settings,
        }))
    }

    /// `<Vector, Float>`: the types a call is called with.
    fn type_args(&mut self) -> Result<Vec<String>, BnError> {
        self.advance();
        let mut types = vec![self.advance().text];
        while self.accept(Punct::Comma).is_some() {
            types.push(self.advance().text);
        }
        self.expect(Punct::Gt, None)?;
        Ok(types)
    }

    /// After `(` at `t`: an expression in parentheses, or a tuple of several.
    fn group(&mut self, t: &Token) -> Result<Expr, BnError> {
        self.enter()?;
        let mut items = vec![self.expr()?];
        let mut height = self.height;
        while self.accept(Punct::Comma).is_some() {
            if self.at(Punct::RParen) {
                break;
            }
            items.push(self.expr()?);
            height = height.max(self.height);
        }
        self.expect(Punct::RParen, None)?;
        self.leave();
        if items.len() == 1 {
            return Ok(items.remove(0));
        }
        self.tall(height + 1, t)?;
        Ok(Expr::Tuple(Tuple {
            items,
            line: t.line,
            col: t.col,
        }))
    }

    /// `match subject {`, the subject a name and its outputs: `match(m) {}` stays a call and a
    /// frame, `match dot n` a product, `x = match` before `y = …` a name.
    fn at_match(&self) -> bool {
        if !(self.at_text(TokenKind::Ident, "match")
            && self.peek(1).is(TokenKind::Ident)
            && !NOT_A_SUBJECT.contains(&self.peek(1).text.as_str()))
        {
            return false;
        }
        let mut i = 2;
        while (self.peek(i).is(Punct::Dot) || self.peek(i).is(Punct::DoubleColon))
            && (self.peek(i + 1).is(TokenKind::Ident) || self.peek(i + 1).is(TokenKind::String))
        {
            i += 2;
        }
        self.peek(i).is(Punct::LBrace)
    }

    /// `match mode { Walk: 4.0, Spawn(object, at): at.x, _: 0.0 }`: a value chosen by case. The
    /// fields a case binds hold a value in its own value.
    fn parse_match(&mut self) -> Result<Expr, BnError> {
        let t = self.advance();
        let subject = self.postfix()?;
        let mut height = self.height;
        self.expect(Punct::LBrace, None)?;
        self.enter()?;
        let mut cases = Vec::new();
        while self.accept(Punct::RBrace).is_none() {
            let c = self.expect(TokenKind::Ident, Some("case name, or _ for the others"))?;
            let bindings = if self.accept(Punct::LParen).is_some() {
                Some(self.case_bindings(&c)?)
            } else {
                None
            };
            self.expect(
                Punct::Colon,
                Some(&format!("':' and the value of the case, {}: value", c.text)),
            )?;
            let outer = self.values.clone();
            self.values.extend(bindings.iter().flatten().cloned());
            let value = self.expr()?;
            self.values = outer;
            height = height.max(self.height);
            cases.push(MatchCase {
                name: c.text,
                bindings,
                value,
                line: c.line,
                col: c.col,
            });
            if self.ends_list(Punct::RBrace, Some("',' or '}' after a case"))? {
                break;
            }
        }
        let end = self.tokens[self.i - 1].line;
        self.leave();
        if cases.is_empty() {
            return Err(self.fail(
                "a match has cases: match mode { Walk: 1.0, _: 0.0 }",
                Some(&t),
            ));
        }
        self.tall(height + 1, &t)?;
        Ok(Expr::Match(Match {
            subject: Box::new(subject),
            cases,
            line: t.line,
            col: t.col,
            end,
        }))
    }

    /// After `(` of the case `c`: the names of the fields it binds, up to `)`, which is consumed.
    fn case_bindings(&mut self, c: &Token) -> Result<Vec<String>, BnError> {
        let mut names = Vec::new();
        while self.accept(Punct::RParen).is_none() {
            names.push(
                self.expect(TokenKind::Ident, Some("name of a field the case binds"))?
                    .text,
            );
            if self.ends_list(Punct::RParen, None)? {
                break;
            }
        }
        if names.is_empty() {
            return Err(self.fail(
                format!(
                    "a case that binds no field writes no parentheses: {}",
                    c.text
                ),
                Some(c),
            ));
        }
        Ok(names)
    }

    /// Arguments up to `)`, which is consumed. Leaves the height of the tallest, 0 for none.
    fn args(&mut self, named_only: bool) -> Result<Vec<Arg>, BnError> {
        self.enter()?;
        let mut args: Vec<Arg> = Vec::new();
        let mut height = 0;
        while self.accept(Punct::RParen).is_none() {
            self.height = 0;
            let positional = !args.iter().any(|a| a.name.is_some());
            args.push(self.arg(named_only, positional)?);
            height = height.max(self.height);
            if self.ends_list(Punct::RParen, None)? {
                break;
            }
        }
        self.leave();
        self.height = height;
        Ok(args)
    }

    /// One argument: `name: value`, `name as key(options): value`, `name(options): value`, or a
    /// value alone where `positional`. Leaves its height, its options' included.
    fn arg(&mut self, named_only: bool, positional: bool) -> Result<Arg, BnError> {
        let t = self.tok().clone();
        let named = t.is(TokenKind::Ident) || t.is(TokenKind::String);
        let as_key = named && self.peek(1).is_with_text(TokenKind::Ident, "as");
        if as_key {
            self.not_reserved(2)?;
        } else if self.peek(1).is(Punct::Colon) {
            self.not_reserved(0)?;
        }
        if as_key
            && self.peek(2).is(TokenKind::Ident)
            && (self.peek(3).is(Punct::Colon) || self.peek(3).is(Punct::LParen))
        {
            self.advance(); // name
            self.advance(); // as
            let alias = self.advance();
            if named_only {
                return Err(self.fail(
                    "'as' is only allowed for items in itemized node calls or inputs in graph headers",
                    Some(&alias),
                ));
            }
            let options = if self.accept(Punct::LParen).is_some() {
                self.args(true)?
            } else {
                Vec::new()
            };
            let mut item = self.item_after_options(&t, options)?;
            item.alias = Some(alias.text);
            return Ok(item);
        }
        if named && self.peek(1).is(Punct::Colon) {
            self.advance();
            self.advance();
            return self.item(&t, Vec::new());
        }
        if !named_only && self.at_item_options() {
            self.advance();
            self.advance();
            let options = self.args(true)?;
            return self.item_after_options(&t, options);
        }
        if named_only {
            return Err(self.fail("expected named argument (name: value)", None));
        }
        if !positional {
            return Err(self.fail("positional argument after named argument", None));
        }
        let value = self.expr()?;
        Ok(Arg {
            name: None,
            value,
            line: t.line,
            col: t.col,
            options: Vec::new(),
            type_decl: None,
            alias: None,
        })
    }

    /// After an item's options: `:` and its value. Leaves the taller of the two.
    fn item_after_options(&mut self, t: &Token, options: Vec<Arg>) -> Result<Arg, BnError> {
        let height = self.height;
        self.expect(Punct::Colon, None)?;
        let item = self.item(t, options)?;
        self.height = self.height.max(height);
        Ok(item)
    }

    /// `[ADD, use_clamp: true]` after a call's name, `[` the current token: its settings, up to
    /// `]`, which is consumed. A setting is `name: value` or a value, the positional ones first.
    /// Leaves the height of the tallest value.
    fn settings(&mut self) -> Result<Vec<Setting>, BnError> {
        let start = self.advance();
        self.enter()?;
        if self.at(Punct::RBracket) {
            return Err(self.fail(
                "empty settings: a call with none writes no brackets, Name(…)",
                Some(&start),
            ));
        }
        let items = self.named_values(
            Punct::RBracket,
            Some("',' or ']' after a setting"),
            &[TokenKind::Ident],
            "setting",
        )?;
        self.leave();
        Ok(items
            .into_iter()
            .map(|(name, value, t)| Setting {
                name,
                value,
                line: t.line,
                col: t.col,
            })
            .collect())
    }

    /// What a setting holds: a literal, a name (an enum value, a template's type, `_`), a tuple
    /// of them or a call of them, such as `Ramp(…)`. No wire feeds a setting: a name that holds
    /// a value is refused. Leaves the height of the value.
    fn setting_value(&mut self) -> Result<Expr, BnError> {
        let t = self.tok().clone();
        self.height = 1;
        if t.is(TokenKind::Number)
            || t.is(TokenKind::String)
            || t.is_with_text(TokenKind::Keyword, "true")
            || t.is_with_text(TokenKind::Keyword, "false")
        {
            return self.primary();
        }
        if t.is(Punct::Minus) && self.peek(1).is(TokenKind::Number) {
            self.advance();
            if let Expr::Number(n) = self.primary()? {
                return Ok(Expr::Number(Number {
                    value: -n.value,
                    is_int: n.is_int,
                    line: t.line,
                    col: t.col,
                }));
            }
        }
        if t.is(TokenKind::Ident) {
            self.advance();
            return self.setting_name(t);
        }
        if self.accept(Punct::LParen).is_some() {
            return self.setting_tuple(&t);
        }
        Err(self.fail(
            format!(
                "expected a setting's value (a literal, an enum value, a tuple), found {}",
                t.describe()
            ),
            None,
        ))
    }

    /// After the name `t` in a setting: a call of setting values, or a name that holds no value.
    fn setting_name(&mut self, t: Token) -> Result<Expr, BnError> {
        if self.accept(Punct::LParen).is_some() {
            let args = self.setting_args()?;
            self.tall(self.height + 1, &t)?;
            return Ok(Expr::Call(Call {
                name: t.text,
                args,
                line: t.line,
                col: t.col,
                outputs: None,
                single_output: false,
                type_args: None,
                settings: Vec::new(),
            }));
        }
        if self.values.contains(&t.text) {
            return Err(self.fail(
                format!(
                    "'{}' holds a value, and no wire feeds a setting: give it in the parentheses, Name[SETTING](input: value)",
                    t.text
                ),
                Some(&t),
            ));
        }
        Ok(Expr::Ref(Ref {
            name: t.text,
            line: t.line,
            col: t.col,
        }))
    }

    /// After `(` at `t` in a setting: a value in parentheses, or a tuple of values, a set of enum
    /// values.
    fn setting_tuple(&mut self, t: &Token) -> Result<Expr, BnError> {
        // A set of enum values is a tuple too: `(LEFT, RIGHT)`, `(LEFT,)`, `()`
        self.enter()?;
        let mut items = Vec::new();
        let (mut height, mut comma) = (0, false);
        while !self.at(Punct::RParen) {
            items.push(self.setting_value()?);
            height = height.max(self.height);
            if self.accept(Punct::Comma).is_none() {
                break;
            }
            comma = true;
        }
        self.expect(Punct::RParen, None)?;
        self.leave();
        if items.len() == 1 && !comma {
            return Ok(items.remove(0));
        }
        self.tall(height + 1, t)?;
        Ok(Expr::Tuple(Tuple {
            items,
            line: t.line,
            col: t.col,
        }))
    }

    /// The arguments of a call in a setting, `Ramp((0.0, (0.0, 0.0, 0.0)), interpolation: EASE)`,
    /// up to `)`, which is consumed: values as a setting holds. Leaves the height of the tallest.
    fn setting_args(&mut self) -> Result<Vec<Arg>, BnError> {
        self.enter()?;
        let items = self.named_values(
            Punct::RParen,
            None,
            &[TokenKind::Ident, TokenKind::String],
            "argument",
        )?;
        self.leave();
        Ok(items
            .into_iter()
            .map(|(name, value, t)| Arg {
                name,
                value,
                line: t.line,
                col: t.col,
                options: Vec::new(),
                type_decl: None,
                alias: None,
            })
            .collect())
    }

    /// `name: value` or a value, as a setting holds, the positional ones first, up to `close`,
    /// which is consumed: (name or none, value, first token) each, a name a token of a kind in
    /// `names`. Leaves the height of the tallest.
    fn named_values(
        &mut self,
        close: Punct,
        what: Option<&str>,
        names: &[TokenKind],
        item: &str,
    ) -> Result<Vec<NamedValue>, BnError> {
        let mut items: Vec<NamedValue> = Vec::new();
        let mut height = 0;
        while self.accept(close).is_none() {
            let t = self.tok().clone();
            if self.peek(1).is(Punct::Colon) {
                self.not_reserved(0)?;
            }
            let name = if names.iter().any(|&k| t.is(k)) && self.peek(1).is(Punct::Colon) {
                self.advance();
                self.advance();
                Some(t.text.clone())
            } else {
                if items.iter().any(|(n, _, _)| n.is_some()) {
                    return Err(self.fail(format!("positional {item} after named {item}"), None));
                }
                None
            };
            let value = self.setting_value()?;
            items.push((name, value, t));
            height = height.max(self.height);
            if self.ends_list(close, what)? {
                break;
            }
        }
        self.height = height;
        Ok(items)
    }

    fn at_item_options(&self) -> bool {
        if !self.tok().is(TokenKind::Ident) && !self.tok().is(TokenKind::String) {
            return false;
        }
        if !self.peek(1).is(Punct::LParen) {
            return false;
        }
        let mut depth = 0;
        let mut k = 1;
        loop {
            let peeked = self.peek(k);
            if peeked.is(TokenKind::Eof) {
                return false;
            }
            if peeked.is(Punct::LParen) {
                depth += 1;
            } else if peeked.is(Punct::RParen) {
                depth -= 1;
                if depth == 0 {
                    return self.peek(k + 1).is(Punct::Colon);
                }
            }
            k += 1;
        }
    }

    fn item(&mut self, t: &Token, mut options: Vec<Arg>) -> Result<Arg, BnError> {
        let mut value = self.expr()?;
        let mut type_decl = None;
        if self.at(Punct::Assign) {
            let eq = self.advance();
            let mut p = self.item_type(&t.text, &value, &eq)?;
            options.extend(p.options);
            p.options = Vec::new();
            type_decl = Some(p);
            let height = self.height;
            value = self.expr()?;
            self.height = height.max(self.height);
        }
        Ok(Arg {
            name: Some(t.text.clone()),
            value,
            line: t.line,
            col: t.col,
            options,
            type_decl,
            alias: None,
        })
    }

    fn item_type(&self, name: &str, e: &Expr, at: &Token) -> Result<Param, BnError> {
        if let Expr::Ref(r) = e {
            return Ok(Param {
                name: name.to_string(),
                type_name: r.name.clone(),
                line: r.line,
                col: r.col,
                default: None,
                range: None,
                options: Vec::new(),
                alias: None,
            });
        }
        if let Expr::Call(c) = e {
            if c.outputs.is_none()
                && c.settings.is_empty()
                && c.args
                    .iter()
                    .all(|a| a.name.is_some() && a.type_decl.is_none())
            {
                return Ok(Param {
                    name: name.to_string(),
                    type_name: c.name.clone(),
                    line: c.line,
                    col: c.col,
                    default: None,
                    range: None,
                    options: c.args.clone(),
                    alias: None,
                });
            }
        }
        Err(self.fail("type expected before '=': name: Type = value", Some(at)))
    }
}

/// A name or none, a value, and the token they start at: an item of a list `named_values` reads.
type NamedValue = (Option<String>, Expr, Token);

/// A list of params or outputs when it holds a panel: else the flat list says it all.
fn with_panels(tree: Vec<ParamTreeItem>) -> Option<Vec<ParamTreeItem>> {
    tree.iter()
        .any(|i| matches!(i, ParamTreeItem::Panel(_)))
        .then_some(tree)
}
