"""`.pybn`: the .bn syntax tree written in Python's syntax, read and never run.

A `.pybn` text is a module that Python's grammar parses (the standard library's `ast`), limited to the
forms below. Each form maps onto one node of the core's syntax tree (`ast.py`), the same tree a `.bn`
text gives: Python's semantics play no part, a name is a name and the host says what it means. Nothing
is imported, compiled or run.

    .bn                                         .pybn
    use m as a                                  import m as a
    use m (x, y)                                from m import x, y
    use m as a (x, y)                           import m as a; from m import x, y  (one line)
    use m from "lib/m.bn"                       m = bn.use("lib/m.bn")
    use m as a from "lib/m.bn"                  a = bn.use("lib/m.bn", name="m")
    kind(option: true) graph "a b"(…)            @kind("a b", option=True) + def a_b(…):
    count: Int = 14 in 2..                      count: Int[2:] = 14
    "Group ID" as gid: Int(subtype: X)          gid: Int("Group ID", subtype=X)
    -> (mesh: Mesh, "Is Valid": Bool)           -> {"mesh": Mesh, "Is Valid": Bool}
    F[ADD, use_clamp: true](a, value: b)        F[ADD, use_clamp: True](a, value=b)
    F("Is Valid": v), F(from: v)                F(**{"Is Valid": v}), F(from_=v)
    F(x(description: "d"): v)                   F(x=bn.item(v, description="d"))
    a |> F(b)                                   a >> F(b)
    c ? a : b                                   a if c else b
    a xor b, u ⋅ v, u × v                       a ^ b, u @ v, u.cross(v)
    n.socket, n."from"                          n.socket, getattr(n, "from")
    m::g(…), m::"a b"(…)                        m.g(…), getattr(m, "a b")(…), where m is imported
    F(a) -> (m: Int)                            bn.declare(F(a), {"m": Int})
    x = e @ "Label" #e73 hide                   x: bn.look("Label", "#e73", hide=True) = e
    return (a: x, "B": y)                       return {"a": x, "B": y}
    return e @ "Label" #e73                     return bn.look(e, "Label", "#e73")
    "Title" #teal { … }                         with bn.frame("Title", "#teal"):
    "Title" .. { … }, .. { … }                  with bn.frame("Title", ...):, with bn.frame(...):
    r = repeat(n, g: x) -> { … }                @repeat(n, g=x) + def r():
    f = graph(t: Float) -> Float { … }          def f(t: Float) -> Float:  (nested, undecorated)
    "Size"(default_closed: true) { w: Float }   @kind(panels=[bn.panel("Size", default_closed=True)])
                                                + w: Float(panel="Size")
    a panel its inputs do not place             bn.panel("Size", at=0): its rank, on every panel
    attribute_or<Vector>[POINT](…)              bn.typed(attribute_or, Vector)[POINT](…)
    from, in, bn (as names)                     from_, in_, bn_ (and from_ is from__)
    inf (a name, not the number)                bn.ref("inf")
    // comment                                  # comment

`bn` is the one name `.pybn` reserves; it and Python's keywords are written with a trailing `_`.
"""

import ast as py
import io
import keyword
import tokenize as pytokenize

from . import ast, colors
from .errors import BnError, Diagnostic
from .names import is_bare, key
from .parser import MAX_HEIGHT, MAX_INT, MAX_NESTING, MAX_SOURCE_BYTES

WIDTH = 100
INDENT = "    "
HELPERS = "bn"


class Refused(Exception):
    """A form outside the white list, or a tree `.pybn` cannot write."""

    def __init__(self, node, message):
        super().__init__(message)
        self.line = getattr(node, "lineno", None) or getattr(node, "line", 0)
        self.col = (getattr(node, "col_offset", -1) + 1) or getattr(node, "col", 0)


# ---------------------------------------------------------------- reading


def parse_pybn(source, filename="<text>"):
    """The syntax tree of a `.pybn` text. Raises BnError when it is not one."""
    if len(source.encode("utf-8")) > MAX_SOURCE_BYTES:
        raise BnError([Diagnostic(filename, 1, 1, f"source too large: at most {MAX_SOURCE_BYTES // 2 ** 20} MiB")])
    try:
        module = py.parse(source, filename)
    except SyntaxError as e:
        raise BnError([Diagnostic(filename, e.lineno or 1, e.offset or 1, f"not Python's syntax: {e.msg}")]) from None
    except RecursionError:
        raise BnError([Diagnostic(filename, 1, 1, "the text nests too deeply")]) from None
    try:
        nesting(module)
        file = Reader(filename).file(module)
        heights(file)
        return file
    except Refused as e:
        raise BnError([Diagnostic(filename, e.line, e.col, str(e))]) from None
    except RecursionError:
        raise BnError([Diagnostic(filename, 1, 1, "the text nests too deeply")]) from None


def nesting(module):
    """Brackets, blocks and prefix operators open at once: at most MAX_NESTING, as in `.bn`. A
    block, a call's or a subscript's brackets, a tuple's, list's or dict's, a prefix `-`, `+`, `~`
    or `not`, and the condition and else branch of `a if c else b` each open one."""
    def walk(n, depth, at):
        if depth > MAX_NESTING:
            raise Refused(at, f"nested too deeply: at most {MAX_NESTING} levels")
        if isinstance(n, (py.FunctionDef, py.With)):
            if isinstance(n, py.FunctionDef):
                for d in n.decorator_list:
                    walk(d, depth, d)
                walk(n.args, depth + 1, n)
                if n.returns is not None:
                    walk(n.returns, depth, n.returns)
            else:
                for i in n.items:
                    walk(i, depth, n)
            for s in n.body:
                walk(s, depth + 1, s)
            return
        if isinstance(n, py.IfExp):
            walk(n.body, depth, n.body)
            walk(n.test, depth + 1, n.test)
            walk(n.orelse, depth + 1, n.orelse)
            return
        if isinstance(n, py.Call):
            walk(n.func, depth, n.func)
            for c in n.args + n.keywords:
                walk(c, depth + 1, c)
            return
        if isinstance(n, py.Subscript):
            walk(n.value, depth, n.value)
            walk(n.slice, depth + 1, n.slice)
            return
        inner = depth + 1 if isinstance(n, (py.List, py.Dict, py.Set, py.UnaryOp)) else depth
        for c in py.iter_child_nodes(n):
            walk(c, inner, c if hasattr(c, "lineno") else at)

    for s in module.body:
        walk(s, 0, s)


def heights(file):
    """The height of each expression, as `.bn` counts it: at most MAX_HEIGHT."""
    def expr(e):
        if isinstance(e, ast.Tuple):
            h = 1 + max((expr(i) for i in e.items), default=0)
        elif isinstance(e, ast.Member):
            h = 1 + expr(e.target)
        elif isinstance(e, ast.Call):
            h = 1 + max([expr(a.value) for a in e.args] + [expr(s.value) for s in e.settings], default=0)
        elif isinstance(e, ast.Pipe):
            h = 1 + max(expr(e.left), expr(e.call))
        elif isinstance(e, ast.BinOp):
            h = 1 + max(expr(e.left), expr(e.right))
        elif isinstance(e, (ast.Neg, ast.Not)):
            h = 1 + expr(e.value)
        elif isinstance(e, ast.Cond):
            h = 1 + max(expr(e.cond), expr(e.then), expr(e.orelse))
        else:
            h = 1
        if h > MAX_HEIGHT:
            raise Refused(e, f"nested too deeply: at most {MAX_HEIGHT} levels")
        return h

    def tree(items):
        for i in items or []:
            if isinstance(i, ast.Panel):
                tree(i.items)
            elif i.default is not None:
                expr(i.default)

    def body(stmts):
        for s in stmts:
            v = getattr(s, "value", None)
            if isinstance(s, ast.Frame):
                body(s.body)
            elif isinstance(v, ast.BodyCall):
                for a in v.args:
                    expr(a.value)
                body(v.body)
            elif isinstance(v, ast.NamelessGraph):
                body(v.body)
            elif isinstance(v, ast.Record):
                for f in v.fields:
                    expr(f.value)
            else:
                expr(v)

    for g in file.graphs:
        for p in g.params:
            if p.default is not None:
                expr(p.default)
        tree(g.param_tree)
        body(g.body)


