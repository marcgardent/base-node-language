use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::errors::BnError;
use crate::lexer::tokenize_with;
use crate::parser::parse_with;
use crate::syntax::Syntax;
use crate::tokens::{Token, TokenKind};

const WIDTH: usize = 100;

/// The words a .bny text keeps beside .bn's: its booleans, its conditional, its empty block.
const BNY_RESERVED: [&str; 5] = ["True", "False", "if", "else", "pass"];

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn precedence(op: &str) -> usize {
    match op {
        // `with` is as strong as `|>`
        "|>" | "with" => 1,
        "or" | "xor" => 2,
        "and" => 3,
        "not" => 4,
        "<" | "<=" | ">" | ">=" | "==" | "!=" => 5,
        "+" | "-" => 6,
        "*" | "/" | "⋅" | "×" => 7,
        _ => 0,
    }
}

/// Writes a tree as a .bn text, or as a .bny: the same layout, its blocks by indentation, its
/// pipe `>>`, its ternary `a if c else b`, its booleans and colors as Python's
/// (python/base_node/printer.py, the same).
pub(crate) struct Printer {
    bny: bool,
    indent: &'static str,
    pipe: &'static str,
    /// A block opens with ` {` and ends with `}` on a line of its own; in .bny, with `:` and its
    /// indentation alone.
    opens: &'static str,
    /// How far in from the header its parameters go, one per line: Python's hanging indent.
    param_step: &'static str,
    /// The first name with no spelling in the syntax, a .bn key that .bny keeps as a word.
    unwritable: RefCell<Option<String>>,
}

/// The lines printed so far: origin in the source, text (None for the end of a .bny block), and
/// whether the line may follow a kept blank line.
type Printed = Vec<(usize, Option<String>, bool)>;
/// Ends a block: (printed, ends, origin, pad, empty).
type Close<'a> = dyn Fn(&mut Printed, &mut HashMap<usize, String>, usize, &str, bool) + 'a;
/// The lines of one item of a list: (item, pad, tail).
type Item<'a, T> = dyn Fn(&T, &str, &str) -> Vec<(usize, String)> + 'a;

/// The canonical .bn text of `source`, its comments and blank lines kept.
pub fn format_source(source: &str, filename: &str) -> Result<String, BnError> {
    format_source_with(source, filename, Syntax::Bn, Syntax::Bn)
}

/// The canonical text of a source in `syntax`, printed in `to`: a .bn becomes its .bny and back,
/// comments and blank lines kept. Fails when the source does not parse, or when it holds a name
/// with no spelling in `to` (a .bn name `if` in a .bny).
pub fn format_source_with(
    source: &str,
    filename: &str,
    syntax: Syntax,
    to: Syntax,
) -> Result<String, BnError> {
    let file = parse_with(source, filename, syntax)?;
    let p = Printer::new(to);
    let rows: Vec<&str> = source.split('\n').collect();

    let comments: Vec<Token> = tokenize_with(source, filename, false, syntax)?
        .into_iter()
        .filter(|t| t.kind == TokenKind::Comment)
        .map(|c| respell(c, syntax, to))
        .collect();

    let mut alone = HashSet::new();
    for c in &comments {
        if c.line <= rows.len() {
            let row = rows[c.line - 1];
            let prefix: String = row.chars().take(c.col - 1).collect();
            if prefix.trim().is_empty() {
                alone.insert(c.line);
            }
        }
    }

    // (origin, text, starts): `starts` marks a line that may follow a kept blank line. The end of
    // a .bny block is no line: its text is None, and `ends` keeps the indent of the block it closes
    let mut printed: Vec<(usize, Option<String>, bool)> = Vec::new();
    let mut ends: HashMap<usize, String> = HashMap::new();

    let close = |printed: &mut Printed,
                 ends: &mut HashMap<usize, String>,
                 origin: usize,
                 pad: &str,
                 empty: bool| {
        if !p.bny {
            printed.push((origin, Some(format!("{pad}}}")), false));
        } else if empty {
            // An empty frame holding comments: `pass` after them
            printed.push((origin, Some(format!("{pad}{}pass", p.indent)), false));
        } else {
            ends.insert(printed.len(), format!("{pad}{}", p.indent));
            printed.push((origin, None, false));
        }
    };

    fn walk(
        p: &Printer,
        statements: &[Stmt],
        pad: &str,
        alone: &HashSet<usize>,
        printed: &mut Printed,
        ends: &mut HashMap<usize, String>,
        close: &Close<'_>,
    ) {
        let inner_pad = format!("{}{}", pad, p.indent);
        for s in statements {
            match s {
                Stmt::Frame(f)
                    if !f.body.is_empty() || alone.iter().any(|&n| f.line < n && n < f.end) =>
                {
                    // An empty frame holding comments keeps its braces apart, around them
                    printed.push((f.line, Some(format!("{}{}", pad, p.frame_head(f))), true));
                    walk(p, &f.body, &inner_pad, alone, printed, ends, close);
                    close(printed, ends, f.end, pad, f.body.is_empty());
                }
                Stmt::Assign(a) if a.value.body().is_some() => {
                    for (k, (o, t)) in p
                        .body_head(&a.name, &a.value, pad, a.line)
                        .into_iter()
                        .enumerate()
                    {
                        printed.push((o, Some(t), k == 0));
                    }
                    let (inner_body, end) = a.value.body().expect("a body");
                    walk(p, inner_body, &inner_pad, alone, printed, ends, close);
                    close(printed, ends, end, pad, false);
                }
                _ => {
                    for (k, (o, t)) in p.format_statement(s, pad).into_iter().enumerate() {
                        printed.push((o, Some(t), k == 0));
                    }
                }
            }
        }
    }

    let blank_fn = |line: usize| -> bool {
        1 <= line && line <= rows.len() && rows[line - 1].trim().is_empty()
    };

    // Sorted, each use keeps its own line, and so its trailing comment. The comments on their own
    // lines between two uses go with the use under them; the ones above the first use stay at the
    // head of the file. The blank lines between uses stay where they were: the n-th use printed
    // follows a blank line when the n-th use of the source did, but comments brought up first
    // keep a blank line from the head comments of the file.
    let mut gap: HashMap<usize, bool> = HashMap::new();
    let mut moved: HashSet<usize> = HashSet::new();
    let mut last_printed: HashMap<usize, usize> = HashMap::new();
    let mut in_order: Vec<&Use> = file.uses.iter().collect();
    in_order.sort_by_key(|u| u.line);
    let mut above: HashMap<usize, Vec<(usize, String)>> = HashMap::new();
    for (i, u) in in_order.iter().enumerate() {
        let group: Vec<(usize, String)> = match i.checked_sub(1) {
            Some(prev) => comments
                .iter()
                .filter(|c| {
                    alone.contains(&c.line) && in_order[prev].line < c.line && c.line < u.line
                })
                .map(|c| (c.line, c.text.trim_end().to_string()))
                .collect(),
            None => Vec::new(),
        };
        moved.extend(group.iter().map(|(l, _)| *l));
        above.insert(u.line, group);
    }
    for (n, u) in sorted_uses(&file.uses).iter().enumerate() {
        let source_nth = in_order[n];
        let first_line = above[&source_nth.line]
            .first()
            .map_or(source_nth.line, |(l, _)| *l);
        let group = &above[&u.line];
        gap.insert(
            printed.len(),
            (n == 0 && !group.is_empty()) || blank_fn(first_line - 1),
        );
        for (l, t) in group {
            printed.push((*l, Some(t.clone()), true));
        }
        for (k, (o, t)) in p.format_use(u).into_iter().enumerate() {
            printed.push((o, Some(t), k == 0));
        }
        last_printed.insert(u.line, printed.len() - 1);
    }
    if !file.uses.is_empty() {
        let max_line = file.uses.iter().map(|u| u.line).max().unwrap_or(1);
        printed.push((max_line, Some(String::new()), false));
    }

    // The graphs and the types, in source order: a blank line around each graph, and between two
    // types where the source has one
    let declarations = file.declarations();
    let mut before: Option<&Declaration> = None;
    for d in &declarations {
        if let Some(b) = before {
            if !(matches!(b, Declaration::Type(_)) && matches!(d, Declaration::Type(_))) {
                printed.push((b.end(), Some(String::new()), false));
            }
        }
        before = Some(d);
        let g = match d {
            Declaration::Type(t) => {
                for (k, (o, t)) in p.format_type(t).into_iter().enumerate() {
                    printed.push((o, Some(t), k == 0));
                }
                continue;
            }
            Declaration::Graph(g) => g,
        };
        for (k, (o, t)) in p.format_header(g).into_iter().enumerate() {
            printed.push((o, Some(t), k == 0));
        }
        for (o, t) in p.description(g) {
            printed.push((o, Some(t), true));
        }
        walk(
            &p,
            &g.body,
            p.indent,
            &alone,
            &mut printed,
            &mut ends,
            &close,
        );
        close(&mut printed, &mut ends, g.end, "", false);
    }
    p.written(filename)?;

    let mut own = Vec::new();
    let mut trailing: HashMap<usize, Vec<String>> = HashMap::new();
    let code = |t: &Option<String>| t.as_ref().is_some_and(|t| !t.is_empty());

    let uses_end = declarations.first().map_or(rows.len() + 1, |d| d.line());
    for c in &comments {
        let text = c.text.trim_end().to_string();
        if moved.contains(&c.line) {
            continue;
        }
        if !alone.contains(&c.line) {
            // After code: at the end of the printed line that code went to
            // (its own line first: sorted uses are printed out of order)
            let on = printed
                .iter()
                .enumerate()
                .filter(|(_, (o, t, _))| *o == c.line && code(t))
                .map(|(k, _)| k)
                .next_back();
            let within = file
                .uses
                .iter()
                .map(|u| u.line)
                .filter(|&l| l <= c.line && c.line < uses_end)
                .max();
            let at = if let Some(k) = on {
                k
            } else if let Some(l) = within {
                // On a later line of a use split over several: at the end of that use
                last_printed[&l]
            } else {
                printed
                    .iter()
                    .enumerate()
                    .filter(|(_, (o, t, _))| *o <= c.line && code(t))
                    .map(|(k, _)| k)
                    .next_back()
                    .unwrap_or(0)
            };
            trailing.entry(at).or_default().push(text);
        } else {
            own.push((c.line, text));
        }
    }

    let mut out: Vec<String> = Vec::new();
    let opener = if p.bny { ':' } else { '{' };

    let mut emit = |origin: usize, text: String, starts: bool, after_blank: Option<bool>| {
        if starts
            && !out.is_empty()
            && !out.last().unwrap().is_empty()
            && !out.last().unwrap().ends_with(opener)
            && after_blank.unwrap_or_else(|| blank_fn(origin - 1))
        {
            out.push(String::new());
        }
        out.push(text);
    };

    let mut j = 0;
    for (k, (origin, text, starts)) in printed.into_iter().enumerate() {
        // A comment on its own line goes before the first line whose code came after it
        while j < own.len() && own[j].0 < origin {
            let (line, comment) = &own[j];
            let pad = match &text {
                Some(t) => indent(t, p.indent),
                None => ends[&k].clone(),
            };
            emit(*line, format!("{}{}", pad, comment), true, None);
            j += 1;
        }
        let Some(text) = text else { continue };
        let line_text = if let Some(tr) = trailing.get(&k) {
            let mut parts = vec![text];
            parts.extend(tr.clone());
            parts.join("  ")
        } else {
            text
        };
        emit(origin, line_text, starts, gap.get(&k).copied());
    }

    while j < own.len() {
        let (line, comment) = &own[j];
        emit(*line, comment.clone(), true, None);
        j += 1;
    }

    let mut result = out.join("\n");
    result.push('\n');
    Ok(result)
}

