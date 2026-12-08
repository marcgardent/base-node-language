//! From Python's parse tree to Base Node's syntax tree: each form of the white list onto its node,
//! anything else refused at its place. The same reader as `python/base_node/pybn.py`, `Reader`.

use std::collections::{HashMap, HashSet};

use super::syntax::{Arguments, Ex, Keyword, St, TypeParam as PyTypeParam, E, S};
use super::{unescape, Refused, HELPERS};
use crate::ast::{self, is_identifier, key, Arg, Expr, Param, ParamTreeItem};

type R<T> = Result<T, Refused>;

fn refuse<T>(line: usize, col: usize, message: impl Into<String>) -> R<T> {
    Err(Refused {
        line,
        col,
        message: message.into(),
    })
}

/// `bn.<name>`, or any `bn.<…>` when `name` is empty
fn is_helper(e: &E, name: &str) -> bool {
    matches!(&e.kind, Ex::Attribute(v, attr)
        if matches!(&v.kind, Ex::Name(n) if n == HELPERS) && (name.is_empty() || attr == name))
}

fn is_str(e: &E) -> Option<&str> {
    match &e.kind {
        Ex::Str(s) => Some(s),
        _ => None,
    }
}

const CALLEE: &str =
    "a call's name is a name, or a name of an imported module: m.f(…), getattr(m, \"a b\")(…)";

/// `import m` alone, `m = bn.use(…)` (whole), `from m import …` (from), and whether a use of the same
/// line merged into it: what `Reader::merge` needs
#[derive(Clone, Copy, Default)]
struct UseForm {
    whole: bool,
    from: bool,
    merged: bool,
}

/// `m = bn.use(…)`, or an import
fn is_use(s: &S) -> bool {
    match &s.kind {
        St::Import(_) | St::ImportFrom(..) => true,
        St::Assign(_, v) => matches!(&v.kind, Ex::Call(f, ..) if is_helper(f, "use")),
        _ => false,
    }
}

/// An input or output and the panel path it names, if any
type Placed = (Param, Option<Vec<String>>);
/// A panel's path, options, place in the text, and `at=`: its rank among the items of what holds it
pub(crate) type PanelDecl = (Vec<String>, Vec<Arg>, usize, usize, Option<usize>);

#[derive(Default)]
pub struct Reader {
    modules: HashSet<String>,
}

impl Reader {
    pub fn file(&mut self, module: &[S]) -> R<ast::File> {
        let mut f = ast::File {
            uses: Vec::new(),
            graphs: Vec::new(),
        };
        let mut graphs_started = false;
        // The uses read on the line of the last import, and that line: those of one line may merge
        let mut line_uses: Option<(usize, Vec<usize>)> = None;
        let mut forms: Vec<UseForm> = Vec::new();
        for s in module {
            match &s.kind {
                St::Import(_) | St::ImportFrom(..) | St::Assign(..) if is_use(s) => {
                    if graphs_started {
                        return refuse(s.line, s.col, "an import goes before the first graph");
                    }
                    if line_uses.as_ref().is_some_and(|(l, _)| *l != s.line) {
                        line_uses = None;
                    }
                    for (u, form) in self.use_(s)? {
                        let earlier = line_uses.as_ref().map_or(&[][..], |(_, v)| &v[..]);
                        if !self.merge(&mut f.uses, &mut forms, earlier, u.clone(), form, s)? {
                            f.uses.push(u);
                            forms.push(form);
                            line_uses
                                .get_or_insert_with(|| (s.line, Vec::new()))
                                .1
                                .push(f.uses.len() - 1);
                        }
                    }
                }
                St::Def { .. } => {
                    graphs_started = true;
                    f.graphs.push(self.graph(s)?);
                }
                _ => {
                    return refuse(
                        s.line,
                        s.col,
                        "a .pybn file holds imports, then graphs: decorated functions",
                    )
                }
            }
        }
        Ok(f)
    }

    /// `import m as a; from m import x, y` on one line are one use, `use m as a (x, y)`; so are
    /// `m = bn.use("path"); from m import x` (`use m (x) from "path"`). Whether `u` merged into one
    /// of the uses `earlier` names, false when it stands alone.
    fn merge(
        &mut self,
        uses: &mut [ast::Use],
        forms: &mut [UseForm],
        earlier: &[usize],
        u: ast::Use,
        form: UseForm,
        s: &S,
    ) -> R<bool> {
        for &k in earlier {
            let (e, ef) = (&mut uses[k], &mut forms[k]);
            if e.name != u.name || ef.merged {
                continue;
            }
            if e.names.is_none()
                && u.names.is_some()
                && u.alias.is_none()
                && u.source.is_none()
                && ef.whole
            {
                e.names = u.names;
            } else if u.names.is_none() && e.names.is_some() && form.whole && ef.from {
                self.modules
                    .insert(u.alias.clone().unwrap_or_else(|| u.name.clone()));
                e.alias = u.alias;
                e.source = u.source;
            } else {
                return refuse(
                    s.line,
                    s.col,
                    format!(
                        "one use of {} per line: `import {} as a; from {} import x` is one",
                        pyrepr(&u.name),
                        u.name,
                        u.name
                    ),
                );
            }
            ef.merged = true;
            return Ok(true);
        }
        Ok(false)
    }