def pos(n):
    if not hasattr(n, "lineno"):  # a node of the syntax tree, when the printer checks its own panels
        return n.line, n.col
    return n.lineno, n.col_offset + 1


def unescape(n):
    """The .bn name of a Python name: `from_` → `from`, `bn_` → `bn` (see `ident`)."""
    return n[:-1] if n.endswith("_") and reserved(n.rstrip("_")) else n


def is_helper(n, name=None):
    """`bn.<name>`, or any `bn.<…>` when no name is given."""
    return (isinstance(n, py.Attribute) and isinstance(n.value, py.Name) and n.value.id == HELPERS
            and (name is None or n.attr == name))


class Reader:
    def __init__(self, filename):
        self.filename = filename
        self.modules = set()

    def file(self, module):
        f = ast.File()
        graphs_started = False
        line_uses = []  # the uses of the line read last, and that line: those of one line may merge
        for s in module.body:
            if isinstance(s, (py.Import, py.ImportFrom)) or self.is_use_assign(s):
                if graphs_started:
                    raise Refused(s, "an import goes before the first graph")
                if line_uses and line_uses[0] != s.lineno:
                    line_uses = []
                for u in self.use(s):
                    merged = self.merge(line_uses[1:], u, s)
                    if merged is None:
                        f.uses.append(u)
                        line_uses = line_uses or [s.lineno]
                        line_uses.append(u)
            elif isinstance(s, py.FunctionDef):
                graphs_started = True
                f.graphs.append(self.graph(s))
            else:
                raise Refused(s, "a .pybn file holds imports, then graphs: decorated functions")
        for u in f.uses:
            for k in ("_whole", "_from", "_merged"):
                u.__dict__.pop(k, None)
        return f

    @staticmethod
    def is_use_assign(s):
        return (isinstance(s, py.Assign) and isinstance(s.value, py.Call)
                and is_helper(s.value.func, "use"))

    def merge(self, earlier, u, s):
        """`import m as a; from m import x, y` on one line are one use, `use m as a (x, y)`; so are
        `m = bn.use("path"); from m import x` (`use m (x) from "path"`). The use of `u` merged into
        one of `earlier`, or None when it stands alone."""
        for e in earlier:
            if e.name != u.name or getattr(e, "_merged", False):
                continue
            if e.names is None and u.names is not None and u.alias is None and u.source is None and getattr(e, "_whole", False):
                e.names = u.names
            elif u.names is None and e.names is not None and getattr(u, "_whole", False) and getattr(e, "_from", False):
                e.alias, e.source = u.alias, u.source
                self.modules.add(u.alias or u.name)
            else:
                raise Refused(s, f"one use of {u.name!r} per line: `import {u.name} as a; from {u.name} import x` is one")
            e._merged = True
            return e
        return None

    def use(self, s):
        line, col = pos(s)
        if isinstance(s, py.Assign):
            # `math = bn.use("lib/math.bn")`, `m = bn.use("lib/math.bn", name="math")`
            call = s.value
            if len(s.targets) != 1 or not isinstance(s.targets[0], py.Name):
                raise Refused(s, "a module from a file is one name: math = bn.use(\"lib/math.bn\")")
            if len(call.args) != 1 or not self.is_str(call.args[0]):
                raise Refused(call, "bn.use takes the module's file, a string: bn.use(\"lib/math.bn\")")
            target = s.targets[0].id
            name, alias = target, None
            for k in call.keywords:
                if k.arg != "name" or not (self.is_str(k.value) and k.value.value.isidentifier()):
                    raise Refused(k, "bn.use takes the module's name as name=\"math\", when the name it is bound to differs")
                name, alias = k.value.value, target
            self.module_name(s, name)
            self.module_name(s, target)
            self.modules.add(target)
            u = ast.Use(name, None, call.args[0].value, line, col, alias=alias)
            u._whole = True
            return [u]
        if isinstance(s, py.Import):
            out = []
            for a in s.names:
                self.module_name(s, a.name)
                self.modules.add(a.asname or a.name)
                u = ast.Use(a.name, None, None, line, col, alias=a.asname)
                u._whole = len(s.names) == 1
                out.append(u)
            return out
        if s.level or not s.module:
            raise Refused(s, "a relative import: write the module's name")
        self.module_name(s, s.module)
        names = []
        for a in s.names:
            if a.asname:
                raise Refused(s, "`as` on an imported graph: .bn has none")
            if a.name == "*":
                raise Refused(s, "`import *`: write `import m`, which imports every graph")
            names.append(a.name)
        u = ast.Use(s.module, names, None, line, col)
        u._from = True
        return [u]

    def module_name(self, s, name):
        if name == HELPERS:
            raise Refused(s, f"`{HELPERS}` is the name .pybn keeps for its own forms")
        if "." in name:
            raise Refused(s, "a module's name is one identifier")

    # Graphs

    def graph(self, d):
        if len(d.decorator_list) != 1:
            raise Refused(d, "a graph has one decorator, its kind: @kind, or @kind(\"name\", option=…)")
        dec = d.decorator_list[0]
        name, settings = unescape(d.name), []
        if isinstance(dec, py.Call):
            kind = self.word(dec.func, "a graph's kind")
            if len(dec.args) > 1 or (dec.args and not self.is_str(dec.args[0])):
                raise Refused(dec, "the kind takes the graph's name, a string, then its settings by name")
            if dec.args:
                name = dec.args[0].value
                if key(name) != unescape(d.name):
                    raise Refused(d, f"the function of the graph {name!r} is named {key(name)}")
            settings = [self.named(k) for k in dec.keywords if k.arg not in ("panels", "output_panels")]
            panels = {k.arg: self.panel_decls(k.value) for k in dec.keywords if k.arg in ("panels", "output_panels")}
        else:
            kind = self.word(dec, "a graph's kind")
            panels = {}
        line, col = pos(dec)  # a graph starts at its decorator, as `kind graph` starts it in .bn
        params, _tree = self.params(d.args)
        outputs, single = self.outputs(d.returns, d)
        param_tree = self.panel_tree(params, panels.get("panels"))
        output_tree = self.panel_tree(outputs, panels.get("output_panels"))
        body, description, description_line = self.body(d.body, docstring=True)
        g = ast.Graph(kind, name, params, outputs, single, body, line, col, end=d.end_lineno,
                      description=description, description_line=description_line, settings=settings,
                      param_tree=param_tree, output_tree=output_tree)
        g.type_params = [self.type_param(t) for t in getattr(d, "type_params", [])]
        return g

    def panel_decls(self, n):
        """`[bn.panel("Size"), bn.panel(("Size", "Random"), default_closed=True)]`: every panel of a
        side, parents before their children, with its settings."""
        if not isinstance(n, py.List):
            raise Refused(n, "panels=[bn.panel(\"Title\", …), …]")
        out = []
        for c in n.elts:
            if not (isinstance(c, py.Call) and is_helper(c.func, "panel") and len(c.args) == 1):
                raise Refused(c, "a panel is bn.panel(\"Title\", options…), or bn.panel((\"Outer\", \"Inner\"), …)")
            at = None
            options = []
            for k in c.keywords:
                if k.arg == "at":
                    if not (isinstance(k.value, py.Constant) and type(k.value.value) is int and k.value.value >= 0):
                        raise Refused(k, "a panel's place is at=0, 1, …: its rank among what holds it")
                    at = k.value.value
                else:
                    options.append(self.named(k))
            out.append((self.panel_path(c.args[0]), options, c, at))
        return out

    def panel_path(self, n):
        if self.is_str(n):
            return (n.value,)
        if isinstance(n, py.Tuple) and n.elts and all(self.is_str(e) for e in n.elts):
            return tuple(e.value for e in n.elts)
        raise Refused(n, "a panel is named by a string, or a tuple of them for a panel in a panel")

    def panel_tree(self, params, decls):
        """The inputs or outputs as written, panels rebuilt: None when there are none."""
        paths = [getattr(p, "_panel", None) for p in params]
        for p in params:
            p.__dict__.pop("_panel", None)
        if decls is None:
            if any(paths):
                raise Refused(params[paths.index(next(x for x in paths if x))], "an input in a panel the decorator does not declare: panels=[bn.panel(…)]")
            return None
        return self.place(params, paths, decls)

    def place(self, params, paths, decls):
        """The tree of `params`, each in the panel its path names, the panels `decls` declares. A
        panel stands at its `at=` among the items of what holds it when the panels give one, else
        at its first input, and a panel with no input just before the next panel declared."""
        panels, order = {}, {}
        top = []
        given = [d[3] is not None for d in decls]
        if any(given) and not all(given):
            raise Refused(decls[given.index(False)][2], "at= on every panel of the list, or on none")
        for k, (path, options, node, _at) in enumerate(decls):
            panel = ast.Panel(path[-1], [], *pos(node), options=options)
            if path in panels or (len(path) > 1 and path[:-1] not in panels):
                raise Refused(node, "each panel once, after the panel that holds it")
            panels[path] = panel
            order[path] = k
        for i, path in enumerate(paths):
            if path and path not in panels:
                raise Refused(params[i], f"the panel {path[-1]!r} is not declared: panels=[bn.panel(…)]")
        if decls and all(given):
            return self.place_at(params, paths, decls, panels, top)
        # Where each panel stands among the items of what holds it: at its first input, else after the one before
        first = {}
        for i, path in enumerate(paths):
            while path:
                if path not in panels:
                    raise Refused(params[i], f"the panel {path[-1]!r} is not declared: panels=[bn.panel(…)]")
                first.setdefault(path, i)
                path = path[:-1]
        # A panel with no input stands just before the next declared panel, else at the end
        at, nxt = {}, float(len(params))
        for k, (path, _o, _n, _a) in enumerate(reversed(decls)):
            nxt = first.get(path, nxt - 1e-6 * (k + 1))
            at[path] = nxt
        holders = {(): top}
        for path in sorted(panels, key=lambda q: order[q]):
            holders[path] = panels[path].items
        entries = {}
        for i, (p, path) in enumerate(zip(params, paths)):
            entries.setdefault(path or (), []).append((i - 0.5e-6, 0, p))
        for path in panels:
            entries.setdefault(path[:-1], []).append((at[path], 1, panels[path]))
        for holder, items in entries.items():
            if holder:
                # In a panel, its inputs come first, then the panels it holds
                items.sort(key=lambda t: (t[1], t[0]))
            else:
                items.sort(key=lambda t: t[0])
            holders[holder].extend(i for _a, _k, i in items)
        return top

    @staticmethod
    def place_at(params, paths, decls, panels, top):
        holders = {(): top}
        for path, panel in panels.items():
            holders[path] = panel.items
        slots = {h: [None] * (sum(1 for q in paths if (q or ()) == h) + sum(1 for q in panels if q[:-1] == h))
                 for h in holders}
        for path, _o, node, at in decls:
            row = slots[path[:-1]]
            if at >= len(row) or row[at] is not None:
                raise Refused(node, f"at={at}: no such free place among the {len(row)} items of what holds the panel")
            row[at] = panels[path]
        for p, path in zip(params, paths):
            row = slots[path or ()]
            row[row.index(None)] = p
        for h, row in slots.items():
            holders[h].extend(row)
        return top

    def word(self, n, what):
        if isinstance(n, py.Name):
            return n.id
        raise Refused(n, f"{what} is a name")

    def is_str(self, n):
        return isinstance(n, py.Constant) and isinstance(n.value, str)

    def type_param(self, t):
        if not isinstance(t, py.TypeVar) or t.bound is None:
            raise Refused(t, "a type parameter lists its types: def f[T: (Float, Vector)](…)")
        types = t.bound.elts if isinstance(t.bound, py.Tuple) else [t.bound]
        return ast.TypeParam(t.name, [self.word(x, "a type") for x in types], *pos(t))

    def params(self, a):
        """The inputs, in order. Those after a lone `*` may take a default or not in any order."""
        if a.posonlyargs or a.vararg or a.kwarg:
            raise Refused(a.args[0] if a.args else a, "a graph's inputs are plain parameters")
        defaults = [None] * (len(a.args) - len(a.defaults)) + list(a.defaults)
        pairs = list(zip(a.args, defaults)) + list(zip(a.kwonlyargs, a.kw_defaults))
        out = [self.param(unescape(p.arg), p.annotation, dft, p) for p, dft in pairs]
        return out, None

    def param(self, ident, annotation, default, node):
        if annotation is None:
            raise Refused(node, "an input takes its type: x: Float")
        type_, name, options, range_ = self.type_expr(annotation)
        if name is None:
            name, alias = ident, None
        else:
            alias = None if key(name) == ident else ident
        line, col = pos(node)
        p = ast.Param(name, type_, line, col, default=None if default is None else self.expr(default),
                      range=range_, options=options, alias=alias)
        if self.last_panel:
            p._panel = self.last_panel
        return p

    def type_expr(self, n):
        """`Float`, `Int("Group ID", subtype=X)`, either with a range: `Float[0.0:1.0]`."""
        range_ = None
        if isinstance(n, py.Subscript):
            s = n.slice
            if not isinstance(s, py.Slice) or s.step is not None or (s.lower is None and s.upper is None):
                raise Refused(n, "a range is a slice on the type: Float[0.0:1.0], Int[2:]")
            range_ = (None if s.lower is None else self.literal(s.lower),
                      None if s.upper is None else self.literal(s.upper))
            n = n.value
        name, options = None, []
        self.last_panel = None
        if isinstance(n, py.Call):
            if len(n.args) > 1 or (n.args and not self.is_str(n.args[0])):
                raise Refused(n, "a type takes the socket's name, a string, then its options by name")
            name = n.args[0].value if n.args else None
            for k in n.keywords:
                if k.arg == "panel":
                    self.last_panel = self.panel_path(k.value)
                else:
                    options.append(self.named(k))
            n = n.func
        return self.word(n, "a type"), name, options, range_

    def literal(self, n):
        e = self.expr(n)
        if not isinstance(e, (ast.Number, ast.Bool, ast.String, ast.Ref)):
            raise Refused(n, "a range's bounds are numbers")
        return e

    def outputs(self, r, d):
        if r is None:
            return [], False
        if isinstance(r, py.Dict):
            return self.output_dict(r), False
        type_, name, options, range_ = self.type_expr(r)
        line, col = pos(r)
        return [ast.Param(name or type_, type_, line, col, range=range_, options=options)], True

    def output_dict(self, r):
        out = []
        for k, v in zip(r.keys, r.values):
            if k is None or not self.is_str(k):
                raise Refused(r, "an output's name is a string: {\"mesh\": Mesh}")
            alias = None
            if isinstance(v, py.Call) and is_helper(v.func, "item"):
                if len(v.args) != 1 or len(v.keywords) != 1 or v.keywords[0].arg != "alias" or not self.is_str(v.keywords[0].value):
                    raise Refused(v, "an output with an alias is bn.item(Type, alias=\"key\")")
                alias, v = v.keywords[0].value.value, v.args[0]
            type_, name, options, range_ = self.type_expr(v)
            if name is not None:
                raise Refused(v, "an output's name is its key in the braces")
            p = ast.Param(k.value, type_, *pos(k), range=range_, options=options, alias=alias)
            if self.last_panel:
                p._panel = self.last_panel
            out.append(p)
        return out

    # Statements

    def body(self, stmts, docstring=False):
        description, description_line = None, 0
        if docstring and stmts and isinstance(stmts[0], py.Expr) and self.is_str(stmts[0].value):
            description, description_line = stmts[0].value.value, stmts[0].lineno
            stmts = stmts[1:]
        if len(stmts) == 1 and isinstance(stmts[0], py.Pass):
            stmts = []
        return [self.statement(s) for s in stmts], description, description_line

    def statement(self, s):
        line, col = pos(s)
        if isinstance(s, py.Assign):
            if len(s.targets) != 1 or not isinstance(s.targets[0], py.Name):
                raise Refused(s, "a statement binds one name: x = …")
            return ast.Assign(unescape(s.targets[0].id), self.expr(s.value), line, col)
        if isinstance(s, py.AnnAssign):
            if not isinstance(s.target, py.Name) or s.value is None:
                raise Refused(s, "an annotated statement is a look: x: bn.look(…) = …")
            return ast.Assign(unescape(s.target.id), self.expr(s.value), line, col, look=self.look(s.annotation))
        if isinstance(s, py.Return):
            if s.value is None:
                raise Refused(s, "return gives a value")
            value, look = s.value, None
            if isinstance(value, py.Call) and is_helper(value.func, "look"):
                # `return bn.look(value, "Label", "#e73", hide=True)`: the look of the group output
                if not value.args:
                    raise Refused(value, "bn.look on a return takes the value first: return bn.look(x, \"Label\")")
                look = self.look(value, value.args[1:])
                value = value.args[0]
            if isinstance(value, py.Dict):
                return ast.Return(self.record(value), line, col, look=look)
            return ast.Return(self.expr(value), line, col, look=look)
        if isinstance(s, py.With):
            return self.frame(s)
        if isinstance(s, py.FunctionDef):
            return self.inner(s)
        raise Refused(s, f"{type(s).__name__.lower()}: not a statement of Base Node")

    def look(self, n, args=None):
        if not (isinstance(n, py.Call) and is_helper(n.func, "look")):
            raise Refused(n, "an annotation is a look: bn.look(\"Label\", \"#e73\", hide=True)")
        label = color = None
        args = n.args if args is None else args
        for a in args:
            if not self.is_str(a):
                raise Refused(a, "a look takes its label and its color as strings")
            if a.value.startswith("#") and color is None and (label is not None or len(args) == 1 and colors_ok(a.value)):
                color = a.value
            elif label is None:
                label = a.value
            else:
                color = a.value
        flags = []
        for k in n.keywords:
            if k.arg not in ("hide", "mute") or not (isinstance(k.value, py.Constant) and k.value.value is True):
                raise Refused(k, "a look's flags are hide=True and mute=True")
            flags.append(k.arg)
        return ast.Look(flags, *pos(n), label=label, color=color)

    def record(self, d):
        fields = []
        for k, v in zip(d.keys, d.values):
            if k is None or not self.is_str(k):
                raise Refused(d, "a field of the return is named by a string: {\"mesh\": m}")
            fields.append(self.item(k.value, v, k))
        return ast.Record(fields, *pos(d))

    def frame(self, s):
        if len(s.items) != 1 or s.items[0].optional_vars is not None:
            raise Refused(s, "a frame is `with bn.frame(\"Title\", \"#color\"):`")
        c = s.items[0].context_expr
        if not (isinstance(c, py.Call) and is_helper(c.func, "frame")) or c.keywords or len(c.args) > 2:
            raise Refused(c, "a frame is `with bn.frame(\"Title\", \"#color\"):`")
        label = color = None
        continued = False
        if len(c.args) == 1 and isinstance(c.args[0], py.Constant) and c.args[0].value is Ellipsis:
            # `with bn.frame(...):` continues the last frame without a title
            body, _d, _l = self.body(s.body)
            return ast.Frame(None, None, body, *pos(s), end=s.end_lineno, continued=True)
        if c.args:
            a = c.args[0]
            if not (self.is_str(a) or isinstance(a, py.Constant) and a.value is None):
                raise Refused(a, "a frame's title is a string, or None")
            label = a.value
        if len(c.args) == 2:
            a = c.args[1]
            if isinstance(a, py.Constant) and a.value is Ellipsis:
                continued = True
            elif self.is_str(a):
                color = a.value
            else:
                raise Refused(a, "a frame's color is a string: \"#teal\"; `...` continues the frame")
        body, _d, _l = self.body(s.body)
        return ast.Frame(label, color, body, *pos(s), end=s.end_lineno, continued=continued)

    def inner(self, d):
        line, col = pos(d)
        if not d.decorator_list:
            params, _tree = self.params(d.args)
            outputs, single = self.outputs(d.returns, d)
            body, _d, _l = self.body(d.body)
            value = ast.NamelessGraph(params, outputs, single, body, line, col, end=d.end_lineno)
            return ast.Assign(unescape(d.name), value, line, col)
        if len(d.decorator_list) != 1 or not isinstance(d.decorator_list[0], py.Call):
            raise Refused(d, "a call with a body is one decorator: @repeat(n, g=x)")
        if d.args.args or d.args.vararg or d.args.kwarg or d.args.kwonlyargs or d.returns:
            raise Refused(d, "the function of a call with a body takes nothing: its items are the call's")
        call = self.call(d.decorator_list[0])
        body, _d, _l = self.body(d.body)
        value = ast.BodyCall(call.name, call.args, body, call.line, call.col, end=d.end_lineno,
                             settings=call.settings)
        return ast.Assign(unescape(d.name), value, line, col)

    # Expressions

    def named(self, k):
        if k.arg is None:
            raise Refused(k, "settings are given by name")
        return ast.Arg(k.arg, self.expr(k.value), *pos(k))

    def item(self, name, v, at):
        """An argument named `name`, its value perhaps wrapped in bn.item(value, type=…, alias=…, options…)."""
        line, col = pos(at)
        if isinstance(v, py.Call) and is_helper(v.func, "item"):
            if len(v.args) != 1:
                raise Refused(v, "bn.item takes the value, then its options by name")
            a = ast.Arg(name, self.expr(v.args[0]), line, col)
            for k in v.keywords:
                if k.arg == "alias":
                    if not self.is_str(k.value):
                        raise Refused(k, "an alias is a string")
                    a.alias = k.value.value
                elif k.arg == "type":
                    type_, tname, options, range_ = self.type_expr(k.value)
                    a.type = ast.Param(tname or name, type_, *pos(k.value), range=range_, options=options)
                elif k.arg is None:
                    raise Refused(k, "bn.item's options are named")
                else:
                    a.options.append(self.named(k))
            return a
        return ast.Arg(name, self.expr(v), line, col)

    def args(self, call):
        out = []
        for a in call.args:
            if isinstance(a, py.Starred):
                raise Refused(a, "*args: give each argument")
            out.append(ast.Arg(None, self.expr(a), *pos(a)))
        for k in call.keywords:
            if k.arg is not None:
                out.append(self.item(unescape(k.arg), k.value, k))
            elif isinstance(k.value, py.Dict):
                for kk, vv in zip(k.value.keys, k.value.values):
                    if kk is None or not self.is_str(kk):
                        raise Refused(k.value, "**{…} names its arguments with strings")
                    out.append(self.item(kk.value, vv, kk))
            else:
                raise Refused(k, "**: give each argument, or a dict of them: **{\"Is Valid\": v}")
        return out

    def callee(self, f):
        """A call's name, settings and template types: `F`, `m.F`, `F[…]`, `bn.typed(F, Vector)[…]`."""
        settings, type_args = [], None
        if isinstance(f, py.Subscript):
            settings = self.settings(f.slice)
            f = f.value
        if isinstance(f, py.Call) and is_helper(f.func, "typed"):
            if len(f.args) < 2 or f.keywords:
                raise Refused(f, "bn.typed(template, Type, …): a template and the types it is called with")
            type_args = [self.word(t, "a template's type") for t in f.args[1:]]
            f = f.args[0]
        if isinstance(f, py.Name):
            return unescape(f.id), settings, type_args
        if isinstance(f, py.Attribute) and isinstance(f.value, py.Name) and f.value.id in self.modules:
            return f"{f.value.id}::{unescape(f.attr)}", settings, type_args
        if (isinstance(f, py.Call) and isinstance(f.func, py.Name) and f.func.id == "getattr" and len(f.args) == 2
                and not f.keywords and isinstance(f.args[0], py.Name) and f.args[0].id in self.modules
                and self.is_str(f.args[1])):
            # `getattr(c2, "parallel contour 2d")(…)`: a graph of a module whose name is no Python name
            return f"{f.args[0].id}::{f.args[1].value}", settings, type_args
        raise Refused(f, "a call's name is a name, or a name of an imported module: m.f(…), getattr(m, \"a b\")(…)")

    def settings(self, s):
        items = s.elts if isinstance(s, py.Tuple) else [s]
        out = []
        for i in items:
            if isinstance(i, py.Slice):
                if i.step is not None or not isinstance(i.lower, py.Name) or i.upper is None:
                    raise Refused(i, "a named setting is `name: value`")
                out.append(ast.Setting(i.lower.id, self.expr(i.upper), *pos(i.lower)))
            else:
                out.append(ast.Setting(None, self.expr(i), *pos(i)))
        if not out:
            raise Refused(s, "empty brackets: a call with no settings writes none")
        return out

    def call(self, n):
        name, settings, type_args = self.callee(n.func)
        return ast.Call(name, self.args(n), *pos(n), settings=settings, type_args=type_args)

    def expr(self, n):
        line, col = pos(n)
        if isinstance(n, py.Constant):
            v = n.value
            if isinstance(v, bool):
                return ast.Bool(v, line, col)
            if isinstance(v, int):
                if v > MAX_INT:
                    raise Refused(n, "number too large")
                return ast.Number(v, True, line, col)
            if isinstance(v, float):
                if v in (float("inf"), float("-inf")):
                    raise Refused(n, "number too large")
                return ast.Number(v, False, line, col)
            if isinstance(v, str):
                return ast.String(v, line, col)
            if v is None:
                return ast.Ref("None", line, col)
            raise Refused(n, f"{type(v).__name__}: not a value of Base Node")
        if isinstance(n, py.Name):
            if n.id in ("inf", "nan"):
                return ast.Number(float(n.id), False, line, col)
            return ast.Ref(unescape(n.id), line, col)
        if isinstance(n, py.Tuple):
            return ast.Tuple([self.expr(i) for i in n.elts], line, col)
        if isinstance(n, py.Attribute):
            if isinstance(n.value, py.Name) and n.value.id in self.modules | {HELPERS}:
                raise Refused(n, "a module's graph is called: m.f(…)")
            return ast.Member(self.expr(n.value), n.attr, line, col)
        if isinstance(n, py.Call):
            f = n.func
            if isinstance(f, py.Name) and f.id == "getattr" and len(n.args) == 2 and self.is_str(n.args[1]):
                return ast.Member(self.expr(n.args[0]), n.args[1].value, line, col)
            if isinstance(f, py.Attribute) and f.attr == "cross" and not (isinstance(f.value, py.Name) and f.value.id in self.modules | {HELPERS}):
                if len(n.args) != 1 or n.keywords:
                    raise Refused(n, "u.cross(v) takes one vector")
                return ast.BinOp("×", self.expr(f.value), self.expr(n.args[0]), line, col)
            if is_helper(f, "declare"):
                return self.declare(n)
            if is_helper(f, "ref"):
                if len(n.args) != 1 or not self.is_str(n.args[0]):
                    raise Refused(n, "bn.ref takes a name, a string")
                return ast.Ref(n.args[0].value, line, col)
            if is_helper(f):
                raise Refused(n, f"bn.{f.attr} is not a form of .pybn here")
            return self.call(n)
        if isinstance(n, py.UnaryOp):
            if isinstance(n.op, py.USub):
                v = self.expr(n.operand)
                if isinstance(v, ast.Number) and isinstance(n.operand, py.Constant):
                    return ast.Number(-v.value, v.is_int, line, col)
                return ast.Neg(v, line, col)
            if isinstance(n.op, py.Not):
                return ast.Not(self.expr(n.operand), line, col)
            raise Refused(n, "unary + and ~: not operators of Base Node")
        if isinstance(n, py.BoolOp):
            op = "and" if isinstance(n.op, py.And) else "or"
            left = self.expr(n.values[0])
            for v in n.values[1:]:
                left = ast.BinOp(op, left, self.expr(v), line, col)
            return left
        if isinstance(n, py.Compare):
            if len(n.ops) != 1:
                raise Refused(n, "comparisons do not chain: (a < b) and (b < c)")
            op = COMPARE.get(type(n.ops[0]))
            if op is None:
                raise Refused(n, "is, in: not operators of Base Node")
            return ast.BinOp(op, self.expr(n.left), self.expr(n.comparators[0]), line, col)
        if isinstance(n, py.BinOp):
            if isinstance(n.op, py.RShift):
                right = n.right
                if not (isinstance(right, py.Call) or isinstance(right, py.Attribute) and isinstance(right.value, py.Call)):
                    raise Refused(right, "a pipe goes into a call: a >> F(b)")
                return ast.Pipe(self.expr(n.left), self.expr(right), *pos(right))  # where `>>` stands, as `|>` does
            op = BINARY.get(type(n.op))
            if op is None:
                raise Refused(n, "%, //, **, <<, |, &: not operators of Base Node")
            return ast.BinOp(op, self.expr(n.left), self.expr(n.right), line, col)
        if isinstance(n, py.IfExp):
            return ast.Cond(self.expr(n.test), self.expr(n.body), self.expr(n.orelse), line, col)
        raise Refused(n, f"{type(n).__name__.lower()}: not an expression of Base Node")

    def declare(self, n):
        if len(n.args) != 2 or n.keywords or not isinstance(n.args[0], py.Call):
            raise Refused(n, "bn.declare(F(…), {\"m\": Int}) declares the outputs of a call")
        c = self.expr(n.args[0])
        if not isinstance(c, ast.Call):
            raise Refused(n, "bn.declare's first argument is a call")
        spec = n.args[1]
        if isinstance(spec, py.Dict):
            c.outputs, c.single_output = self.output_dict(spec), False
        else:
            c.outputs, c.single_output = self.outputs(spec, n)
        return c


