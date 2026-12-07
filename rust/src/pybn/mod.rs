//! `.pybn`: the syntax tree of `.bn` written in Python's syntax, read and never run.
//!
//! A `.pybn` text is a module that Python's grammar parses, limited to a white list of forms. Each
//! form maps onto one node of the core's syntax tree (`ast`), the same tree a `.bn` text gives:
//! Python's semantics play no part, a name is a name and the host says what it means. The forms
//! are listed in `python/base_node/pybn.py` and `docs/proposals/pybn.md`; this reader and printer
//! give the same trees and the same texts as the Python ones.
//!
//! `bn` is the one name `.pybn` keeps for its own forms (`bn.frame`, `bn.look`…). It and Python's
//! keywords, used as names, are written with a trailing `_`: `from` is `from_`, `from_` is `from__`.

mod lex;
mod read;
mod syntax;
mod write;

use crate::ast::{is_identifier, AssignValue, Expr, File, ParamTreeItem, ReturnValue, Stmt};
use crate::errors::BnError;
use crate::format::layout_file;
use crate::parser::{parse, MAX_HEIGHT, MAX_SOURCE_BYTES};
use crate::tokens::{Token, TokenKind};

pub(crate) const HELPERS: &str = "bn";

/// A form outside the white list, or a tree `.pybn` cannot write, and where it stands
#[derive(Debug)]
pub(crate) struct Refused {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl Refused {
    fn error(self, filename: &str) -> BnError {
        BnError::new(filename, self.line, self.col, self.message)
    }
}

/// A name Python or `.pybn` keeps for itself: `from`, `in`, `bn`
pub(crate) fn reserved(n: &str) -> bool {
    syntax::is_keyword(n) || n == HELPERS
}

/// A name as Python writes it: a reserved name takes a trailing `_`, and so does a name that
/// already ends that way, so that reading it back is one rule, `unescape`.
pub(crate) fn ident(n: &str, line: usize, col: usize) -> Result<String, Refused> {
    if !is_identifier(n) {
        return Err(Refused {
            line,
            col,
            message: format!(
                "{} is no Python name: .pybn cannot write it here",
                py_repr(n)
            ),
        });
    }
    Ok(if reserved(n.trim_end_matches('_')) {
        format!("{}_", n)
    } else {
        n.to_string()
    })
}

/// The `.bn` name of a Python name: `from_` → `from`, `bn_` → `bn`
pub(crate) fn unescape(n: &str) -> String {
    if n.ends_with('_') && reserved(n.trim_end_matches('_')) {
        n[..n.len() - 1].to_string()
    } else {
        n.to_string()
    }
}

fn py_repr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        format!("\"{}\"", s)
    } else {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// The syntax tree of a `.pybn` text
pub fn parse_pybn(source: &str, filename: &str) -> Result<File, BnError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(BnError::new(
            filename,
            1,
            1,
            format!(
                "source too large: at most {} MiB",
                MAX_SOURCE_BYTES / (1024 * 1024)
            ),
        ));
    }
    let lexed = lex::lex(source, filename)?;
    let module = syntax::Parser::new(&lexed.tokens, filename).module()?;
    let file = read::Reader::default()
        .file(&module)
        .map_err(|e| e.error(filename))?;
    check_height(&file).map_err(|e| e.error(filename))?;
    Ok(file)
}

/// The `.pybn` text of a syntax tree, without comments
pub fn to_pybn(file: &File) -> Result<String, BnError> {
    let lines = write::Writer::new(file)
        .printed()
        .map_err(|e| e.error("<text>"))?;
    let mut s = lines
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join("\n");
    s.push('\n');
    Ok(s)
}

/// A `.bn` text as `.pybn`, its comments and blank lines kept
pub fn bn_to_pybn(source: &str, filename: &str) -> Result<String, BnError> {
    let file = parse(source, filename)?;
    let lines = write::Writer::new(&file)
        .printed()
        .map_err(|e| e.error(filename))?;
    let comments: Vec<(usize, usize, String)> = crate::lexer::tokenize(source, filename, false)?
        .into_iter()
        .filter(|t| t.kind == TokenKind::Comment)
        .map(|t| (t.line, t.col, t.text))
        .collect();
    let rows: Vec<&str> = source.split('\n').collect();
    Ok(write::place_comments(&lines, &comments, &rows, "#", 2))
}

/// A `.pybn` text as canonical `.bn`, its comments kept
pub fn pybn_to_bn(source: &str, filename: &str) -> Result<String, BnError> {
    let file = parse_pybn(source, filename)?;
    let comments: Vec<Token> = lex::lex(source, filename)?
        .comments
        .into_iter()
        .map(|c| {
            let width = c.text.chars().count() - 1;
            Token::new(TokenKind::Comment, c.text, c.line, c.col, width)
        })
        .collect();
    let rows: Vec<&str> = source.split('\n').collect();
    Ok(layout_file(&file, &comments, &rows))
}

