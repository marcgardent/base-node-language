//! Python's grammar, as far as a `.pybn` text needs it: the parse tree that Python's own `ast`
//! module would give, for the reader to check against the white list. Forms no `.pybn` text may
//! hold are still read, so that the reader refuses them with the message the Python reader gives.

use super::lex::{StrKind, Tok, T};
use crate::errors::BnError;
use crate::parser::{MAX_HEIGHT, MAX_NESTING};

#[derive(Clone, Debug)]
pub struct E {
    pub kind: Ex,
    pub line: usize,
    pub col: usize,
    /// Its height, as `.bn` counts it: what walking the tree recurses on
    pub h: usize,
}

#[derive(Clone, Debug)]
pub enum Ex {
    Name(String),
    Int(String),
    Float(f64),
    Str(String),
    Bool(bool),
    NoneLit,
    /// A constant `.pybn` has no use for: `complex`, `bytes`, `ellipsis`
    Odd(&'static str),
    Ellipsis,
    Tuple(Vec<E>),
    List(Vec<E>),
    Dict(Vec<(Option<E>, E)>),
    Attribute(Box<E>, String),
    Call(Box<E>, Vec<E>, Vec<Keyword>),
    Subscript(Box<E>, Box<E>),
    Slice(Option<Box<E>>, Option<Box<E>>, Option<Box<E>>),
    Starred(Box<E>),
    Unary(&'static str, Box<E>),
    BoolOp(&'static str, Vec<E>),
    Compare(Box<E>, Vec<(&'static str, E)>),
    Bin(&'static str, Box<E>, Box<E>),
    IfExp(Box<E>, Box<E>, Box<E>),
    /// An expression no `.pybn` text holds, by the name of its Python node: `lambda`, `listcomp`…
    Other(&'static str),
}

#[derive(Clone, Debug)]
pub struct Keyword {
    pub arg: Option<String>,
    pub value: E,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub annotation: Option<E>,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Arguments {
    pub posonly: bool,
    pub args: Vec<Param>,
    pub defaults: Vec<E>,
    pub vararg: bool,
    pub kwonly: Vec<Param>,
    pub kw_defaults: Vec<Option<E>>,
    pub kwarg: bool,
}

#[derive(Clone, Debug)]
pub struct TypeParam {
    pub name: String,
    pub bound: Option<E>,
    /// A plain type variable, not `*Ts` or `**P`
    pub plain: bool,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct S {
    pub kind: St,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
}

#[derive(Clone, Debug)]
pub enum St {
    Import(Vec<(String, Option<String>)>),
    ImportFrom(Option<String>, usize, Vec<(String, Option<String>)>),
    Def {
        name: String,
        type_params: Vec<TypeParam>,
        args: Arguments,
        returns: Option<E>,
        decorators: Vec<E>,
        body: Vec<S>,
    },
    Assign(Vec<E>, E),
    AnnAssign(E, E, Option<E>),
    Return(Option<E>),
    With(Vec<(E, Option<E>)>, Vec<S>),
    Pass,
    Expr(E),
    /// A statement no `.pybn` text holds, by the name of its Python node: `for`, `classdef`…
    Other(&'static str),
}

pub struct Parser<'a> {
    toks: &'a [T],
    i: usize,
    filename: &'a str,
    nest: usize,
}

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

pub fn is_keyword(s: &str) -> bool {
    KEYWORDS.contains(&s)
}

type R<T> = Result<T, BnError>;

impl<'a> Parser<'a> {
    pub fn new(toks: &'a [T], filename: &'a str) -> Self {
        Self {
            toks,
            i: 0,
            filename,
            nest: 0,
        }
    }

    fn t(&self) -> &T {
        &self.toks[self.i.min(self.toks.len() - 1)]
    }

    fn at(&self, k: usize) -> &Tok {
        &self.toks[(self.i + k).min(self.toks.len() - 1)].tok
    }

    fn is_op(&self, op: &str) -> bool {
        matches!(self.at(0), Tok::Op(o) if *o == op)
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.at(0), Tok::Name(n) if n == kw)
    }

    fn next(&mut self) -> T {
        let t = self.t().clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }

    fn last_line(&self) -> usize {
        self.toks[self.i.saturating_sub(1)].end_line
    }

    fn fail<X>(&self, message: &str) -> R<X> {
        let t = self.t();
        Err(BnError::new(
            self.filename,
            t.line,
            t.col,
            format!("not Python's syntax: {}", message),
        ))
    }

    fn expect(&mut self, op: &str) -> R<T> {
        if self.is_op(op) {
            Ok(self.next())
        } else {
            self.fail(&format!("expected '{}'", op))
        }
    }

    fn accept(&mut self, op: &str) -> bool {
        if self.is_op(op) {
            self.next();
            true
        } else {
            false
        }
    }

    fn accept_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.next();
            true
        } else {
            false
        }
    }

    fn name(&mut self) -> R<(String, usize, usize)> {
        match self.at(0).clone() {
            Tok::Name(n) if !is_keyword(&n) => {
                let t = self.next();
                Ok((n, t.line, t.col))
            }
            _ => self.fail("expected a name"),
        }
    }

    /// One bracket, block or prefix operator more open: past MAX_NESTING, refused, as in `.bn`.
    fn enter(&mut self) -> R<()> {
        self.nest += 1;
        if self.nest > MAX_NESTING {
            let t = self.t();
            return Err(BnError::new(
                self.filename,
                t.line,
                t.col,
                format!("nested too deeply: at most {} levels", MAX_NESTING),
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.nest -= 1;
    }

    // Statements

    pub fn module(&mut self) -> R<Vec<S>> {
        let mut out = Vec::new();
        while !matches!(self.at(0), Tok::End) {
            if matches!(self.at(0), Tok::Newline) {
                self.next();
                continue;
            }
            out.extend(self.statement()?);
        }
        Ok(out)
    }

    fn statement(&mut self) -> R<Vec<S>> {
        let t = self.t().clone();
        let (line, col) = (t.line, t.col);
        if self.is_op("@") || self.is_kw("def") {
            return Ok(vec![self.def()?]);
        }
        if let Tok::Name(n) = &t.tok {
            let other = match n.as_str() {
                "if" => Some("if"),
                "while" => Some("while"),
                "for" => Some("for"),
                "try" => Some("try"),
                "class" => Some("classdef"),
                "async" => Some(match self.at(1) {
                    Tok::Name(n) if n == "def" => "asyncfunctiondef",
                    Tok::Name(n) if n == "with" => "asyncwith",
                    _ => "asyncfor",
                }),
                "match" if self.soft_keyword_statement() => Some("match"),
                _ => None,
            };
            if let Some(kind) = other {
                self.skip_compound()?;
                return Ok(vec![S {
                    kind: St::Other(kind),
                    line,
                    col,
                    end_line: self.last_line(),
                }]);
            }
            if n == "with" {
                return Ok(vec![self.with()?]);
            }
        }
        // Simple statements, `;` between them
        let mut out = Vec::new();
        loop {
            out.push(self.simple()?);
            if self.accept(";") {
                if matches!(self.at(0), Tok::Newline) {
                    break;
                }
                continue;
            }
            break;
        }
        if !matches!(self.at(0), Tok::Newline | Tok::End) {
            return self.fail("invalid syntax");
        }
        self.next();
        Ok(out)
    }

    /// `match x:` as a statement, not a name `match`
    fn soft_keyword_statement(&self) -> bool {
        !matches!(
            self.at(1),
            Tok::Op("=" | "." | "(" | "[" | ":" | ",") | Tok::Newline
        )
    }

    /// A compound statement, its other clauses too: `elif`, `else`, `except`, `finally`
    fn skip_compound(&mut self) -> R<()> {
        self.skip_clause()?;
        while matches!(self.at(0), Tok::Name(n) if matches!(n.as_str(), "elif" | "else" | "except" | "finally"))
        {
            self.skip_clause()?;
        }
        Ok(())
    }

    fn skip_clause(&mut self) -> R<()> {
        // To the `:` that opens the block, then the block
        loop {
            match self.at(0) {
                Tok::Op(":") => {
                    self.next();
                    break;
                }
                Tok::End | Tok::Newline => return self.fail("expected ':'"),
                _ => {
                    self.next();
                }
            }
        }
        self.skip_block()
    }

    fn skip_block(&mut self) -> R<()> {
        if !matches!(self.at(0), Tok::Newline) {
            while !matches!(self.at(0), Tok::Newline | Tok::End) {
                self.next();
            }
            self.next();
            return Ok(());
        }
        self.next();
        if !matches!(self.at(0), Tok::Indent) {
            return self.fail("expected an indented block");
        }
        let mut depth = 0;
        loop {
            match self.next().tok {
                Tok::Indent => depth += 1,
                Tok::Dedent => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Tok::End => break,
                _ => {}
            }
        }
        Ok(())
    }

    fn simple(&mut self) -> R<S> {
        let t = self.t().clone();
        let (line, col) = (t.line, t.col);
        let st = |kind, s: &Self| S {
            kind,
            line,
            col,
            end_line: s.last_line(),
        };
        if let Tok::Name(n) = &t.tok {
            match n.as_str() {
                "pass" => {
                    self.next();
                    return Ok(st(St::Pass, self));
                }
                "return" => {
                    self.next();
                    let value = if matches!(self.at(0), Tok::Newline | Tok::End) || self.is_op(";")
                    {
                        None
                    } else {
                        Some(self.test_list()?)
                    };
                    return Ok(st(St::Return(value), self));
                }
                "import" => {
                    self.next();
                    let mut names = Vec::new();
                    loop {
                        let module = self.dotted()?;
                        let alias = if self.accept_kw("as") {
                            Some(self.name()?.0)
                        } else {
                            None
                        };
                        names.push((module, alias));
                        if !self.accept(",") {
                            break;
                        }
                    }
                    return Ok(st(St::Import(names), self));
                }
                "from" => {
                    self.next();
                    let mut level = 0;
                    while self.is_op(".") || self.is_op("...") {
                        level += if self.is_op(".") { 1 } else { 3 };
                        self.next();
                    }
                    let module = if self.is_kw("import") {
                        None
                    } else {
                        Some(self.dotted()?)
                    };
                    if !self.accept_kw("import") {
                        return self.fail("expected 'import'");
                    }
                    let mut names = Vec::new();
                    if self.accept("*") {
                        names.push(("*".to_string(), None));
                    } else {
                        let paren = self.accept("(");
                        loop {
                            let n = self.name()?.0;
                            let alias = if self.accept_kw("as") {
                                Some(self.name()?.0)
                            } else {
                                None
                            };
                            names.push((n, alias));
                            if !self.accept(",") || (paren && self.is_op(")")) {
                                break;
                            }
                        }
                        if paren {
                            self.expect(")")?;
                        }
                    }
                    return Ok(st(St::ImportFrom(module, level, names), self));
                }
                "del" | "global" | "nonlocal" | "assert" | "raise" | "break" | "continue" => {
                    let kind = match n.as_str() {
                        "del" => "delete",
                        "global" => "global",
                        "nonlocal" => "nonlocal",
                        "assert" => "assert",
                        "raise" => "raise",
                        "break" => "break",
                        _ => "continue",
                    };
                    while !matches!(self.at(0), Tok::Newline | Tok::End) && !self.is_op(";") {
                        self.next();
                    }
                    return Ok(st(St::Other(kind), self));
                }
                "type"
                    if matches!(self.at(1), Tok::Name(_))
                        && !is_keyword(match self.at(1) {
                            Tok::Name(n) => n,
                            _ => "",
                        }) =>
                {
                    while !matches!(self.at(0), Tok::Newline | Tok::End) {
                        self.next();
                    }
                    return Ok(st(St::Other("typealias"), self));
                }
                _ => {}
            }
        }
        let first = self.test_list_star()?;
        if self.is_op(":") {
            self.next();
            let annotation = self.test()?;
            let value = if self.accept("=") {
                Some(self.test_list()?)
            } else {
                None
            };
            return Ok(st(St::AnnAssign(first, annotation, value), self));
        }
        if let Tok::Op(op) = self.at(0) {
            if op.len() >= 2 && op.ends_with('=') && !matches!(*op, "==" | "<=" | ">=" | "!=") {
                while !matches!(self.at(0), Tok::Newline | Tok::End) && !self.is_op(";") {
                    self.next();
                }
                return Ok(st(St::Other("augassign"), self));
            }
        }
        if self.is_op("=") {
            let mut targets = vec![first];
            let mut value;
            loop {
                self.next();
                value = self.test_list_star()?;
                if self.is_op("=") {
                    targets.push(value);
                    continue;
                }
                break;
            }
            return Ok(st(St::Assign(targets, value), self));
        }
        Ok(st(St::Expr(first), self))
    }

    fn dotted(&mut self) -> R<String> {
        let mut s = self.name()?.0;
        while self.accept(".") {
            s.push('.');
            s.push_str(&self.name()?.0);
        }
        Ok(s)
    }

    fn block(&mut self) -> R<Vec<S>> {
        self.expect(":")?;
        if !matches!(self.at(0), Tok::Newline) {
            // `def f(): pass`: simple statements on the line
            let mut out = Vec::new();
            loop {
                out.push(self.simple()?);
                if !self.accept(";") || matches!(self.at(0), Tok::Newline) {
                    break;
                }
            }
            if !matches!(self.at(0), Tok::Newline | Tok::End) {
                return self.fail("invalid syntax");
            }
            self.next();
            return Ok(out);
        }
        self.next();
        if !matches!(self.at(0), Tok::Indent) {
            return self.fail("expected an indented block");
        }
        self.next();
        self.enter()?;
        let mut out = Vec::new();
        while !matches!(self.at(0), Tok::Dedent | Tok::End) {
            if matches!(self.at(0), Tok::Newline) {
                self.next();
                continue;
            }
            out.extend(self.statement()?);
        }
        self.leave();
        if matches!(self.at(0), Tok::Dedent) {
            self.next();
        }
        Ok(out)
    }

    fn with(&mut self) -> R<S> {
        let t = self.next();
        let mut items = Vec::new();
        loop {
            let e = self.test()?;
            let target = if self.accept_kw("as") {
                Some(self.primary()?)
            } else {
                None
            };
            items.push((e, target));
            if !self.accept(",") {
                break;
            }
        }
        let body = self.block()?;
        let end_line = body.last().map_or(t.line, |s| s.end_line);
        Ok(S {
            kind: St::With(items, body),
            line: t.line,
            col: t.col,
            end_line,
        })
    }

    fn def(&mut self) -> R<S> {
        let mut decorators = Vec::new();
        while self.accept("@") {
            decorators.push(self.named_test()?);
            if !matches!(self.at(0), Tok::Newline) {
                return self.fail("expected a new line after a decorator");
            }
            self.next();
        }
        if self.is_kw("async") || self.is_kw("class") {
            let t = self.t().clone();
            let kind = if self.is_kw("class") {
                "classdef"
            } else {
                "asyncfunctiondef"
            };
            self.skip_compound()?;
            return Ok(S {
                kind: St::Other(kind),
                line: t.line,
                col: t.col,
                end_line: self.last_line(),
            });
        }
        if !self.is_kw("def") {
            return self.fail("expected 'def' after a decorator");
        }
        let t = self.next();
        let name = self.name()?.0;
        let mut type_params = Vec::new();
        if self.accept("[") {
            loop {
                if self.is_op("]") {
                    break;
                }
                let star = if self.accept("**") {
                    2
                } else if self.accept("*") {
                    1
                } else {
                    0
                };
                let (n, line, col) = self.name()?;
                let bound = if self.accept(":") {
                    Some(self.test()?)
                } else {
                    None
                };
                if self.accept("=") {
                    self.test()?;
                }
                type_params.push(TypeParam {
                    name: n,
                    bound,
                    plain: star == 0,
                    line,
                    col,
                });
                if !self.accept(",") {
                    break;
                }
            }
            self.expect("]")?;
        }
        self.expect("(")?;
        self.enter()?;
        let args = self.arguments()?;
        self.leave();
        self.expect(")")?;
        let returns = if self.accept("->") {
            Some(self.test()?)
        } else {
            None
        };
        let body = self.block()?;
        let end_line = body.last().map_or(t.line, |s| s.end_line);
        Ok(S {
            kind: St::Def {
                name,
                type_params,
                args,
                returns,
                decorators,
                body,
            },
            line: t.line,
            col: t.col,
            end_line,
        })
    }

    fn arguments(&mut self) -> R<Arguments> {
        let mut a = Arguments::default();
        let mut star = false;
        while !self.is_op(")") {
            if self.accept("/") {
                a.posonly = true;
            } else if self.accept("**") {
                self.name()?;
                if self.accept(":") {
                    self.test()?;
                }
                a.kwarg = true;
            } else if self.accept("*") {
                star = true;
                if !self.is_op(",") && !self.is_op(")") {
                    self.name()?;
                    if self.accept(":") {
                        self.test()?;
                    }
                    a.vararg = true;
                }
            } else {
                let (name, line, col) = self.name()?;
                let annotation = if self.accept(":") {
                    Some(self.test()?)
                } else {
                    None
                };
                let default = if self.accept("=") {
                    Some(self.test()?)
                } else {
                    None
                };
                let p = Param {
                    name,
                    annotation,
                    line,
                    col,
                };
                if star {
                    a.kwonly.push(p);
                    a.kw_defaults.push(default);
                } else {
                    if default.is_none() && !a.defaults.is_empty() {
                        return self
                            .fail("parameter without a default follows parameter with a default");
                    }
                    a.args.push(p);
                    if let Some(d) = default {
                        a.defaults.push(d);
                    }
                }
            }
            if !self.accept(",") {
                break;
            }
        }
        Ok(a)
    }

    // Expressions

    /// A node, refused when it stands taller than MAX_HEIGHT, as in `.bn`
    fn mk(&self, kind: Ex, line: usize, col: usize) -> R<E> {
        let sub = |e: &E| e.h;
        let h = match &kind {
            Ex::Tuple(items) | Ex::List(items) => 1 + items.iter().map(sub).max().unwrap_or(0),
            Ex::Dict(pairs) => {
                1 + pairs
                    .iter()
                    .map(|(k, v)| k.as_ref().map_or(0, sub).max(v.h))
                    .max()
                    .unwrap_or(0)
            }
            Ex::Attribute(v, _) | Ex::Starred(v) | Ex::Unary(_, v) => 1 + v.h,
            Ex::Call(f, args, kws) => {
                1 + f
                    .h
                    .max(args.iter().map(sub).max().unwrap_or(0))
                    .max(kws.iter().map(|k| k.value.h).max().unwrap_or(0))
            }
            Ex::Subscript(v, s) => 1 + v.h.max(s.h),
            Ex::Slice(a, b, c) => {
                1 + [a, b, c]
                    .iter()
                    .map(|x| x.as_ref().map_or(0, |e| e.h))
                    .max()
                    .unwrap_or(0)
            }
            Ex::BoolOp(_, values) => values.len() - 1 + values.iter().map(sub).max().unwrap_or(0),
            Ex::Compare(l, ops) => {
                ops.len() + l.h.max(ops.iter().map(|(_, e)| e.h).max().unwrap_or(0))
            }
            Ex::Bin(_, l, r) => 1 + l.h.max(r.h),
            Ex::IfExp(a, b, c) => 1 + a.h.max(b.h).max(c.h),
            _ => 1,
        };
        if h > MAX_HEIGHT {
            return Err(BnError::new(
                self.filename,
                line,
                col,
                format!("nested too deeply: at most {} levels", MAX_HEIGHT),
            ));
        }
        Ok(E { kind, line, col, h })
    }

    /// `a, b` without parentheses: a tuple, as `return a, b` gives one
    fn test_list(&mut self) -> R<E> {
        let first = self.test()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let (line, col) = (first.line, first.col);
        let mut items = vec![first];
        while self.accept(",") {
            if self.ends_list() {
                break;
            }
            items.push(self.test()?);
        }
        self.mk(Ex::Tuple(items), line, col)
    }

    fn test_list_star(&mut self) -> R<E> {
        if self.is_op("*") {
            let t = self.next();
            let v = self.bitor()?;
            return self.mk(Ex::Starred(Box::new(v)), t.line, t.col);
        }
        if self.is_kw("yield") {
            let t = self.next();
            while !matches!(self.at(0), Tok::Newline | Tok::End) && !self.is_op(";") {
                self.next();
            }
            return self.mk(Ex::Other("yield"), t.line, t.col);
        }
        self.test_list()
    }

    fn ends_list(&self) -> bool {
        matches!(
            self.at(0),
            Tok::Newline | Tok::End | Tok::Op(")" | "]" | "}" | "=" | ":" | ";")
        )
    }

    fn named_test(&mut self) -> R<E> {
        let e = self.test()?;
        if self.is_op(":=") {
            self.next();
            self.test()?;
            return self.mk(Ex::Other("namedexpr"), e.line, e.col);
        }
        Ok(e)
    }

    pub fn test(&mut self) -> R<E> {
        if self.is_kw("lambda") {
            let t = self.next();
            while !self.is_op(":") {
                if matches!(self.at(0), Tok::Newline | Tok::End) {
                    return self.fail("expected ':'");
                }
                self.next();
            }
            self.next();
            self.test()?;
            return self.mk(Ex::Other("lambda"), t.line, t.col);
        }
        let body = self.or_test()?;
        if self.is_kw("if") {
            self.next();
            self.enter()?;
            let test = self.or_test()?;
            if !self.accept_kw("else") {
                return self.fail("expected 'else' after 'if' expression");
            }
            let orelse = self.test()?;
            self.leave();
            let (line, col) = (body.line, body.col);
            return self.mk(
                Ex::IfExp(Box::new(test), Box::new(body), Box::new(orelse)),
                line,
                col,
            );
        }
        Ok(body)
    }

    fn or_test(&mut self) -> R<E> {
        self.bool_op("or", Self::and_test)
    }

    fn and_test(&mut self) -> R<E> {
        self.bool_op("and", Self::not_test)
    }

    fn bool_op(&mut self, op: &'static str, sub: fn(&mut Self) -> R<E>) -> R<E> {
        let first = sub(self)?;
        if !self.is_kw(op) {
            return Ok(first);
        }
        let (line, col) = (first.line, first.col);
        let mut values = vec![first];
        while self.accept_kw(op) {
            values.push(sub(self)?);
        }
        self.mk(Ex::BoolOp(op, values), line, col)
    }

    fn not_test(&mut self) -> R<E> {
        if self.is_kw("not") {
            let t = self.next();
            self.enter()?;
            let v = self.not_test()?;
            self.leave();
            return self.mk(Ex::Unary("not", Box::new(v)), t.line, t.col);
        }
        self.comparison()
    }

    fn comparison(&mut self) -> R<E> {
        let left = self.bitor()?;
        let mut ops = Vec::new();
        loop {
            let op = match self.at(0) {
                Tok::Op(o @ ("<" | ">" | "==" | ">=" | "<=" | "!=")) => {
                    let o = *o;
                    self.next();
                    o
                }
                Tok::Name(n) if n == "in" => {
                    self.next();
                    "in"
                }
                Tok::Name(n) if n == "not" && matches!(self.at(1), Tok::Name(m) if m == "in") => {
                    self.next();
                    self.next();
                    "not in"
                }
                Tok::Name(n) if n == "is" => {
                    self.next();
                    if self.accept_kw("not") {
                        "is not"
                    } else {
                        "is"
                    }
                }
                _ => break,
            };
            ops.push((op, self.bitor()?));
        }
        if ops.is_empty() {
            return Ok(left);
        }
        let (line, col) = (left.line, left.col);
        self.mk(Ex::Compare(Box::new(left), ops), line, col)
    }

    fn binary(&mut self, ops: &[&'static str], sub: fn(&mut Self) -> R<E>) -> R<E> {
        let mut left = sub(self)?;
        loop {
            let op = match self.at(0) {
                Tok::Op(o) if ops.contains(o) => *o,
                _ => break,
            };
            let op = *ops.iter().find(|x| **x == op).unwrap();
            self.next();
            let right = sub(self)?;
            let (line, col) = (left.line, left.col);
            left = self.mk(Ex::Bin(op, Box::new(left), Box::new(right)), line, col)?;
        }
        Ok(left)
    }

    fn bitor(&mut self) -> R<E> {
        self.binary(&["|"], Self::bitxor)
    }

    fn bitxor(&mut self) -> R<E> {
        self.binary(&["^"], Self::bitand)
    }

    fn bitand(&mut self) -> R<E> {
        self.binary(&["&"], Self::shift)
    }

    fn shift(&mut self) -> R<E> {
        self.binary(&["<<", ">>"], Self::arith)
    }

    fn arith(&mut self) -> R<E> {
        self.binary(&["+", "-"], Self::term)
    }

    fn term(&mut self) -> R<E> {
        self.binary(&["*", "@", "/", "%", "//"], Self::factor)
    }

    fn factor(&mut self) -> R<E> {
        if let Tok::Op(o @ ("+" | "-" | "~")) = self.at(0) {
            let o = *o;
            let t = self.next();
            self.enter()?;
            let v = self.factor()?;
            self.leave();
            return self.mk(Ex::Unary(o, Box::new(v)), t.line, t.col);
        }
        self.power()
    }

    fn power(&mut self) -> R<E> {
        let base = if self.is_kw("await") {
            let t = self.next();
            self.primary()?;
            self.mk(Ex::Other("await"), t.line, t.col)?
        } else {
            self.primary()?
        };
        if self.accept("**") {
            let exp = self.factor()?;
            let (line, col) = (base.line, base.col);
            return self.mk(Ex::Bin("**", Box::new(base), Box::new(exp)), line, col);
        }
        Ok(base)
    }

    fn primary(&mut self) -> R<E> {
        let mut e = self.atom()?;
        loop {
            let (line, col) = (e.line, e.col);
            if self.accept(".") {
                let n = match self.at(0).clone() {
                    Tok::Name(n) => {
                        self.next();
                        n
                    }
                    _ => return self.fail("expected a name after '.'"),
                };
                e = self.mk(Ex::Attribute(Box::new(e), n), line, col)?;
            } else if self.is_op("(") {
                self.next();
                self.enter()?;
                let (args, keywords) = self.call_args()?;
                self.leave();
                self.expect(")")?;
                e = self.mk(Ex::Call(Box::new(e), args, keywords), line, col)?;
            } else if self.is_op("[") {
                self.next();
                self.enter()?;
                let slice = self.subscript()?;
                self.leave();
                self.expect("]")?;
                e = self.mk(Ex::Subscript(Box::new(e), Box::new(slice)), line, col)?;
            } else {
                return Ok(e);
            }
        }
    }

    fn call_args(&mut self) -> R<(Vec<E>, Vec<Keyword>)> {
        let mut args = Vec::new();
        let mut keywords = Vec::new();
        while !self.is_op(")") {
            let t = self.t().clone();
            if self.accept("**") {
                let v = self.test()?;
                keywords.push(Keyword {
                    arg: None,
                    value: v,
                    line: t.line,
                    col: t.col,
                });
            } else if self.accept("*") {
                let v = self.test()?;
                args.push(self.mk(Ex::Starred(Box::new(v)), t.line, t.col)?);
            } else if matches!(self.at(0), Tok::Name(n) if !is_keyword(n))
                && matches!(self.at(1), Tok::Op("="))
            {
                let n = self.name()?.0;
                self.next();
                let v = self.test()?;
                keywords.push(Keyword {
                    arg: Some(n),
                    value: v,
                    line: t.line,
                    col: t.col,
                });
            } else {
                let v = self.named_test()?;
                if self.is_kw("for") || self.is_kw("async") {
                    self.skip_comprehension(")")?;
                    args.push(self.mk(Ex::Other("generatorexp"), v.line, v.col)?);
                    break;
                }
                args.push(v);
            }
            if !self.accept(",") {
                break;
            }
        }
        Ok((args, keywords))
    }

    /// The rest of a comprehension, up to the bracket that closes it
    fn skip_comprehension(&mut self, close: &str) -> R<()> {
        let mut depth = 0usize;
        loop {
            match self.at(0) {
                Tok::Op("(" | "[" | "{") => depth += 1,
                Tok::Op(o @ (")" | "]" | "}")) => {
                    if depth == 0 {
                        if *o != close {
                            return self.fail(&format!("expected '{}'", close));
                        }
                        return Ok(());
                    }
                    depth -= 1;
                }
                Tok::End => return self.fail(&format!("expected '{}'", close)),
                _ => {}
            }
            self.next();
        }
    }

    fn subscript(&mut self) -> R<E> {
        let first = self.slice_item()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let (line, col) = (first.line, first.col);
        let mut items = vec![first];
        while self.accept(",") {
            if self.is_op("]") {
                break;
            }
            items.push(self.slice_item()?);
        }
        self.mk(Ex::Tuple(items), line, col)
    }

    fn slice_item(&mut self) -> R<E> {
        let t = self.t().clone();
        let lower = if self.is_op(":") {
            None
        } else {
            Some(self.named_test()?)
        };
        if !self.is_op(":") {
            return Ok(lower.unwrap());
        }
        self.next();
        let upper = if self.is_op(":") || self.is_op(",") || self.is_op("]") {
            None
        } else {
            Some(self.test()?)
        };
        let step = if self.accept(":") {
            if self.is_op(",") || self.is_op("]") {
                None
            } else {
                Some(self.test()?)
            }
        } else {
            None
        };
        let (line, col) = lower.as_ref().map_or((t.line, t.col), |l| (l.line, l.col));
        self.mk(
            Ex::Slice(lower.map(Box::new), upper.map(Box::new), step.map(Box::new)),
            line,
            col,
        )
    }

    fn atom(&mut self) -> R<E> {
        let t = self.t().clone();
        let (line, col) = (t.line, t.col);
        match t.tok {
            Tok::Name(n) => {
                let kind = match n.as_str() {
                    "True" => Ex::Bool(true),
                    "False" => Ex::Bool(false),
                    "None" => Ex::NoneLit,
                    "yield" => {
                        self.next();
                        while !self.ends_list() && !self.is_op(",") {
                            self.next();
                        }
                        return self.mk(Ex::Other("yield"), line, col);
                    }
                    k if is_keyword(k) => return self.fail("invalid syntax"),
                    _ => Ex::Name(n),
                };
                self.next();
                self.mk(kind, line, col)
            }
            Tok::Int(s) => {
                self.next();
                self.mk(Ex::Int(s), line, col)
            }
            Tok::Float(v) => {
                self.next();
                self.mk(Ex::Float(v), line, col)
            }
            Tok::Imaginary => {
                self.next();
                self.mk(Ex::Odd("complex"), line, col)
            }
            Tok::Str(..) => {
                // Strings side by side are one
                let mut value = String::new();
                let mut kind = StrKind::Text;
                while let Tok::Str(s, k) = self.at(0).clone() {
                    self.next();
                    if k == StrKind::Format || kind == StrKind::Format {
                        kind = StrKind::Format;
                    } else if k == StrKind::Bytes {
                        kind = StrKind::Bytes;
                    }
                    value.push_str(&s);
                }
                self.mk(
                    match kind {
                        StrKind::Text => Ex::Str(value),
                        StrKind::Bytes => Ex::Odd("bytes"),
                        StrKind::Format => Ex::Other("joinedstr"),
                    },
                    line,
                    col,
                )
            }
            Tok::Op("...") => {
                self.next();
                self.mk(Ex::Ellipsis, line, col)
            }
            Tok::Op("(") => {
                self.next();
                self.enter()?;
                let e = self.parenthesized(line, col)?;
                self.leave();
                self.expect(")")?;
                Ok(e)
            }
            Tok::Op("[") => {
                self.next();
                self.enter()?;
                let mut items = Vec::new();
                let mut comp = false;
                while !self.is_op("]") {
                    let v = if self.is_op("*") {
                        self.test_list_star()?
                    } else {
                        self.named_test()?
                    };
                    if self.is_kw("for") || self.is_kw("async") {
                        self.skip_comprehension("]")?;
                        comp = true;
                        break;
                    }
                    items.push(v);
                    if !self.accept(",") {
                        break;
                    }
                }
                self.leave();
                self.expect("]")?;
                self.mk(
                    if comp {
                        Ex::Other("listcomp")
                    } else {
                        Ex::List(items)
                    },
                    line,
                    col,
                )
            }
            Tok::Op("{") => {
                self.next();
                self.enter()?;
                let e = self.braces(line, col)?;
                self.leave();
                self.expect("}")?;
                Ok(e)
            }
            _ => self.fail("invalid syntax"),
        }
    }

    fn parenthesized(&mut self, line: usize, col: usize) -> R<E> {
        if self.is_op(")") {
            return self.mk(Ex::Tuple(Vec::new()), line, col);
        }
        let first = if self.is_op("*") {
            self.test_list_star()?
        } else {
            self.named_test()?
        };
        if self.is_kw("for") || self.is_kw("async") {
            self.skip_comprehension(")")?;
            return self.mk(Ex::Other("generatorexp"), line, col);
        }
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.accept(",") {
            if self.is_op(")") {
                break;
            }
            items.push(if self.is_op("*") {
                self.test_list_star()?
            } else {
                self.named_test()?
            });
        }
        self.mk(Ex::Tuple(items), line, col)
    }

    fn braces(&mut self, line: usize, col: usize) -> R<E> {
        if self.is_op("}") {
            return self.mk(Ex::Dict(Vec::new()), line, col);
        }
        let mut pairs = Vec::new();
        let mut set = false;
        loop {
            if self.accept("**") {
                let v = self.bitor()?;
                pairs.push((None, v));
            } else {
                let k = if self.is_op("*") {
                    self.test_list_star()?
                } else {
                    self.named_test()?
                };
                if self.is_kw("for") || self.is_kw("async") {
                    self.skip_comprehension("}")?;
                    return self.mk(Ex::Other("setcomp"), line, col);
                }
                if self.accept(":") {
                    let v = self.test()?;
                    if self.is_kw("for") || self.is_kw("async") {
                        self.skip_comprehension("}")?;
                        return self.mk(Ex::Other("dictcomp"), line, col);
                    }
                    pairs.push((Some(k), v));
                } else {
                    set = true;
                    pairs.push((None, k));
                }
            }
            if !self.accept(",") || self.is_op("}") {
                break;
            }
        }
        if set {
            return self.mk(Ex::Other("set"), line, col);
        }
        self.mk(Ex::Dict(pairs), line, col)
    }
}
