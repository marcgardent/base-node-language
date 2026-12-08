//! From Base Node's syntax tree to `.pybn` text: the same printer as `python/base_node/pybn.py`,
//! `Writer`, so that both write the very same text.

use std::collections::{HashMap, HashSet};

use super::{ident, Refused, HELPERS};
use crate::ast::*;
use crate::format::format_expr;

type R<T> = Result<T, Refused>;

pub const WIDTH: usize = 100;
pub const INDENT: &str = "    ";

// Python's binding strengths: what takes parentheses where
const IF: usize = 1;
const OR: usize = 2;
const AND: usize = 3;
const NOT: usize = 4;
const CMP: usize = 5;
const XOR: usize = 7;
const SHIFT: usize = 9;
const ADD: usize = 10;
const MUL: usize = 11;
const NEG: usize = 12;
const ATOM: usize = 15;

fn op_of(op: &str) -> Option<(&'static str, usize)> {
    Some(match op {
        "or" => ("or", OR),
        "and" => ("and", AND),
        "xor" => ("^", XOR),
        "<" => ("<", CMP),
        "<=" => ("<=", CMP),
        ">" => (">", CMP),
        ">=" => (">=", CMP),
        "==" => ("==", CMP),
        "!=" => ("!=", CMP),
        "+" => ("+", ADD),
        "-" => ("-", ADD),
        "*" => ("*", MUL),
        "/" => ("/", MUL),
        "⋅" => ("@", MUL),
        _ => return None,
    })
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// A string as Python reads it back: `"`, `\` and the control characters escaped
pub fn pystr(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' || c == '\x7f' => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn refuse<T>(line: usize, col: usize, message: impl Into<String>) -> R<T> {
    Err(Refused {
        line,
        col,
        message: message.into(),
    })
}

fn py_name_ok(n: &str) -> bool {
    is_identifier(n) && !super::syntax::is_keyword(n)
}

pub type Lines = Vec<(usize, String)>;

pub struct Writer<'a> {
    file: &'a File,
    /// The panel path of each input or output, by its address in the tree
    panel_of: HashMap<*const Param, Vec<String>>,
}

impl<'a> Writer<'a> {
    pub fn new(file: &'a File) -> Self {
        Self {
            file,
            panel_of: HashMap::new(),
        }
    }

    // Expressions, flat

    fn expr(&self, e: &Expr, outer: usize) -> R<String> {
        let (text, prec) = self.flat(e)?;
        Ok(if prec < outer {
            format!("({})", text)
        } else {
            text
        })
    }

    fn flat(&self, e: &Expr) -> R<(String, usize)> {
        Ok(match e {
            Expr::Number(_) => {
                let text = format_expr(e, 0);
                let p = if text.starts_with('-') { NEG } else { ATOM };
                (text, p)
            }
            Expr::String(s) => (pystr(&s.value), ATOM),
            Expr::Bool(b) => ((if b.value { "True" } else { "False" }).to_string(), ATOM),
            Expr::Tuple(t) => {
                let items = t
                    .items
                    .iter()
                    .map(|i| self.expr(i, 0))
                    .collect::<R<Vec<_>>>()?;
                (
                    format!(
                        "({}{})",
                        items.join(", "),
                        if items.len() == 1 { "," } else { "" }
                    ),
                    ATOM,
                )
            }
            Expr::Ref(r) => {
                if r.name == "None" {
                    ("None".to_string(), ATOM)
                } else if r.name == "inf" || r.name == "nan" || !is_identifier(&r.name) {
                    (format!("{}.ref({})", HELPERS, pystr(&r.name)), ATOM)
                } else {
                    (ident(&r.name, r.line, r.col)?, ATOM)
                }
            }
            Expr::Member(m) => {
                if py_name_ok(&m.socket) {
                    (
                        format!("{}.{}", self.expr(&m.target, ATOM)?, m.socket),
                        ATOM,
                    )
                } else {
                    (
                        format!(
                            "getattr({}, {})",
                            self.expr(&m.target, 0)?,
                            pystr(&m.socket)
                        ),
                        ATOM,
                    )
                }
            }
            Expr::Call(c) => {
                let mut text = self.call_flat(c)?;
                if let Some(outputs) = &c.outputs {
                    text = format!(
                        "{}.declare({}, {})",
                        HELPERS,
                        text,
                        self.outputs_flat(outputs, c.single_output)?
                    );
                }
                (text, ATOM)
            }
            Expr::Neg(n) => (format!("-{}", self.expr(&n.value, NEG)?), NEG),
            Expr::Not(n) => (format!("not {}", self.expr(&n.value, NOT)?), NOT),
            Expr::Cond(c) => (
                format!(
                    "{} if {} else {}",
                    self.expr(&c.then, IF + 1)?,
                    self.expr(&c.cond, IF + 1)?,
                    self.expr(&c.orelse, IF)?
                ),
                IF,
            ),
            Expr::Pipe(p) => (
                format!(
                    "{} >> {}",
                    self.expr(&p.left, SHIFT)?,
                    self.expr(&p.call, SHIFT + 1)?
                ),
                SHIFT,
            ),
            Expr::BinOp(b) => {
                if b.op == "×" || b.op == "cross" {
                    return Ok((
                        format!(
                            "{}.cross({})",
                            self.expr(&b.left, ATOM)?,
                            self.expr(&b.right, 0)?
                        ),
                        ATOM,
                    ));
                }
                let op = if b.op == "dot" { "⋅" } else { b.op.as_str() };
                let Some((op, p)) = op_of(op) else {
                    return refuse(
                        b.line,
                        b.col,
                        format!("BinOp {}: .pybn cannot write it", b.op),
                    );
                };
                // Comparisons do not chain in .bn: either side that is one takes parentheses
                let left = self.expr(&b.left, if p == CMP { p + 1 } else { p })?;
                (
                    format!("{} {} {}", left, op, self.expr(&b.right, p + 1)?),
                    p,
                )
            }
        })
    }

