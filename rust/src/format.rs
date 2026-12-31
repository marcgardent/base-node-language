use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::colors::{is_css_name, is_hex};
use crate::errors::BnError;
use crate::lexer::tokenize_with;
use crate::parser::{parse_turned, read};
use crate::places::{List, Places};
use crate::syntax::Syntax;
use crate::tokens::{Token, TokenKind};
use crate::turn::{turned, Source};

const WIDTH: usize = 100;

/// In a flat text, after a list that holds a comment: no line holds it, so the list is laid out one
/// item per line. No other text of one line has a line break: a string writes its own `\n`.
const BREAK: char = '\n';

/// The words a .bny text keeps beside .bn's: its booleans, its conditional, its empty block.
const BNY_RESERVED: [&str; 5] = ["True", "False", "if", "else", "pass"];

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// Whether a flat text may be a line: not too long, and with no list that holds a comment.
fn fits(line: &str) -> bool {
    char_len(line) <= WIDTH && !line.contains(BREAK)
}

/// `text` where nothing can spread: a comment in one of its lists follows its line.
fn flat(text: String) -> String {
    text.replace(BREAK, "")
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
///
/// Each line is printed with its origin, the source line its first word comes from.
pub(crate) struct Printer {
    bny: bool,
    indent: &'static str,
    pipe: &'static str,
    /// A block opens with ` {` and ends with `}` on a line of its own; in .bny, with `:` and its
    /// indentation alone.
    opens: &'static str,
    /// How far in from the header its parameters go, one per line: Python's hanging indent.
    param_step: &'static str,
    /// Why the text has no spelling in the syntax, the first reason met: a .bn key that .bny
    /// keeps as a word, an annotation after a block.
    unwritable: RefCell<Option<String>>,
    /// The places of the source the tree was read from: the origins the tree does not hold.
    places: Places,
}

/// The lines printed so far: origin in the source, text (None for the end of a .bny block), and
/// whether the line may follow a kept blank line.
type Printed = Vec<(usize, Option<String>, bool)>;
/// The lines of one item of a list: (item, pad, tail).
type Item<'a, T> = dyn Fn(&T, &str, &str) -> Vec<(usize, String)> + 'a;

/// Whether a line of a .bny holds a `pass` alone and its comment.
fn lone_pass(row: &str) -> bool {
    row.trim_start()
        .strip_prefix("pass")
        .is_some_and(|rest| rest.trim_start().starts_with('#'))
}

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
    let (mut file, tokens, ternaries) = read(source, filename, syntax)?;
    let mut text = read_source(source, filename, syntax)?;
    if syntax != to && !text.comments.is_empty() && !ternaries.is_empty() {
        // The parts of a ternary are printed in another order there: the comments follow them
        text = turned(text, &tokens, &ternaries, syntax == Syntax::Bny);
        file = parse_turned(&text.tokens, filename, syntax)?;
    }
    text.comments = text
        .comments
        .into_iter()
        .map(|c| respell(c, syntax, to))
        .collect();
    Layout::new(text, to).text(&file, filename)
}

/// The rows, the tokens and the comments of a source.
fn read_source<'a>(source: &'a str, filename: &str, syntax: Syntax) -> Result<Source<'a>, BnError> {
    let rows: Vec<&str> = source.split('\n').collect();
    let (comments, tokens): (Vec<Token>, Vec<Token>) =
        tokenize_with(source, filename, false, syntax)?
            .into_iter()
            .partition(|t| t.kind == TokenKind::Comment);
    let alone = comments
        .iter()
        .filter(|c| {
            c.line <= rows.len()
                && rows[c.line - 1]
                    .chars()
                    .take(c.col - 1)
                    .all(char::is_whitespace)
        })
        .map(|c| c.line)
        .collect();
    Ok(Source {
        rows,
        tokens,
        comments,
        alone,
    })
}

/// The printed lines of a file, then its comments put back where they were
/// (python/base_node/format.py, the same).
struct Layout<'a> {
    rows: Vec<&'a str>,
    printer: Printer,
    comments: Vec<Token>,
    /// The lines of the comments with nothing but blanks before them.
    alone: HashSet<usize>,
    /// (origin, text, starts): the source line the code comes from, the line, and whether it may
    /// follow a kept blank line. The end of a .bny block is no line: its text is None. `ends`
    /// keeps, for such an end and for the lines closing the lists of a signature or a type, the
    /// indent of what they close.
    printed: Printed,
    ends: HashMap<usize, String>,
    /// .bny only: the lines of the `}` of the source it writes no line for.
    closed: HashSet<usize>,
    /// Index into `printed` -> a blank line before it, in place of the source's.
    gap: HashMap<usize, bool>,
    /// The lines of the comments printed with their use.
    moved: HashSet<usize>,
    /// Use line -> index of the last printed line of that use.
    last_printed: HashMap<usize, usize>,
}

/// A comment on a line of its own: its line, whether it stands for the comment of the `}` on that
/// line, which goes right under it, and its text.
type Own = (usize, bool, String);

/// The comments on lines of their own, and those after code, by the index of the printed line they
/// end.
type Placed = (Vec<Own>, HashMap<usize, Vec<String>>);

impl<'a> Layout<'a> {
    fn new(source: Source<'a>, to: Syntax) -> Self {
        let Source {
            rows,
            tokens,
            comments,
            alone,
        } = source;
        let mut printer = Printer::new(to);
        printer.places = Places::new(tokens, &comments, alone.clone());
        Layout {
            rows,
            printer,
            comments,
            alone,
            printed: Vec::new(),
            ends: HashMap::new(),
            closed: HashSet::new(),
            gap: HashMap::new(),
            moved: HashSet::new(),
            last_printed: HashMap::new(),
        }
    }

    fn text(mut self, file: &File, filename: &str) -> Result<String, BnError> {
        self.uses(file);
        self.declarations(file);
        self.printer.written(filename)?;
        let (own, trailing) = self.place_comments(file);
        Ok(self.emit(&own, &trailing))
    }

    /// Lines of one piece of code: only its first may follow a kept blank line.
    fn add(&mut self, lines: Vec<(usize, String)>) {
        self.printed.extend(
            lines
                .into_iter()
                .enumerate()
                .map(|(k, (o, t))| (o, Some(t), k == 0)),
        );
    }

    /// The end of a block; `parts`, the annotations after its `}`.
    fn close(&mut self, origin: usize, pad: &str, empty: bool, parts: &[Part]) {
        let step = self.printer.indent;
        if !self.printer.bny {
            let lines = self
                .printer
                .annotate(vec![(origin, format!("{pad}}}"))], pad, parts);
            self.printed
                .extend(lines.into_iter().map(|(o, t)| (o, Some(t), false)));
        } else if empty {
            // A block with no statement: `pass`, after its comments
            self.printed
                .push((origin, Some(format!("{pad}{step}pass")), false));
        } else {
            self.closed.insert(origin);
            self.ends.insert(self.printed.len(), format!("{pad}{step}"));
            self.printed.push((origin, None, false));
        }
    }

