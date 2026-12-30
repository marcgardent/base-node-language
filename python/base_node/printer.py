"""AST -> text, in the one canonical layout.

Printing a parsed canonical file gives it back unchanged. Comments are
not in the AST: `format.py` puts them back.
"""

from . import ast, colors
from .names import RESERVED, is_identifier
from .places import Places

# The words a .bny text keeps beside .bn's: its booleans, its conditional, its empty block
BNY_RESERVED = {"True", "False", "if", "else", "pass"}

WIDTH = 100

# Binding strength, for parentheses: unary minus is 4, `.socket` is 9. `cond ? a : b` binds loosest:
# it takes parentheses wherever the strength around it is 1 or more. `with` is as strong as `|>`
PRECEDENCE = {"|>": 1, "with": 1, "or": 2, "xor": 2, "and": 3, "not": 4, "<": 5, "<=": 5, ">": 5, ">=": 5, "==": 5, "!=": 5,
              "+": 6, "-": 6, "*": 7, "/": 7, "⋅": 7, "×": 7}


ESCAPED = {'"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t", "\r": "\\r"}


def sorted_uses(uses):
    return sorted(uses, key=lambda u: (u.name, u.source or ""))


def render(lines):
    return "".join(text + "\n" for _origin, text in lines)


def escaped(c):
    """A character as a string writes it: `"` and `\\` escaped, a control character by its escape,
    `\\n` or `\\u{1b}`."""
    return ESCAPED.get(c) or (f"\\u{{{ord(c):x}}}" if c < " " or c == "\x7f" else c)


def docstring_quote(s):
    """The text of a .bny docstring, between its triple quotes: a string's escapes, but its line
    breaks as they are, and a quote escaped only where it would end the docstring."""
    out = []
    for i, c in enumerate(s):
        if c == '"':
            out.append('\\"' if i == len(s) - 1 or s[i + 1] == '"' else c)
        elif c == "\n":
            out.append(c)
        else:
            out.append(escaped(c))
    return "".join(out)


def quote(s):
    """A string of the text, any string read back as it is."""
    return '"' + "".join(escaped(c) for c in s) + '"'


class Printer:
    """Writes a tree as a .bn text, or as a .bny with `syntax="bny"`: the same layout, its blocks by
    indentation, its pipe `>>`, its ternary `a if c else b`, its booleans and colors as Python's.

    Each line is printed with its origin, the source line its first word comes from. `places`, those
    of the source the tree was read from, gives the origins the tree does not hold."""

    def __init__(self, syntax="bn", places=None):
        self.places = places or Places()
        self.bny = syntax == "bny"
        self.indent = "    " if self.bny else "  "
        self.pipe = ">>" if self.bny else "|>"
        # A block opens with ` {` and ends with `}` on a line of its own; in .bny, with `:` and its
        # indentation alone
        self.opens = ":" if self.bny else " {"
        # How far in from the header its parameters go, one per line: Python's hanging indent
        self.param_step = self.indent if self.bny else self.indent * 2
        self.reserved = RESERVED | BNY_RESERVED if self.bny else RESERVED

    def to_source(self, file):
        head = render(line for u in sorted_uses(file.uses) for line in self.use(u))
        out, before = head, None
        for d in file.declarations():
            if out and not (isinstance(before, ast.TYPES) and isinstance(d, ast.TYPES)):
                out += "\n"
            out += render(self.declaration(d))
            before = d
        return out

    def declaration(self, d):
        """A graph, a record or an enum of the top of a file, as (origin, text) lines."""
        if isinstance(d, ast.RecordType):
            return self.record_type(d)
        if isinstance(d, ast.EnumType):
            return self.enum_type(d)
        return self.graph(d)

    def record_type(self, r):
        """`record Player(position: Vector, lives: Int = 3)`, one field per line when too long, as a
        graph's inputs."""
        line = f"record {r.name}({', '.join(self.param(f) for f in r.fields)})"
        if len(line) <= WIDTH:
            return [(r.line, line)]
        return [(r.line, f"record {r.name}(")] + self.one_per_line(r.fields) + [(r.end, ")")]

    def enum_type(self, e):
        """`enum Mode(Idle, Walk)`, one case per line when too long; a case too long for its line
        has its fields one per line, one step further in."""
        line = f"enum {e.name}({', '.join(self.case(c) for c in e.cases)})"
        if len(line) <= WIDTH:
            return [(e.line, line)]
        lines = [(e.line, f"enum {e.name}(")]
        for c in e.cases:
            flat = f"{self.param_step}{self.case(c)},"
            if len(flat) <= WIDTH or not c.fields:
                lines.append((c.line, flat))
            else:
                lines += [(c.line, f"{self.param_step}{c.name}(")] + \
                    self.one_per_line(c.fields, self.param_step * 2) + [(self.last_line(c.fields), f"{self.param_step}),")]
        lines[-1] = (lines[-1][0], lines[-1][1][:-1])
        return lines + [(e.end, ")")]

    def case(self, c):
        """`Idle`, or `Spawn(object: String, at: Vector)`: a case of an enum."""
        return c.name + (f"({', '.join(self.param(f) for f in c.fields)})" if c.fields else "")

    def use(self, u):
        """`use name as alias (a, b) from "source"`, one name per line when too long."""
        tail = f' from {quote(u.source)}' if u.source is not None else ""
        alias = f" as {u.alias}" if getattr(u, "alias", None) else ""
        line = f"use {u.name}{alias}" + (f" ({', '.join(u.names)})" if u.names else "") + tail
        if len(line) <= WIDTH or not u.names:
            return [(u.line, line)]
        names, end = self.places.use_names(u) or ([], u.line)
        if len(names) != len(u.names):
            names, end = [u.line] * len(u.names), u.line
        return [(u.line, f"use {u.name}{alias} (")] + [(o, f"{self.indent}{n},") for o, n in zip(names, u.names)] + \
            [(end, ")" + tail)]

    def is_bare(self, n):
        """A name written as it is: an identifier, and no word of the text's syntax."""
        return n not in self.reserved and is_identifier(n)

    def name(self, n):
        """A declared, argument or socket name: bare when the lexer reads it back as that name, else
        quoted."""
        return n if self.is_bare(n) else quote(n)

    def key(self, n):
        """A name only its key writes, bound or referred to: a .bn key that .bny keeps as a word,
        `if` or `pass`, has no spelling there."""
        if self.bny and n in BNY_RESERVED:
            raise ValueError(f"'{n}' is a reserved word in .bny: rename it to write the text as .bny")
        return n

    def call_name(self, n):
        """A call's name: `m::"Big Blend"` when what follows the module is not a chain of identifiers."""
        module, sep, rest = n.partition("::")
        if not sep or all(self.is_bare(part) for part in rest.split("::")):
            return self.key(n)
        return f"{module}::{quote(rest)}"

    def graph(self, g):
        """A graph as (origin, text) lines; origin is the source line the printed line's code starts on."""
        lines = self.header(g) + self.description(g)
        for i, s in enumerate(g.body):
            lines += self.statement(s, described=i == 0 and g.description is not None)
        return lines + self.end(g.end, "", not g.body and g.description is None)

    def end(self, origin, pad, empty=False):
        """The line that closes a block: `}`, or none in .bny, whose indentation closes it: a block
        with nothing in it (`empty`) holds a `pass` there."""
        if not self.bny:
            return [(origin, pad + "}")]
        return [(origin, pad + self.indent + "pass")] if empty else []

    def header(self, g):
        lead = f"{g.kind}{f'({self.args(g.settings)})' if g.settings else ''} graph {self.name(g.name)}{self.type_params(g)}"
        params = [self.param(p) for p in g.params]
        outputs = self.signature_outputs(g.outputs, g.single_output)
        head = f"{lead}({', '.join(params)}) -> {outputs}{self.opens}"
        # Panels always take one line per item, their contents one step further in
        paneled = g.param_tree is not None, g.output_tree is not None
        if len(head) <= WIDTH and not any(paneled):
            return [(g.line, head)]
        if params or paneled[0]:
            ins = g.tree("INPUT")
            lines = [(g.line, f"{lead}(")] + self.one_per_line(ins) + [(self.last_line(ins), f") -> {outputs}{self.opens}")]
        else:
            lines = [(g.line, f"{lead}() -> {outputs}{self.opens}")]
        if (len(lines[-1][1]) <= WIDTH and not paneled[1]) or g.single_output:
            return lines
        # Outputs too long for the closing line: one per line as well
        close = ") -> (" if len(lines) > 1 else f"{lead}() -> ("
        outs = g.tree("OUTPUT")
        return lines[:-1] + [(lines[-1][0], close)] + self.one_per_line(outs) + [(self.last_line(outs), ")" + self.opens)]

    def type_params(self, g):
        """`<T: Float | Vector, U: Int | Float>` of a template, nothing for a graph."""
        if not g.type_params:
            return ""
        return "<" + ", ".join(f"{t.name}: {' | '.join(t.types)}" for t in g.type_params) + ">"

    def typed(self, e):
        """A call's name, with the types it is called with when written: `attribute_or<Vector>`."""
        type_args = getattr(e, "type_args", None)
        name = self.call_name(e.name)
        return f"{name}<{', '.join(type_args)}>" if type_args else name

    def callee(self, e):
        """A call's name, its types and its settings, all before `(`: `Math[ADD]`, `f<Vector>`."""
        return self.typed(e) + (f"[{self.settings(e.settings)}]" if e.settings else "")

    def settings(self, items):
        return ", ".join(self.setting(s) for s in items)

    def setting(self, s):
        return f"{s.name}: {self.expr(s.value)}" if s.name is not None else self.expr(s.value)

    def setting_lines(self, s, pad, tail):
        """A setting on a line of its own at `pad`, laid out like any value."""
        return self.layout(s.value, pad + (f"{s.name}: " if s.name is not None else ""), pad, tail, 0, s.line)

    def call_lines(self, lead, e, origin, pad, close):
        """A call too long for its line, after `lead`, `close` after its last argument.

        Its arguments spread, one per line. Its settings stay with its name while that first line
        fits, else they spread first, one per line, the last one ending with `](`; the arguments then
        follow on that line while they fit there, else they spread in turn."""
        if not e.settings:
            return self.spread(f"{lead}{self.typed(e)}(", e.args, origin, pad, close)
        head = f"{lead}{self.callee(e)}("
        if e.args and len(head) <= WIDTH:
            return self.spread(head, e.args, origin, pad, close)
        lines = self.spread(f"{lead}{self.typed(e)}[", e.settings, origin, pad, "](", self.setting_lines)
        at, last = lines.pop()
        flat = last + self.args(e.args) + close
        if len(flat) <= WIDTH or not e.args:
            return lines + [(at, flat)]
        return lines + self.spread(last, e.args, at, pad, close)

    def one_per_line(self, items, pad=None):
        """Params and panels one per line, separated by commas. An empty panel holding comments keeps
        its braces apart, around them."""
        pad = self.param_step if pad is None else pad
        lines = []
        for i in items:
            if isinstance(i, ast.Panel):
                apart = i.items or self.places.commented(i)
                close = " {" if apart else " {},"
                head = f"{pad}{quote(i.name)}{f'({self.args(i.options)})' if i.options else ''}{close}"
                if len(head) > WIDTH and i.options:
                    lines += self.spread(f"{pad}{quote(i.name)}(", i.options, i.line, pad, ")" + close)
                else:
                    lines.append((i.line, head))
                if apart:
                    lines += self.one_per_line(i.items, pad + self.param_step) + [(i.end, pad + "},")]
            else:
                lines += self.param_lines(i, pad, ",")
        if lines:
            lines[-1] = (lines[-1][0], lines[-1][1][:-1])
        return lines

    def last_line(self, items):
        """Source line of the bracket closing a list; without a source, that of its last item's end."""
        if not items:
            return 0
        last = items[-1]
        return self.places.list_end(last) or (last.end if isinstance(last, ast.Panel) else last.line)

    def description(self, g):
        if g.description is None:
            return []
        if not self.bny:
            return [(g.description_line, self.indent + quote(g.description))]
        # A docstring: its lines after the first at the body's indent, which reading takes off
        first, *rest = docstring_quote(g.description).split("\n")
        lines = [self.indent + '"""' + first] + [(self.indent + r if r else r) for r in rest]
        lines[-1] += '"""'
        return [(g.description_line, line) for line in lines]

    def param(self, p):
        return self.param_head(p) + (f"({self.args(p.options)})" if p.options else "") + self.param_rest(p)

    def param_head(self, p):
        return self.name(p.name) + (f" as {p.alias}" if p.alias is not None else "") + f": {p.type}"

    def param_lines(self, p, pad, tail=""):
        """A param on a line of its own at `pad`; its options one per line when it is too long."""
        flat = pad + self.param(p) + tail
        if len(flat) <= WIDTH or not p.options:
            return [(p.line, flat)]
        return self.spread(f"{pad}{self.param_head(p)}(", p.options, p.line, pad, ")" + self.param_rest(p) + tail)

    def param_rest(self, p):
        """What follows a param's type and options: its default and its range."""
        text = ""
        if p.default is not None:
            text += f" = {self.expr(p.default)}"
        if p.range is not None:
            lo, hi = (self.expr(b) if b is not None else "" for b in p.range)
            text += f" in {lo}..{hi}"
        return text

    def statement(self, s, pad=None, described=False, frame=None):
        """A statement indented by `pad`; a frame with its body one step further in, or its one
        statement and `@frame`. `described`, the first statement after a description; `frame`, the
        frame around this one statement, written `@frame` after it."""
        pad = self.indent if pad is None else pad
        if isinstance(s, ast.Frame):
            if self.braceless(s):
                return self.statement(s.body[0], pad, frame=s)
            head, parts = self.frame_ends(s, described)
            if not s.body:
                return self.annotate([(s.line, f"{pad}{head}{' pass' if self.bny else '}'}")], pad, parts)
            return self.annotate(self.block([(s.line, pad + head)], s.body, s.end, pad), pad, parts)
        parts = self.annotation_parts(s, frame)
        if isinstance(s, ast.Assign) and isinstance(s.value, ast.BODIES):
            if parts and self.bny:
                raise ValueError(f"an annotation after a call with a body has no .bny spelling: @{parts[0][0]}")
            return self.annotate(self.block(self.body_head(s, pad), s.value.body, s.value.end, pad), pad, parts)
        return self.annotated(lambda tail: self.statement_lines(s, pad, tail), pad, parts)

    def statement_lines(self, s, pad, tail):
        """An assignment or a return of a value, `tail` at its end."""
        if isinstance(s, ast.Assign):
            return self.value(f"{pad}{self.key(s.name)} = ", s.value, s.line, pad, tail)
        if isinstance(s.value, ast.Record):
            line = f"{pad}return ({self.args(s.value.fields)}){tail}"
            if len(line) <= WIDTH or not s.value.fields:
                return [(s.line, line)]
            return self.spread(f"{pad}return (", s.value.fields, s.line, pad, ")" + tail)
        return self.value(f"{pad}return ", s.value, s.line, pad, tail)

    def block(self, lines, body, end, pad):
        """`lines`, then the statements of its block one step further in than `pad`, then its end."""
        for inner in body:
            lines = lines + self.statement(inner, pad + self.indent)
        return lines + self.end(end, pad, not body)

    def braceless(self, f):
        """Whether a frame is written as its one statement and `@frame`: one statement, no frame,
        and no annotation of the frame's own, which would read as the statement's. A .bny has no
        `}` to write it after a call with a body."""
        if len(f.body) != 1 or isinstance(f.body[0], ast.Frame) or f.annotations:
            return False
        return not (self.bny and isinstance(f.body[0], ast.Assign) and isinstance(f.body[0].value, ast.BODIES))

    def frame_ends(self, f, described=False):
        """What opens a frame's block, and the annotations after its end: `{` and `@frame …` in
        .bn, where a frame with nothing to say and no description before it takes none;
        `"Title" teal:` in .bny, which has no `}`."""
        parts = [(a.name, self.host_entries(a)) for a in f.annotations]
        if self.bny:
            if parts:
                raise ValueError(f"an annotation after a frame has no .bny spelling: @{parts[0][0]}")
            return self.frame_head(f), []
        entries = self.frame_entries(f)
        # After a description, a plain `{` would read as a frame titled by it
        if entries or described:
            parts.insert(0, ("frame", entries))
        return "{", parts

    def annotation_parts(self, s, frame=None):
        """The annotations after a statement, (name, entries) each, an entry an (origin, text), its
        origin None for that of the line before: its look, the frame around it, those of a host."""
        parts = []
        if s.look is not None:
            parts.append(("look", self.look_entries(s.look)))
        if frame is not None:
            parts.append(("frame", self.frame_entries(frame)))
        return parts + [(a.name, self.host_entries(a)) for a in s.annotations]

    def look_entries(self, look):
        """`label: "Height"`, `color: teal`, `hide`, `mute`: what a look holds."""
        at = self.places.look_entries(look).get
        entries = [(at("label"), f"label: {quote(look.label)}")] if look.label is not None else []
        if look.color is not None:
            entries.append((at("color"), f"color: {self.entry_color(look.color)}"))
        return entries + [(at(flag), flag) for flag in look.flags]

    def frame_entries(self, f):
        """`title: "Noise"`, `color: teal`, `continues`: what a frame's head says."""
        at = self.places.frame_entries(f).get
        entries = [(at("title"), f"title: {quote(f.label)}")] if f.label is not None else []
        if f.color is not None and not f.continued:
            entries.append((at("color"), f"color: {self.entry_color(f.color)}"))
        return entries + ([(at("continues"), "continues")] if f.continued else [])

    def host_entries(self, a):
        return [(e.line, e.name if e.value is None else f"{e.name}: {self.entry_value(e.value)}") for e in a.entries]

    def entry_value(self, v):
        return self.color(v.text) if isinstance(v, ast.Color) else self.expr(v)

    def entry_color(self, color):
        """A color in an entry: a CSS name bare, `teal`; a code with its `#`, `#e07030` (`0xe07030`
        in .bny)."""
        text = self.color(color)
        word = text[1:] if text.startswith("#") else text
        return word if colors.rgb(word) is not None and not colors.HEX.fullmatch(word) else text

    def annotated(self, lines_with, pad, parts):
        """The lines `lines_with(tail)` makes, `tail` the annotations `parts`: each on the last line
        while it fits there, else in parentheses, its entries one per line one indent further in
        than `pad`, the `)` after the last, and the annotations after it on that line."""
        tail = ""
        for k, (name, entries) in enumerate(parts):
            one = " " + self.annotation(name, entries)
            if not entries or len(lines_with(tail + one)[-1][1]) <= WIDTH:
                tail += one
                continue
            lines = lines_with(f"{tail} @{name}(")
            origin, inner = lines[-1][0], pad + self.indent
            spread = [(at or origin, inner + e) for at, e in entries]
            lines += [(at, e + ",") for at, e in spread[:-1]]
            at, last = spread[-1]
            return lines + self.annotated(lambda t: [(at, f"{last}){t}")], pad, parts[k + 1:])
        return lines_with(tail)

    def annotate(self, lines, pad, parts):
        """`lines` with the annotations `parts` after the last one, as `annotated` puts them."""
        return self.annotated(lambda t: lines[:-1] + [(lines[-1][0], lines[-1][1] + t)], pad, parts)

    def annotation(self, name, entries):
        """`@name entry, entry`, on one line."""
        return f"@{name}" + (" " + ", ".join(e for _origin, e in entries) if entries else "")

    def color(self, color):
        """A frame's or a look's color: `#teal`, `#e73` in .bn; `teal`, `0xe73` in .bny. None for none."""
        if color is None:
            return None
        text = color if isinstance(color, str) else "#" + colors.spell(color)
        if not self.bny:
            return text
        word = text[1:]
        # No CSS name is made of hex digits alone: `teal` stays a name, `e73` is digits
        return "0x" + word if colors.HEX.fullmatch(word) else word

    def body_head(self, s, pad):
        """`name = call(argument, item: value, …) -> {`, one argument per line when too long."""
        z = s.value
        if isinstance(z, ast.NamelessGraph):
            return self.nameless_head(s, pad)
        arrow = ")" + (":" if self.bny else " -> {")
        line = f"{pad}{self.key(s.name)} = {self.callee(z)}({self.args(z.args)}{arrow}"
        if len(line) <= WIDTH or not z.args and not z.settings:
            return [(s.line, line)]
        return self.call_lines(f"{pad}{self.key(s.name)} = ", z, s.line, pad, arrow)

    def nameless_head(self, s, pad):
        """`name = graph(x: Float, …) -> Float {`, one input per line when too long."""
        c = s.value
        outs = self.signature_outputs(c.outputs, c.single_output)
        line = f"{pad}{self.key(s.name)} = graph({', '.join(self.param(p) for p in c.params)}) -> {outs}{self.opens}"
        if len(line) <= WIDTH or not c.params:
            return [(s.line, line)]
        lines = [(s.line, f"{pad}{self.key(s.name)} = graph(")]
        for p in c.params:
            lines += self.param_lines(p, pad + self.indent, ",")
        lines[-1] = (lines[-1][0], lines[-1][1][:-1])
        return lines + [(self.last_line(c.params), f"{pad}) -> {outs}{self.opens}")]

    def signature_outputs(self, outputs, single):
        return outputs[0].type if single else "(" + ", ".join(self.param(o) for o in outputs) + ")"

    def frame_head(self, f):
        """`"Title" #color {`, each part only when there is one; `"Title" .. {` for more of a frame.
        In .bny, `"Title" teal:`, and `"":` for a frame with no title."""
        color = ".." if f.continued else self.color(f.color)
        label = quote(f.label) if f.label is not None else '""' if self.bny else None
        if self.bny:
            return " ".join(part for part in (label, color) if part) + ":"
        return "".join(part + " " for part in (label, color) if part) + "{"

    def value(self, lead, e, origin, pad, tail=""):
        """A statement's value after `lead`, `tail` (its look) at the end. A pipe always puts each
        step on a line of its own; anything else stays on one line while it fits (`layout`)."""
        if isinstance(e, ast.Pipe):
            return self.piped(e, lead, pad, tail, origin)
        return self.layout(e, lead, pad, tail, 0, origin)

    def layout(self, e, lead, pad, tail="", outer=0, origin=0):
        """`lead`, `e` and `tail` as lines no wider than WIDTH where they can be.

        On one line when it fits; else the outermost structure spreads, one item per line one
        indent further in than `pad` (the indent of the line it starts on), and each of those
        lines follows the same rule. `outer` is the binding strength around `e`, as in `expr`."""
        flat = lead + self.expr(e, outer) + tail
        if len(flat) <= WIDTH:
            return [(origin, flat)]
        if self.parenthesized(e, outer):
            return self.layout(e, lead + "(", pad, ")" + tail, 0, origin)
        if isinstance(e, ast.Call) and (e.args or e.settings):
            return self.call_layout(e, lead, pad, tail, origin)
        if isinstance(e, ast.Tuple) and e.items:
            # One item takes a comma, else it reads as the item alone: `(LEFT,)`
            close = ("," if len(e.items) == 1 else "") + ")" + tail
            return self.spread(lead + "(", e.items, origin, pad, close,
                               lambda item, p, t: self.layout(item, p, p, t, 0, ast.first_line(item)))
        if isinstance(e, ast.Member):
            return self.layout(e.target, lead, pad, f".{self.name(e.socket)}{tail}", 9, origin)
        if isinstance(e, ast.Pipe):
            return self.piped(e, lead, pad, tail, origin)
        if isinstance(e, ast.With):
            # The value, then its fields one per line, as a call's arguments
            lines = self.layout(e.target, lead, pad, " with (", PRECEDENCE["with"], origin)
            at, last = lines.pop()
            return lines + self.spread(last, e.fields, at, pad, ")" + tail)
        if isinstance(e, ast.Match):
            # The subject on the line, then each case on a line of its own, the brace on its own line
            lines = self.spread(f"{lead}match {self.expr(e.subject, 9)} {{", e.cases, origin, pad, "",
                                lambda c, p, t: self.layout(c.value, f"{p}{self.case_head(c)}: ", p, t, 0, c.line))
            return lines + [(e.end, f"{pad}}}{tail}")]
        if isinstance(e, ast.BinOp):
            return self.chained(e, lead, pad, tail, origin)
        if isinstance(e, ast.Neg):
            return self.layout(e.value, lead + "-", pad, tail, 9, origin)
        if isinstance(e, ast.Not):
            return self.layout(e.value, lead + "not ", pad, tail, PRECEDENCE["not"], origin)
        if isinstance(e, ast.Cond):
            return self.cond_layout(e, lead, pad, tail, origin)
        return [(origin, flat)]

    def call_layout(self, e, lead, pad, tail, origin):
        """A call too long for its line, after `lead`: its arguments spread, and its declared outputs
        too when they are too long for the closing line."""
        outputs = f" -> {self.signature_outputs(e.outputs, e.single_output)}" if e.outputs is not None else ""
        lines = self.call_lines(lead, e, origin, pad, ")" + outputs + tail)
        if len(lines[-1][1]) > WIDTH and e.outputs and not e.single_output:
            # Declared outputs too long for the closing line: one per line as well
            lines = self.call_lines(lead, e, origin, pad, ") -> (")
            at, last = lines.pop()
            lines += self.spread(last, e.outputs, at, pad, ")" + tail, self.param_lines)
        return lines

    def cond_layout(self, e, lead, pad, tail, origin):
        """A conditional too long for its line: its first part after `lead`, then each of the two
        others on a line of its own, one indent further in, like operators. In .bn the condition
        comes first (`c`, `? a`, `: b`); in .bny the value (`a`, `if c`, `else b`)."""
        inner = pad + self.indent
        first, second, words = (e.then, e.cond, ("if ", "else ")) if self.bny else (e.cond, e.then, ("? ", ": "))
        lines = self.layout(first, lead, inner, "", 1, origin)
        lines += self.layout(second, inner + words[0], inner, "", 1, e.line)
        return lines + self.layout(e.orelse, inner + words[1], inner, tail, 0, ast.first_line(e.orelse))

    def parenthesized(self, e, outer):
        """Whether `expr(e, outer)` puts `e` in parentheses."""
        if isinstance(e, ast.Call):
            # Declared outputs end a call: picking one of them takes parentheses
            return e.outputs is not None and outer >= 9
        if isinstance(e, ast.Neg):
            return outer > 8
        if isinstance(e, ast.Not):
            return outer > PRECEDENCE["not"]
        if isinstance(e, ast.BinOp):
            return PRECEDENCE[e.op] < outer
        if isinstance(e, (ast.Pipe, ast.With)):
            return PRECEDENCE["|>"] < outer
        if isinstance(e, ast.Cond):
            return outer > 0
        return False

    def piped(self, e, lead, pad, tail, origin):
        """The head of a pipe after `lead`, then each step on a line of its own, one indent further in;
        a head too long for its line spreads one indent further in than the steps."""
        pipes = []
        while isinstance(e, ast.Pipe):
            pipes.append(e)
            e = e.left
        p = PRECEDENCE["|>"]
        # A head spread over lines goes one indent further in than the steps, which are not its own
        lines = self.layout(e, lead, pad + self.indent, "", self.pipe_head(e), origin)
        for i, step in enumerate(reversed(pipes)):
            last = i == len(pipes) - 1
            lines += self.layout(step.call, f"{pad}{self.indent}{self.pipe} ", pad + self.indent, tail if last else "",
                                 p + 1, step.line)
        return lines

    def pipe_head(self, e):
        """The binding strength around the value a pipe passes on. Python binds `>>` tighter than a
        comparison, `not`, `and` and `or`: .bny writes their parentheses, `(a < b) >> f()`, so that
        none reads it the other way."""
        if self.bny and isinstance(e, (ast.BinOp, ast.Not)) and self.parenthesized(e, PRECEDENCE["+"]):
            return PRECEDENCE["+"]
        return PRECEDENCE["|>"]

    def left_outer(self, e):
        """The binding strength `expr` prints a BinOp's left operand with. Comparisons do not chain:
        a comparison on the left takes parentheses. Neither do `⋅ ×` beside `* /` nor `xor` beside
        `or`, which would be hard to read: `(n ⋅ u) * 2.0`."""
        p = PRECEDENCE[e.op]
        mixed = isinstance(e.left, ast.BinOp) and e.left.op != e.op and {e.op, e.left.op} & {"⋅", "×", "xor"}
        return p + 1 if p == PRECEDENCE["=="] or mixed else p

    def chained(self, e, lead, pad, tail, origin):
        """A chain of operators of one strength: its first operand after `lead`, then each operator
        with its operand on a line of its own, one indent further in (`+ b`); a first operand too long
        for its line spreads one indent further in than the operators."""
        p = PRECEDENCE[e.op]
        rest = []
        while True:
            rest.append(e)
            if not (isinstance(e.left, ast.BinOp) and PRECEDENCE[e.left.op] == p and self.left_outer(e) == p):
                break
            e = e.left
        lines = self.layout(e.left, lead, pad + self.indent, "", self.left_outer(e), origin)
        for i, op in enumerate(reversed(rest)):
            last = i == len(rest) - 1
            lines += self.layout(op.right, f"{pad}{self.indent}{op.op} ", pad + self.indent, tail if last else "", p + 1, op.line)
        return lines

    def spread(self, head, items, origin, pad, close=")", item=None):
        """`head` then one argument (or what `item` lays out) per line one indent further in, the
        last one ending with `close`."""
        inner = pad + self.indent
        lines = [(origin, head)]
        for i, a in enumerate(items):
            lines += (item or self.argument)(a, inner, close if i == len(items) - 1 else ",")
        return lines

    def argument(self, a, pad, tail):
        """An argument on a line of its own at `pad`, laid out like any value; its options one per
        line first when it is too long, the value laid out from the line they end on."""
        if a.name is None:
            return self.layout(a.value, pad, pad, tail, 0, a.line)
        lead = pad + self.arg_head(a)
        if len(lead + self.expr(a.value) + tail) > WIDTH and a.options:
            lines = self.spread(f"{pad}{self.arg_name(a)}(", a.options, a.line, pad, f"): {self.arg_type(a)}")
            origin, last = lines.pop()
            return lines + self.layout(a.value, last, pad + self.indent, tail, 0, origin)
        return self.layout(a.value, lead, pad, tail, 0, a.line)

    def args(self, items):
        return ", ".join(self.arg(a) for a in items)

    def case_head(self, c):
        """`Walk`, `Spawn(object, at)` or `_`: a case of a match and the fields it binds."""
        return c.name + (f"({', '.join(self.key(b) for b in c.bindings)})" if c.bindings else "")

    def arg(self, a):
        if a.name is None:
            return self.expr(a.value)
        return self.arg_head(a) + self.expr(a.value)

    def arg_head(self, a):
        """What comes before a named argument's value: `name as key(options): Type = `."""
        options = f"({self.args(a.options)})" if a.options else ""
        return f"{self.arg_name(a)}{options}: {self.arg_type(a)}"

    def arg_name(self, a):
        return self.name(a.name) + (f" as {a.alias}" if a.alias else "")

    def arg_type(self, a):
        return f"{a.type.type} = " if a.type is not None else ""

    def expr(self, e, outer=0):
        text = self.plain_expr(e)
        return f"({text})" if self.parenthesized(e, outer) else text

    def plain_expr(self, e):
        """The text of `e` alone: `expr` adds the parentheses its place calls for."""
        if isinstance(e, ast.Number):
            return str(int(e.value)) if e.is_int else repr(float(e.value))
        if isinstance(e, ast.String):
            return quote(e.value)
        if isinstance(e, ast.Bool):
            return ("True" if e.value else "False") if self.bny else ("true" if e.value else "false")
        if isinstance(e, ast.Tuple):
            # One item takes a comma, else it reads as the item alone: `(LEFT,)`
            return "(" + ", ".join(self.expr(i) for i in e.items) + ("," if len(e.items) == 1 else "") + ")"
        if isinstance(e, ast.Ref):
            return self.key(e.name)
        if isinstance(e, ast.Member):
            return f"{self.expr(e.target, 9)}.{self.name(e.socket)}"
        if isinstance(e, ast.Call):
            call = f"{self.callee(e)}({self.args(e.args)})"
            if e.outputs is None:
                return call
            return f"{call} -> {self.signature_outputs(e.outputs, e.single_output)}"
        if isinstance(e, ast.Neg):
            return "-" + self.expr(e.value, 9)
        if isinstance(e, ast.Not):
            return "not " + self.expr(e.value, PRECEDENCE["not"])
        if isinstance(e, ast.Cond):
            # A ternary as condition or as the first branch takes parentheses; as the last one it chains
            if self.bny:
                return f"{self.expr(e.then, 1)} if {self.expr(e.cond, 1)} else {self.expr(e.orelse)}"
            return f"{self.expr(e.cond, 1)} ? {self.expr(e.then, 1)} : {self.expr(e.orelse)}"
        if isinstance(e, ast.With):
            return f"{self.expr(e.target, PRECEDENCE['with'])} with ({self.args(e.fields)})"
        if isinstance(e, ast.Match):
            cases = ", ".join(f"{self.case_head(c)}: {self.expr(c.value)}" for c in e.cases)
            return f"match {self.expr(e.subject, 9)} {{ {cases} }}"
        if isinstance(e, ast.BinOp):
            return f"{self.expr(e.left, self.left_outer(e))} {e.op} {self.expr(e.right, PRECEDENCE[e.op] + 1)}"
        if isinstance(e, ast.Pipe):
            return f"{self.expr(e.left, self.pipe_head(e.left))} {self.pipe} {self.expr(e.call, PRECEDENCE['|>'] + 1)}"
        raise TypeError(e)


BN = Printer()
BNY = Printer("bny")
PRINTERS = {"bn": BN, "bny": BNY}


def to_source(file, syntax="bn"):
    """The text of a tree: a .bn, or a .bny with `syntax="bny"`."""
    return PRINTERS[syntax].to_source(file)


# The .bn spellings, for those who write a piece of a .bn text: a host's error messages and
# its own layout of comments
INDENT = BN.indent
expr = BN.expr
call_name = BN.call_name
callee = BN.callee
name = BN.name
label = BN.name  # an argument or socket name: spelled as any name