    fn callee(&self, c: &Call) -> R<String> {
        let mut head = match c.name.split_once("::") {
            Some((module, rest)) if is_identifier(rest) => format!(
                "{}.{}",
                ident(module, c.line, c.col)?,
                ident(rest, c.line, c.col)?
            ),
            // a graph whose name is no Python name: `getattr(c2, "parallel contour 2d")`
            Some((module, rest)) => {
                format!(
                    "getattr({}, {})",
                    ident(module, c.line, c.col)?,
                    pystr(rest)
                )
            }
            None => ident(&c.name, c.line, c.col)?,
        };
        if let Some(types) = &c.type_args {
            let mut parts = vec![head];
            for t in types {
                parts.push(ident(t, c.line, c.col)?);
            }
            head = format!("{}.typed({})", HELPERS, parts.join(", "));
        }
        if !c.settings.is_empty() {
            head = format!("{}[{}]", head, self.settings_flat(&c.settings)?);
        }
        Ok(head)
    }

    fn settings_flat(&self, items: &[Setting]) -> R<String> {
        let mut parts = Vec::new();
        for s in items {
            parts.push(match &s.name {
                Some(n) => format!("{}: {}", n, self.expr(&s.value, 0)?),
                None => self.expr(&s.value, 0)?,
            });
        }
        // One setting that is a tuple keeps a comma: `[(LEFT, RIGHT),]` is one setting, `[LEFT, RIGHT]` two
        if items.len() == 1 && items[0].name.is_none() && matches!(items[0].value, Expr::Tuple(_)) {
            return Ok(format!("{},", parts[0]));
        }
        Ok(parts.join(", "))
    }

    fn call_flat(&self, c: &Call) -> R<String> {
        Ok(format!(
            "{}({})",
            self.callee(c)?,
            self.arg_parts(&c.args)?.join(", ")
        ))
    }

    /// Positional arguments, then named ones; those that are no Python name in one `**{…}`
    fn arg_parts(&self, args: &[Arg]) -> R<Vec<String>> {
        let mut out = Vec::new();
        let mut odd: Vec<String> = Vec::new();
        let flush = |out: &mut Vec<String>, odd: &mut Vec<String>| {
            if !odd.is_empty() {
                out.push(format!("**{{{}}}", odd.join(", ")));
                odd.clear();
            }
        };
        for a in args {
            let v = self.item_value(a)?;
            match &a.name {
                None => out.push(v),
                Some(n) if is_identifier(n) => {
                    flush(&mut out, &mut odd);
                    out.push(format!("{}={}", ident(n, a.line, a.col)?, v));
                }
                Some(n) => odd.push(format!("{}: {}", pystr(n), v)),
            }
        }
        flush(&mut out, &mut odd);
        Ok(out)
    }