def colors_ok(text):
    return text.startswith("#")


COMPARE = {py.Lt: "<", py.LtE: "<=", py.Gt: ">", py.GtE: ">=", py.Eq: "==", py.NotEq: "!="}
BINARY = {py.Add: "+", py.Sub: "-", py.Mult: "*", py.Div: "/", py.MatMult: "⋅", py.BitXor: "xor"}


def comments_of(source):
    """The comments of a `.pybn` text, as the .bn lexer gives them: `//` and the rest, 1-based."""
    out = []
    try:
        for t in pytokenize.generate_tokens(io.StringIO(source).readline):
            if t.type == pytokenize.COMMENT:
                out.append(Comment("//" + t.string[1:], t.start[0], t.start[1] + 1))
    except (pytokenize.TokenError, SyntaxError):
        pass
    return out


class Comment:
    kind = "COMMENT"

    def __init__(self, text, line, col):
        self.text, self.line, self.col = text, line, col


# ---------------------------------------------------------------- writing

# Python's binding strengths: what takes parentheses where
P = {"if": 1, "or": 2, "and": 3, "not": 4, "cmp": 5, "^": 7, ">>": 9, "+": 10, "*": 11, "neg": 12, "atom": 15}
OPS = {"or": ("or", P["or"]), "and": ("and", P["and"]), "xor": ("^", P["^"]),
       "<": ("<", P["cmp"]), "<=": ("<=", P["cmp"]), ">": (">", P["cmp"]), ">=": (">=", P["cmp"]),
       "==": ("==", P["cmp"]), "!=": ("!=", P["cmp"]), "+": ("+", P["+"]), "-": ("-", P["+"]),
       "*": ("*", P["*"]), "/": ("/", P["*"]), "⋅": ("@", P["*"])}