    /// `described`, the statements of a graph with a description: a first frame is written with
    /// its `@frame`, as `"Description"` then `{` would read as a frame of that title.
    fn statements(&mut self, statements: &[Stmt], pad: &str, described: bool) {
        let inner_pad = format!("{pad}{}", self.printer.indent);
        for (i, s) in statements.iter().enumerate() {
            let first = described && i == 0;
            match s {
                Stmt::Frame(f) if self.printer.braceless(f) && !self.commented(f) => {
                    self.statement(&f.body[0], pad, Some(f));
                    let first = match &f.body[0] {
                        Stmt::Assign(a) => a.line,
                        Stmt::Return(r) => r.line,
                        Stmt::Frame(g) => g.line,
                    };
                    if self.printer.bny && f.line != first {
                        self.closed.insert(f.end); // written as a block in the source
                    }
                }
                Stmt::Frame(f)
                    if !f.body.is_empty()
                        || self.alone.iter().any(|&n| f.line < n && n < f.end) =>
                {
                    // An empty frame holding comments keeps its braces apart, around them
                    let (head, parts) = self.printer.frame_ends(f, first);
                    self.printed
                        .push((f.line, Some(format!("{pad}{head}")), true));
                    self.statements(&f.body, &inner_pad, false);
                    self.close(f.end, pad, f.body.is_empty(), &parts);
                }
                Stmt::Frame(_) => {
                    let lines = self.printer.statement_lines(s, pad, first, None);
                    self.add(lines);
                }
                _ => self.statement(s, pad, None),
            }
        }
    }

    /// A statement that is no frame, `frame` around it written `@frame` after it.
    fn statement(&mut self, s: &Stmt, pad: &str, frame: Option<&Frame>) {
        match s {
            Stmt::Assign(a) if a.value.body().is_some() => {
                let parts = self.printer.body_call_parts(s, frame);
                let head = self.printer.body_head(&a.name, &a.value, pad, a.line);
                self.add(head);
                let (body, end) = a.value.body().expect("a body");
                let inner_pad = format!("{pad}{}", self.printer.indent);
                self.statements(body, &inner_pad, false);
                self.close(end, pad, body.is_empty(), &parts);
            }
            _ => {
                let lines = self.printer.statement_lines(s, pad, false, frame);
                self.add(lines);
            }
        }
    }

    /// Whether a frame written as a block in the source holds a comment, which its one statement
    /// and `@frame` would carry away from it: it stays a block. One in the parentheses of its
    /// `@frame`, which may start on the line of its `}`, stays in them.
    fn commented(&self, f: &Frame) -> bool {
        let first = match &f.body[0] {
            Stmt::Assign(a) => a.line,
            Stmt::Return(r) => r.line,
            Stmt::Frame(g) => g.line,
        };
        if f.line == first {
            return false;
        }
        let places = &self.printer.places;
        let after = places.inside(places.frame_list(f));
        // The line of the `}`: its comment, which a .bny writes under the block. One with a line of
        // its own there is under a block of a .bny, not in it
        self.comments.iter().any(|c| {
            (f.line <= c.line && c.line < f.end
                || c.line == f.end && !self.alone.contains(&c.line) && !self.printer.bny)
                && !after.iter().any(|(line, _)| *line == c.line)
        })
    }

    /// Sorted, each use keeps its own line, and so its trailing comment; one printed over several
    /// lines keeps the comments between its names. The comments on their own lines between two uses
    /// go with the use under them; the ones above the first use stay at the head of the file. The n-th use printed follows a blank line when the n-th use of the source
    /// did, but comments brought up first keep a blank line from the head comments.
    fn uses(&mut self, file: &File) {
        let mut in_order: Vec<&Use> = file.uses.iter().collect();
        in_order.sort_by_key(|u| u.line);
        let mut above: HashMap<usize, Vec<(usize, String)>> =
            in_order.iter().map(|u| (u.line, Vec::new())).collect();
        for pair in in_order.windows(2) {
            let (prev, u) = (self.printer.format_use(pair[0]), pair[1].line);
            let end = prev.last().expect("a line").0;
            above.insert(u, self.alone_between(end, u));
        }
        for (n, u) in sorted_uses(&file.uses).iter().enumerate() {
            let source_nth = in_order[n].line;
            let first_line = above[&source_nth].first().map_or(source_nth, |(l, _)| *l);
            let group = &above[&u.line];
            let gap = (n == 0 && !group.is_empty()) || blank(&self.rows, first_line - 1);
            self.gap.insert(self.printed.len(), gap);
            self.printed
                .extend(group.iter().map(|(l, t)| (*l, Some(t.clone()), true)));
            let (step, mut before) = (self.printer.indent, u.line);
            for (k, (origin, text)) in self.printer.format_use(u).into_iter().enumerate() {
                let between = self.alone_between(before, origin);
                self.printed.extend(
                    between
                        .into_iter()
                        .map(|(l, t)| (l, Some(format!("{step}{t}")), true)),
                );
                self.printed.push((origin, Some(text), k == 0));
                before = origin;
            }
            self.last_printed.insert(u.line, self.printed.len() - 1);
        }
        if let Some(last) = file.uses.iter().map(|u| u.line).max() {
            self.printed.push((last, Some(String::new()), false));
        }
    }

    /// The comments on lines of their own between two lines, which the caller prints.
    fn alone_between(&mut self, start: usize, end: usize) -> Vec<(usize, String)> {
        let first = self.comments.partition_point(|c| c.line <= start);
        let between: Vec<(usize, String)> = self.comments[first..]
            .iter()
            .take_while(|c| c.line < end)
            .filter(|c| self.alone.contains(&c.line))
            .map(|c| (c.line, c.text.trim_end().to_string()))
            .collect();
        self.moved.extend(between.iter().map(|(l, _)| *l));
        between
    }

    /// The graphs and the types, in source order: a blank line around each graph, and between two
    /// types where the source has one.
    fn declarations(&mut self, file: &File) {
        let mut before: Option<&Declaration> = None;
        for d in &file.declarations() {
            if let Some(b) = before {
                if !(matches!(b, Declaration::Type(_)) && matches!(d, Declaration::Type(_))) {
                    // After the last line printed, not the last read: a type on one line now, its
                    // comments after it, may have been written over several
                    let last = self.printed.last().expect("a declaration").0;
                    self.printed.push((last, Some(String::new()), false));
                }
            }
            before = Some(d);
            match d {
                Declaration::Type(t) => {
                    let lines = self.printer.format_type(t);
                    self.signature(lines);
                }
                Declaration::Graph(g) => self.graph(g),
            }
        }
    }

    fn graph(&mut self, g: &Graph) {
        let header = self.printer.format_header(g);
        self.signature(header);
        let description = self.printer.description(g);
        self.printed
            .extend(description.into_iter().map(|(o, t)| (o, Some(t), true)));
        let step = self.printer.indent;
        self.statements(&g.body, step, g.description.is_some());
        self.close(g.end, "", g.body.is_empty() && g.description.is_none(), &[]);
    }