    fn item_value(&self, a: &Arg) -> R<String> {
        let v = self.expr(&a.value, 0)?;
        let mut extra = Vec::new();
        if let Some(t) = &a.type_decl {
            let named = Some(&t.name) != a.name.as_ref();
            extra.push(format!("type={}", self.type_flat(t, named)?));
        }
        if let Some(alias) = &a.alias {
            extra.push(format!("alias={}", pystr(alias)));
        }
        for o in &a.options {
            extra.push(format!(
                "{}={}",
                o.name.as_deref().unwrap_or(""),
                self.expr(&o.value, 0)?
            ));
        }
        Ok(if extra.is_empty() {
            v
        } else {
            let mut parts = vec![v];
            parts.extend(extra);
            format!("{}.item({})", HELPERS, parts.join(", "))
        })
    }

    fn type_flat(&self, p: &Param, with_name: bool) -> R<String> {
        let mut parts = Vec::new();
        if with_name {
            parts.push(pystr(&p.name));
        }
        for o in &p.options {
            parts.push(format!(
                "{}={}",
                ident(o.name.as_deref().unwrap_or(""), o.line, o.col)?,
                self.expr(&o.value, 0)?
            ));
        }
        if let Some(path) = self.panel_of.get(&(p as *const Param)) {
            if !path.is_empty() {
                parts.push(format!("panel={}", panel_name(path)));
            }
        }
        let mut text = p.type_name.clone();
        if !parts.is_empty() {
            text = format!("{}({})", text, parts.join(", "));
        }
        if let Some((lo, hi)) = &p.range {
            let lo = lo
                .as_ref()
                .map(|e| self.expr(e, 0))
                .transpose()?
                .unwrap_or_default();
            let hi = hi
                .as_ref()
                .map(|e| self.expr(e, 0))
                .transpose()?
                .unwrap_or_default();
            text = format!("{}[{}:{}]", text, lo, hi);
        }
        Ok(text)
    }

    fn outputs_flat(&self, outputs: &[Param], single: bool) -> R<String> {
        if single {
            let o = &outputs[0];
            return self.type_flat(o, o.name != o.type_name);
        }
        let mut parts = Vec::new();
        for o in outputs {
            let t = self.type_flat(o, false)?;
            let t = match &o.alias {
                Some(a) => format!("{}.item({}, alias={})", HELPERS, t, pystr(a)),
                None => t,
            };
            parts.push(format!("{}: {}", pystr(&o.name), t));
        }
        Ok(format!("{{{}}}", parts.join(", ")))
    }

    // Layout: a line too long breaks its outermost call, tuple or pipe, one item per line