def reserved(n):
    """A name Python or .pybn keeps for itself: `from`, `in`, `bn`."""
    return keyword.iskeyword(n) or n == HELPERS


def ident(n, node):
    """A name as Python writes it. A reserved name takes a trailing `_` (`from_`), as PEP 8 does,
    and so does a name that already ends that way (`from_` → `from__`), so that reading it back
    is one rule: `unescape`."""
    if not n.isidentifier():
        raise Refused(node, f"{n!r} is no Python name: .pybn cannot write it here")
    return n + "_" if reserved(n.rstrip("_")) else n


def pystr(s):
    out = []
    for c in s:
        if c in '"\\':
            out.append("\\" + c)
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif c == "\r":
            out.append("\\r")
        elif c < " " or c == "\x7f":
            out.append(f"\\x{ord(c):02x}")
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


def number(e):
    if e.is_int:
        return str(int(e.value))
    v = float(e.value)
    if v != v:
        return "nan"
    if v in (float("inf"), float("-inf")):
        return "inf" if v > 0 else "-inf"
    return repr(v)


class Writer:
    def __init__(self, file):
        self.modules = {u.alias or u.name for u in file.uses}
        self.file = file

    # Expressions, flat

    def expr(self, e, outer=0):
        text, prec = self.flat(e)
        return f"({text})" if prec < outer else text

    def flat(self, e):
        if isinstance(e, ast.Number):
            text = number(e)
            return text, P["neg"] if text.startswith("-") else P["atom"]
        if isinstance(e, ast.String):
            return pystr(e.value), P["atom"]
        if isinstance(e, ast.Bool):
            return ("True" if e.value else "False"), P["atom"]
        if isinstance(e, ast.Tuple):
            return "(" + ", ".join(self.expr(i) for i in e.items) + ("," if len(e.items) == 1 else "") + ")", P["atom"]
        if isinstance(e, ast.Ref):
            if e.name == "None":
                return "None", P["atom"]
            if e.name in ("inf", "nan") or not e.name.isidentifier():
                return f"{HELPERS}.ref({pystr(e.name)})", P["atom"]
            return ident(e.name, e), P["atom"]
        if isinstance(e, ast.Member):
            target = self.expr(e.target, P["atom"])
            if e.socket.isidentifier() and not keyword.iskeyword(e.socket):
                return f"{target}.{e.socket}", P["atom"]
            return f"getattr({self.expr(e.target)}, {pystr(e.socket)})", P["atom"]
        if isinstance(e, ast.Call):
            text = self.call_flat(e)
            if e.outputs is not None:
                text = f"{HELPERS}.declare({text}, {self.outputs_flat(e.outputs, e.single_output)})"
            return text, P["atom"]
        if isinstance(e, ast.Neg):
            return "-" + self.expr(e.value, P["neg"]), P["neg"]
        if isinstance(e, ast.Not):
            return "not " + self.expr(e.value, P["not"]), P["not"]
        if isinstance(e, ast.Cond):
            return f"{self.expr(e.then, P['if'] + 1)} if {self.expr(e.cond, P['if'] + 1)} else {self.expr(e.orelse, P['if'])}", P["if"]
        if isinstance(e, ast.Pipe):
            return f"{self.expr(e.left, P['>>'])} >> {self.expr(e.call, P['>>'] + 1)}", P[">>"]
        if isinstance(e, ast.BinOp):
            if e.op == "×":
                return f"{self.expr(e.left, P['atom'])}.cross({self.expr(e.right)})", P["atom"]
            op, p = OPS[e.op]
            # Comparisons do not chain in .bn: either side that is one takes parentheses
            left = self.expr(e.left, p + 1 if p == P["cmp"] else p)
            return f"{left} {op} {self.expr(e.right, p + 1)}", p
        raise Refused(e, f"{type(e).__name__}: .pybn cannot write it")

    def callee(self, e):
        module, sep, rest = e.name.partition("::")
        if sep:
            if rest.isidentifier():
                head = f"{ident(module, e)}.{ident(rest, e)}"
            else:
                head = f"getattr({ident(module, e)}, {pystr(rest)})"
        else:
            head = ident(e.name, e)
        if e.type_args:
            head = f"{HELPERS}.typed({', '.join([head] + [ident(t, e) for t in e.type_args])})"
        if e.settings:
            head += "[" + self.settings_flat(e.settings) + "]"
        return head

    def settings_flat(self, items):
        parts = [f"{s.name}: {self.expr(s.value)}" if s.name else self.expr(s.value) for s in items]
        # One setting that is a tuple keeps a comma: `[(LEFT, RIGHT),]` is one setting, `[LEFT, RIGHT]` two
        if len(items) == 1 and items[0].name is None and isinstance(items[0].value, ast.Tuple):
            return parts[0] + ","
        return ", ".join(parts)

    def call_flat(self, e):
        return f"{self.callee(e)}({', '.join(self.arg_parts(e.args))})"

    def arg_parts(self, args):
        """Positional arguments, then named ones; those that are no Python name in one `**{…}`."""
        out, odd = [], []

        def flush():
            if odd:
                out.append("**{" + ", ".join(odd) + "}")
                odd.clear()

        for a in args:
            v = self.item_value(a)
            if a.name is None:
                out.append(v)
            elif a.name.isidentifier():
                flush()
                out.append(f"{ident(a.name, a)}={v}")
            else:
                odd.append(f"{pystr(a.name)}: {v}")
        flush()
        return out

    def item_value(self, a):
        v = self.expr(a.value)
        extra = []
        if a.type is not None:
            extra.append(f"type={self.type_flat(a.type, with_name=a.type.name != a.name)}")
        if a.alias:
            extra.append(f"alias={pystr(a.alias)}")
        extra += [f"{o.name}={self.expr(o.value)}" for o in a.options]
        return f"{HELPERS}.item({', '.join([v] + extra)})" if extra else v

    def type_flat(self, p, with_name=False):
        parts = ([pystr(p.name)] if with_name else []) + [f"{ident(o.name, o)}={self.expr(o.value)}" for o in p.options]
        path = getattr(self, "panel_of", {}).get(id(p))
        if path:
            parts.append("panel=" + (pystr(path[0]) if len(path) == 1 else "(" + ", ".join(pystr(x) for x in path) + ")"))
        text = p.type + (f"({', '.join(parts)})" if parts else "")
        if p.range is not None:
            lo, hi = p.range
            text += f"[{'' if lo is None else self.expr(lo)}:{'' if hi is None else self.expr(hi)}]"
        return text

    def outputs_flat(self, outputs, single):
        if single:
            return self.type_flat(outputs[0], with_name=outputs[0].name != outputs[0].type)
        def one(o):
            t = self.type_flat(o)
            return f"{HELPERS}.item({t}, alias={pystr(o.alias)})" if o.alias else t
        return "{" + ", ".join(f"{pystr(o.name)}: {one(o)}" for o in outputs) + "}"

    # Layout: a line too long breaks its outermost call, tuple or pipe, one item per line

    def lines(self, lead, e, tail, pad, statement=False):
        """(origin, text) lines of an expression: one line when it fits, else its outermost call,
        tuple or pipe broken one item per line. `origin` is the .bn line of the item, 0 for a
        closing bracket."""
        at = getattr(e, "line", 0)
        flat = self.expr(e)
        if statement and isinstance(e, ast.Pipe) and len(pad + lead + flat + tail) > WIDTH:
            steps = []
            while isinstance(e, ast.Pipe):
                steps.append(e.call)
                e = e.left
            out = [(at, pad + lead + "(")]
            if self.flat(e)[1] < P[">>"]:
                out.append((getattr(e, "line", 0), pad + INDENT + "(" + self.expr(e) + ")"))
            else:
                out += self.lines("", e, "", pad + INDENT)
            for s in reversed(steps):
                out += self.lines(">> ", s, "", pad + INDENT)
            return out + [(0, pad + ")" + tail)]
        if len(pad + lead + flat + tail) <= WIDTH:
            return [(at, pad + lead + flat + tail)]
        if statement and isinstance(e, ast.Cond):
            return [(at, pad + lead + "("),
                    (getattr(e.then, "line", 0), pad + INDENT + self.expr(e.then, P["if"] + 1)),
                    (getattr(e.cond, "line", 0), pad + INDENT + "if " + self.expr(e.cond, P["if"] + 1)),
                    (getattr(e.orelse, "line", 0), pad + INDENT + "else " + self.expr(e.orelse, P["if"])),
                    (0, pad + ")" + tail)]
        if isinstance(e, ast.Call) and e.outputs is None and e.args:
            out = [(at, pad + lead + self.callee(e) + "(")]
            odd = []

            def flush():
                if odd:
                    out.append((0, pad + INDENT + "**{"))
                    out.extend((o, pad + INDENT * 2 + t + ",") for o, t in odd)
                    out.append((0, pad + INDENT + "},"))
                    odd.clear()

            for a in e.args:
                v = self.item_value(a)
                plain = v == self.expr(a.value)
                o = getattr(a.value, "line", 0)
                if a.name is None:
                    out += self.lines("", a.value, ",", pad + INDENT) if plain else [(o, pad + INDENT + v + ",")]
                elif a.name.isidentifier():
                    flush()
                    name = ident(a.name, a)
                    out += self.lines(f"{name}=", a.value, ",", pad + INDENT) if plain else [(o, pad + INDENT + f"{name}={v},")]
                else:
                    odd.append((o, f"{pystr(a.name)}: {v}"))
            flush()
            return out + [(0, pad + ")" + tail)]
        if isinstance(e, ast.Tuple) and len(e.items) > 1:
            out = [(at, pad + lead + "(")]
            for i in e.items:
                out += self.lines("", i, ",", pad + INDENT)
            return out + [(0, pad + ")" + tail)]
        return [(at, pad + lead + flat + tail)]

    # Statements

    def statements(self, body, pad):
        out = []
        for s in body:
            out += self.statement(s, pad)
        return out

    def statement(self, s, pad):
        """(origin, text) lines; `origin` is the .bn line the code came from, 0 for a line of no code."""
        if isinstance(s, ast.Assign):
            if isinstance(s.value, ast.BodyCall):
                b = s.value
                call = ast.Call(b.name, b.args, b.line, b.col, settings=b.settings)
                head = self.first_at(s.line, self.lines("@", call, "", pad))
                body = self.statements(b.body, pad + INDENT) or [(0, pad + INDENT + "pass")]
                return head + [(s.line, f"{pad}def {ident(s.name, s)}():")] + body
            if isinstance(s.value, ast.NamelessGraph):
                g = s.value
                head = self.def_lines(s.name, g.params, g.outputs, g.single_output, pad, s)
                body = self.statements(g.body, pad + INDENT) or [(0, pad + INDENT + "pass")]
                return [(s.line, t) for t in head] + body
            lead = ident(s.name, s) + (f": {self.look(s.look)}" if s.look else "") + " = "
            return self.first_at(s.line, self.lines(lead, s.value, "", pad, statement=True))
        if isinstance(s, ast.Return):
            if s.look is not None:
                inner = self.look(s.look)[len(HELPERS) + len(".look("):-1]
                lead, tail = f"return {HELPERS}.look(", (f", {inner}" if inner else "") + ")"
                if isinstance(s.value, ast.Record):
                    return [(s.line, pad + lead + self.record_flat(s.value) + tail)]
                return self.first_at(s.line, self.lines(lead, s.value, tail, pad, statement=True))
            if isinstance(s.value, ast.Record):
                parts = [f"{pystr(f.name)}: {self.item_value(f)}" for f in s.value.fields]
                flat = pad + "return {" + ", ".join(parts) + "}"
                if len(flat) <= WIDTH:
                    return [(s.line, flat)]
                return [(s.line, pad + "return {")] + [(s.line, pad + INDENT + p + ",") for p in parts] + [(s.line, pad + "}")]
            return self.first_at(s.line, self.lines("return ", s.value, "", pad, statement=True))
        if isinstance(s, ast.Frame):
            args = [] if s.label is None else [pystr(s.label)]
            if s.label is None and s.color is not None:
                args.append("None")
            if s.continued:
                args.append("...")
            elif s.color is not None:
                args.append(pystr(self.color(s.color)))
            head = (s.line, f"{pad}with {HELPERS}.frame({', '.join(args)}):")
            return [head] + (self.statements(s.body, pad + INDENT) or [(0, pad + INDENT + "pass")])
        raise Refused(s, f"{type(s).__name__}: .pybn cannot write it")

    def record_flat(self, r):
        return "{" + ", ".join(f"{pystr(f.name)}: {self.item_value(f)}" for f in r.fields) + "}"

    @staticmethod
    def first_at(line, lines):
        """A statement's lines: its first one comes from the statement's own line."""
        return [(line, lines[0][1])] + lines[1:]

    def color(self, c):
        return c if c is None or isinstance(c, str) else "#" + colors.spell(c)

    def look(self, look):
        parts = []
        if look.label is not None:
            parts.append(pystr(look.label))
        if look.color is not None:
            if look.label is None and False:
                pass
            parts.append(pystr(self.color(look.color)))
        parts += [f"{f}=True" for f in look.flags]
        return f"{HELPERS}.look({', '.join(parts)})"

    def def_lines(self, name, params, outputs, single, pad, node, graph=None):
        ps = [self.param_flat(p) for p in params]
        ret = "" if not outputs and not single else f" -> {self.outputs_flat(outputs, single)}"
        tp = ""
        if graph is not None and graph.type_params:
            tp = "[" + ", ".join(f"{t.name}: ({', '.join(t.types)}{',' if len(t.types) == 1 else ''})" for t in graph.type_params) + "]"
        # Python takes no input without a default after one with: a lone `*` first lifts that rule
        seen = False
        for p in params:
            if p.default is not None:
                seen = True
            elif seen:
                ps = ["*"] + ps
                break
        line = f"{pad}def {ident(name, node)}{tp}({', '.join(ps)}){ret}:"
        if len(line) <= WIDTH or not ps:
            return [line]
        return [f"{pad}def {ident(name, node)}{tp}("] + [pad + INDENT + p + "," for p in ps] + [f"{pad}){ret}:"]

    def param_flat(self, p):
        if p.alias:
            ident_ = p.alias
            named = True
        else:
            ident_ = p.name if is_bare(p.name) and p.name.isidentifier() else key(p.name)
            named = ident_ != p.name
        text = f"{ident(ident_, p)}: {self.type_flat(p, with_name=named)}"
        if p.default is not None:
            text += f" = {self.expr(p.default)}"
        return text

    def panels(self, tree, params, word):
        """`panels=[…]`, and the panel of each input or output in its `panel=` option. Each panel
        takes `at=`, its rank among the items of what holds it, when the reader would not find its
        place from the inputs alone."""
        decls = []

        def walk(items, path):
            for k, i in enumerate(items):
                if isinstance(i, ast.Panel):
                    here = path + (i.name,)
                    decls.append((here, i, k))
                    walk(i.items, here)
                else:
                    self.panel_of[id(i)] = path

        walk(tree, ())
        if not decls:
            return []
        paths = [self.panel_of.get(id(p)) or None for p in params]
        inferred = Reader("").place(params, paths, [(h, i.options, i, None) for h, i, _k in decls])
        texts = []
        for here, i, k in decls:
            name = pystr(here[0]) if len(here) == 1 else "(" + ", ".join(pystr(x) for x in here) + ")"
            args = [name] + [f"{ident(o.name, o)}={self.expr(o.value)}" for o in i.options]
            if not same_tree(inferred, tree):
                args.append(f"at={k}")
            texts.append(f"{HELPERS}.panel({', '.join(args)})")
        return [(word, texts)]

    def graph(self, g):
        k = key(g.name)
        self.panel_of = {}
        panels = (self.panels(g.param_tree, g.params, "panels") if g.param_tree is not None else []) + (
            self.panels(g.output_tree, g.outputs, "output_panels") if g.output_tree is not None else [])
        dec_args = ([pystr(g.name)] if k != g.name else []) + [f"{ident(a.name, a)}={self.expr(a.value)}" for a in g.settings]
        out = [(g.line, t) for t in self.decorator(g.kind, dec_args, panels)] + [(g.line, t) for t in self.def_lines(k, g.params, g.outputs, g.single_output, "", g, graph=g)]
        if g.description is not None:
            out.append((g.description_line or g.line, INDENT + '"""' + g.description.replace("\\", "\\\\").replace('"""', '\\"\\"\\"') + '"""'))
        body = self.statements(g.body, INDENT)
        return out + (body or ([] if g.description is not None else [(0, INDENT + "pass")]))

    @staticmethod
    def decorator(kind, args, panels):
        """A graph's decorator: on one line when it fits, else one argument per line, and a list of
        panels that does not fit on its line one panel per line."""
        lists = [f"{word}=[{', '.join(texts)}]" for word, texts in panels]
        if not args and not lists:
            return [f"@{kind}"]
        flat = f"@{kind}({', '.join(args + lists)})"
        if len(flat) <= WIDTH:
            return [flat]
        out = [f"@{kind}("] + [INDENT + a + "," for a in args]
        for (word, texts), text in zip(panels, lists):
            if len(INDENT + text + ",") <= WIDTH:
                out.append(INDENT + text + ",")
            else:
                out += [INDENT + word + "=["] + [INDENT * 2 + t + "," for t in texts] + [INDENT + "],"]
        return out + [")"]

    def uses(self):
        """One line per use: `import m as a`, `from m import x, y`, `m = bn.use("path")`, and for a use
        that is two of them, both on its line, which the reader merges back:
        `import m as a; from m import x, y`."""
        out = []
        for u in self.file.uses:
            parts = []
            if u.source is not None:
                bound = u.alias or u.name
                parts.append(f"{ident(bound, u)} = {HELPERS}.use({pystr(u.source)}"
                             + (f", name={pystr(u.name)}" if u.alias else "") + ")")
                ident(u.name, u)
            elif u.alias or not u.names:
                parts.append(f"import {ident(u.name, u)}" + (f" as {ident(u.alias, u)}" if u.alias else ""))
            if u.names:
                parts.append(f"from {ident(u.name, u)} import {', '.join(ident(n, u) for n in u.names)}")
            out.append((u.line, "; ".join(parts)))
        return out