fn indent(text: &str, step: &str) -> String {
    let stripped = text.trim_start();
    let pad = &text[..text.len() - stripped.len()];
    // Before a closing brace, the comment belongs to the block it closes
    if stripped == "}" {
        format!("{}{}", pad, step)
    } else {
        pad.to_string()
    }
}

/// A comment token of a text in `syntax` as the text in `to` writes it: `// x` is `# x`.
fn respell(c: Token, syntax: Syntax, to: Syntax) -> Token {
    if syntax == to {
        return c;
    }
    let text = format!("{}{}", to.comment(), &c.text[syntax.comment().len()..]);
    Token::new(c.kind, text, c.line, c.col, c.width)
}

/// The .bn text of a tree.
pub fn format_file(file: &File) -> String {
    Printer::new(Syntax::Bn).format_file(file)
}

/// The text of a tree in `syntax`; fails when it holds a name with no spelling there (a .bn name
/// `if` in a .bny).
pub fn format_file_in(file: &File, syntax: Syntax) -> Result<String, BnError> {
    let p = Printer::new(syntax);
    let text = p.format_file(file);
    p.written("<tree>")?;
    Ok(text)
}

/// A param as .bn writes it.
pub fn format_param(p: &Param) -> String {
    Printer::new(Syntax::Bn).format_param(p)
}

/// A statement as .bn writes it, indented by `pad`.
pub fn format_statement(s: &Stmt, pad: &str) -> Vec<(usize, String)> {
    Printer::new(Syntax::Bn).format_statement(s, pad)
}

/// A call's settings as .bn writes them, between its brackets.
pub fn format_settings(items: &[Setting]) -> String {
    Printer::new(Syntax::Bn).format_settings(items)
}

/// Arguments as .bn writes them, between their parentheses.
pub fn format_args(items: &[Arg]) -> String {
    Printer::new(Syntax::Bn).format_args(items)
}

/// An argument as .bn writes it.
pub fn format_arg(a: &Arg) -> String {
    Printer::new(Syntax::Bn).format_arg(a)
}

/// An expression as .bn writes it, `outer` the binding strength around it.
pub fn format_expr(e: &Expr, outer: usize) -> String {
    Printer::new(Syntax::Bn).format_expr(e, outer)
}