    fn use_(&mut self, s: &S) -> R<Vec<(ast::Use, UseForm)>> {
        let (line, col) = (s.line, s.col);
        match &s.kind {
            St::Assign(targets, call) => {
                // `math = bn.use("lib/math.bn")`, `m = bn.use("lib/math.bn", name="math")`
                let Ex::Call(_, args, keywords) = &call.kind else {
                    unreachable!()
                };
                let [E {
                    kind: Ex::Name(target),
                    ..
                }] = targets.as_slice()
                else {
                    return refuse(
                        line,
                        col,
                        "a module from a file is one name: math = bn.use(\"lib/math.bn\")",
                    );
                };
                let source = match args.as_slice() {
                    [a] => is_str(a),
                    _ => None,
                };
                let Some(source) = source else {
                    return refuse(
                        call.line,
                        call.col,
                        "bn.use takes the module's file, a string: bn.use(\"lib/math.bn\")",
                    );
                };
                let (mut name, mut alias) = (target.clone(), None);
                for k in keywords {
                    match (k.arg.as_deref(), is_str(&k.value)) {
                        (Some("name"), Some(v)) if is_identifier(v) => {
                            name = v.to_string();
                            alias = Some(target.clone());
                        }
                        _ => return refuse(
                            k.line,
                            k.col,
                            "bn.use takes the module's name as name=\"math\", when the name it is bound to differs",
                        ),
                    }
                }
                module_name(s, &name)?;
                module_name(s, target)?;
                self.modules.insert(target.clone());
                let u = ast::Use {
                    name,
                    alias,
                    names: None,
                    source: Some(source.to_string()),
                    line,
                    col,
                };
                Ok(vec![(
                    u,
                    UseForm {
                        whole: true,
                        ..UseForm::default()
                    },
                )])
            }
            St::Import(names) => {
                let mut out = Vec::new();
                for (name, alias) in names {
                    module_name(s, name)?;
                    self.modules
                        .insert(alias.clone().unwrap_or_else(|| name.clone()));
                    let u = ast::Use {
                        name: name.clone(),
                        alias: alias.clone(),
                        names: None,
                        source: None,
                        line,
                        col,
                    };
                    let form = UseForm {
                        whole: names.len() == 1,
                        ..UseForm::default()
                    };
                    out.push((u, form));
                }
                Ok(out)
            }
            St::ImportFrom(module, level, names) => {
                let Some(module) = module.as_ref().filter(|_| *level == 0) else {
                    return refuse(line, col, "a relative import: write the module's name");
                };
                module_name(s, module)?;
                let mut out = Vec::new();
                for (n, alias) in names {
                    if alias.is_some() {
                        return refuse(line, col, "`as` on an imported graph: .bn has none");
                    }
                    if n == "*" {
                        return refuse(
                            line,
                            col,
                            "`import *`: write `import m`, which imports every graph",
                        );
                    }
                    out.push(n.clone());
                }
                let u = ast::Use {
                    name: module.clone(),
                    alias: None,
                    names: Some(out),
                    source: None,
                    line,
                    col,
                };
                let form = UseForm {
                    from: true,
                    ..UseForm::default()
                };
                Ok(vec![(u, form)])
            }
            _ => unreachable!(),
        }
    }

    // Graphs

    fn graph(&mut self, d: &S) -> R<ast::Graph> {
        let St::Def {
            name: fname,
            type_params,
            args,
            returns,
            decorators,
            body,
        } = &d.kind
        else {
            unreachable!()
        };
        if decorators.len() != 1 {
            return refuse(
                d.line,
                d.col,
                "a graph has one decorator, its kind: @kind, or @kind(\"name\", option=…)",
            );
        }
        let dec = &decorators[0];
        let mut name = unescape(fname);
        let mut settings = Vec::new();
        let mut panels: HashMap<&str, Vec<PanelDecl>> = HashMap::new();
        let kind = if let Ex::Call(func, pargs, keywords) = &dec.kind {
            let kind = word(func, "a graph's kind")?;
            if pargs.len() > 1 || (pargs.len() == 1 && is_str(&pargs[0]).is_none()) {
                return refuse(
                    dec.line,
                    dec.col,
                    "the kind takes the graph's name, a string, then its settings by name",
                );
            }
            if let Some(a) = pargs.first() {
                name = is_str(a).unwrap().to_string();
                if key(&name) != unescape(fname) {
                    return refuse(
                        d.line,
                        d.col,
                        format!(
                            "the function of the graph {} is named {}",
                            pyrepr(&name),
                            key(&name)
                        ),
                    );
                }
            }
            for k in keywords {
                match k.arg.as_deref() {
                    Some(side @ ("panels" | "output_panels")) => {
                        panels.insert(side, self.panel_decls(&k.value)?);
                    }
                    _ => settings.push(self.named(k)?),
                }
            }
            kind
        } else {
            word(dec, "a graph's kind")?
        };
        let params = self.params(args)?;
        let (outputs, single) = self.outputs(returns.as_ref(), d)?;
        let (params, param_tree) = panel_tree(params, panels.remove("panels"))?;
        let (outputs, output_tree) = panel_tree(outputs, panels.remove("output_panels"))?;
        let (body, description, description_line) = self.body(body, true)?;
        let type_params = type_params.iter().map(type_param).collect::<R<Vec<_>>>()?;
        Ok(ast::Graph {
            kind,
            name,
            params,
            outputs,
            single_output: single,
            body,
            // a graph starts at its decorator, as `kind graph` starts it in .bn
            line: dec.line,
            col: dec.col,
            end: d.end_line,
            description,
            description_line,
            settings,
            param_tree,
            output_tree,
            type_params,
        })
    }

    fn panel_decls(&mut self, n: &E) -> R<Vec<PanelDecl>> {
        let Ex::List(items) = &n.kind else {
            return refuse(n.line, n.col, "panels=[bn.panel(\"Title\", …), …]");
        };
        let mut out = Vec::new();
        for c in items {
            match &c.kind {
                Ex::Call(f, a, kws) if is_helper(f, "panel") && a.len() == 1 => {
                    let mut at = None;
                    let mut options = Vec::new();
                    for k in kws {
                        if k.arg.as_deref() == Some("at") {
                            let Ex::Int(text) = &k.value.kind else {
                                return refuse(
                                    k.line,
                                    k.col,
                                    "a panel's place is at=0, 1, …: its rank among what holds it",
                                );
                            };
                            let v = int_value(text, k.line, k.col).unwrap_or(f64::MAX);
                            at = Some(if v < usize::MAX as f64 { v as usize } else { usize::MAX });
                        } else {
                            options.push(self.named(k)?);
                        }
                    }
                    out.push((panel_path(&a[0])?, options, c.line, c.col, at));
                }
                _ => {
                    return refuse(
                        c.line,
                        c.col,
                        "a panel is bn.panel(\"Title\", options…), or bn.panel((\"Outer\", \"Inner\"), …)",
                    )
                }
            }
        }
        Ok(out)
    }

    fn params(&mut self, a: &Arguments) -> R<Vec<Placed>> {
        if a.posonly || a.vararg || a.kwarg {
            let (line, col) = a.args.first().map_or((0, 0), |p| (p.line, p.col));
            return refuse(line, col, "a graph's inputs are plain parameters");
        }
        let skip = a.args.len() - a.defaults.len();
        let mut out = Vec::new();
        for (i, p) in a.args.iter().enumerate() {
            let default = if i >= skip {
                Some(&a.defaults[i - skip])
            } else {
                None
            };
            out.push(self.param(
                &unescape(&p.name),
                p.annotation.as_ref(),
                default,
                p.line,
                p.col,
            )?);
        }
        for (p, d) in a.kwonly.iter().zip(&a.kw_defaults) {
            out.push(self.param(
                &unescape(&p.name),
                p.annotation.as_ref(),
                d.as_ref(),
                p.line,
                p.col,
            )?);
        }
        Ok(out)
    }