def same_tree(a, b):
    """Two panel trees hold the same inputs (the same objects) and panels, in the same order."""
    if len(a) != len(b):
        return False
    for x, y in zip(a, b):
        if isinstance(x, ast.Panel) != isinstance(y, ast.Panel):
            return False
        if isinstance(x, ast.Panel):
            if x.name != y.name or not same_tree(x.items, y.items):
                return False
        elif x is not y:
            return False
    return True


def to_pybn(file):
    """The `.pybn` text of a syntax tree, without comments. Raises Refused for what it cannot write."""
    return "\n".join(t for _o, t in printed(file)) + "\n"


def printed(file):
    w = Writer(file)
    out = w.uses()
    for g in file.graphs:
        if out:
            out += [(0, ""), (0, "")]
        out += w.graph(g)
    return out


def bn_to_pybn(source, filename="<text>"):
    """A `.bn` text as `.pybn`, its comments and blank lines kept."""
    from .lexer import tokenize
    from .parser import parse

    file = parse(source, filename)
    try:
        lines = printed(file)
    except Refused as e:
        raise BnError([Diagnostic(filename, e.line, e.col, str(e))]) from None
    comments = [c for c in tokenize(source, filename, strict=False) if c.kind == "COMMENT"]
    return place_comments(lines, comments, source.split("\n"), "#", 2)