/// The text of a .bny docstring, between its triple quotes: a string's escapes, but its line breaks
/// as they are, and a quote escaped only where it would end the docstring.
fn docstring_quote(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '"' if i + 1 == chars.len() || chars[i + 1] == '"' => out.push_str("\\\""),
            '"' | '\n' => out.push(c),
            _ => {
                let q = quote(&c.to_string());
                out.push_str(&q[1..q.len() - 1]);
            }
        }
    }
    out
}

fn sorted_uses(uses: &[Use]) -> Vec<Use> {
    let mut out = uses.to_vec();
    out.sort_by(|a, b| {
        a.name.cmp(&b.name).then_with(|| {
            a.source
                .as_deref()
                .unwrap_or("")
                .cmp(b.source.as_deref().unwrap_or(""))
        })
    });
    out
}

/// A float as Python's `repr` spells it, so both printers write the same text: the shortest
/// digits that read back the same, with an exponent below 1e-4 and from 1e16 (`1e-05`, `1e+18`),
/// and `inf`, `-inf`, `nan` (of any sign).
fn float_repr(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v != 0.0 && v.is_finite() {
        let sci = format!("{:e}", v);
        if let Some((mantissa, exp)) = sci.split_once('e') {
            let exp: i32 = exp.parse().unwrap_or(0);
            if !(-4..16).contains(&exp) {
                let sign = if exp < 0 { '-' } else { '+' };
                return format!("{}e{}{:02}", mantissa, sign, exp.abs());
            }
        }
    }
    let mut s = format!("{}", v);
    if v.is_finite() && !s.contains('.') {
        s.push_str(".0");
    }
    s
}

/// What of a call or of a call with a body is printed before its closing parenthesis.
struct CallParts<'a> {
    /// With the types it is called with, when written
    name: &'a str,
    settings: &'a [Setting],
    args: &'a [Arg],
}

impl Printer {
    fn new(syntax: Syntax) -> Self {
        let bny = syntax == Syntax::Bny;
        Self {
            bny,
            indent: if bny { "    " } else { "  " },
            pipe: if bny { ">>" } else { "|>" },
            opens: if bny { ":" } else { " {" },
            // Parameters one per line: two levels of .bn, one of .bny
            param_step: "    ",
            unwritable: RefCell::new(None),
        }
    }

    /// The text of a tree.
    fn format_file(&self, file: &File) -> String {
        let mut parts = Vec::new();
        let head = sorted_uses(&file.uses)
            .iter()
            .flat_map(|u| self.format_use(u))
            .map(|(_, t)| format!("{}\n", t))
            .collect::<String>();
        if !head.is_empty() {
            parts.push(head);
        }
        let mut out = parts.join("\n");
        let mut before: Option<Declaration> = None;
        for d in file.declarations() {
            let types =
                matches!(before, Some(Declaration::Type(_))) && matches!(d, Declaration::Type(_));
            if !out.is_empty() && !types {
                out.push('\n');
            }
            let lines = match d {
                Declaration::Type(t) => self.format_type(t),
                Declaration::Graph(g) => {
                    let mut lines = self.format_header(g);
                    lines.extend(self.description(g));
                    for s in &g.body {
                        lines.extend(self.format_statement(s, self.indent));
                    }
                    lines.extend(self.end(g.end, ""));
                    lines
                }
            };
            for (_, t) in lines {
                out.push_str(&t);
                out.push('\n');
            }
            before = Some(d);
        }
        out
    }

    /// A record or an enum of the top of a file, as (origin, text) lines.
    fn format_type(&self, t: &TypeDecl) -> Vec<(usize, String)> {
        match t {
            TypeDecl::Record(r) => self.record_type(r),
            TypeDecl::Enum(e) => self.enum_type(e),
        }
    }

    /// Params one per line at `pad`, as a graph's inputs.
    fn params_per_line(&self, params: &[Param], pad: &str) -> Vec<(usize, String)> {
        let items: Vec<ParamTreeItem> = params.iter().cloned().map(ParamTreeItem::Param).collect();
        self.one_per_line(&items, pad)
    }

    /// `record Player(position: Vector, lives: Int = 3)`, one field per line when too long, as a
    /// graph's inputs.
    fn record_type(&self, r: &RecordType) -> Vec<(usize, String)> {
        let fields: Vec<String> = r.fields.iter().map(|f| self.format_param(f)).collect();
        let line = format!("record {}({})", r.name, fields.join(", "));
        if char_len(&line) <= WIDTH {
            return vec![(r.line, line)];
        }
        let mut lines = vec![(r.line, format!("record {}(", r.name))];
        lines.extend(self.params_per_line(&r.fields, self.param_step));
        lines.push((r.end, ")".to_string()));
        lines
    }

    /// `enum Mode(Idle, Walk)`, one case per line when too long; a case too long for its line has
    /// its fields one per line, one step further in.
    fn enum_type(&self, e: &EnumType) -> Vec<(usize, String)> {
        let cases: Vec<String> = e.cases.iter().map(|c| self.case(c)).collect();
        let line = format!("enum {}({})", e.name, cases.join(", "));
        if char_len(&line) <= WIDTH {
            return vec![(e.line, line)];
        }
        let step = self.param_step;
        let mut lines = vec![(e.line, format!("enum {}(", e.name))];
        for c in &e.cases {
            let flat = format!("{step}{},", self.case(c));
            match c.fields {
                Some(ref fields) if char_len(&flat) > WIDTH => {
                    lines.push((c.line, format!("{step}{}(", c.name)));
                    lines.extend(self.params_per_line(fields, &format!("{step}{step}")));
                    let last = fields.last().map_or(c.line, |f| f.line);
                    lines.push((last, format!("{step}),")));
                }
                _ => lines.push((c.line, flat)),
            }
        }
        if let Some(last) = lines.last_mut() {
            last.1.pop(); // the comma of the last case
        }
        lines.push((e.end, ")".to_string()));
        lines
    }