    /// (origin, text) lines of an expression: one line when it fits, else its outermost call,
    /// tuple or pipe broken one item per line. `origin` is the .bn line of the item, 0 for a
    /// closing bracket.
    fn lines(&self, lead: &str, e: &Expr, tail: &str, pad: &str, statement: bool) -> R<Lines> {
        let at = e.line();
        let flat = self.expr(e, 0)?;
        let fits = len(pad) + len(lead) + len(&flat) + len(tail) <= WIDTH;
        if statement && matches!(e, Expr::Pipe(_)) && !fits {
            let mut steps = Vec::new();
            let mut head = e;
            while let Expr::Pipe(p) = head {
                steps.push(&*p.call);
                head = &p.left;
            }
            let inner = format!("{}{}", pad, INDENT);
            let mut out = vec![(at, format!("{}{}(", pad, lead))];
            if self.flat(head)?.1 < SHIFT {
                out.push((head.line(), format!("{}({})", inner, self.expr(head, 0)?)));
            } else {
                out.extend(self.lines("", head, "", &inner, false)?);
            }
            for s in steps.iter().rev() {
                out.extend(self.lines(">> ", s, "", &inner, false)?);
            }
            out.push((0, format!("{}){}", pad, tail)));
            return Ok(out);
        }
        if fits {
            return Ok(vec![(at, format!("{}{}{}{}", pad, lead, flat, tail))]);
        }
        let inner = format!("{}{}", pad, INDENT);
        if let (true, Expr::Cond(c)) = (statement, e) {
            return Ok(vec![
                (at, format!("{}{}(", pad, lead)),
                (
                    c.then.line(),
                    format!("{}{}", inner, self.expr(&c.then, IF + 1)?),
                ),
                (
                    c.cond.line(),
                    format!("{}if {}", inner, self.expr(&c.cond, IF + 1)?),
                ),
                (
                    c.orelse.line(),
                    format!("{}else {}", inner, self.expr(&c.orelse, IF)?),
                ),
                (0, format!("{}){}", pad, tail)),
            ]);
        }
        if let Expr::Call(c) = e {
            if c.outputs.is_none() && !c.args.is_empty() {
                let mut out = vec![(at, format!("{}{}{}(", pad, lead, self.callee(c)?))];
                let mut odd: Lines = Vec::new();
                let flush = |out: &mut Lines, odd: &mut Lines| {
                    if !odd.is_empty() {
                        out.push((0, format!("{}**{{", inner)));
                        for (o, t) in odd.drain(..) {
                            out.push((o, format!("{}{}{},", inner, INDENT, t)));
                        }
                        out.push((0, format!("{}}},", inner)));
                    }
                };
                for a in &c.args {
                    let v = self.item_value(a)?;
                    let plain = v == self.expr(&a.value, 0)?;
                    let o = a.value.line();
                    match &a.name {
                        None => {
                            if plain {
                                out.extend(self.lines("", &a.value, ",", &inner, false)?);
                            } else {
                                out.push((o, format!("{}{},", inner, v)));
                            }
                        }
                        Some(n) if is_identifier(n) => {
                            flush(&mut out, &mut odd);
                            let n = ident(n, a.line, a.col)?;
                            if plain {
                                out.extend(self.lines(
                                    &format!("{}=", n),
                                    &a.value,
                                    ",",
                                    &inner,
                                    false,
                                )?);
                            } else {
                                out.push((o, format!("{}{}={},", inner, n, v)));
                            }
                        }
                        Some(n) => odd.push((o, format!("{}: {}", pystr(n), v))),
                    }
                }
                flush(&mut out, &mut odd);
                out.push((0, format!("{}){}", pad, tail)));
                return Ok(out);
            }
        }
        if let Expr::Tuple(t) = e {
            if t.items.len() > 1 {
                let mut out = vec![(at, format!("{}{}(", pad, lead))];
                for i in &t.items {
                    out.extend(self.lines("", i, ",", &inner, false)?);
                }
                out.push((0, format!("{}){}", pad, tail)));
                return Ok(out);
            }
        }
        Ok(vec![(at, format!("{}{}{}{}", pad, lead, flat, tail))])
    }

    // Statements

    fn statements(&self, body: &[Stmt], pad: &str) -> R<Lines> {
        let mut out = Vec::new();
        for s in body {
            out.extend(self.statement(s, pad)?);
        }
        Ok(out)
    }

    fn block(&self, body: &[Stmt], pad: &str) -> R<Lines> {
        let inner = format!("{}{}", pad, INDENT);
        let out = self.statements(body, &inner)?;
        Ok(if out.is_empty() {
            vec![(0, format!("{}pass", inner))]
        } else {
            out
        })
    }