    fn param(
        &mut self,
        ident: &str,
        annotation: Option<&E>,
        default: Option<&E>,
        line: usize,
        col: usize,
    ) -> R<Placed> {
        let Some(annotation) = annotation else {
            return refuse(line, col, "an input takes its type: x: Float");
        };
        let (type_name, name, options, range, panel) = self.type_expr(annotation)?;
        let (name, alias) = match name {
            None => (ident.to_string(), None),
            Some(n) => {
                let alias = if key(&n) == ident {
                    None
                } else {
                    Some(ident.to_string())
                };
                (n, alias)
            }
        };
        let default = default.map(|d| self.expr(d)).transpose()?;
        Ok((
            Param {
                name,
                type_name,
                line,
                col,
                default,
                range,
                options,
                alias,
            },
            panel,
        ))
    }

    /// `Float`, `Int("Group ID", subtype=X)`, either with a range: `Float[0.0:1.0]`
    #[allow(clippy::type_complexity)]
    fn type_expr(
        &mut self,
        n: &E,
    ) -> R<(
        String,
        Option<String>,
        Vec<Arg>,
        Option<(Option<Expr>, Option<Expr>)>,
        Option<Vec<String>>,
    )> {
        let mut n = n;
        let mut range = None;
        if let Ex::Subscript(v, s) = &n.kind {
            match &s.kind {
                Ex::Slice(lo, hi, None) if lo.is_some() || hi.is_some() => {
                    let lo = lo.as_deref().map(|e| self.literal(e)).transpose()?;
                    let hi = hi.as_deref().map(|e| self.literal(e)).transpose()?;
                    range = Some((lo, hi));
                }
                _ => {
                    return refuse(
                        n.line,
                        n.col,
                        "a range is a slice on the type: Float[0.0:1.0], Int[2:]",
                    )
                }
            }
            n = v;
        }
        let mut name = None;
        let mut options = Vec::new();
        let mut panel = None;
        if let Ex::Call(f, args, keywords) = &n.kind {
            if args.len() > 1 || (args.len() == 1 && is_str(&args[0]).is_none()) {
                return refuse(
                    n.line,
                    n.col,
                    "a type takes the socket's name, a string, then its options by name",
                );
            }
            name = args.first().map(|a| is_str(a).unwrap().to_string());
            for k in keywords {
                if k.arg.as_deref() == Some("panel") {
                    panel = Some(panel_path(&k.value)?);
                } else {
                    options.push(self.named(k)?);
                }
            }
            n = f;
        }
        Ok((word(n, "a type")?, name, options, range, panel))
    }

    fn literal(&mut self, n: &E) -> R<Expr> {
        let e = self.expr(n)?;
        if !matches!(
            e,
            Expr::Number(_) | Expr::Bool(_) | Expr::String(_) | Expr::Ref(_)
        ) {
            return refuse(n.line, n.col, "a range's bounds are numbers");
        }
        Ok(e)
    }

    fn outputs(&mut self, r: Option<&E>, _d: &S) -> R<(Vec<Placed>, bool)> {
        let Some(r) = r else {
            return Ok((Vec::new(), false));
        };
        if let Ex::Dict(pairs) = &r.kind {
            return Ok((self.output_dict(pairs, r)?, false));
        }
        let (type_name, name, options, range, panel) = self.type_expr(r)?;
        let p = Param {
            name: name.unwrap_or_else(|| type_name.clone()),
            type_name,
            line: r.line,
            col: r.col,
            default: None,
            range,
            options,
            alias: None,
        };
        Ok((vec![(p, panel)], true))
    }

    fn output_dict(&mut self, pairs: &[(Option<E>, E)], r: &E) -> R<Vec<Placed>> {
        let mut out = Vec::new();
        for (k, v) in pairs {
            let Some((kname, k)) = k
                .as_ref()
                .and_then(|k| is_str(k).map(|s| (s.to_string(), k)))
            else {
                return refuse(
                    r.line,
                    r.col,
                    "an output's name is a string: {\"mesh\": Mesh}",
                );
            };
            let mut v = v;
            let mut alias = None;
            if let Ex::Call(f, a, kws) = &v.kind {
                if is_helper(f, "item") {
                    if a.len() != 1
                        || kws.len() != 1
                        || kws[0].arg.as_deref() != Some("alias")
                        || is_str(&kws[0].value).is_none()
                    {
                        return refuse(
                            v.line,
                            v.col,
                            "an output with an alias is bn.item(Type, alias=\"key\")",
                        );
                    }
                    alias = Some(is_str(&kws[0].value).unwrap().to_string());
                    v = &a[0];
                }
            }
            let (type_name, name, options, range, panel) = self.type_expr(v)?;
            if name.is_some() {
                return refuse(v.line, v.col, "an output's name is its key in the braces");
            }
            out.push((
                Param {
                    name: kname,
                    type_name,
                    line: k.line,
                    col: k.col,
                    default: None,
                    range,
                    options,
                    alias,
                },
                panel,
            ));
        }
        Ok(out)
    }

    // Statements

    fn body(&mut self, stmts: &[S], docstring: bool) -> R<(Vec<ast::Stmt>, Option<String>, usize)> {
        let mut stmts = stmts;
        let mut description = None;
        let mut description_line = 0;
        if docstring {
            if let Some(S {
                kind: St::Expr(E {
                    kind: Ex::Str(s), ..
                }),
                line,
                ..
            }) = stmts.first()
            {
                description = Some(s.clone());
                description_line = *line;
                stmts = &stmts[1..];
            }
        }
        if stmts.len() == 1 && matches!(stmts[0].kind, St::Pass) {
            stmts = &[];
        }
        let body = stmts
            .iter()
            .map(|s| self.statement(s))
            .collect::<R<Vec<_>>>()?;
        Ok((body, description, description_line))
    }