    /// `Idle`, or `Spawn(object: String, at: Vector)`: a case of an enum.
    fn case(&self, c: &EnumCase) -> String {
        match c.fields {
            Some(ref fields) => format!(
                "{}({})",
                c.name,
                fields
                    .iter()
                    .map(|f| self.format_param(f))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None => c.name.clone(),
        }
    }

    /// `Walk`, `Spawn(object, at)` or `_`: a case of a match and the fields it binds.
    fn case_head(&self, c: &MatchCase) -> String {
        match c.bindings {
            Some(ref names) => format!(
                "{}({})",
                c.name,
                names
                    .iter()
                    .map(|n| self.key(n))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None => c.name.clone(),
        }
    }

    /// Fails when the text printed held a name with no spelling in its syntax.
    fn written(&self, filename: &str) -> Result<(), BnError> {
        match self.unwritable.borrow().as_ref() {
            Some(n) => Err(BnError::new(
                filename,
                1,
                1,
                format!("'{n}' is a reserved word in .bny: rename it to write the text as .bny"),
            )),
            None => Ok(()),
        }
    }

    /// A name written as it is: an identifier, and no word of the text's syntax.
    fn is_bare(&self, n: &str) -> bool {
        is_bare(n) && !(self.bny && BNY_RESERVED.contains(&n))
    }

    /// A declared name: bare when the lexer reads it back as that name, else quoted.
    fn name_display(&self, n: &str) -> String {
        if self.is_bare(n) {
            n.to_string()
        } else {
            quote(n)
        }
    }

    /// An argument or socket name: bare when the lexer reads it back as that name, else quoted.
    fn label_display(&self, n: &str) -> String {
        self.name_display(n)
    }

    /// A name only its key writes, bound or referred to: a .bn key that .bny keeps as a word, `if`
    /// or `pass`, has no spelling there (`written` fails).
    fn key(&self, n: &str) -> String {
        if self.bny && BNY_RESERVED.contains(&n) {
            self.unwritable
                .borrow_mut()
                .get_or_insert_with(|| n.to_string());
        }
        n.to_string()
    }

    /// A call's name: `m::"Big Blend"` when what follows the module is not a chain of identifiers.
    fn call_name(&self, n: &str) -> String {
        match n.split_once("::") {
            Some((module, rest)) if !rest.split("::").all(|p| self.is_bare(p)) => {
                format!("{}::{}", module, quote(rest))
            }
            _ => self.key(n),
        }
    }

    /// A frame's or a look's color: `#teal`, `#e73` in .bn; `teal`, `0xe73` in .bny.
    fn color(&self, color: &str) -> String {
        if !self.bny {
            return color.to_string();
        }
        let word = color.strip_prefix('#').unwrap_or(color);
        let hex =
            (word.len() == 3 || word.len() == 6) && word.chars().all(|c| c.is_ascii_hexdigit());
        // No CSS name is made of hex digits alone: `teal` stays a name, `e73` is digits
        if hex {
            format!("0x{word}")
        } else {
            word.to_string()
        }
    }

    /// The line that closes a block: `}`, or none in .bny, whose indentation closes it.
    fn end(&self, origin: usize, pad: &str) -> Vec<(usize, String)> {
        if self.bny {
            Vec::new()
        } else {
            vec![(origin, format!("{pad}}}"))]
        }
    }

    /// A graph's description: a string first in its body, a docstring in .bny, its lines after the
    /// first at the body's indent, which reading takes off.
    fn description(&self, g: &Graph) -> Vec<(usize, String)> {
        let Some(desc) = g.description.as_ref() else {
            return Vec::new();
        };
        if !self.bny {
            return vec![(
                g.description_line,
                format!("{}{}", self.indent, quote(desc)),
            )];
        }
        let text = docstring_quote(desc);
        let mut lines: Vec<String> = Vec::new();
        for (i, r) in text.split('\n').enumerate() {
            lines.push(match (i, r.is_empty()) {
                (0, _) => format!("{}\"\"\"{}", self.indent, r),
                (_, true) => String::new(),
                _ => format!("{}{}", self.indent, r),
            });
        }
        if let Some(last) = lines.last_mut() {
            last.push_str("\"\"\"");
        }
        lines.into_iter().map(|l| (g.description_line, l)).collect()
    }

    /// The binding strength around the value a pipe passes on. Python binds `>>` tighter than a
    /// comparison, `not`, `and` and `or`: .bny writes their parentheses, `(a < b) >> f()`, so that
    /// none reads it the other way.
    fn pipe_head(&self, e: &Expr) -> usize {
        let plus = precedence("+");
        if self.bny && matches!(e, Expr::BinOp(_) | Expr::Not(_)) && self.parenthesized(e, plus) {
            plus
        } else {
            precedence("|>")
        }
    }

    fn format_use(&self, u: &Use) -> Vec<(usize, String)> {
        let tail = if let Some(ref src) = u.source {
            format!(" from {}", quote(src))
        } else {
            String::new()
        };
        let alias_str = if let Some(ref alias) = u.alias {
            format!(" as {}", alias)
        } else {
            String::new()
        };
        let names_str = if let Some(ref names) = u.names {
            format!(" ({})", names.join(", "))
        } else {
            String::new()
        };
        let line = format!("use {}{}{}{}", u.name, alias_str, names_str, tail);
        if char_len(&line) <= WIDTH || u.names.is_none() {
            return vec![(u.line, line)];
        }
        let mut lines = vec![(u.line, format!("use {}{} (", u.name, alias_str))];
        if let Some(ref names) = u.names {
            for n in names {
                lines.push((u.line, format!("{}{},", self.indent, n)));
            }
        }
        lines.push((u.line, format!("){}", tail)));
        lines
    }

    fn format_header(&self, g: &Graph) -> Vec<(usize, String)> {
        let lead_settings = if !g.settings.is_empty() {
            format!("({})", self.format_args(&g.settings))
        } else {
            String::new()
        };
        let lead = format!(
            "{}{lead_settings} graph {}{}",
            g.kind,
            self.name_display(&g.name),
            self.type_params(g)
        );
        let params: Vec<String> = g.params.iter().map(|a| self.format_param(a)).collect();
        let outputs = if g.single_output {
            g.outputs[0].type_name.clone()
        } else {
            format!(
                "({})",
                g.outputs
                    .iter()
                    .map(|a| self.format_param(a))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let head = format!("{lead}({}) -> {}{}", params.join(", "), outputs, self.opens);
        let paneled = (g.param_tree.is_some(), g.output_tree.is_some());
        if char_len(&head) <= WIDTH && !paneled.0 && !paneled.1 {
            return vec![(g.line, head)];
        }

        let mut lines = Vec::new();
        if !params.is_empty() || paneled.0 {
            let ins = g.tree("INPUT");
            let ins_last = self.last_line(&ins);
            lines.push((g.line, format!("{lead}(")));
            lines.extend(self.one_per_line(&ins, self.param_step));
            lines.push((ins_last, format!(") -> {}{}", outputs, self.opens)));
        } else {
            lines.push((g.line, format!("{lead}() -> {}{}", outputs, self.opens)));
        }

        if (char_len(&lines.last().unwrap().1) <= WIDTH && !paneled.1) || g.single_output {
            return lines;
        }

        let close = if lines.len() > 1 {
            ") -> (".to_string()
        } else {
            format!("{lead}() -> (")
        };
        let outs = g.tree("OUTPUT");
        let outs_last = self.last_line(&outs);
        let last_idx = lines.len() - 1;
        lines[last_idx].1 = close;
        lines.extend(self.one_per_line(&outs, self.param_step));
        lines.push((outs_last, format!("){}", self.opens)));
        lines
    }

    fn one_per_line(&self, items: &[ParamTreeItem], pad: &str) -> Vec<(usize, String)> {
        let mut lines = Vec::new();
        for i in items {
            match i {
                ParamTreeItem::Panel(p) => {
                    let opt_str = if p.options.is_empty() {
                        String::new()
                    } else {
                        format!("({})", self.format_args(&p.options))
                    };
                    let close = if p.items.is_empty() { " {}," } else { " {" };
                    let head = format!("{}{}{}{}", pad, quote(&p.name), opt_str, close);
                    if char_len(&head) > WIDTH && !p.options.is_empty() {
                        let open = format!("{}{}(", pad, quote(&p.name));
                        lines.extend(self.spread(
                            &open,
                            &p.options,
                            p.line,
                            pad,
                            &format!("){}", close),
                        ));
                    } else {
                        lines.push((p.line, head));
                    }
                    if !p.items.is_empty() {
                        let inner_pad = format!("{}{}", pad, self.param_step);
                        lines.extend(self.one_per_line(&p.items, &inner_pad));
                        lines.push((p.end, format!("{}}},", pad)));
                    }
                }
                ParamTreeItem::Param(p) => {
                    lines.extend(self.param_lines(p, pad, ","));
                }
            }
        }
        if let Some(last) = lines.last_mut() {
            last.1.pop(); // remove trailing comma
        }
        lines
    }

    fn last_line(&self, items: &[ParamTreeItem]) -> usize {
        if let Some(last) = items.last() {
            match last {
                ParamTreeItem::Panel(p) => p.end,
                ParamTreeItem::Param(p) => p.line,
            }
        } else {
            0
        }
    }

    fn format_param(&self, p: &Param) -> String {
        let options = if p.options.is_empty() {
            String::new()
        } else {
            format!("({})", self.format_args(&p.options))
        };
        format!("{}{}{}", self.param_head(p), options, self.param_rest(p))
    }

    fn param_head(&self, p: &Param) -> String {
        let alias = p
            .alias
            .as_ref()
            .map(|a| format!(" as {}", a))
            .unwrap_or_default();
        format!("{}{}: {}", self.name_display(&p.name), alias, p.type_name)
    }

    /// A param on a line of its own at `pad`; its options one per line when it is too long.
    fn param_lines(&self, p: &Param, pad: &str, tail: &str) -> Vec<(usize, String)> {
        let flat = format!("{}{}{}", pad, self.format_param(p), tail);
        if char_len(&flat) <= WIDTH || p.options.is_empty() {
            return vec![(p.line, flat)];
        }
        let head = format!("{}{}(", pad, self.param_head(p));
        self.spread(
            &head,
            &p.options,
            p.line,
            pad,
            &format!("){}{}", self.param_rest(p), tail),
        )
    }

    /// What follows a param's type and options: its default and its range.
    fn param_rest(&self, p: &Param) -> String {
        let mut text = String::new();
        if let Some(ref default) = p.default {
            text.push_str(&format!(" = {}", self.format_expr(default, 0)));
        }
        if let Some(ref range) = p.range {
            let lo = range
                .0
                .as_ref()
                .map(|b| self.format_expr(b, 0))
                .unwrap_or_default();
            let hi = range
                .1
                .as_ref()
                .map(|b| self.format_expr(b, 0))
                .unwrap_or_default();
            text.push_str(&format!(" in {}..{}", lo, hi));
        }
        text
    }

    fn format_statement(&self, s: &Stmt, pad: &str) -> Vec<(usize, String)> {
        match s {
            Stmt::Frame(f) => {
                let head = self.frame_head(f);
                if f.body.is_empty() {
                    let empty = if self.bny { " pass" } else { "}" };
                    return vec![(f.line, format!("{}{}{}", pad, head, empty))];
                }
                let mut lines = vec![(f.line, format!("{}{}", pad, head))];
                let inner_pad = format!("{}{}", pad, self.indent);
                for inner in &f.body {
                    lines.extend(self.format_statement(inner, &inner_pad));
                }
                lines.extend(self.end(f.end, pad));
                lines
            }
            Stmt::Assign(a) => match &a.value {
                AssignValue::BodyCall(_) | AssignValue::NamelessGraph(_) => {
                    let mut lines = self.body_head(&a.name, &a.value, pad, a.line);
                    let (inner_body, end) = a.value.body().unwrap();
                    let inner_pad = format!("{}{}", pad, self.indent);
                    for inner in inner_body {
                        lines.extend(self.format_statement(inner, &inner_pad));
                    }
                    lines.extend(self.end(end, pad));
                    lines
                }
                AssignValue::Expr(e) => {
                    let lead = format!("{}{} = ", pad, self.key(&a.name));
                    self.value(&lead, e, a.line, pad, &self.look_tail(a.look.as_ref()))
                }
            },
            Stmt::Return(r) => {
                let tail = self.look_tail(r.look.as_ref());
                match &r.value {
                    ReturnValue::Record(rec) => {
                        let line =
                            format!("{}return ({}){}", pad, self.format_args(&rec.fields), tail);
                        if char_len(&line) <= WIDTH || rec.fields.is_empty() {
                            vec![(r.line, line)]
                        } else {
                            let lead = format!("{}return (", pad);
                            self.spread(&lead, &rec.fields, r.line, pad, &format!("){}", tail))
                        }
                    }
                    ReturnValue::Expr(e) => {
                        let lead = format!("{}return ", pad);
                        self.value(&lead, e, r.line, pad, &tail)
                    }
                }
            }
        }
    }

    /// A statement's look (`@ mute`) as the tail of its last line, or nothing.
    fn look_tail(&self, look: Option<&Look>) -> String {
        look.map(|l| format!(" {}", self.look_text(l)))
            .unwrap_or_default()
    }

    fn look_text(&self, look: &Look) -> String {
        let mut parts = vec!["@".to_string()];
        if let Some(ref label) = look.label {
            parts.push(quote(label));
        }
        if let Some(ref color) = look.color {
            parts.push(self.color(color));
        }
        for f in &look.flags {
            parts.push(f.clone());
        }
        parts.join(" ")
    }

    /// `name = call(argument, item: value, …) -> {`, one argument per line when too long.
    fn body_head(
        &self,
        name: &str,
        z: &AssignValue,
        pad: &str,
        assign_line: usize,
    ) -> Vec<(usize, String)> {
        match z {
            AssignValue::NamelessGraph(g) => self.nameless_head(name, g, pad, assign_line),
            AssignValue::BodyCall(c) => {
                let callee_name = self.call_name(&c.name);
                let named = self.with_settings(&callee_name, &c.settings);
                let arrow = if self.bny { "):" } else { ") -> {" };
                let name = self.key(name);
                let line = format!(
                    "{}{} = {}({}{}",
                    pad,
                    name,
                    named,
                    self.format_args(&c.args),
                    arrow
                );
                if char_len(&line) <= WIDTH || (c.args.is_empty() && c.settings.is_empty()) {
                    return vec![(assign_line, line)];
                }
                let lead = format!("{}{} = ", pad, name);
                let call = CallParts {
                    name: &callee_name,
                    settings: &c.settings,
                    args: &c.args,
                };
                self.call_lines(&lead, &call, assign_line, pad, arrow)
            }
            AssignValue::Expr(_) => unreachable!(),
        }
    }

    /// `name = graph(x: Float, …) -> Float {`, one input per line when too long.
    fn nameless_head(
        &self,
        name: &str,
        c: &NamelessGraph,
        pad: &str,
        assign_line: usize,
    ) -> Vec<(usize, String)> {
        let outs = self.signature_outputs(&c.outputs, c.single_output);
        let params_str = c
            .params
            .iter()
            .map(|a| self.format_param(a))
            .collect::<Vec<_>>()
            .join(", ");
        let name = self.key(name);
        let line = format!(
            "{}{} = graph({}) -> {}{}",
            pad, name, params_str, outs, self.opens
        );
        if char_len(&line) <= WIDTH || c.params.is_empty() {
            return vec![(assign_line, line)];
        }
        let mut lines = vec![(assign_line, format!("{}{} = graph(", pad, name))];
        let inner = format!("{}{}", pad, self.indent);
        for p in &c.params {
            lines.extend(self.param_lines(p, &inner, ","));
        }
        if let Some(last) = lines.last_mut() {
            last.1.pop(); // remove comma
        }
        lines.push((
            c.params.last().map(|p| p.line).unwrap_or(c.line),
            format!("{}) -> {}{}", pad, outs, self.opens),
        ));
        lines
    }

    fn signature_outputs(&self, outputs: &[Param], single: bool) -> String {
        if single {
            outputs[0].type_name.clone()
        } else {
            format!(
                "({})",
                outputs
                    .iter()
                    .map(|a| self.format_param(a))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    }

    /// `"Title" #color {`, each part only when there is one; `"Title" .. {` for more of a frame.
    /// In .bny, `"Title" teal:`, and `"":` for a frame with no title.
    fn frame_head(&self, f: &Frame) -> String {
        let mut parts = Vec::new();
        if let Some(ref label) = f.label {
            parts.push(quote(label));
        } else if self.bny {
            parts.push("\"\"".to_string());
        }
        if f.continued {
            parts.push("..".to_string());
        } else if let Some(ref color) = f.color {
            parts.push(self.color(color));
        }
        if self.bny {
            return format!("{}:", parts.join(" "));
        }
        let mut s = String::new();
        for p in parts {
            s.push_str(&p);
            s.push(' ');
        }
        s.push('{');
        s
    }

    /// A statement's value after `lead`, `tail` (its look) at the end. A pipe always puts each
    /// step on a line of its own; anything else stays on one line while it fits (`layout`).
    fn value(
        &self,
        lead: &str,
        e: &Expr,
        origin: usize,
        pad: &str,
        tail: &str,
    ) -> Vec<(usize, String)> {
        if let Expr::Pipe(_) = e {
            return self.piped(e, lead, pad, tail, origin);
        }
        self.layout(e, lead, pad, tail, 0, origin)
    }

    /// `lead`, `e` and `tail` as lines no wider than WIDTH where they can be.
    ///
    /// On one line when it fits; else the outermost structure spreads, one item per line one
    /// indent further in than `pad` (the indent of the line it starts on), and each of those
    /// lines follows the same rule. `outer` is the binding strength around `e`, as in `format_expr`.
    fn layout(
        &self,
        e: &Expr,
        lead: &str,
        pad: &str,
        tail: &str,
        outer: usize,
        origin: usize,
    ) -> Vec<(usize, String)> {
        let flat = format!("{}{}{}", lead, self.format_expr(e, outer), tail);
        if char_len(&flat) <= WIDTH {
            return vec![(origin, flat)];
        }
        if self.parenthesized(e, outer) {
            return self.layout(
                e,
                &format!("{}(", lead),
                pad,
                &format!("){}", tail),
                0,
                origin,
            );
        }
        let inner = format!("{}{}", pad, self.indent);
        match e {
            Expr::Call(c) if !c.args.is_empty() || !c.settings.is_empty() => {
                let outputs = c
                    .outputs
                    .as_ref()
                    .map(|o| format!(" -> {}", self.signature_outputs(o, c.single_output)))
                    .unwrap_or_default();
                let name = self.typed(c);
                let call = CallParts {
                    name: &name,
                    settings: &c.settings,
                    args: &c.args,
                };
                let mut lines =
                    self.call_lines(lead, &call, origin, pad, &format!("){}{}", outputs, tail));
                if let Some(outs) = c.outputs.as_ref() {
                    let too_long = char_len(&lines.last().unwrap().1) > WIDTH;
                    if too_long && !outs.is_empty() && !c.single_output {
                        // Declared outputs too long for the closing line: one per line as well
                        lines = self.call_lines(lead, &call, origin, pad, ") -> (");
                        for (i, o) in outs.iter().enumerate() {
                            let close = if i + 1 == outs.len() {
                                format!("){}", tail)
                            } else {
                                ",".to_string()
                            };
                            lines.extend(self.param_lines(o, &inner, &close));
                        }
                    }
                }
                lines
            }
            Expr::Tuple(t) if !t.items.is_empty() => {
                let mut lines = vec![(origin, format!("{}(", lead))];
                let one = if t.items.len() == 1 { "," } else { "" };
                for (i, item) in t.items.iter().enumerate() {
                    let close = if i + 1 == t.items.len() {
                        format!("{one}){}", tail)
                    } else {
                        ",".to_string()
                    };
                    lines.extend(self.layout(item, &inner, &inner, &close, 0, item.line()));
                }
                lines
            }
            Expr::Member(m) => self.layout(
                &m.target,
                lead,
                pad,
                &format!(".{}{}", self.label_display(&m.socket), tail),
                9,
                origin,
            ),
            Expr::Pipe(_) => self.piped(e, lead, pad, tail, origin),
            Expr::With(w) => {
                // The value, then its fields one per line, as a call's arguments
                let mut lines =
                    self.layout(&w.target, lead, pad, " with (", precedence("with"), origin);
                let (at, last) = lines.pop().unwrap();
                lines.extend(self.spread(&last, &w.fields, at, pad, &format!("){}", tail)));
                lines
            }
            Expr::Match(m) => {
                // The subject on the line, then each case on a line of its own, the brace on its
                // own line
                let mut lines = vec![(
                    origin,
                    format!("{}match {} {{", lead, self.format_expr(&m.subject, 9)),
                )];
                for (i, c) in m.cases.iter().enumerate() {
                    let close = if i + 1 == m.cases.len() { "" } else { "," };
                    let case_lead = format!("{}{}: ", inner, self.case_head(c));
                    lines.extend(self.layout(&c.value, &case_lead, &inner, close, 0, c.line));
                }
                lines.push((m.end, format!("{}}}{}", pad, tail)));
                lines
            }
            Expr::BinOp(b) => self.chained(b, lead, pad, tail, origin),
            Expr::Neg(n) => self.layout(&n.value, &format!("{}-", lead), pad, tail, 9, origin),
            Expr::Not(n) => self.layout(
                &n.value,
                &format!("{}not ", lead),
                pad,
                tail,
                precedence("not"),
                origin,
            ),
            Expr::Cond(c) if self.bny => {
                // The value after `lead`, then `if c` and `else b` each on a line of its own
                let mut lines = self.layout(&c.then, lead, &inner, "", 1, origin);
                lines.extend(self.layout(&c.cond, &format!("{}if ", inner), &inner, "", 1, c.line));
                lines.extend(self.layout(
                    &c.orelse,
                    &format!("{}else ", inner),
                    &inner,
                    tail,
                    0,
                    c.orelse.line(),
                ));
                lines
            }
            Expr::Cond(c) => {
                // The condition after `lead`, then `? a` and `: b` each on a line of its own, like operators
                let mut lines = self.layout(&c.cond, lead, &inner, "", 1, origin);
                lines.extend(self.layout(&c.then, &format!("{}? ", inner), &inner, "", 1, c.line));
                lines.extend(self.layout(
                    &c.orelse,
                    &format!("{}: ", inner),
                    &inner,
                    tail,
                    0,
                    c.orelse.line(),
                ));
                lines
            }
            _ => vec![(origin, flat)],
        }
    }

    /// Whether `format_expr(e, outer)` puts `e` in parentheses.
    fn parenthesized(&self, e: &Expr, outer: usize) -> bool {
        match e {
            Expr::Call(c) => c.outputs.is_some() && outer >= 9,
            Expr::Neg(_) => outer > 8,
            Expr::Not(_) => outer > precedence("not"),
            Expr::BinOp(b) => precedence(&b.op) < outer,
            Expr::Pipe(_) | Expr::With(_) => precedence("|>") < outer,
            Expr::Cond(_) => outer > 0,
            _ => false,
        }
    }

    /// The head of a pipe after `lead`, then each step on a line of its own, one indent further in;
    /// a head too long for its line spreads one indent further in than the steps.
    fn piped(
        &self,
        e: &Expr,
        lead: &str,
        pad: &str,
        tail: &str,
        origin: usize,
    ) -> Vec<(usize, String)> {
        let mut pipes = Vec::new();
        let mut cur = e;
        while let Expr::Pipe(p) = cur {
            pipes.push(p);
            cur = p.left.as_ref();
        }
        let p = precedence("|>");
        let step_pad = format!("{}{}", pad, self.indent);
        let mut lines = self.layout(cur, lead, &step_pad, "", self.pipe_head(cur), origin);
        for (i, step) in pipes.iter().rev().enumerate() {
            let close = if i + 1 == pipes.len() { tail } else { "" };
            let step_lead = format!("{}{} ", step_pad, self.pipe);
            lines.extend(self.layout(&step.call, &step_lead, &step_pad, close, p + 1, step.line));
        }
        lines
    }

    /// The binding strength `format_expr` prints a BinOp's left operand with.
    fn left_outer(&self, b: &BinOp) -> usize {
        let p = precedence(&b.op);
        let mixed = match b.left.as_ref() {
            Expr::BinOp(left) => {
                left.op != b.op
                    && (["⋅", "×", "xor"].contains(&b.op.as_str())
                        || ["⋅", "×", "xor"].contains(&left.op.as_str()))
            }
            _ => false,
        };
        if p == precedence("==") || mixed {
            p + 1
        } else {
            p
        }
    }

    /// A chain of operators of one strength: its first operand after `lead`, then each operator
    /// with its operand on a line of its own, one indent further in (`+ b`); a first operand too long
    /// for its line spreads one indent further in than the operators.
    fn chained(
        &self,
        b: &BinOp,
        lead: &str,
        pad: &str,
        tail: &str,
        origin: usize,
    ) -> Vec<(usize, String)> {
        let p = precedence(&b.op);
        let mut rest = Vec::new();
        let mut cur = b;
        loop {
            rest.push(cur);
            match cur.left.as_ref() {
                Expr::BinOp(left) if precedence(&left.op) == p && self.left_outer(cur) == p => {
                    cur = left
                }
                _ => break,
            }
        }
        let op_pad = format!("{}{}", pad, self.indent);
        let mut lines = self.layout(&cur.left, lead, &op_pad, "", self.left_outer(cur), origin);
        for (i, op) in rest.iter().rev().enumerate() {
            let close = if i + 1 == rest.len() { tail } else { "" };
            let op_lead = format!("{}{} ", op_pad, op.op);
            lines.extend(self.layout(&op.right, &op_lead, &op_pad, close, p + 1, op.line));
        }
        lines
    }

    /// `head` then one argument per line one indent further in, the last one ending with `close`.
    fn spread(
        &self,
        head: &str,
        items: &[Arg],
        origin: usize,
        pad: &str,
        close: &str,
    ) -> Vec<(usize, String)> {
        self.spread_with(head, items, origin, pad, close, &|a, p, t| {
            self.argument(a, p, t)
        })
    }

    /// `head` then one item per line one indent further in, as `item` lays it out, the last one
    /// ending with `close`.
    fn spread_with<T>(
        &self,
        head: &str,
        items: &[T],
        origin: usize,
        pad: &str,
        close: &str,
        item: &Item<'_, T>,
    ) -> Vec<(usize, String)> {
        let inner = format!("{}{}", pad, self.indent);
        let mut lines = vec![(origin, head.to_string())];
        for (i, a) in items.iter().enumerate() {
            let tail = if i + 1 == items.len() { close } else { "," };
            lines.extend(item(a, &inner, tail));
        }
        lines
    }

    /// A call too long for its line, after `lead`, `close` after its last argument.
    ///
    /// Its arguments spread, one per line. Its settings stay with its name while that first line
    /// fits, else they spread first, one per line, the last one ending with `](`; the arguments then
    /// follow on that line while they fit there, else they spread in turn.
    fn call_lines(
        &self,
        lead: &str,
        c: &CallParts,
        origin: usize,
        pad: &str,
        close: &str,
    ) -> Vec<(usize, String)> {
        if c.settings.is_empty() {
            return self.spread(&format!("{}{}(", lead, c.name), c.args, origin, pad, close);
        }
        let head = format!("{}{}(", lead, self.with_settings(c.name, c.settings));
        if !c.args.is_empty() && char_len(&head) <= WIDTH {
            return self.spread(&head, c.args, origin, pad, close);
        }
        let open = format!("{}{}[", lead, c.name);
        let mut lines = self.spread_with(&open, c.settings, origin, pad, "](", &|s, p, t| {
            self.setting_lines(s, p, t)
        });
        let (at, last) = lines.pop().unwrap();
        let flat = format!("{}{}{}", last, self.format_args(c.args), close);
        if char_len(&flat) <= WIDTH || c.args.is_empty() {
            lines.push((at, flat));
            return lines;
        }
        lines.extend(self.spread(&last, c.args, at, pad, close));
        lines
    }

    /// A setting on a line of its own at `pad`, laid out like any value.
    fn setting_lines(&self, s: &Setting, pad: &str, tail: &str) -> Vec<(usize, String)> {
        let lead = match s.name {
            Some(ref name) => format!("{}{}: ", pad, name),
            None => pad.to_string(),
        };
        self.layout(&s.value, &lead, pad, tail, 0, s.line)
    }

    fn format_settings(&self, items: &[Setting]) -> String {
        items
            .iter()
            .map(|s| match s.name {
                Some(ref name) => format!("{}: {}", name, self.format_expr(&s.value, 0)),
                None => self.format_expr(&s.value, 0),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// A name, then its settings in brackets when it has some: `Math[ADD]`.
    fn with_settings(&self, name: &str, settings: &[Setting]) -> String {
        if settings.is_empty() {
            name.to_string()
        } else {
            format!("{}[{}]", name, self.format_settings(settings))
        }
    }

    /// An argument on a line of its own at `pad`, laid out like any value.
    fn argument(&self, a: &Arg, pad: &str, tail: &str) -> Vec<(usize, String)> {
        let Some(ref name) = a.name else {
            return self.layout(&a.value, pad, pad, tail, 0, a.line);
        };
        let alias = a
            .alias
            .as_ref()
            .map(|x| format!(" as {}", x))
            .unwrap_or_default();
        let options = if a.options.is_empty() {
            String::new()
        } else {
            format!("({})", self.format_args(&a.options))
        };
        let typed = a
            .type_decl
            .as_ref()
            .map(|t| format!("{} = ", t.type_name))
            .unwrap_or_default();
        let lead = format!(
            "{}{}{}{}: {}",
            pad,
            self.label_display(name),
            alias,
            options,
            typed
        );
        let flat = format!("{}{}{}", lead, self.format_expr(&a.value, 0), tail);
        if char_len(&flat) > WIDTH && !a.options.is_empty() {
            // Options first, one per line; the value after them, laid out from the line they end on
            let open = format!("{}{}{}(", pad, self.label_display(name), alias);
            let mut lines = self.spread(&open, &a.options, a.line, pad, &format!("): {}", typed));
            let (origin, last) = lines.pop().unwrap();
            let value_pad = format!("{}{}", pad, self.indent);
            lines.extend(self.layout(&a.value, &last, &value_pad, tail, 0, origin));
            return lines;
        }
        self.layout(&a.value, &lead, pad, tail, 0, a.line)
    }

    fn format_args(&self, items: &[Arg]) -> String {
        items
            .iter()
            .map(|a| self.format_arg(a))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn format_arg(&self, a: &Arg) -> String {
        if let Some(ref name) = a.name {
            let mut options = String::new();
            if let Some(ref alias) = a.alias {
                options.push_str(&format!(" as {}", alias));
            }
            if !a.options.is_empty() {
                options.push_str(&format!("({})", self.format_args(&a.options)));
            }
            if let Some(ref type_decl) = a.type_decl {
                format!(
                    "{}{}: {} = {}",
                    self.label_display(name),
                    options,
                    type_decl.type_name,
                    self.format_expr(&a.value, 0)
                )
            } else {
                format!(
                    "{}{}: {}",
                    self.label_display(name),
                    options,
                    self.format_expr(&a.value, 0)
                )
            }
        } else {
            self.format_expr(&a.value, 0)
        }
    }

    fn format_expr(&self, e: &Expr, outer: usize) -> String {
        match e {
            Expr::Number(num) => {
                if num.is_int {
                    format!("{}", num.value as i64)
                } else {
                    float_repr(num.value)
                }
            }
            Expr::String(s) => quote(&s.value),
            Expr::Bool(b) => match (b.value, self.bny) {
                (true, true) => "True".to_string(),
                (false, true) => "False".to_string(),
                (true, false) => "true".to_string(),
                (false, false) => "false".to_string(),
            },
            Expr::Tuple(t) => {
                // One item takes a comma, else it reads as the item alone: `(LEFT,)`
                format!(
                    "({}{})",
                    t.items
                        .iter()
                        .map(|i| self.format_expr(i, 0))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if t.items.len() == 1 { "," } else { "" }
                )
            }
            Expr::Ref(r) => self.key(&r.name),
            Expr::Member(m) => {
                format!(
                    "{}.{}",
                    self.format_expr(&m.target, 9),
                    self.label_display(&m.socket)
                )
            }
            Expr::Call(c) => {
                if let Some(ref outs) = c.outputs {
                    let text = format!(
                        "{}({}) -> {}",
                        self.callee(c),
                        self.format_args(&c.args),
                        self.signature_outputs(outs, c.single_output)
                    );
                    if outer >= 9 {
                        format!("({})", text)
                    } else {
                        text
                    }
                } else {
                    format!("{}({})", self.callee(c), self.format_args(&c.args))
                }
            }
            Expr::Neg(neg) => {
                let text = format!("-{}", self.format_expr(&neg.value, 9));
                if outer > 8 {
                    format!("({})", text)
                } else {
                    text
                }
            }
            Expr::Not(not) => {
                let p = precedence("not");
                let text = format!("not {}", self.format_expr(&not.value, p));
                if outer > p {
                    format!("({})", text)
                } else {
                    text
                }
            }
            Expr::BinOp(b) => {
                let p = precedence(&b.op);
                let mixed = match b.left.as_ref() {
                    Expr::BinOp(left_bin) => {
                        left_bin.op != b.op
                            && (["⋅", "×", "xor"].contains(&b.op.as_str())
                                || ["⋅", "×", "xor"].contains(&left_bin.op.as_str()))
                    }
                    _ => false,
                };
                let left_outer = if p == precedence("==") || mixed {
                    p + 1
                } else {
                    p
                };
                let left_str = self.format_expr(&b.left, left_outer);
                let right_str = self.format_expr(&b.right, p + 1);
                let text = format!("{} {} {}", left_str, b.op, right_str);
                if p < outer {
                    format!("({})", text)
                } else {
                    text
                }
            }
            Expr::Cond(c) => {
                // A ternary as condition or as the first branch takes parentheses; as the last one it chains
                let (cond, then) = (self.format_expr(&c.cond, 1), self.format_expr(&c.then, 1));
                let orelse = self.format_expr(&c.orelse, 0);
                let text = if self.bny {
                    format!("{then} if {cond} else {orelse}")
                } else {
                    format!("{cond} ? {then} : {orelse}")
                };
                if outer > 0 {
                    format!("({})", text)
                } else {
                    text
                }
            }
            Expr::With(w) => {
                let p = precedence("with");
                let text = format!(
                    "{} with ({})",
                    self.format_expr(&w.target, p),
                    self.format_args(&w.fields)
                );
                if p < outer {
                    format!("({})", text)
                } else {
                    text
                }
            }
            Expr::Match(m) => {
                let cases: Vec<String> = m
                    .cases
                    .iter()
                    .map(|c| format!("{}: {}", self.case_head(c), self.format_expr(&c.value, 0)))
                    .collect();
                format!(
                    "match {} {{ {} }}",
                    self.format_expr(&m.subject, 9),
                    cases.join(", ")
                )
            }
            Expr::Pipe(p) => {
                let prec = precedence("|>");
                let left_str = self.format_expr(&p.left, self.pipe_head(&p.left));
                let right_str = self.format_expr(&p.call, prec + 1);
                let text = format!("{} {} {}", left_str, self.pipe, right_str);
                if prec < outer {
                    format!("({})", text)
                } else {
                    text
                }
            }
        }
    }

    /// `<T: Float | Vector, U: Int | Float>` of a template, nothing for a graph.
    fn type_params(&self, g: &Graph) -> String {
        if g.type_params.is_empty() {
            return String::new();
        }
        let params: Vec<String> = g
            .type_params
            .iter()
            .map(|t| format!("{}: {}", t.name, t.types.join(" | ")))
            .collect();
        format!("<{}>", params.join(", "))
    }

    /// A call's name, with the types it is called with when written: `attribute_or<Vector>`.
    fn typed(&self, c: &Call) -> String {
        let name = self.call_name(&c.name);
        match c.type_args {
            Some(ref types) if !types.is_empty() => format!("{}<{}>", name, types.join(", ")),
            _ => name,
        }
    }

    /// A call's name, its types and its settings, all before `(`: `Math[ADD]`, `f<Vector>`.
    fn callee(&self, c: &Call) -> String {
        self.with_settings(&self.typed(c), &c.settings)
    }
}