    fn statement(&self, s: &Stmt, pad: &str) -> R<Lines> {
        match s {
            Stmt::Assign(a) => match &a.value {
                AssignValue::BodyCall(b) => {
                    let call = Expr::Call(Call {
                        name: b.name.clone(),
                        args: b.args.clone(),
                        line: b.line,
                        col: b.col,
                        outputs: None,
                        single_output: false,
                        type_args: None,
                        settings: b.settings.clone(),
                    });
                    let mut out = first_at(a.line, self.lines("@", &call, "", pad, false)?);
                    out.push((
                        a.line,
                        format!("{}def {}():", pad, ident(&a.name, a.line, a.col)?),
                    ));
                    out.extend(self.block(&b.body, pad)?);
                    Ok(out)
                }
                AssignValue::NamelessGraph(g) => {
                    let head = self.def_lines(
                        &a.name,
                        &g.params,
                        &g.outputs,
                        g.single_output,
                        pad,
                        a.line,
                        a.col,
                        None,
                    )?;
                    let mut out: Lines = head.into_iter().map(|t| (a.line, t)).collect();
                    out.extend(self.block(&g.body, pad)?);
                    Ok(out)
                }
                AssignValue::Expr(e) => {
                    let mut lead = ident(&a.name, a.line, a.col)?;
                    if let Some(look) = &a.look {
                        lead = format!("{}: {}", lead, self.look(look));
                    }
                    lead.push_str(" = ");
                    Ok(first_at(a.line, self.lines(&lead, e, "", pad, true)?))
                }
            },
            Stmt::Return(r) => {
                if let Some(look) = &r.look {
                    // `return bn.look(value, "Label", "#e73", hide=True)`
                    let text = self.look(look);
                    let inner = &text[HELPERS.len() + ".look(".len()..text.len() - 1];
                    let lead = format!("return {}.look(", HELPERS);
                    let tail = if inner.is_empty() {
                        ")".to_string()
                    } else {
                        format!(", {})", inner)
                    };
                    return match &r.value {
                        ReturnValue::Record(rec) => Ok(vec![(
                            r.line,
                            format!("{}{}{}{}", pad, lead, self.record_flat(rec)?, tail),
                        )]),
                        ReturnValue::Expr(e) => {
                            Ok(first_at(r.line, self.lines(&lead, e, &tail, pad, true)?))
                        }
                    };
                }
                match &r.value {
                    ReturnValue::Record(rec) => {
                        let parts = rec
                            .fields
                            .iter()
                            .map(|f| {
                                Ok(format!(
                                    "{}: {}",
                                    pystr(f.name.as_deref().unwrap_or("")),
                                    self.item_value(f)?
                                ))
                            })
                            .collect::<R<Vec<_>>>()?;
                        let flat = format!("{}return {{{}}}", pad, parts.join(", "));
                        if len(&flat) <= WIDTH {
                            return Ok(vec![(r.line, flat)]);
                        }
                        let mut out = vec![(r.line, format!("{}return {{", pad))];
                        for p in parts {
                            out.push((r.line, format!("{}{}{},", pad, INDENT, p)));
                        }
                        out.push((r.line, format!("{}}}", pad)));
                        Ok(out)
                    }
                    ReturnValue::Expr(e) => {
                        Ok(first_at(r.line, self.lines("return ", e, "", pad, true)?))
                    }
                }
            }
            Stmt::Frame(f) => {
                let mut args: Vec<String> = f.label.iter().map(|l| pystr(l)).collect();
                if f.label.is_none() && f.color.is_some() {
                    args.push("None".to_string());
                }
                if f.continued {
                    args.push("...".to_string());
                } else if let Some(c) = &f.color {
                    args.push(pystr(c));
                }
                let mut out = vec![(
                    f.line,
                    format!("{}with {}.frame({}):", pad, HELPERS, args.join(", ")),
                )];
                out.extend(self.block(&f.body, pad)?);
                Ok(out)
            }
        }
    }

    fn record_flat(&self, rec: &Record) -> R<String> {
        let parts = rec
            .fields
            .iter()
            .map(|f| {
                Ok(format!(
                    "{}: {}",
                    pystr(f.name.as_deref().unwrap_or("")),
                    self.item_value(f)?
                ))
            })
            .collect::<R<Vec<_>>>()?;
        Ok(format!("{{{}}}", parts.join(", ")))
    }

    fn look(&self, look: &Look) -> String {
        let mut parts = Vec::new();
        if let Some(l) = &look.label {
            parts.push(pystr(l));
        }
        if let Some(c) = &look.color {
            parts.push(pystr(c));
        }
        for f in &look.flags {
            parts.push(format!("{}=True", f));
        }
        format!("{}.look({})", HELPERS, parts.join(", "))
    }

    #[allow(clippy::too_many_arguments)]
    fn def_lines(
        &self,
        name: &str,
        params: &[Param],
        outputs: &[Param],
        single: bool,
        pad: &str,
        line: usize,
        col: usize,
        graph: Option<&Graph>,
    ) -> R<Vec<String>> {
        let mut ps = params
            .iter()
            .map(|p| self.param_flat(p))
            .collect::<R<Vec<_>>>()?;
        let ret = if outputs.is_empty() && !single {
            String::new()
        } else {
            format!(" -> {}", self.outputs_flat(outputs, single)?)
        };
        let mut tp = String::new();
        if let Some(g) = graph.filter(|g| !g.type_params.is_empty()) {
            let parts: Vec<String> = g
                .type_params
                .iter()
                .map(|t| {
                    format!(
                        "{}: ({}{})",
                        t.name,
                        t.types.join(", "),
                        if t.types.len() == 1 { "," } else { "" }
                    )
                })
                .collect();
            tp = format!("[{}]", parts.join(", "));
        }
        // Python takes no input without a default after one with: a lone `*` first lifts that rule
        let mut seen = false;
        for p in params {
            if p.default.is_some() {
                seen = true;
            } else if seen {
                ps.insert(0, "*".to_string());
                break;
            }
        }
        let fname = ident(name, line, col)?;
        let one = format!("{}def {}{}({}){}:", pad, fname, tp, ps.join(", "), ret);
        if len(&one) <= WIDTH || ps.is_empty() {
            return Ok(vec![one]);
        }
        let mut out = vec![format!("{}def {}{}(", pad, fname, tp)];
        for p in ps {
            out.push(format!("{}{}{},", pad, INDENT, p));
        }
        out.push(format!("{}){}:", pad, ret));
        Ok(out)
    }