/// The tokens of a `.pybn` text, as `tokenize` gives those of `.bn`, comments among them: Python's
/// keywords are keywords, its literals numbers and strings, its operators punctuation. Line breaks
/// and indentation are left out.
pub fn tokenize_pybn(source: &str, filename: &str) -> Result<Vec<Token>, BnError> {
    let lexed = lex::lex(source, filename)?;
    let mut out: Vec<Token> = Vec::with_capacity(lexed.tokens.len() + lexed.comments.len());
    for t in lexed.tokens {
        let (kind, text) = match t.tok {
            lex::Tok::Name(n) if syntax::is_keyword(&n) => (TokenKind::Keyword, n),
            lex::Tok::Name(n) => (TokenKind::Ident, n),
            lex::Tok::Int(s) => (TokenKind::Number, s),
            lex::Tok::Float(v) => (TokenKind::Number, v.to_string()),
            lex::Tok::Imaginary => (TokenKind::Number, String::new()),
            lex::Tok::Str(s, _) => (TokenKind::String, s),
            lex::Tok::Op(o) => (TokenKind::Punct(o.to_string()), o.to_string()),
            lex::Tok::End => (TokenKind::Eof, String::new()),
            lex::Tok::Newline | lex::Tok::Indent | lex::Tok::Dedent => continue,
        };
        out.push(Token::new(kind, text, t.line, t.col, t.width));
    }
    for c in lexed.comments {
        // `#` in the source, `//` in the token's text
        let width = c.text.chars().count() - 1;
        out.push(Token::new(TokenKind::Comment, c.text, c.line, c.col, width));
    }
    out.sort_by_key(|t| (t.kind == TokenKind::Eof, t.line, t.col));
    Ok(out)
}

/// Whether a text is `.pybn` rather than `.bn`, by the first line of code: `@kind`, `def`,
/// `import` or `from` begin one; `.bn` has none of these at the start of a line.
pub fn looks_like_pybn(source: &str) -> bool {
    for line in source.lines() {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        if t.starts_with('#') {
            continue;
        }
        return t.starts_with('@')
            || t.starts_with("def ")
            || t.starts_with("from ")
            || (t.starts_with("import ") && !t.contains("::"));
    }
    false
}

// Limits: the height of an expression, as `.bn` counts it (the nesting is the parser's)

fn check_height(file: &File) -> Result<(), Refused> {
    fn tree(items: &[ParamTreeItem]) -> Result<(), Refused> {
        for i in items {
            match i {
                ParamTreeItem::Param(p) => param(p)?,
                ParamTreeItem::Panel(p) => tree(&p.items)?,
            }
        }
        Ok(())
    }
    fn param(p: &crate::ast::Param) -> Result<(), Refused> {
        if let Some(d) = &p.default {
            expr(d)?;
        }
        Ok(())
    }
    fn expr(e: &Expr) -> Result<usize, Refused> {
        let h = match e {
            Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Ref(_) => 1,
            Expr::Tuple(t) => {
                1 + t
                    .items
                    .iter()
                    .map(expr)
                    .try_fold(0, |m, h| h.map(|h| m.max(h)))?
            }
            Expr::Member(m) => 1 + expr(&m.target)?,
            Expr::Call(c) => {
                let mut m = 0;
                for a in &c.args {
                    m = m.max(expr(&a.value)?);
                }
                for s in &c.settings {
                    m = m.max(expr(&s.value)?);
                }
                1 + m
            }
            Expr::Pipe(p) => 1 + expr(&p.left)?.max(expr(&p.call)?),
            Expr::BinOp(b) => 1 + expr(&b.left)?.max(expr(&b.right)?),
            Expr::Neg(n) => 1 + expr(&n.value)?,
            Expr::Not(n) => 1 + expr(&n.value)?,
            Expr::Cond(c) => 1 + expr(&c.cond)?.max(expr(&c.then)?).max(expr(&c.orelse)?),
        };
        if h > MAX_HEIGHT {
            return Err(Refused {
                line: e.line(),
                col: e.col(),
                message: format!("nested too deeply: at most {} levels", MAX_HEIGHT),
            });
        }
        Ok(h)
    }
    fn body(stmts: &[Stmt]) -> Result<(), Refused> {
        for s in stmts {
            match s {
                Stmt::Assign(a) => match &a.value {
                    AssignValue::Expr(e) => {
                        expr(e)?;
                    }
                    AssignValue::BodyCall(b) => {
                        for a in &b.args {
                            expr(&a.value)?;
                        }
                        body(&b.body)?;
                    }
                    AssignValue::NamelessGraph(g) => body(&g.body)?,
                },
                Stmt::Return(r) => match &r.value {
                    ReturnValue::Expr(e) => {
                        expr(e)?;
                    }
                    ReturnValue::Record(rec) => {
                        for f in &rec.fields {
                            expr(&f.value)?;
                        }
                    }
                },
                Stmt::Frame(f) => body(&f.body)?,
            }
        }
        Ok(())
    }
    for g in &file.graphs {
        for p in &g.params {
            param(p)?;
        }
        if let Some(t) = &g.param_tree {
            tree(t)?;
        }
        body(&g.body)?;
    }
    Ok(())
}