    fn statement(&mut self, s: &S) -> R<ast::Stmt> {
        let (line, col) = (s.line, s.col);
        match &s.kind {
            St::Assign(targets, value) => {
                let [E {
                    kind: Ex::Name(n), ..
                }] = targets.as_slice()
                else {
                    return refuse(line, col, "a statement binds one name: x = …");
                };
                Ok(ast::Stmt::Assign(ast::Assign {
                    name: unescape(n),
                    value: ast::AssignValue::Expr(self.expr(value)?),
                    line,
                    col,
                    look: None,
                }))
            }
            St::AnnAssign(target, annotation, value) => {
                let (Ex::Name(n), Some(value)) = (&target.kind, value) else {
                    return refuse(
                        line,
                        col,
                        "an annotated statement is a look: x: bn.look(…) = …",
                    );
                };
                let value = ast::AssignValue::Expr(self.expr(value)?);
                Ok(ast::Stmt::Assign(ast::Assign {
                    name: unescape(n),
                    value,
                    line,
                    col,
                    look: Some(look(annotation, None)?),
                }))
            }
            St::Return(value) => {
                let Some(value) = value else {
                    return refuse(line, col, "return gives a value");
                };
                let (mut value, mut look_) = (value, None);
                if let Ex::Call(f, args, _) = &value.kind {
                    if is_helper(f, "look") {
                        // `return bn.look(value, "Label", "#e73", hide=True)`: the look of the group output
                        let Some(first) = args.first() else {
                            return refuse(
                                value.line,
                                value.col,
                                "bn.look on a return takes the value first: return bn.look(x, \"Label\")",
                            );
                        };
                        look_ = Some(look(value, Some(&args[1..]))?);
                        value = first;
                    }
                }
                let value = if let Ex::Dict(pairs) = &value.kind {
                    ast::ReturnValue::Record(self.record(pairs, value)?)
                } else {
                    ast::ReturnValue::Expr(self.expr(value)?)
                };
                Ok(ast::Stmt::Return(ast::Return {
                    value,
                    line,
                    col,
                    look: look_,
                }))
            }
            St::With(items, body) => self.frame(s, items, body),
            St::Def { .. } => self.inner(s),
            St::Import(_) => refuse(line, col, "import: not a statement of Base Node"),
            St::ImportFrom(..) => refuse(line, col, "importfrom: not a statement of Base Node"),
            St::Pass => refuse(line, col, "pass: not a statement of Base Node"),
            St::Expr(_) => refuse(line, col, "expr: not a statement of Base Node"),
            St::Other(kind) => refuse(line, col, format!("{}: not a statement of Base Node", kind)),
        }
    }

    fn record(&mut self, pairs: &[(Option<E>, E)], d: &E) -> R<ast::Record> {
        let mut fields = Vec::new();
        for (k, v) in pairs {
            let Some((name, k)) = k
                .as_ref()
                .and_then(|k| is_str(k).map(|s| (s.to_string(), k)))
            else {
                return refuse(
                    d.line,
                    d.col,
                    "a field of the return is named by a string: {\"mesh\": m}",
                );
            };
            fields.push(self.item(&name, v, k.line, k.col)?);
        }
        Ok(ast::Record {
            fields,
            line: d.line,
            col: d.col,
        })
    }

    fn frame(&mut self, s: &S, items: &[(E, Option<E>)], body: &[S]) -> R<ast::Stmt> {
        let [(c, None)] = items else {
            return refuse(
                s.line,
                s.col,
                "a frame is `with bn.frame(\"Title\", \"#color\"):`",
            );
        };
        let Ex::Call(f, args, kws) = &c.kind else {
            return refuse(
                c.line,
                c.col,
                "a frame is `with bn.frame(\"Title\", \"#color\"):`",
            );
        };
        if !is_helper(f, "frame") || !kws.is_empty() || args.len() > 2 {
            return refuse(
                c.line,
                c.col,
                "a frame is `with bn.frame(\"Title\", \"#color\"):`",
            );
        }
        let mut label = None;
        let mut color = None;
        let mut continued = false;
        if let [E {
            kind: Ex::Ellipsis, ..
        }] = args.as_slice()
        {
            // `with bn.frame(...):` continues the last frame without a title
            continued = true;
        } else if let Some(a) = args.first() {
            match &a.kind {
                Ex::Str(t) => label = Some(t.clone()),
                Ex::NoneLit => {}
                _ => return refuse(a.line, a.col, "a frame's title is a string, or None"),
            }
        }
        if let Some(a) = args.get(1) {
            match &a.kind {
                Ex::Ellipsis => continued = true,
                Ex::Str(t) => color = Some(t.clone()),
                _ => {
                    return refuse(
                        a.line,
                        a.col,
                        "a frame's color is a string: \"#teal\"; `...` continues the frame",
                    )
                }
            }
        }
        let (body, _, _) = self.body(body, false)?;
        Ok(ast::Stmt::Frame(ast::Frame {
            label,
            color,
            body,
            line: s.line,
            col: s.col,
            end: s.end_line,
            continued,
        }))
    }

    fn inner(&mut self, d: &S) -> R<ast::Stmt> {
        let St::Def {
            name,
            args,
            returns,
            decorators,
            body,
            ..
        } = &d.kind
        else {
            unreachable!()
        };
        let (line, col) = (d.line, d.col);
        if decorators.is_empty() {
            let params = self.params(args)?.into_iter().map(|(p, _)| p).collect();
            let (outputs, single) = self.outputs(returns.as_ref(), d)?;
            let outputs = outputs.into_iter().map(|(p, _)| p).collect();
            let (body, _, _) = self.body(body, false)?;
            let value = ast::NamelessGraph {
                params,
                outputs,
                single_output: single,
                body,
                line,
                col,
                end: d.end_line,
            };
            return Ok(ast::Stmt::Assign(ast::Assign {
                name: unescape(name),
                value: ast::AssignValue::NamelessGraph(value),
                line,
                col,
                look: None,
            }));
        }
        let [dec @ E {
            kind: Ex::Call(..), ..
        }] = decorators.as_slice()
        else {
            return refuse(
                line,
                col,
                "a call with a body is one decorator: @repeat(n, g=x)",
            );
        };
        if !args.args.is_empty()
            || args.vararg
            || args.kwarg
            || !args.kwonly.is_empty()
            || returns.is_some()
        {
            return refuse(
                line,
                col,
                "the function of a call with a body takes nothing: its items are the call's",
            );
        }
        let call = self.call(dec)?;
        let (body, _, _) = self.body(body, false)?;
        let value = ast::BodyCall {
            name: call.name,
            args: call.args,
            body,
            line: call.line,
            col: call.col,
            end: d.end_line,
            settings: call.settings,
        };
        Ok(ast::Stmt::Assign(ast::Assign {
            name: unescape(name),
            value: ast::AssignValue::BodyCall(value),
            line,
            col,
            look: None,
        }))
    }

    // Expressions

    fn named(&mut self, k: &Keyword) -> R<Arg> {
        let Some(name) = &k.arg else {
            return refuse(k.line, k.col, "settings are given by name");
        };
        Ok(arg(Some(name.clone()), self.expr(&k.value)?, k.line, k.col))
    }