    fn param_flat(&self, p: &Param) -> R<String> {
        let (ident_, named) = match &p.alias {
            Some(a) => (a.clone(), true),
            None => {
                let i = if is_bare(&p.name) && is_identifier(&p.name) {
                    p.name.clone()
                } else {
                    key(&p.name)
                };
                let named = i != p.name;
                (i, named)
            }
        };
        let mut text = format!(
            "{}: {}",
            ident(&ident_, p.line, p.col)?,
            self.type_flat(p, named)?
        );
        if let Some(d) = &p.default {
            text = format!("{} = {}", text, self.expr(d, 0)?);
        }
        Ok(text)
    }

    /// `panels=[…]`, and the panel of each input or output, kept for its `panel=` option. Each panel
    /// takes `at=`, its rank among the items of what holds it, when the reader would not find its
    /// place from the inputs alone.
    fn panels(
        &mut self,
        tree: &[ParamTreeItem],
        flat: &[Param],
        word: &str,
    ) -> R<Vec<(String, Vec<String>)>> {
        // (path, panel, rank among the items of what holds it)
        let mut decls: Vec<(Vec<String>, &Panel, usize)> = Vec::new();
        let mut paths: Vec<Vec<String>> = Vec::new();
        fn walk<'t>(
            items: &'t [ParamTreeItem],
            path: &[String],
            decls: &mut Vec<(Vec<String>, &'t Panel, usize)>,
            paths: &mut Vec<Vec<String>>,
        ) {
            for (k, i) in items.iter().enumerate() {
                match i {
                    ParamTreeItem::Panel(p) => {
                        let mut here = path.to_vec();
                        here.push(p.name.clone());
                        decls.push((here.clone(), p, k));
                        walk(&p.items, &here, decls, paths);
                    }
                    ParamTreeItem::Param(_) => paths.push(path.to_vec()),
                }
            }
        }
        walk(tree, &[], &mut decls, &mut paths);
        // The tree holds copies: an input is found again by its place among the flat ones
        let order = crate::ast::flatten(tree);
        let mut used = HashSet::new();
        for (p, path) in order.iter().zip(paths) {
            if let Some(k) = flat
                .iter()
                .enumerate()
                .position(|(k, q)| !used.contains(&k) && q == p)
            {
                used.insert(k);
                self.panel_of.insert(&flat[k] as *const Param, path);
            }
        }
        if decls.is_empty() {
            return Ok(Vec::new());
        }
        let placed: Vec<Option<Vec<String>>> = flat
            .iter()
            .map(|p| {
                self.panel_of
                    .get(&(p as *const Param))
                    .filter(|path| !path.is_empty())
                    .cloned()
            })
            .collect();
        let inferred = super::read::place(
            flat,
            &placed,
            &decls
                .iter()
                .map(|(path, p, _)| (path.clone(), p.options.clone(), p.line, p.col, None))
                .collect::<Vec<_>>(),
        )?;
        let ranked = !same_tree(&inferred, tree);
        let mut parts = Vec::new();
        for (path, panel, k) in decls {
            let mut args = vec![panel_name(&path)];
            for o in &panel.options {
                args.push(format!(
                    "{}={}",
                    ident(o.name.as_deref().unwrap_or(""), o.line, o.col)?,
                    self.expr(&o.value, 0)?
                ));
            }
            if ranked {
                args.push(format!("at={}", k));
            }
            parts.push(format!("{}.panel({})", HELPERS, args.join(", ")));
        }
        Ok(vec![(word.to_string(), parts)])
    }