    /// A graph's signature or a type. The items of its lists go a parameter's step in, not a
    /// block's, but options go a block's: a comment before the line that closes one takes the step
    /// of the items above.
    fn signature(&mut self, lines: Vec<(usize, String)>) {
        let first = self.printed.len();
        // The indent of a line -> that of the line after the last one at that indent
        let mut items: HashMap<&str, &str> = HashMap::new();
        let mut above: Option<&str> = None;
        for (k, (_, text)) in lines.iter().enumerate() {
            let pad = pad_of(text);
            if closes(text) {
                let end = match items.get(pad) {
                    Some(step) if text[pad.len()..].starts_with(')') => step.to_string(),
                    _ => format!("{pad}{}", self.printer.param_step),
                };
                self.ends.insert(first + k, end);
            }
            if let Some(above) = above.filter(|a| pad.len() > a.len()) {
                items.insert(above, pad);
            }
            above = Some(pad);
        }
        self.add(lines);
    }

    fn place_comments(&self, file: &File) -> Placed {
        let mut own = Vec::new();
        let mut trailing: HashMap<usize, Vec<String>> = HashMap::new();
        let uses_end = file
            .declarations()
            .first()
            .map_or(self.rows.len() + 1, |d| d.line());
        // The lines of the `}` a .bny writes no line for
        let closed: HashSet<usize> = self
            .closed
            .iter()
            .copied()
            .filter(|&n| self.last_code(|o| o == n).is_none())
            .collect();
        for c in &self.comments {
            if self.moved.contains(&c.line) {
                continue;
            }
            let text = c.text.trim_end().to_string();
            if self.alone.contains(&c.line) {
                own.push((c.line, false, text));
            } else if closed.contains(&c.line) {
                // After such a `}`: a line of its own under the block, at the level that opened it
                own.push((c.line, true, text));
            } else {
                let at = self.trailing_at(file, c.line, uses_end);
                trailing.entry(at).or_default().push(text);
            }
        }
        (own, trailing)
    }

    /// The printed line a comment after code goes to the end of: that of its code (its own line
    /// first: sorted uses are printed out of order), the end of a use split over several lines, or
    /// the last line printed before it.
    fn trailing_at(&self, file: &File, line: usize, uses_end: usize) -> usize {
        if let Some(k) = self.last_code(|o| o == line) {
            return k;
        }
        if lone_pass(self.rows[line - 1]) {
            // After the `pass` of an empty block: the line printed to close that block, if one is
            let after = self
                .printed
                .iter()
                .position(|(o, t, _)| *o > line && t.as_ref().is_some_and(|t| !t.is_empty()));
            if let Some(k) = after {
                let close = self.printed[k].1.as_deref().unwrap_or("").trim_start();
                if close.starts_with("pass") || close.starts_with('}') {
                    return k;
                }
            }
        }
        let within = file
            .uses
            .iter()
            .map(|u| u.line)
            .filter(|&l| l <= line && line < uses_end)
            .max();
        match within {
            Some(l) => self.last_printed[&l],
            None => self.last_code(|o| o <= line).unwrap_or(0),
        }
    }

    /// The index of the last printed line of code whose origin `keep` takes.
    fn last_code(&self, keep: impl Fn(usize) -> bool) -> Option<usize> {
        self.printed
            .iter()
            .rposition(|(o, t, _)| keep(*o) && t.as_ref().is_some_and(|t| !t.is_empty()))
    }

    /// The text: each comment on its own line before the first line whose code came after it.
    fn emit(self, own: &[Own], trailing: &HashMap<usize, Vec<String>>) -> String {
        let Layout {
            rows,
            printer,
            printed,
            ends,
            gap,
            ..
        } = self;
        let opener = if printer.bny { ':' } else { '{' };
        let mut out: Vec<String> = Vec::new();
        let mut line = |origin: usize, text: String, starts: bool, after_blank: Option<bool>| {
            let after_code = out
                .last()
                .is_some_and(|l| !l.is_empty() && !l.ends_with(opener));
            if starts && after_code && after_blank.unwrap_or_else(|| blank(&rows, origin - 1)) {
                out.push(String::new());
            }
            out.push(text);
        };

        let mut own = own.iter().peekable();
        for (k, (origin, text, starts)) in printed.into_iter().enumerate() {
            while let Some((at, under, comment)) = own.next_if(|(at, _, _)| *at < origin) {
                let pad = match (ends.get(&k), &text) {
                    (Some(pad), _) => pad.clone(),
                    (None, Some(t)) => indent(t, printer.indent),
                    (None, None) => unreachable!("the end of a .bny block has its indent"),
                };
                // Under the `}` of its line, with no line between
                line(*at, format!("{pad}{comment}"), true, under.then_some(false));
            }
            let Some(text) = text else { continue };
            let text = match trailing.get(&k) {
                Some(tr) => std::iter::once(text)
                    .chain(tr.iter().cloned())
                    .collect::<Vec<_>>()
                    .join("  "),
                None => text,
            };
            line(origin, text, starts, gap.get(&k).copied());
        }
        for (at, under, comment) in own {
            line(*at, comment.clone(), true, under.then_some(false));
        }

        let mut result = out.join("\n");
        result.push('\n');
        result
    }
}

fn blank(rows: &[&str], line: usize) -> bool {
    1 <= line && line <= rows.len() && rows[line - 1].trim().is_empty()
}

fn pad_of(text: &str) -> &str {
    &text[..text.len() - text.trim_start().len()]
}

/// Whether a printed line starts by closing a block or a list: `}`, `} @frame`, `) -> Float {`,
/// `](`.
fn closes(text: &str) -> bool {
    text.trim_start().starts_with(['}', ')', ']'])
}

fn indent(text: &str, step: &str) -> String {
    // Before a closing bracket, the comment belongs to what it closes
    let step = if closes(text) { step } else { "" };
    format!("{}{step}", pad_of(text))
}

/// A comment token of a text in `syntax` as the text in `to` writes it: `// x` is `# x`.
fn respell(c: Token, syntax: Syntax, to: Syntax) -> Token {
    if syntax == to {
        return c;
    }
    let text = format!("{}{}", to.comment(), &c.text[syntax.comment().len()..]);
    Token::new(c.kind, text, c.line, c.col, c.width)
}

/// An entry of an annotation to print: its origin, None for that of the line before, and its text.
type EntryText = (Option<usize>, String);
/// An annotation to print: its name, its entries and the place of their list.
type Part = (String, Vec<EntryText>, List);

/// `@name entry, entry`, on one line.
fn annotation(name: &str, entries: &[EntryText]) -> String {
    if entries.is_empty() {
        format!("@{name}")
    } else {
        let entries: Vec<&str> = entries.iter().map(|(_, e)| e.as_str()).collect();
        format!("@{name} {}", entries.join(", "))
    }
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
    /// The place of its arguments
    list: List,
}