    /// An argument named `name`, its value perhaps wrapped in bn.item(value, type=…, alias=…, options…)
    fn item(&mut self, name: &str, v: &E, line: usize, col: usize) -> R<Arg> {
        if let Ex::Call(f, args, keywords) = &v.kind {
            if is_helper(f, "item") {
                if args.len() != 1 {
                    return refuse(
                        v.line,
                        v.col,
                        "bn.item takes the value, then its options by name",
                    );
                }
                let mut a = arg(Some(name.to_string()), self.expr(&args[0])?, line, col);
                for k in keywords {
                    match k.arg.as_deref() {
                        Some("alias") => match is_str(&k.value) {
                            Some(s) => a.alias = Some(s.to_string()),
                            None => return refuse(k.line, k.col, "an alias is a string"),
                        },
                        Some("type") => {
                            let (type_name, tname, options, range, _) = self.type_expr(&k.value)?;
                            a.type_decl = Some(Param {
                                name: tname.unwrap_or_else(|| name.to_string()),
                                type_name,
                                line: k.value.line,
                                col: k.value.col,
                                default: None,
                                range,
                                options,
                                alias: None,
                            });
                        }
                        None => return refuse(k.line, k.col, "bn.item's options are named"),
                        Some(_) => {
                            let o = self.named(k)?;
                            a.options.push(o);
                        }
                    }
                }
                return Ok(a);
            }
        }
        Ok(arg(Some(name.to_string()), self.expr(v)?, line, col))
    }

    fn args(&mut self, args: &[E], keywords: &[Keyword]) -> R<Vec<Arg>> {
        let mut out = Vec::new();
        for a in args {
            if matches!(a.kind, Ex::Starred(_)) {
                return refuse(a.line, a.col, "*args: give each argument");
            }
            out.push(arg(None, self.expr(a)?, a.line, a.col));
        }
        for k in keywords {
            match (&k.arg, &k.value.kind) {
                (Some(n), _) => out.push(self.item(&unescape(n), &k.value, k.line, k.col)?),
                (None, Ex::Dict(pairs)) => {
                    for (kk, vv) in pairs {
                        let Some((n, kk)) = kk
                            .as_ref()
                            .and_then(|kk| is_str(kk).map(|s| (s.to_string(), kk)))
                        else {
                            return refuse(
                                k.value.line,
                                k.value.col,
                                "**{…} names its arguments with strings",
                            );
                        };
                        out.push(self.item(&n, vv, kk.line, kk.col)?);
                    }
                }
                (None, _) => {
                    return refuse(
                        k.line,
                        k.col,
                        "**: give each argument, or a dict of them: **{\"Is Valid\": v}",
                    )
                }
            }
        }
        Ok(out)
    }

    /// A call's name, settings and template types: `F`, `m.F`, `F[…]`, `bn.typed(F, Vector)[…]`
    fn callee(&mut self, f: &E) -> R<(String, Vec<ast::Setting>, Option<Vec<String>>)> {
        let mut f = f;
        let mut settings = Vec::new();
        let mut type_args = None;
        if let Ex::Subscript(v, s) = &f.kind {
            settings = self.settings(s)?;
            f = v;
        }
        if let Ex::Call(func, args, keywords) = &f.kind {
            if is_helper(func, "typed") {
                if args.len() < 2 || !keywords.is_empty() {
                    return refuse(
                        f.line,
                        f.col,
                        "bn.typed(template, Type, …): a template and the types it is called with",
                    );
                }
                type_args = Some(
                    args[1..]
                        .iter()
                        .map(|t| word(t, "a template's type"))
                        .collect::<R<Vec<_>>>()?,
                );
                f = &args[0];
            }
        }
        match &f.kind {
            Ex::Name(n) => Ok((unescape(n), settings, type_args)),
            Ex::Attribute(v, attr) if matches!(&v.kind, Ex::Name(m) if self.modules.contains(m)) => {
                let Ex::Name(m) = &v.kind else { unreachable!() };
                Ok((format!("{}::{}", m, unescape(attr)), settings, type_args))
            }
            // `getattr(c2, "parallel contour 2d")(…)`: a graph of a module whose name is no Python name
            Ex::Call(g, args, keywords)
                if matches!(&g.kind, Ex::Name(n) if n == "getattr") && keywords.is_empty() =>
            {
                match args.as_slice() {
                    [E {
                        kind: Ex::Name(m), ..
                    }, name]
                        if self.modules.contains(m) && is_str(name).is_some() =>
                    {
                        Ok((
                            format!("{}::{}", m, is_str(name).unwrap()),
                            settings,
                            type_args,
                        ))
                    }
                    _ => refuse(f.line, f.col, CALLEE),
                }
            }
            _ => refuse(f.line, f.col, CALLEE),
        }
    }

    fn settings(&mut self, s: &E) -> R<Vec<ast::Setting>> {
        let items: Vec<&E> = match &s.kind {
            Ex::Tuple(items) => items.iter().collect(),
            _ => vec![s],
        };
        let mut out = Vec::new();
        for i in items {
            if let Ex::Slice(lo, hi, step) = &i.kind {
                match (lo.as_deref(), hi.as_deref(), step) {
                    (
                        Some(E {
                            kind: Ex::Name(n),
                            line,
                            col,
                            ..
                        }),
                        Some(hi),
                        None,
                    ) => out.push(ast::Setting {
                        name: Some(n.clone()),
                        value: self.expr(hi)?,
                        line: *line,
                        col: *col,
                    }),
                    _ => return refuse(i.line, i.col, "a named setting is `name: value`"),
                }
            } else {
                out.push(ast::Setting {
                    name: None,
                    value: self.expr(i)?,
                    line: i.line,
                    col: i.col,
                });
            }
        }
        if out.is_empty() {
            return refuse(
                s.line,
                s.col,
                "empty brackets: a call with no settings writes none",
            );
        }
        Ok(out)
    }

    fn call(&mut self, n: &E) -> R<ast::Call> {
        let Ex::Call(func, args, keywords) = &n.kind else {
            unreachable!()
        };
        let (name, settings, type_args) = self.callee(func)?;
        Ok(ast::Call {
            name,
            args: self.args(args, keywords)?,
            line: n.line,
            col: n.col,
            outputs: None,
            single_output: false,
            type_args,
            settings,
        })
    }