    fn graph(&mut self, g: &Graph) -> R<Lines> {
        let k = key(&g.name);
        self.panel_of.clear();
        let mut panels = Vec::new();
        if let Some(t) = &g.param_tree {
            panels.extend(self.panels(t, &g.params, "panels")?);
        }
        if let Some(t) = &g.output_tree {
            panels.extend(self.panels(t, &g.outputs, "output_panels")?);
        }
        let mut dec_args = Vec::new();
        if k != g.name {
            dec_args.push(pystr(&g.name));
        }
        for a in &g.settings {
            dec_args.push(format!(
                "{}={}",
                ident(a.name.as_deref().unwrap_or(""), a.line, a.col)?,
                self.expr(&a.value, 0)?
            ));
        }
        let mut out: Lines = decorator(&g.kind, &dec_args, &panels)
            .into_iter()
            .map(|t| (g.line, t))
            .collect();
        for t in self.def_lines(
            &k,
            &g.params,
            &g.outputs,
            g.single_output,
            "",
            g.line,
            g.col,
            Some(g),
        )? {
            out.push((g.line, t));
        }
        if let Some(d) = &g.description {
            let line = if g.description_line > 0 {
                g.description_line
            } else {
                g.line
            };
            out.push((
                line,
                format!(
                    "{}\"\"\"{}\"\"\"",
                    INDENT,
                    d.replace('\\', "\\\\").replace("\"\"\"", "\\\"\\\"\\\"")
                ),
            ));
        }
        let body = self.statements(&g.body, INDENT)?;
        if body.is_empty() && g.description.is_none() {
            out.push((0, format!("{}pass", INDENT)));
        }
        out.extend(body);
        Ok(out)
    }

    /// One line per use: `import m as a`, `from m import x, y`, `m = bn.use("path")`, and for a use
    /// that is two of them, both on its line, which the reader merges back:
    /// `import m as a; from m import x, y`.
    fn uses(&self) -> R<Lines> {
        let mut out = Vec::new();
        for u in &self.file.uses {
            let (line, col) = (u.line, u.col);
            let names = u.names.as_ref().filter(|n| !n.is_empty());
            let mut parts = Vec::new();
            if let Some(source) = &u.source {
                let bound = u.alias.as_deref().unwrap_or(&u.name);
                let mut text = format!(
                    "{} = {}.use({}",
                    ident(bound, line, col)?,
                    HELPERS,
                    pystr(source)
                );
                if u.alias.is_some() {
                    text = format!("{}, name={}", text, pystr(&u.name));
                }
                text.push(')');
                parts.push(text);
                ident(&u.name, line, col)?;
            } else if u.alias.is_some() || names.is_none() {
                let mut text = format!("import {}", ident(&u.name, line, col)?);
                if let Some(a) = &u.alias {
                    text = format!("{} as {}", text, ident(a, line, col)?);
                }
                parts.push(text);
            }
            if let Some(names) = names {
                let names = names
                    .iter()
                    .map(|n| ident(n, line, col))
                    .collect::<R<Vec<_>>>()?;
                parts.push(format!(
                    "from {} import {}",
                    ident(&u.name, line, col)?,
                    names.join(", ")
                ));
            }
            out.push((line, parts.join("; ")));
        }
        Ok(out)
    }

    /// The (origin, text) lines of the file, without comments
    pub fn printed(&mut self) -> R<Lines> {
        let mut out = self.uses()?;
        let file = self.file;
        for g in &file.graphs {
            if !out.is_empty() {
                out.push((0, String::new()));
                out.push((0, String::new()));
            }
            out.extend(self.graph(g)?);
        }
        Ok(out)
    }
}

/// Two panel trees hold the same inputs and panels, in the same order
fn same_tree(a: &[ParamTreeItem], b: &[ParamTreeItem]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (x, y) {
            (ParamTreeItem::Panel(x), ParamTreeItem::Panel(y)) => {
                x.name == y.name && same_tree(&x.items, &y.items)
            }
            (ParamTreeItem::Param(x), ParamTreeItem::Param(y)) => x == y,
            _ => false,
        })
}