/// How the items of a list spread (`Printer::spread_with`).
struct Spread<'a, T> {
    items: &'a [T],
    /// What follows the last item, on its line: the comma of a tuple of one
    comma: &'a str,
    /// The bracket closing the list, and what follows it
    close: &'a str,
    /// The place of the list
    list: List,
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
            places: Places::default(),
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
                    for (i, s) in g.body.iter().enumerate() {
                        let described = i == 0 && g.description.is_some();
                        lines.extend(self.statement_lines(s, self.indent, described, None));
                    }
                    let empty = g.body.is_empty() && g.description.is_none();
                    lines.extend(self.end(g.end, "", empty));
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

    /// The flat text of a list, its brackets included, `list` its place.
    fn listed(&self, mut text: String, list: List) -> String {
        if self.places.commented(list) {
            text.push(BREAK);
        }
        text
    }

    /// `(x: Float, y: Int = 3)`: params on one line.
    fn params(&self, params: &[Param], list: List) -> String {
        let params: Vec<String> = params.iter().map(|p| self.format_param(p)).collect();
        self.listed(format!("({})", params.join(", ")), list)
    }

    /// `(min: 0.0, max: 1.0)`, or nothing: options on one line.
    fn options(&self, options: &[Arg]) -> String {
        if options.is_empty() {
            return String::new();
        }
        // Those of an item may be read from two lists: `a(min: 0.0): Float(max: 1.0) = b`
        let text = format!("({})", self.format_args(options));
        let text = self.listed(text, self.places.list_of(&options[..1]));
        self.listed(text, self.places.list_of(options))
    }

    /// `record Player(position: Vector, lives: Int = 3)`, one field per line when it does not fit, as
    /// a graph's inputs.
    fn record_type(&self, r: &RecordType) -> Vec<(usize, String)> {
        let fields = self.params(&r.fields, self.places.list_of(&r.fields));
        let line = format!("record {}{fields}", r.name);
        if fits(&line) {
            return vec![(r.line, line)];
        }
        let mut lines = vec![(r.line, format!("record {}(", r.name))];
        lines.extend(self.params_per_line(&r.fields, self.param_step));
        lines.push((r.end, ")".to_string()));
        lines
    }

    /// `enum Mode(Idle, Walk)`, one case per line when it does not fit; a case that does not fit on
    /// its line has its fields one per line, one step further in.
    fn enum_type(&self, e: &EnumType) -> Vec<(usize, String)> {
        let cases: Vec<String> = e.cases.iter().map(|c| self.case(c)).collect();
        let cases = format!("({})", cases.join(", "));
        let cases = self.listed(cases, self.places.list_of(&e.cases));
        let line = format!("enum {}{cases}", e.name);
        if fits(&line) {
            return vec![(e.line, line)];
        }
        let step = self.param_step;
        let mut lines = vec![(e.line, format!("enum {}(", e.name))];
        for c in &e.cases {
            let line = format!("{step}{},", self.case(c));
            match c.fields {
                Some(ref fields) if !fits(&line) => {
                    lines.push((c.line, format!("{step}{}(", c.name)));
                    lines.extend(self.params_per_line(fields, &format!("{step}{step}")));
                    let end = self.params_end(fields, self.places.list_of(fields), c.line);
                    lines.push((end, format!("{step}),")));
                }
                _ => lines.push((c.line, line)),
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
            Some(ref fields) => {
                format!(
                    "{}{}",
                    c.name,
                    self.params(fields, self.places.list_of(fields))
                )
            }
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
            Some(why) => Err(BnError::new(filename, 1, 1, why.clone())),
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
            self.unwritable.borrow_mut().get_or_insert_with(|| {
                format!("'{n}' is a reserved word in .bny: rename it to write the text as .bny")
            });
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
    /// The line that closes a block: `}`, or none in .bny, whose indentation closes it: a block
    /// with nothing in it (`empty`) holds a `pass` there.
    fn end(&self, origin: usize, pad: &str, empty: bool) -> Vec<(usize, String)> {
        if !self.bny {
            vec![(origin, format!("{pad}}}"))]
        } else if empty {
            vec![(origin, format!("{pad}{}pass", self.indent))]
        } else {
            Vec::new()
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
            self.listed(format!(" ({})", names.join(", ")), self.places.use_list(u))
        } else {
            String::new()
        };
        let line = format!("use {}{}{}{}", u.name, alias_str, names_str, tail);
        if fits(&line) || u.names.is_none() {
            return vec![(u.line, line)];
        }
        let names = u.names.as_deref().unwrap_or_default();
        let (origins, end) = self
            .places
            .use_names(u)
            .filter(|(origins, _)| origins.len() == names.len())
            .unwrap_or_else(|| (vec![u.line; names.len()], u.line));
        let mut lines = vec![(u.line, format!("use {}{} (", u.name, alias_str))];
        for (origin, n) in origins.into_iter().zip(names) {
            lines.push((origin, format!("{}{},", self.indent, n)));
        }
        lines.push((end, format!("){}", tail)));
        lines
    }

    fn format_header(&self, g: &Graph) -> Vec<(usize, String)> {
        let lead = format!(
            "{}{} graph {}{}",
            g.kind,
            flat(self.options(&g.settings)),
            self.name_display(&g.name),
            self.type_params(g)
        );
        let list = self.places.parameters(g);
        let outs_list = self.places.outputs(list);
        let outputs = self.signature_outputs(&g.outputs, g.single_output, outs_list);
        let params = self.params(&g.params, list);
        let head = format!("{lead}{params} -> {outputs}{}", self.opens);
        // Panels always take one line per item, their contents one step further in
        let paneled = (g.param_tree.is_some(), g.output_tree.is_some());
        if fits(&head) && !paneled.0 && !paneled.1 {
            return vec![(g.line, head)];
        }

        let mut lines = Vec::new();
        if !g.params.is_empty() || paneled.0 || self.places.commented(list) {
            let ins = g.tree("INPUT");
            let ins_last = self.last_line(&ins, list);
            lines.push((g.line, format!("{lead}(")));
            lines.extend(self.one_per_line(&ins, self.param_step));
            lines.push((ins_last, format!(") -> {}{}", outputs, self.opens)));
        } else {
            lines.push((g.line, format!("{lead}() -> {}{}", outputs, self.opens)));
        }

        if (fits(&lines.last().unwrap().1) && !paneled.1) || g.single_output {
            return lines;
        }
        // Outputs that do not fit on the closing line: one per line as well
        let close = if lines.len() > 1 {
            ") -> (".to_string()
        } else {
            format!("{lead}() -> (")
        };
        let outs = g.tree("OUTPUT");
        let outs_last = self.last_line(&outs, outs_list);
        let last_idx = lines.len() - 1;
        lines[last_idx].1 = close;
        lines.extend(self.one_per_line(&outs, self.param_step));
        lines.push((outs_last, format!("){}", self.opens)));
        lines
    }

    /// Params and panels one per line, separated by commas. An empty panel holding comments keeps
    /// its braces apart, around them.
    fn one_per_line(&self, items: &[ParamTreeItem], pad: &str) -> Vec<(usize, String)> {
        let mut lines = Vec::new();
        for i in items {
            match i {
                ParamTreeItem::Panel(p) => {
                    let opt_str = self.options(&p.options);
                    let items = self.places.panel_items(p);
                    let apart = !p.items.is_empty() || self.places.commented(items);
                    let close = if apart { " {" } else { " {}," };
                    let head = format!("{}{}{}{}", pad, quote(&p.name), opt_str, close);
                    if !fits(&head) && !p.options.is_empty() {
                        let open = format!("{}{}(", pad, quote(&p.name));
                        lines.extend(self.spread(
                            &open,
                            &p.options,
                            p.line,
                            pad,
                            &format!("){}", close),
                            self.places.list_of(&p.options),
                        ));
                    } else {
                        lines.push((p.line, head));
                    }
                    if apart {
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

    /// The source line of the bracket closing the list of a graph's inputs or outputs; without a
    /// source, that of its last item's end.
    fn last_line(&self, items: &[ParamTreeItem], list: List) -> usize {
        self.places.end(list).unwrap_or(match items.last() {
            Some(ParamTreeItem::Panel(p)) => p.end,
            Some(ParamTreeItem::Param(p)) => p.line,
            None => 0,
        })
    }

    /// The same for a list of params alone, `line` when it is empty.
    fn params_end(&self, params: &[Param], list: List, line: usize) -> usize {
        let last = params.last().map_or(line, |p| p.line);
        self.places.end(list).unwrap_or(last)
    }

    fn format_param(&self, p: &Param) -> String {
        let options = self.options(&p.options);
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

    /// A param on a line of its own at `pad`; its options one per line when it does not fit.
    fn param_lines(&self, p: &Param, pad: &str, tail: &str) -> Vec<(usize, String)> {
        let line = format!("{}{}{}", pad, self.format_param(p), tail);
        if fits(&line) || p.options.is_empty() {
            return vec![(p.line, line)];
        }
        let head = format!("{}{}(", pad, self.param_head(p));
        self.spread(
            &head,
            &p.options,
            p.line,
            pad,
            &format!("){}{}", self.param_rest(p), tail),
            self.places.list_of(&p.options),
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
        flat(text)
    }

    fn format_statement(&self, s: &Stmt, pad: &str) -> Vec<(usize, String)> {
        self.statement_lines(s, pad, false, None)
    }

    /// A statement indented by `pad`; a frame with its body one step further in, or its one
    /// statement and `@frame`. `described`, the first statement after a description; `frame`, the
    /// frame around this one statement, written `@frame` after it.
    fn statement_lines(
        &self,
        s: &Stmt,
        pad: &str,
        described: bool,
        frame: Option<&Frame>,
    ) -> Vec<(usize, String)> {
        match s {
            Stmt::Frame(f) if self.braceless(f) => {
                self.statement_lines(&f.body[0], pad, false, Some(f))
            }
            Stmt::Frame(f) => {
                let (head, parts) = self.frame_ends(f, described);
                if f.body.is_empty() {
                    let empty = if self.bny { " pass" } else { "}" };
                    let lines = vec![(f.line, format!("{pad}{head}{empty}"))];
                    return self.annotate(lines, pad, &parts);
                }
                let head = vec![(f.line, format!("{pad}{head}"))];
                self.annotate(self.block(head, &f.body, f.end, pad), pad, &parts)
            }
            Stmt::Assign(a) if a.value.body().is_some() => {
                let parts = self.body_call_parts(s, frame);
                let head = self.body_head(&a.name, &a.value, pad, a.line);
                let (body, end) = a.value.body().expect("a body");
                self.annotate(self.block(head, body, end, pad), pad, &parts)
            }
            _ => {
                let parts = self.annotation_parts(s, frame);
                self.annotated(&|tail| self.plain_statement(s, pad, tail), pad, &parts)
            }
        }
    }

    /// An assignment or a return of a value, `tail` at its end.
    fn plain_statement(&self, s: &Stmt, pad: &str, tail: &str) -> Vec<(usize, String)> {
        match s {
            Stmt::Assign(a) => match &a.value {
                AssignValue::Expr(e) => {
                    let lead = format!("{}{} = ", pad, self.key(&a.name));
                    self.value(&lead, e, a.line, pad, tail)
                }
                _ => unreachable!("a call with a body is no plain statement"),
            },
            Stmt::Return(r) => match &r.value {
                ReturnValue::Record(rec) => {
                    let list = self.places.list_after(rec);
                    let fields = format!("({})", self.format_args(&rec.fields));
                    let line = format!("{pad}return {}{tail}", self.listed(fields, list));
                    if fits(&line) {
                        vec![(r.line, line)]
                    } else {
                        let lead = format!("{}return (", pad);
                        let close = format!("){}", tail);
                        self.spread(&lead, &rec.fields, r.line, pad, &close, list)
                    }
                }
                ReturnValue::Expr(e) => {
                    let lead = format!("{}return ", pad);
                    self.value(&lead, e, r.line, pad, tail)
                }
            },
            Stmt::Frame(_) => unreachable!("a frame is no plain statement"),
        }
    }

    /// `head`, then the statements of its block one step further in than `pad`, then its end.
    fn block(
        &self,
        mut lines: Vec<(usize, String)>,
        body: &[Stmt],
        end: usize,
        pad: &str,
    ) -> Vec<(usize, String)> {
        let inner_pad = format!("{}{}", pad, self.indent);
        for inner in body {
            lines.extend(self.format_statement(inner, &inner_pad));
        }
        lines.extend(self.end(end, pad, body.is_empty()));
        lines
    }

    /// Whether a frame is written as its one statement and `@frame`: one statement, no frame,
    /// and no annotation of the frame's own, which would read as the statement's. A .bny has no
    /// `}` to write it after a call with a body.
    fn braceless(&self, f: &Frame) -> bool {
        if f.body.len() != 1 || !f.annotations.is_empty() {
            return false;
        }
        match &f.body[0] {
            Stmt::Frame(_) => false,
            Stmt::Assign(a) => !(self.bny && a.value.body().is_some()),
            Stmt::Return(_) => true,
        }
    }

    /// What opens a frame's block, and the annotations after its end: `{` and `@frame …` in
    /// .bn, where a frame with nothing to say and no description before it takes none;
    /// `"Title" teal:` in .bny, which has no `}`.
    fn frame_ends(&self, f: &Frame, described: bool) -> (String, Vec<Part>) {
        let mut parts = self.host_parts(&f.annotations);
        if self.bny {
            if let Some(first) = parts.first() {
                self.refuse(&format!(
                    "an annotation after a frame has no .bny spelling: @{}",
                    first.0
                ));
            }
            return (self.frame_head(f), Vec::new());
        }
        let entries = self.frame_entries(f);
        // After a description, a plain `{` would read as a frame titled by it
        if !entries.is_empty() || described {
            parts.insert(0, ("frame".to_string(), entries, self.places.frame_list(f)));
        }
        ("{".to_string(), parts)
    }

    /// The annotations after a call with a body, which a .bny, with no `}`, cannot write.
    fn body_call_parts(&self, s: &Stmt, frame: Option<&Frame>) -> Vec<Part> {
        let parts = self.annotation_parts(s, frame);
        if let (Some(first), true) = (parts.first(), self.bny) {
            self.refuse(&format!(
                "an annotation after a call with a body has no .bny spelling: @{}",
                first.0
            ));
        }
        parts
    }

    /// Keeps the first reason the text has no spelling in the syntax it is printed in.
    fn refuse(&self, message: &str) {
        self.unwritable
            .borrow_mut()
            .get_or_insert_with(|| message.to_string());
    }

    /// The annotations after a statement: its look, the frame around it, those of a host.
    fn annotation_parts(&self, s: &Stmt, frame: Option<&Frame>) -> Vec<Part> {
        let (look, annotations) = match s {
            Stmt::Assign(a) => (a.look.as_ref(), &a.annotations),
            Stmt::Return(r) => (r.look.as_ref(), &r.annotations),
            Stmt::Frame(f) => (None, &f.annotations),
        };
        let mut parts = Vec::new();
        if let Some(look) = look {
            let list = self.places.annotation_list(look);
            parts.push(("look".to_string(), self.look_entries(look), list));
        }
        if let Some(f) = frame {
            let list = self.places.frame_list(f);
            parts.push(("frame".to_string(), self.frame_entries(f), list));
        }
        parts.extend(self.host_parts(annotations));
        parts
    }

    fn host_parts(&self, annotations: &[Annotation]) -> Vec<Part> {
        let part = |a: &Annotation| {
            let list = self.places.annotation_list(a);
            (a.name.clone(), self.host_entries(a), list)
        };
        annotations.iter().map(part).collect()
    }

    /// `label: "Height"`, `color: teal`, `hide`, `mute`: what a look holds.
    fn look_entries(&self, look: &Look) -> Vec<EntryText> {
        let places = self.places.entries(self.places.annotation_list(look));
        let at = |name: &str| places.get(name).copied();
        let mut entries = Vec::new();
        if let Some(ref label) = look.label {
            entries.push((at("label"), format!("label: {}", quote(label))));
        }
        if let Some(ref color) = look.color {
            entries.push((at("color"), format!("color: {}", self.entry_color(color))));
        }
        entries.extend(look.flags.iter().map(|f| (at(f), f.clone())));
        entries
    }

    /// `title: "Noise"`, `color: teal`, `continues`: what a frame's head says.
    fn frame_entries(&self, f: &Frame) -> Vec<EntryText> {
        let places = self.places.entries(self.places.frame_list(f));
        let at = |name: &str| places.get(name).copied();
        let mut entries = Vec::new();
        if let Some(ref label) = f.label {
            entries.push((at("title"), format!("title: {}", quote(label))));
        }
        match (&f.color, f.continued) {
            (_, true) => entries.push((at("continues"), "continues".to_string())),
            (Some(color), false) => {
                entries.push((at("color"), format!("color: {}", self.entry_color(color))))
            }
            (None, false) => {}
        }
        entries
    }

    fn host_entries(&self, a: &Annotation) -> Vec<EntryText> {
        a.entries
            .iter()
            .map(|e| {
                let text = match &e.value {
                    None => e.name.clone(),
                    Some(EntryValue::Color(c)) => format!("{}: {}", e.name, self.color(c)),
                    Some(EntryValue::Value(v)) => {
                        format!("{}: {}", e.name, flat(self.format_expr(v, 0)))
                    }
                };
                (Some(e.line), text)
            })
            .collect()
    }

    /// A color in an entry: a CSS name bare, `teal`; a code with its `#`, `#e07030` (`0xe07030`
    /// in .bny).
    fn entry_color(&self, color: &str) -> String {
        let text = self.color(color);
        let word = text.strip_prefix('#').unwrap_or(&text);
        if is_css_name(word) && !is_hex(word) {
            word.to_string()
        } else {
            text
        }
    }

    /// The lines `lines_with(tail)` makes, `tail` the annotations `parts`: each on the last line
    /// while it fits there, else in parentheses, its entries one per line one indent further in
    /// than `pad`, the `)` after the last, and the annotations after it on that line.
    fn annotated(
        &self,
        lines_with: &dyn Fn(&str) -> Vec<(usize, String)>,
        pad: &str,
        parts: &[Part],
    ) -> Vec<(usize, String)> {
        let mut tail = String::new();
        for (k, (name, entries, list)) in parts.iter().enumerate() {
            let one = format!(" {}", annotation(name, entries));
            let ends = |lines: Vec<(usize, String)>| {
                lines.last().is_some_and(|(_, t)| char_len(t) <= WIDTH)
            };
            if !self.places.commented(*list)
                && (entries.is_empty() || ends(lines_with(&format!("{tail}{one}"))))
            {
                tail.push_str(&one);
                continue;
            }
            let mut lines = lines_with(&format!("{tail} @{name}("));
            let origin = lines.last().expect("a line").0;
            let (_, head) = lines.pop().expect("a line");
            let list = Spread {
                items: entries,
                comma: "",
                close: ")",
                list: *list,
            };
            lines.extend(
                self.spread_with(&head, list, origin, pad, &|(at, e), p, t| {
                    vec![(at.unwrap_or(origin), format!("{p}{e}{t}"))]
                }),
            );
            let (at, last) = lines.pop().expect("a line");
            let rest = self.annotated(
                &|t: &str| vec![(at, format!("{last}{t}"))],
                pad,
                &parts[k + 1..],
            );
            lines.extend(rest);
            return lines;
        }
        lines_with(&tail)
    }

    /// `lines` with the annotations `parts` after the last one, as `annotated` puts them.
    fn annotate(
        &self,
        lines: Vec<(usize, String)>,
        pad: &str,
        parts: &[Part],
    ) -> Vec<(usize, String)> {
        let with = |t: &str| {
            let mut out = lines.clone();
            if let Some(last) = out.last_mut() {
                last.1.push_str(t);
            }
            out
        };
        self.annotated(&with, pad, parts)
    }

    /// `name = call(argument, item: value, …) -> {`, one argument per line when it does not fit.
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
                let list = self.places.arguments(c);
                let args = self.listed(format!("({}", self.format_args(&c.args)), list);
                let line = format!("{pad}{name} = {named}{args}{arrow}");
                if fits(&line) {
                    return vec![(assign_line, line)];
                }
                let lead = format!("{}{} = ", pad, name);
                let call = CallParts {
                    name: &callee_name,
                    settings: &c.settings,
                    args: &c.args,
                    list,
                };
                self.call_lines(&lead, &call, assign_line, pad, arrow)
            }
            AssignValue::Expr(_) => unreachable!(),
        }
    }

    /// `name = graph(x: Float, …) -> Float {`, one input per line when it does not fit; its outputs
    /// too when they hold a comment.
    fn nameless_head(
        &self,
        name: &str,
        c: &NamelessGraph,
        pad: &str,
        assign_line: usize,
    ) -> Vec<(usize, String)> {
        let list = self.places.parameters(c);
        let outs_list = self.places.outputs(list);
        let outs = self.signature_outputs(&c.outputs, c.single_output, outs_list);
        let lead = format!("{pad}{} = graph", self.key(name));
        let params = self.params(&c.params, list);
        let line = format!("{lead}{params} -> {outs}{}", self.opens);
        if fits(&line) || !line.contains(BREAK) && c.params.is_empty() {
            return vec![(assign_line, line)];
        }
        let inner = format!("{}{}", pad, self.indent);
        let mut lines = Vec::new();
        let (at, last) = if c.params.is_empty() && !self.places.commented(list) {
            (assign_line, format!("{lead}()"))
        } else {
            lines.push((assign_line, format!("{lead}(")));
            lines.extend(self.params_per_line(&c.params, &inner));
            (self.params_end(&c.params, list, c.line), format!("{pad})"))
        };
        if !outs.contains(BREAK) {
            lines.push((at, format!("{last} -> {outs}{}", self.opens)));
            return lines;
        }
        lines.push((at, format!("{last} -> (")));
        lines.extend(self.params_per_line(&c.outputs, &inner));
        let end = self.params_end(&c.outputs, outs_list, c.line);
        lines.push((end, format!("{pad}){}", self.opens)));
        lines
    }

    /// `Float`, or `(x: Float, y: Int)`, `list` the place of that list.
    fn signature_outputs(&self, outputs: &[Param], single: bool, list: List) -> String {
        if single {
            outputs[0].type_name.clone()
        } else {
            self.params(outputs, list)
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
    /// On one line when it `fits`; else the outermost structure spreads, one item per line one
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
        let line = format!("{}{}{}", lead, self.format_expr(e, outer), tail);
        if fits(&line) {
            return vec![(origin, line)];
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
        match e {
            Expr::Call(c)
                if !c.args.is_empty() || !c.settings.is_empty() || line.contains(BREAK) =>
            {
                self.call_layout(c, lead, pad, tail, origin)
            }
            Expr::Tuple(t) => {
                let list = Spread {
                    items: &t.items,
                    // One item takes a comma, else it reads as the item alone: `(LEFT,)`
                    comma: if t.items.len() == 1 { "," } else { "" },
                    close: &format!("){tail}"),
                    list: self.places.list_at(t),
                };
                self.spread_with(&format!("{lead}("), list, origin, pad, &|item, p, t| {
                    self.layout(item, p, p, t, 0, item.first_line())
                })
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
                let close = format!("){}", tail);
                let list = self.places.list_after(w);
                lines.extend(self.spread(&last, &w.fields, at, pad, &close, list));
                lines
            }
            Expr::Match(m) => {
                // The subject on the line, then each case on a line of its own, the brace on its
                // own line
                let head = format!("{}match {} {{", lead, self.format_expr(&m.subject, 9));
                let list = Spread {
                    items: &m.cases,
                    comma: "",
                    close: "",
                    list: None,
                };
                let mut lines = self.spread_with(&head, list, origin, pad, &|c, p, t| {
                    let case_lead = format!("{}{}: ", p, self.case_head(c));
                    self.layout(&c.value, &case_lead, p, t, 0, c.line)
                });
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
            Expr::Cond(c) => self.cond_layout(c, lead, pad, tail, origin),
            _ => vec![(origin, line)],
        }
    }

    /// A call that does not fit on its line, after `lead`: its arguments spread, and its declared
    /// outputs too when they do not fit on the closing line.
    fn call_layout(
        &self,
        c: &Call,
        lead: &str,
        pad: &str,
        tail: &str,
        origin: usize,
    ) -> Vec<(usize, String)> {
        let list = self.places.arguments(c);
        let outs_list = self.places.outputs(list);
        let outs = c.outputs.as_deref().unwrap_or_default();
        let outputs = c
            .outputs
            .as_ref()
            .map(|o| {
                format!(
                    " -> {}",
                    self.signature_outputs(o, c.single_output, outs_list)
                )
            })
            .unwrap_or_default();
        let name = self.typed(c);
        let call = CallParts {
            name: &name,
            settings: &c.settings,
            args: &c.args,
            list,
        };
        if !outputs.contains(BREAK) {
            let close = format!("){}{}", outputs, tail);
            let lines = self.call_lines(lead, &call, origin, pad, &close);
            let long = char_len(&lines.last().unwrap().1) > WIDTH;
            if !long || outs.is_empty() || c.single_output {
                return lines;
            }
        }
        // Declared outputs that do not fit on the closing line: one per line as well
        let mut lines = self.call_lines(lead, &call, origin, pad, ") -> (");
        let (at, last) = lines.pop().unwrap();
        let list = Spread {
            items: outs,
            comma: "",
            close: &format!("){}", tail),
            list: outs_list,
        };
        lines.extend(self.spread_with(&last, list, at, pad, &|o, p, t| self.param_lines(o, p, t)));
        lines
    }

    /// A conditional too long for its line: its first part after `lead`, then each of the two others
    /// on a line of its own, one indent further in, like operators. In .bn the condition comes first
    /// (`c`, `? a`, `: b`); in .bny the value (`a`, `if c`, `else b`).
    fn cond_layout(
        &self,
        c: &Cond,
        lead: &str,
        pad: &str,
        tail: &str,
        origin: usize,
    ) -> Vec<(usize, String)> {
        let inner = format!("{}{}", pad, self.indent);
        let (first, second, second_word, last_word) = if self.bny {
            (&c.then, &c.cond, "if ", "else ")
        } else {
            (&c.cond, &c.then, "? ", ": ")
        };
        let mut lines = self.layout(first, lead, &inner, "", 1, origin);
        let second_lead = format!("{inner}{second_word}");
        lines.extend(self.layout(second, &second_lead, &inner, "", 1, c.line));
        let last_lead = format!("{inner}{last_word}");
        lines.extend(self.layout(
            &c.orelse,
            &last_lead,
            &inner,
            tail,
            0,
            c.orelse.first_line(),
        ));
        lines
    }

    /// Whether `format_expr(e, outer)` puts `e` in parentheses.
    fn parenthesized(&self, e: &Expr, outer: usize) -> bool {
        match e {
            // Declared outputs end a call: picking one of them takes parentheses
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

    /// `head` then one argument per line one indent further in, as `spread_with` puts them.
    fn spread(
        &self,
        head: &str,
        items: &[Arg],
        origin: usize,
        pad: &str,
        close: &str,
        list: List,
    ) -> Vec<(usize, String)> {
        let list = Spread {
            items,
            comma: "",
            close,
            list,
        };
        self.spread_with(head, list, origin, pad, &|a, p, t| self.argument(a, p, t))
    }

    /// `head` then one item per line one indent further in, as `item` lays it out, the last one
    /// ending with the list's `comma` and `close`. When a comment of the list goes after that last
    /// line, `close` goes under it, on a line of its own.
    fn spread_with<T>(
        &self,
        head: &str,
        list: Spread<'_, T>,
        origin: usize,
        pad: &str,
        item: &Item<'_, T>,
    ) -> Vec<(usize, String)> {
        let inner = format!("{}{}", pad, self.indent);
        let ended = |tail: &str| match list.items.split_last() {
            Some((last, others)) => {
                let mut lines = vec![(origin, head.to_string())];
                for a in others {
                    lines.extend(item(a, &inner, ","));
                }
                lines.extend(item(last, &inner, &format!("{}{tail}", list.comma)));
                lines
            }
            None => vec![(origin, format!("{head}{tail}"))],
        };
        if !self.places.commented(list.list) {
            return ended(list.close);
        }
        let mut bare = ended("");
        if self.places.leaves(list.list, &bare) {
            let end = self.places.end(list.list).expect("a list of the source");
            bare.push((end, format!("{pad}{}", list.close)));
            return bare;
        }
        // Laid out again only when `close` is too long for that line: each list in another would be
        // laid out twice as many times as the one around it
        let last = bare.last_mut().expect("a line");
        last.1.push_str(list.close);
        if fits(&last.1) {
            bare
        } else {
            ended(list.close)
        }
    }

    /// A call that does not fit on its line, after `lead`, `close` after its last argument.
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
            let head = format!("{}{}(", lead, c.name);
            return self.spread(&head, c.args, origin, pad, close, c.list);
        }
        let spreads = !c.args.is_empty() || self.places.commented(c.list);
        let head = format!("{}{}(", lead, self.with_settings(c.name, c.settings));
        if spreads && fits(&head) {
            return self.spread(&head, c.args, origin, pad, close, c.list);
        }
        let open = format!("{}{}[", lead, c.name);
        let settings = Spread {
            items: c.settings,
            comma: "",
            close: "](",
            list: self.places.list_of(c.settings),
        };
        let mut lines = self.spread_with(&open, settings, origin, pad, &|s, p, t| {
            self.setting_lines(s, p, t)
        });
        let (at, last) = lines.pop().unwrap();
        let args = self.listed(self.format_args(c.args), c.list);
        let line = format!("{last}{args}{close}");
        if fits(&line) || !spreads {
            lines.push((at, line));
            return lines;
        }
        lines.extend(self.spread(&last, c.args, at, pad, close, c.list));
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
            let list = self.places.list_of(settings);
            let settings = self.listed(format!("[{}]", self.format_settings(settings)), list);
            format!("{name}{settings}")
        }
    }

    /// An argument on a line of its own at `pad`, laid out like any value; its options one per line
    /// first when it is too long or they hold a comment.
    fn argument(&self, a: &Arg, pad: &str, tail: &str) -> Vec<(usize, String)> {
        let Some(ref name) = a.name else {
            return self.layout(&a.value, pad, pad, tail, 0, a.line);
        };
        let alias = a
            .alias
            .as_ref()
            .map(|x| format!(" as {}", x))
            .unwrap_or_default();
        let options = self.options(&a.options);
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
        let line = format!("{lead}{}{tail}", flat(self.format_expr(&a.value, 0)));
        if !fits(&line) && !a.options.is_empty() {
            // Options first, one per line; the value after them, laid out from the line they end on
            let open = format!("{}{}{}(", pad, self.label_display(name), alias);
            let close = format!("): {}", typed);
            let list = self.places.list_of(&a.options);
            let mut lines = self.spread(&open, &a.options, a.line, pad, &close, list);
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
            options.push_str(&self.options(&a.options));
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
        let text = self.plain_expr(e);
        if self.parenthesized(e, outer) {
            format!("({text})")
        } else {
            text
        }
    }

    /// The text of `e` alone: `format_expr` adds the parentheses its place calls for.
    fn plain_expr(&self, e: &Expr) -> String {
        match e {
            Expr::Number(num) if num.is_int => format!("{}", num.value as i64),
            Expr::Number(num) => float_repr(num.value),
            Expr::String(s) => quote(&s.value),
            Expr::Bool(b) => match (b.value, self.bny) {
                (true, true) => "True",
                (false, true) => "False",
                (true, false) => "true",
                (false, false) => "false",
            }
            .to_string(),
            Expr::Tuple(t) => {
                // One item takes a comma, else it reads as the item alone: `(LEFT,)`
                let items: Vec<String> = t.items.iter().map(|i| self.format_expr(i, 0)).collect();
                let one = if t.items.len() == 1 { "," } else { "" };
                let text = format!("({}{one})", items.join(", "));
                self.listed(text, self.places.list_at(t))
            }
            Expr::Ref(r) => self.key(&r.name),
            Expr::Member(m) => format!(
                "{}.{}",
                self.format_expr(&m.target, 9),
                self.label_display(&m.socket)
            ),
            Expr::Call(c) => {
                let list = self.places.arguments(c);
                let args = self.listed(format!("({})", self.format_args(&c.args)), list);
                let call = format!("{}{args}", self.callee(c));
                match &c.outputs {
                    Some(outs) => {
                        let list = self.places.outputs(list);
                        let outs = self.signature_outputs(outs, c.single_output, list);
                        format!("{call} -> {outs}")
                    }
                    None => call,
                }
            }
            Expr::Neg(neg) => format!("-{}", self.format_expr(&neg.value, 9)),
            Expr::Not(not) => format!("not {}", self.format_expr(&not.value, precedence("not"))),
            Expr::BinOp(b) => format!(
                "{} {} {}",
                self.format_expr(&b.left, self.left_outer(b)),
                b.op,
                self.format_expr(&b.right, precedence(&b.op) + 1)
            ),
            Expr::Cond(c) => {
                // A ternary as condition or as the first branch takes parentheses; as the last one it chains
                let (cond, then) = (self.format_expr(&c.cond, 1), self.format_expr(&c.then, 1));
                let orelse = self.format_expr(&c.orelse, 0);
                if self.bny {
                    format!("{then} if {cond} else {orelse}")
                } else {
                    format!("{cond} ? {then} : {orelse}")
                }
            }
            Expr::With(w) => format!(
                "{} with {}",
                self.format_expr(&w.target, precedence("with")),
                self.listed(
                    format!("({})", self.format_args(&w.fields)),
                    self.places.list_after(w)
                )
            ),
            Expr::Match(m) => {
                let cases: Vec<String> = m
                    .cases
                    .iter()
                    .map(|c| format!("{}: {}", self.case_head(c), self.format_expr(&c.value, 0)))
                    .collect();
                let cases = format!("{{ {} }}", cases.join(", "));
                format!(
                    "match {} {}",
                    self.format_expr(&m.subject, 9),
                    self.listed(cases, self.places.list_of(&m.cases))
                )
            }
            Expr::Pipe(p) => format!(
                "{} {} {}",
                self.format_expr(&p.left, self.pipe_head(&p.left)),
                self.pipe,
                self.format_expr(&p.call, precedence("|>") + 1)
            ),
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