    pub fn expr(&mut self, n: &E) -> R<Expr> {
        let (line, col) = (n.line, n.col);
        Ok(match &n.kind {
            Ex::Bool(v) => Expr::Bool(ast::BoolLit {
                value: *v,
                line,
                col,
            }),
            Ex::Int(text) => Expr::Number(ast::Number {
                value: int_value(text, line, col)?,
                is_int: true,
                line,
                col,
            }),
            Ex::Float(v) => {
                if v.is_infinite() {
                    return refuse(line, col, "number too large");
                }
                Expr::Number(ast::Number {
                    value: *v,
                    is_int: false,
                    line,
                    col,
                })
            }
            Ex::Str(s) => Expr::String(ast::StringLit {
                value: s.clone(),
                line,
                col,
            }),
            Ex::NoneLit => Expr::Ref(ast::Ref {
                name: "None".into(),
                line,
                col,
            }),
            Ex::Odd(kind) => {
                return refuse(line, col, format!("{}: not a value of Base Node", kind))
            }
            Ex::Ellipsis => return refuse(line, col, "ellipsis: not a value of Base Node"),
            Ex::Name(id) => {
                if id == "inf" || id == "nan" {
                    let value = if id == "inf" { f64::INFINITY } else { f64::NAN };
                    Expr::Number(ast::Number {
                        value,
                        is_int: false,
                        line,
                        col,
                    })
                } else {
                    Expr::Ref(ast::Ref {
                        name: unescape(id),
                        line,
                        col,
                    })
                }
            }
            Ex::Tuple(items) => Expr::Tuple(ast::Tuple {
                items: items.iter().map(|i| self.expr(i)).collect::<R<Vec<_>>>()?,
                line,
                col,
            }),
            Ex::Attribute(v, attr) => {
                if matches!(&v.kind, Ex::Name(m) if self.modules.contains(m) || m == HELPERS) {
                    return refuse(line, col, "a module's graph is called: m.f(…)");
                }
                Expr::Member(ast::Member {
                    target: Box::new(self.expr(v)?),
                    socket: attr.clone(),
                    line,
                    col,
                })
            }
            Ex::Call(f, args, keywords) => {
                if let (Ex::Name(g), [target, socket], []) =
                    (&f.kind, args.as_slice(), keywords.as_slice())
                {
                    if g == "getattr" {
                        if let Some(s) = is_str(socket) {
                            return Ok(Expr::Member(ast::Member {
                                target: Box::new(self.expr(target)?),
                                socket: s.to_string(),
                                line,
                                col,
                            }));
                        }
                    }
                }
                if let Ex::Attribute(v, attr) = &f.kind {
                    let module =
                        matches!(&v.kind, Ex::Name(m) if self.modules.contains(m) || m == HELPERS);
                    if attr == "cross" && !module {
                        if args.len() != 1 || !keywords.is_empty() {
                            return refuse(line, col, "u.cross(v) takes one vector");
                        }
                        return Ok(bin("×", self.expr(v)?, self.expr(&args[0])?, line, col));
                    }
                }
                if is_helper(f, "declare") {
                    return self.declare(n, args, keywords);
                }
                if is_helper(f, "ref") {
                    match (args.as_slice(), keywords.is_empty()) {
                        ([a], true) if is_str(a).is_some() => {
                            return Ok(Expr::Ref(ast::Ref {
                                name: is_str(a).unwrap().to_string(),
                                line,
                                col,
                            }))
                        }
                        _ => return refuse(line, col, "bn.ref takes a name, a string"),
                    }
                }
                if let Ex::Attribute(_, attr) = &f.kind {
                    if is_helper(f, "") {
                        return refuse(
                            line,
                            col,
                            format!("bn.{} is not a form of .pybn here", attr),
                        );
                    }
                }
                Expr::Call(self.call(n)?)
            }
            Ex::Unary(op, v) => match *op {
                "-" => {
                    let e = self.expr(v)?;
                    match (e, &v.kind) {
                        (Expr::Number(num), Ex::Int(_) | Ex::Float(_)) => {
                            Expr::Number(ast::Number {
                                value: -num.value,
                                is_int: num.is_int,
                                line,
                                col,
                            })
                        }
                        (e, _) => Expr::Neg(ast::Neg {
                            value: Box::new(e),
                            line,
                            col,
                        }),
                    }
                }
                "not" => Expr::Not(ast::Not {
                    value: Box::new(self.expr(v)?),
                    line,
                    col,
                }),
                _ => return refuse(line, col, "unary + and ~: not operators of Base Node"),
            },
            Ex::BoolOp(op, values) => {
                let mut left = self.expr(&values[0])?;
                for v in &values[1..] {
                    left = bin(op, left, self.expr(v)?, line, col);
                }
                left
            }
            Ex::Compare(left, ops) => {
                if ops.len() != 1 {
                    return refuse(line, col, "comparisons do not chain: (a < b) and (b < c)");
                }
                let (op, right) = &ops[0];
                if !matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") {
                    return refuse(line, col, "is, in: not operators of Base Node");
                }
                bin(op, self.expr(left)?, self.expr(right)?, line, col)
            }
            Ex::Bin(op, left, right) => {
                if *op == ">>" {
                    let ok = matches!(&right.kind, Ex::Call(..))
                        || matches!(&right.kind, Ex::Attribute(v, _) if matches!(v.kind, Ex::Call(..)));
                    if !ok {
                        return refuse(right.line, right.col, "a pipe goes into a call: a >> F(b)");
                    }
                    // where `>>` stands, as `|>` does
                    return Ok(Expr::Pipe(ast::Pipe {
                        left: Box::new(self.expr(left)?),
                        call: Box::new(self.expr(right)?),
                        line: right.line,
                        col: right.col,
                    }));
                }
                let op = match *op {
                    "+" => "+",
                    "-" => "-",
                    "*" => "*",
                    "/" => "/",
                    "@" => "⋅",
                    "^" => "xor",
                    _ => {
                        return refuse(line, col, "%, //, **, <<, |, &: not operators of Base Node")
                    }
                };
                bin(op, self.expr(left)?, self.expr(right)?, line, col)
            }
            Ex::IfExp(test, body, orelse) => Expr::Cond(ast::Cond {
                cond: Box::new(self.expr(test)?),
                then: Box::new(self.expr(body)?),
                orelse: Box::new(self.expr(orelse)?),
                line,
                col,
            }),
            Ex::List(_) => return refuse(line, col, "list: not an expression of Base Node"),
            Ex::Dict(_) => return refuse(line, col, "dict: not an expression of Base Node"),
            Ex::Subscript(..) => {
                return refuse(line, col, "subscript: not an expression of Base Node")
            }
            Ex::Slice(..) => return refuse(line, col, "slice: not an expression of Base Node"),
            Ex::Starred(_) => return refuse(line, col, "starred: not an expression of Base Node"),
            Ex::Other(kind) => {
                return refuse(
                    line,
                    col,
                    format!("{}: not an expression of Base Node", kind),
                )
            }
        })
    }

    fn declare(&mut self, n: &E, args: &[E], keywords: &[Keyword]) -> R<Expr> {
        let (
            [call @ E {
                kind: Ex::Call(..), ..
            }, spec],
            true,
        ) = (args, keywords.is_empty())
        else {
            return refuse(
                n.line,
                n.col,
                "bn.declare(F(…), {\"m\": Int}) declares the outputs of a call",
            );
        };
        let Expr::Call(mut c) = self.expr(call)? else {
            return refuse(n.line, n.col, "bn.declare's first argument is a call");
        };
        let (outputs, single) = if let Ex::Dict(pairs) = &spec.kind {
            (self.output_dict(pairs, spec)?, false)
        } else {
            let fake = S {
                kind: St::Pass,
                line: n.line,
                col: n.col,
                end_line: n.line,
            };
            self.outputs(Some(spec), &fake)?
        };
        c.outputs = Some(outputs.into_iter().map(|(p, _)| p).collect());
        c.single_output = single;
        Ok(Expr::Call(c))
    }
}