/// A graph's decorator: on one line when it fits, else one argument per line, and a list of panels
/// that does not fit on its line one panel per line
fn decorator(kind: &str, args: &[String], panels: &[(String, Vec<String>)]) -> Vec<String> {
    let lists: Vec<String> = panels
        .iter()
        .map(|(word, texts)| format!("{}=[{}]", word, texts.join(", ")))
        .collect();
    if args.is_empty() && lists.is_empty() {
        return vec![format!("@{}", kind)];
    }
    let all: Vec<String> = args.iter().chain(&lists).cloned().collect();
    let flat = format!("@{}({})", kind, all.join(", "));
    if len(&flat) <= WIDTH {
        return vec![flat];
    }
    let mut out = vec![format!("@{}(", kind)];
    out.extend(args.iter().map(|a| format!("{}{},", INDENT, a)));
    for ((word, texts), text) in panels.iter().zip(&lists) {
        if len(INDENT) + len(text) < WIDTH {
            out.push(format!("{}{},", INDENT, text));
        } else {
            out.push(format!("{}{}=[", INDENT, word));
            out.extend(texts.iter().map(|t| format!("{}{}{},", INDENT, INDENT, t)));
            out.push(format!("{}],", INDENT));
        }
    }
    out.push(")".to_string());
    out
}

fn panel_name(path: &[String]) -> String {
    if path.len() == 1 {
        pystr(&path[0])
    } else {
        format!(
            "({})",
            path.iter().map(|p| pystr(p)).collect::<Vec<_>>().join(", ")
        )
    }
}

/// A statement's lines: its first one comes from the statement's own line
fn first_at(line: usize, mut lines: Lines) -> Lines {
    if let Some(first) = lines.first_mut() {
        first.0 = line;
    }
    lines
}

/// Put the comments of the source back into printed (origin, text) lines, `origin` being the
/// source line of the code. A comment on its own line goes before the first line whose code came
/// after it; one after code goes at the end of the last line of that code. A blank line of the
/// source before a comment or a statement stays.
pub fn place_comments(
    lines: &Lines,
    comments: &[(usize, usize, String)],
    rows: &[&str],
    mark: &str,
    cut: usize,
) -> String {
    let own = |line: usize, col: usize| -> bool {
        rows.get(line - 1).is_some_and(|r| {
            r.chars()
                .take(col - 1)
                .collect::<String>()
                .trim()
                .is_empty()
        })
    };
    let text = |t: &str| -> String {
        format!(
            "{}{}",
            mark,
            t.chars().skip(cut).collect::<String>().trim_end()
        )
    };
    let mut alone: Vec<&(usize, usize, String)> = Vec::new();
    let mut trailing: HashMap<usize, Vec<String>> = HashMap::new();
    for c in comments {
        if own(c.0, c.1) {
            alone.push(c);
        } else {
            match lines
                .iter()
                .enumerate()
                .filter(|(_, (o, _))| *o > 0 && *o <= c.0)
                .map(|(k, _)| k)
                .next_back()
            {
                Some(at) => trailing.entry(at).or_default().push(text(&c.2)),
                None => alone.push(c),
            }
        }
    }
    alone.sort_by_key(|c| c.0);
    let blank = |line: usize| line >= 2 && rows.get(line - 2).is_some_and(|r| r.trim().is_empty());
    let indent = |t: &str| -> String { t[..t.len() - t.trim_start().len()].to_string() };
    let mut out: Vec<String> = Vec::new();
    let mut j = 0;
    let mut last = 0;
    let gap = |out: &mut Vec<String>, line: usize, last: usize| {
        // The source has a blank line just above, and nothing printed stands in for it
        if blank(line)
            && last + 1 < line
            && out
                .last()
                .is_some_and(|l| !l.trim().is_empty() && !l.ends_with(':'))
        {
            out.push(String::new());
        }
    };
    for (k, (origin, t)) in lines.iter().enumerate() {
        if *origin > 0 {
            while j < alone.len() && alone[j].0 < *origin {
                let c = alone[j];
                gap(&mut out, c.0, last);
                // A comment closing a block keeps the block's indent, not the next line's
                let next_indent = rows
                    .get(origin - 1)
                    .map_or(0, |r| r.len() - r.trim_start().len());
                let deeper =
                    c.1 - 1 > next_indent && out.last().is_some_and(|l| !l.trim().is_empty());
                let pad = if deeper {
                    indent(out.last().unwrap())
                } else if !t.trim().is_empty() {
                    indent(t)
                } else {
                    String::new()
                };
                out.push(format!("{}{}", pad, text(&c.2)));
                last = c.0;
                j += 1;
            }
            gap(&mut out, *origin, last);
            last = last.max(*origin);
        }
        let mut line = t.clone();
        if let Some(tr) = trailing.get(&k) {
            for c in tr {
                line.push_str("  ");
                line.push_str(c);
            }
        }
        out.push(line);
    }
    for c in &alone[j..] {
        gap(&mut out, c.0, last);
        out.push(text(&c.2));
        last = c.0;
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}