def place_comments(lines, comments, rows, mark, cut):
    """Put the comments of the source back into printed (origin, text) lines, `origin` being the
    source line of the code. A comment on its own line goes before the first line whose code came
    after it; one after code goes at the end of the last line of that code. A blank line of the
    source before a comment or a statement stays."""
    def own(c):
        return not rows[c.line - 1][:c.col - 1].strip()

    def text(c):
        return mark + c.text[cut:].rstrip()

    alone = sorted((c for c in comments if own(c)), key=lambda c: c.line)
    trailing = {}
    for c in comments:
        if not own(c):
            at = max((k for k, (o, _t) in enumerate(lines) if 0 < o <= c.line), default=None)
            if at is None:
                alone.append(c)
            else:
                trailing.setdefault(at, []).append(text(c))
    alone.sort(key=lambda c: c.line)
    out, j, last = [], 0, 0

    def gap(line):
        # The source has a blank line just above, and nothing printed stands in for it
        if line >= 2 and not rows[line - 2].strip() and last < line - 1 and out and out[-1].strip() \
                and not out[-1].endswith(":"):
            out.append("")

    def indent(t):
        return t[:len(t) - len(t.lstrip())]

    for k, (origin, t) in enumerate(lines):
        if origin:
            while j < len(alone) and alone[j].line < origin:
                c = alone[j]
                gap(c.line)
                # A comment closing a block keeps the block's indent, not the next line's
                deeper = c.col - 1 > len(indent(rows[origin - 1])) and out and out[-1].strip()
                out.append((indent(out[-1]) if deeper else indent(t) if t.strip() else "") + text(c))
                last = c.line
                j += 1
            gap(origin)
            last = max(last, origin)
        out.append("  ".join([t] + trailing.get(k, [])))
    for c in alone[j:]:
        gap(c.line)
        out.append(text(c))
        last = c.line
    return "\n".join(out) + "\n"


def pybn_to_bn(source, filename="<text>"):
    """A `.pybn` text as canonical `.bn`, its comments kept."""
    from .format import layout

    file = parse_pybn(source, filename)
    return layout(file, comments_of(source), source.split("\n"))