fn arg(name: Option<String>, value: Expr, line: usize, col: usize) -> Arg {
    Arg {
        name,
        value,
        line,
        col,
        options: Vec::new(),
        type_decl: None,
        alias: None,
    }
}

fn bin(op: &str, left: Expr, right: Expr, line: usize, col: usize) -> Expr {
    Expr::BinOp(ast::BinOp {
        op: op.to_string(),
        left: Box::new(left),
        right: Box::new(right),
        line,
        col,
    })
}

/// An integer literal: past 2⁶³ − 1 refused, as in `.bn`
fn int_value(text: &str, line: usize, col: usize) -> R<f64> {
    let digits = text.replace('_', "");
    let parsed = match digits.get(..2) {
        Some("0x") => i64::from_str_radix(&digits[2..], 16),
        Some("0o") => i64::from_str_radix(&digits[2..], 8),
        Some("0b") => i64::from_str_radix(&digits[2..], 2),
        _ => digits.parse::<i64>(),
    };
    match parsed {
        Ok(v) => Ok(v as f64),
        Err(_) => refuse(line, col, "number too large"),
    }
}

fn module_name(s: &S, name: &str) -> R<()> {
    if name == HELPERS {
        return refuse(
            s.line,
            s.col,
            format!("`{}` is the name .pybn keeps for its own forms", HELPERS),
        );
    }
    if name.contains('.') {
        return refuse(s.line, s.col, "a module's name is one identifier");
    }
    Ok(())
}

fn word(n: &E, what: &str) -> R<String> {
    match &n.kind {
        Ex::Name(id) => Ok(id.clone()),
        _ => refuse(n.line, n.col, format!("{} is a name", what)),
    }
}

/// A string as Python's `repr` writes it, for messages
fn pyrepr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        format!("\"{}\"", s)
    } else {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

fn type_param(t: &PyTypeParam) -> R<ast::TypeParam> {
    let Some(bound) = t.bound.as_ref().filter(|_| t.plain) else {
        return refuse(
            t.line,
            t.col,
            "a type parameter lists its types: def f[T: (Float, Vector)](…)",
        );
    };
    let types: Vec<&E> = match &bound.kind {
        Ex::Tuple(items) => items.iter().collect(),
        _ => vec![bound],
    };
    Ok(ast::TypeParam {
        name: t.name.clone(),
        types: types
            .into_iter()
            .map(|x| word(x, "a type"))
            .collect::<R<Vec<_>>>()?,
        line: t.line,
        col: t.col,
    })
}

/// A look, `bn.look("Label", "#e73", hide=True)`; on a return, `args` are those after the value
fn look(n: &E, args: Option<&[E]>) -> R<ast::Look> {
    let Ex::Call(f, all, keywords) = &n.kind else {
        return refuse(
            n.line,
            n.col,
            "an annotation is a look: bn.look(\"Label\", \"#e73\", hide=True)",
        );
    };
    if !is_helper(f, "look") {
        return refuse(
            n.line,
            n.col,
            "an annotation is a look: bn.look(\"Label\", \"#e73\", hide=True)",
        );
    }
    let args = args.unwrap_or(all);
    let mut label: Option<String> = None;
    let mut color: Option<String> = None;
    for a in args {
        let Some(v) = is_str(a) else {
            return refuse(
                a.line,
                a.col,
                "a look takes its label and its color as strings",
            );
        };
        if v.starts_with('#') && color.is_none() && (label.is_some() || args.len() == 1) {
            color = Some(v.to_string());
        } else if label.is_none() {
            label = Some(v.to_string());
        } else {
            color = Some(v.to_string());
        }
    }
    let mut flags = Vec::new();
    for k in keywords {
        match (k.arg.as_deref(), &k.value.kind) {
            (Some(f @ ("hide" | "mute")), Ex::Bool(true)) => flags.push(f.to_string()),
            _ => return refuse(k.line, k.col, "a look's flags are hide=True and mute=True"),
        }
    }
    Ok(ast::Look {
        flags,
        line: n.line,
        col: n.col,
        label,
        color,
    })
}

fn panel_path(n: &E) -> R<Vec<String>> {
    if let Some(s) = is_str(n) {
        return Ok(vec![s.to_string()]);
    }
    if let Ex::Tuple(items) = &n.kind {
        if !items.is_empty() && items.iter().all(|e| is_str(e).is_some()) {
            return Ok(items
                .iter()
                .map(|e| is_str(e).unwrap().to_string())
                .collect());
        }
    }
    refuse(
        n.line,
        n.col,
        "a panel is named by a string, or a tuple of them for a panel in a panel",
    )
}

/// The inputs or outputs as written, panels rebuilt: no tree when the decorator declares none.
fn panel_tree(
    placed: Vec<Placed>,
    decls: Option<Vec<PanelDecl>>,
) -> R<(Vec<Param>, Option<Vec<ParamTreeItem>>)> {
    let params: Vec<Param> = placed.iter().map(|(p, _)| p.clone()).collect();
    let paths: Vec<Option<Vec<String>>> = placed.into_iter().map(|(_, path)| path).collect();
    let Some(decls) = decls else {
        if let Some(i) = paths.iter().position(|p| p.is_some()) {
            return refuse(
                params[i].line,
                params[i].col,
                "an input in a panel the decorator does not declare: panels=[bn.panel(…)]",
            );
        }
        return Ok((params, None));
    };
    let tree = place(&params, &paths, &decls)?;
    Ok((params, Some(tree)))
}

/// An item of a panel tree being built: an input by its rank, or a panel by its path
enum Slot {
    Param(usize),
    Panel(Vec<String>),
}

/// The tree of `params`, each in the panel its path names, the panels `decls` declares. A panel
/// stands at its `at=` among the items of what holds it when the panels give one, else at its first
/// input, and a panel with no input just before the next panel declared.
pub(crate) fn place(
    params: &[Param],
    paths: &[Option<Vec<String>>],
    decls: &[PanelDecl],
) -> R<Vec<ParamTreeItem>> {
    if let Some(d) = decls.iter().find(|d| d.4.is_none()) {
        if decls.iter().any(|d| d.4.is_some()) {
            return refuse(d.2, d.3, "at= on every panel of the list, or on none");
        }
    }
    let mut panels: HashMap<Vec<String>, ast::Panel> = HashMap::new();
    for (path, options, line, col, _) in decls {
        if panels.contains_key(path)
            || (path.len() > 1 && !panels.contains_key(&path[..path.len() - 1]))
        {
            return refuse(
                *line,
                *col,
                "each panel once, after the panel that holds it",
            );
        }
        panels.insert(
            path.clone(),
            ast::Panel {
                name: path.last().unwrap().clone(),
                items: Vec::new(),
                line: *line,
                col: *col,
                options: options.clone(),
                end: 0,
            },
        );
    }
    for (i, path) in paths.iter().enumerate() {
        if let Some(path) = path.as_ref().filter(|p| !p.is_empty()) {
            if !panels.contains_key(path) {
                return refuse(
                    params[i].line,
                    params[i].col,
                    format!(
                        "the panel {} is not declared: panels=[bn.panel(…)]",
                        pyrepr(path.last().unwrap())
                    ),
                );
            }
        }
    }
    let rows = if !decls.is_empty() && decls.iter().all(|d| d.4.is_some()) {
        place_at(paths, decls)?
    } else {
        place_inferred(params, paths, decls)
    };
    // Built from the deepest panels up
    fn build(
        holder: &[String],
        rows: &mut HashMap<Vec<String>, Vec<Slot>>,
        params: &[Param],
        panels: &mut HashMap<Vec<String>, ast::Panel>,
    ) -> Vec<ParamTreeItem> {
        let items = rows.remove(holder).unwrap_or_default();
        items
            .into_iter()
            .map(|item| match item {
                Slot::Param(i) => ParamTreeItem::Param(params[i].clone()),
                Slot::Panel(path) => {
                    let mut panel = panels.remove(&path).unwrap();
                    panel.items = build(&path, rows, params, panels);
                    ParamTreeItem::Panel(panel)
                }
            })
            .collect()
    }
    let mut rows = rows;
    Ok(build(&[], &mut rows, params, &mut panels))
}

/// The items of each holder when every panel gives its rank, `at=`: the inputs fill the places left
fn place_at(
    paths: &[Option<Vec<String>>],
    decls: &[PanelDecl],
) -> R<HashMap<Vec<String>, Vec<Slot>>> {
    let holder = |p: &Option<Vec<String>>| p.clone().unwrap_or_default();
    let mut slots: HashMap<Vec<String>, Vec<Option<Slot>>> = HashMap::new();
    for p in paths {
        slots.entry(holder(p)).or_default().push(None);
    }
    for d in decls {
        slots
            .entry(d.0[..d.0.len() - 1].to_vec())
            .or_default()
            .push(None);
    }
    for (path, _, line, col, at) in decls {
        let row = slots.get_mut(&path[..path.len() - 1]).unwrap();
        let at = at.unwrap();
        if at >= row.len() || row[at].is_some() {
            return refuse(
                *line,
                *col,
                format!(
                    "at={}: no such free place among the {} items of what holds the panel",
                    at,
                    row.len()
                ),
            );
        }
        row[at] = Some(Slot::Panel(path.clone()));
    }
    for (i, p) in paths.iter().enumerate() {
        let row = slots.get_mut(&holder(p)).unwrap();
        let free = row.iter().position(|x| x.is_none()).unwrap();
        row[free] = Some(Slot::Param(i));
    }
    Ok(slots
        .into_iter()
        .map(|(h, row)| (h, row.into_iter().map(Option::unwrap).collect()))
        .collect())
}

/// The items of each holder when no panel gives its rank: a panel stands at its first input
fn place_inferred(
    params: &[Param],
    paths: &[Option<Vec<String>>],
    decls: &[PanelDecl],
) -> HashMap<Vec<String>, Vec<Slot>> {
    let mut first: HashMap<Vec<String>, f64> = HashMap::new();
    for (i, path) in paths.iter().enumerate() {
        let mut path = path.clone().unwrap_or_default();
        while !path.is_empty() {
            first.entry(path.clone()).or_insert(i as f64);
            path.pop();
        }
    }
    // A panel with no input stands just before the next declared panel, else at the end
    let mut at: HashMap<Vec<String>, f64> = HashMap::new();
    let mut next = params.len() as f64;
    for (k, (path, ..)) in decls.iter().rev().enumerate() {
        next = first
            .get(path)
            .copied()
            .unwrap_or(next - 1e-6 * (k as f64 + 1.0));
        at.insert(path.clone(), next);
    }
    // (place, panels after inputs in a panel, the item)
    let mut entries: HashMap<Vec<String>, Vec<(f64, u8, Slot)>> = HashMap::new();
    for (i, path) in paths.iter().enumerate() {
        entries
            .entry(path.clone().unwrap_or_default())
            .or_default()
            .push((i as f64 - 0.5e-6, 0, Slot::Param(i)));
    }
    for (path, ..) in decls {
        entries
            .entry(path[..path.len() - 1].to_vec())
            .or_default()
            .push((at[path], 1, Slot::Panel(path.clone())));
    }
    entries
        .into_iter()
        .map(|(holder, mut items)| {
            if holder.is_empty() {
                items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            } else {
                // In a panel, its inputs come first, then the panels it holds
                items.sort_by(|a, b| (a.1, a.0).partial_cmp(&(b.1, b.0)).unwrap());
            }
            (holder, items.into_iter().map(|(_, _, s)| s).collect())
        })
        .collect()
}
