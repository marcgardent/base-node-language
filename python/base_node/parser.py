"""Recursive descent parser.

Precedence, loosest first: `? :`, `|>` and `with`, `or xor`, `and`, `not`, comparisons, `+ -`,
`* / ⋅ ×`, unary `-`, then `.socket`. Statements need no separator: an
expression ends where the next token cannot continue it.
"""

import math

from . import ast, colors
from .errors import LIMIT, SYNTAX, BnError, Diagnostic
from .header import edition_error
from .lexer import WORD_NUMBERS, lex
from .syntax import Syntax

# How the comparisons are spelled, and the products of two vectors: AZERTY has neither sign of
# these, `dot` and `cross` are written in their place (the editor swaps them as you type), `·` too
COMPARE = ("<", "<=", ">", ">=", "==", "!=")
WORDS = {"dot": "⋅", "cross": "×", "·": "⋅"}


# The names each zone gives its body, beside its items: they hold a value there, so `iteration < n`
# compares (spec/reference.md, 6). The same whatever the version of the host and the settings
ZONE_NAMES = {"repeat": ("iteration",), "simulate": ("delta_time",), "foreach": ("index", "element")}

# The contextual words that declare a type at the top of a file, followed by its name: each stays a
# name anywhere else (spec/reference.md, 3.5)
TYPE_WORDS = ("record", "enum")
# What the word after `match` may not be, for `match` to open a choice: an operator or a word that
# goes on with a value named match (`match dot n`, `match in 0.0..1.0`)
NOT_A_SUBJECT = ("dot", "cross", "in", "as", "with")


# What a reader accepts, the same in every implementation (spec/reference.md, "Limits"): a .bn text
# may come from anyone, and reading it must end with a tree or an error, never a crash or a hang
MAX_SOURCE_BYTES = 4 * 1024 * 1024  # of a source, in UTF-8
# Each bracket costs a parser its whole descent through the precedences: 32 of them stay under
# 400 kB of stack in the Rust crate (1 MiB is all a wasm32 module has); the deepest text of the
# third-party corpora opens 13
MAX_NESTING = 32  # brackets, blocks and prefix operators open at once
MAX_HEIGHT = 256  # of an expression: operators, calls and `.socket`s one inside another
MAX_INT = 2 ** 63 - 1


def too_deep(filename, line=1, col=1, limit=MAX_NESTING):
    return BnError([Diagnostic(filename, line, col, f"nested too deeply: at most {limit} levels", code=LIMIT)])


def parse(source, filename="<text>", syntax=Syntax.BN):
    """The syntax tree of a text: a .bn, or a .bny with `Syntax.BNY`, which reads to the same tree."""
    return read(source, filename, syntax)[0]


def read(source, filename, syntax):
    """The syntax tree of a text and the parser that read it, with its tokens and their ternaries."""
    if len(source) > MAX_SOURCE_BYTES or len(source.encode("utf-8", "surrogatepass")) > MAX_SOURCE_BYTES:
        raise BnError([Diagnostic(filename, 1, 1, f"source too large: at most {MAX_SOURCE_BYTES // 2 ** 20} MiB",
                                  code=LIMIT)])
    # The edition says which language the text is written in: one this reader does not know is not read
    edition = edition_error(source, filename, syntax)
    if edition is not None:
        raise BnError([edition])
    try:
        tokens = lex(source, filename, syntax=syntax)
        if syntax is Syntax.BNY:
            from .bny import blocks
            tokens = blocks(tokens, filename)
        parser = Parser(tokens, filename, syntax)
        return parser.file(), parser
    except RecursionError:
        # The limits keep the parser far from it; a caller already deep in its own stack may not be
        raise too_deep(filename) from None


class Parser:
    def __init__(self, tokens, filename, syntax=Syntax.BN, turned=False):
        self.tokens = tokens
        self.docstrings = syntax.spelling.docstrings  # a graph's description is one
        # Its ternary is `a if c else b`, that of a .bn `c ? a : b`; `turned`, that of the other (turn.py)
        self.value_first = syntax.spelling.value_first != turned
        # Index of the first token of a ternary -> those of its two operators and of the token after it
        self.ternaries = {}
        self.filename = filename
        self.i = 0
        self.nest = 0    # brackets and blocks open around the current token
        self.height = 0  # of the expression just read: 1 for a name, one more for each node above it
        self.closing = None  # token index of a `(` -> that of its `)`, made when first asked
        # The names that hold a value where the parser is: the graph's inputs, what the statements
        # before bound, the items of the bodies around. Such a name is never a template: `a < b`
        self.values = set()

    # Token helpers

    @property
    def tok(self):
        return self.tokens[self.i]

    def peek(self, offset=1):
        return self.tokens[min(self.i + offset, len(self.tokens) - 1)]

    def at(self, kind, text=None):
        t = self.tok
        return t.kind == kind and (text is None or t.text == text)

    def advance(self):
        t = self.tok
        self.i += 1
        return t

    def accept(self, kind, text=None):
        if self.at(kind, text):
            return self.advance()
        return None

    def expect(self, kind, text=None, what=None):
        if self.at(kind, text):
            return self.advance()
        if kind == "IDENT":
            self.not_reserved()
        self.fail(f"expected {what or text or kind}, found {describe(self.tok)}")

    def ends_list(self, close, what=None):
        """After an item of a list: True when no comma follows, its closing token then consumed."""
        if self.accept(","):
            return False
        self.expect(close, what=what)
        return True

    def not_reserved(self, tok=None):
        """Refuses a reserved word where a name is written: `inf = 1.0`, `f(true: x)`."""
        tok = tok or self.tok
        if reserved(tok):
            self.fail(f"'{tok.text}' is a reserved word: choose another name", tok)

    def fail(self, message, tok=None, code=SYNTAX):
        tok = tok or self.tok
        raise BnError([Diagnostic(self.filename, tok.line, tok.col, message, code=code)])

    # Limits

    def enter(self):
        """Inside one more bracket, block or prefix operator: what the parser recurses on."""
        self.nest += 1
        if self.nest > MAX_NESTING:
            raise too_deep(self.filename, self.tok.line, self.tok.col)

    def leave(self):
        self.nest -= 1

    def tall(self, height, tok=None):
        """The height of the expression just made: what those who walk the tree recurse on."""
        if height > MAX_HEIGHT:
            tok = tok or self.tok
            raise too_deep(self.filename, tok.line, tok.col, MAX_HEIGHT)
        self.height = height
        return height

    # Grammar

    def file(self):
        f = ast.File()
        while self.at_use():
            f.uses.append(self.use())
        while not self.at("EOF"):
            if self.at_use():
                self.fail("use statements must be at the top of the file, before graphs")
            if self.at_type():
                f.types.append(self.record_type() if self.tok.text == "record" else self.enum_type())
            else:
                f.graphs.append(self.graph())
        if not f.graphs and not f.types:
            self.fail("empty file: no graph found")
        return f

    def at_type(self):
        """`record Name` or `enum Name`: a type declared. `record graph g` is a graph of kind record."""
        return self.at("IDENT") and self.tok.text in TYPE_WORDS and self.peek().kind == "IDENT"

    def type_name(self, word):
        self.values = set()
        self.advance()
        name = self.expect("IDENT", what=f"{word} name")
        self.expect("(", what=f"'(' and the {'fields' if word == 'record' else 'cases'} after the {word}'s name")
        return name

    def record_type(self):
        """`record Player(position: Vector, lives: Int = 3)`: its fields, written as a graph's inputs."""
        t = self.tok
        name = self.type_name("record")
        fields = self.typed_list(")")
        if not fields:
            self.fail(f"a record has fields: record {name.text}(value: Float)", name)
        return ast.RecordType(name.text, fields, t.line, t.col, self.tokens[self.i - 1].line)

    def enum_type(self):
        """`enum Mode(Idle, Walk)`, `enum Command(Spawn(at: Vector), Quit)`: its cases, each with
        its fields in parentheses when it has some."""
        t = self.tok
        name = self.type_name("enum")
        cases = []
        while not self.accept(")"):
            c = self.expect("IDENT", what="case name")
            fields = None
            if self.accept("("):
                fields = self.typed_list(")")
                if not fields:
                    self.fail(f"a case with no fields writes no parentheses: {c.text}", c)
            cases.append(ast.EnumCase(c.text, fields, c.line, c.col))
            if self.ends_list(")"):
                break
        if not cases:
            self.fail(f"an enum has cases: enum {name.text}(A, B)", name)
        return ast.EnumType(name.text, cases, t.line, t.col, self.tokens[self.i - 1].line)

    def at_use(self):
        # `use` is a keyword only here, so that a socket or a name may still be called use
        return self.at("IDENT", "use") and self.peek().kind == "IDENT"

    def use(self):
        t = self.advance()
        name = self.advance()
        alias = None
        if self.accept("IDENT", "as"):
            alias = self.expect("IDENT", what="module alias").text
        names = None
        if self.accept("("):
            names = []
            while not self.accept(")"):
                names.append(self.expect("IDENT", what="graph name").text)
                if self.ends_list(")"):
                    break
            if not names:
                self.fail("empty list: write use " + name.text + " for the whole module", t)
        source = None
        if self.accept("IDENT", "from"):
            source = self.expect("STRING", what="quoted source").text
        return ast.Use(name.text, names, source, t.line, t.col, alias=alias)

    def graph(self):
        self.values = set()  # a header holds no value: those of the graph before stay there
        kind = self.expect("IDENT", what="tree kind")
        settings = self.args(named_only=True) if self.accept("(") else []
        self.expect("KEYWORD", "graph")
        name = self.accept("STRING") or self.expect("IDENT", what="graph name")
        type_params = self.type_params() if self.accept("<") else []
        self.expect("(")
        param_tree = self.typed_list(")", header=True)
        self.expect("->")
        output_tree, single = self.output_tree(header=True)
        params, outputs = ast.flatten(param_tree), ast.flatten(output_tree)
        self.values = {p.key for p in params}
        self.expect("{")
        description, body, end = self.graph_body()
        g = ast.Graph(kind.text, name.text, params, outputs, single, body, kind.line, kind.col, end.line)
        g.settings = settings
        g.type_params = type_params
        if any(isinstance(i, ast.Panel) for i in param_tree):
            g.param_tree = param_tree
        if any(isinstance(i, ast.Panel) for i in output_tree):
            g.output_tree = output_tree
        if description is not None:
            g.description, g.description_line = description.text, description.line
        return g

    def graph_body(self):
        """After a graph's `{`: its description token or None, its statements and its `}`.

        A string first, then a block that `@frame` follows, is the description and a frame: the
        frame's title is in its `@frame`, so the string is not."""
        description = self.advance() if self.at_description() or self.before_framed_block() or \
            self.at_docstring() else None
        body = []
        while not self.at("}"):
            if self.at("EOF"):
                self.fail("'}' expected before end of file")
            if self.at_description():
                self.fail("graph description must be on the first line of its body")
            body.append(self.statement())
        return description, body, self.advance()

    def type_params(self):
        """`T: Float | Vector, U: Int | Float>` after `<`, which is consumed: a template's types."""
        out = []
        while True:
            t = self.expect("IDENT", what="type parameter name, such as T")
            if not self.accept(":"):
                self.fail(f"a type parameter lists its types: <{t.text}: Float | Vector>")
            types = [self.expect("IDENT", what="type").text]
            while self.accept("|"):
                types.append(self.expect("IDENT", what="type after '|'").text)
            out.append(ast.TypeParam(t.text, types, t.line, t.col))
            if self.ends_list(">", what="'>' after the type parameters"):
                return out

    def at_type_args(self, name):
        """`<Vector>(` or `<Float, Color>[` after a call's name: the types of a template.

        A name that holds a value is no template: `Math(a < b, c > (d))` compares."""
        if name in self.values or not self.at("<") or self.peek().kind != "IDENT":
            return False
        i = 2
        while self.peek(i).kind == ",":
            if self.peek(i + 1).kind != "IDENT":
                return False
            i += 2
        return self.peek(i).kind == ">" and self.peek(i + 1).kind in ("(", "[")

    def at_docstring(self):
        """The docstring of a .bny: a string alone on its line, where a frame's title has its
        color or its block after it on the same line."""
        return self.docstrings and self.at("STRING") and self.peek().line > self.tok.line

    def before_framed_block(self):
        """A string, then `{ … } @frame` ahead."""
        if not (self.at("STRING") and self.peek().kind == "{"):
            return False
        depth = 0
        for j in range(self.i + 1, len(self.tokens)):
            kind = self.tokens[j].kind
            if kind == "{":
                depth += 1
            elif kind == "}":
                depth -= 1
                if depth == 0:
                    at, name = self.tokens[j + 1], self.tokens[min(j + 2, len(self.tokens) - 1)]
                    return at.kind == "@" and name.kind == "IDENT" and name.text == "frame" \
                        and name.line == at.line
        return False

    def at_description(self):
        # A string alone: `"Title" {` and `"Title" #color {` are frames
        return self.at("STRING") and self.peek().kind not in ("{", "COLOR", "..")

    def typed_list(self, close, header=False):
        """`name: Type = default in lo..hi, ...` up to `close`, which is consumed.

        In a graph's header, a `"Title" { … }` among them is a panel, its own list inside,
        and `name as key: Type` gives a socket a key of its own."""
        items = []
        while not self.accept(close):
            if self.at("STRING") and self.peek().kind in ("{", "("):
                if not header:
                    self.fail("panels can only be defined in the header of a named graph")
                items.append(self.panel())
            else:
                items.append(self.param(header))
            if self.ends_list(close):
                break
        return items

    def param(self, header):
        """`name as key: Type(options) = default in lo..hi`, all but `name: Type` optional."""
        name = self.accept("STRING") or self.expect("IDENT", what="name")
        alias = self.param_alias(header)
        self.expect(":")
        t = self.expect("IDENT", what="type")
        p = ast.Param(name.text, t.text, name.line, name.col, alias=alias)
        if self.accept("("):
            p.options = self.args(named_only=True)
        if self.accept("="):
            p.default = self.unary()
        if self.at("IDENT", "in") and self.peek().kind != ":":
            self.advance()
            p.range = self.param_range()
        return p

    def param_alias(self, header):
        """The key after `as`, or None."""
        if self.at("IDENT", "as"):
            self.not_reserved(self.peek())
        if not (self.at("IDENT", "as") and self.peek().kind == "IDENT"):
            return None
        if not header:
            self.fail("'as' can only be used in the header of a named graph")
        self.advance()
        return self.advance().text

    def param_range(self):
        """`lo..hi` after `in`: either side may be left open, `0.0..`, `..1.0`."""
        lo = None if self.at("..") else self.unary()
        self.expect("..", what="'..' between min and max")
        hi = self.unary() if self.tok.kind in ("NUMBER", "-") else None
        if lo is None and hi is None:
            self.fail("empty range: specify at least min or max")
        return lo, hi

    def panel(self):
        t = self.advance()
        options = self.args(named_only=True) if self.accept("(") else []
        self.expect("{", what="'{' after panel name")
        self.enter()
        items = self.typed_list("}", header=True)
        self.leave()
        # typed_list took the closing brace
        return ast.Panel(t.text, items, t.line, t.col, options, self.tokens[self.i - 1].line)

    def statement(self):
        t = self.tok
        if self.at_frame():
            return self.frame()
        if self.accept("KEYWORD", "return"):
            return self.return_statement(t)
        if self.peek().kind == "=":
            self.not_reserved()
        if self.at("IDENT") and self.peek().kind == "=":
            return self.assign(t)
        self.fail(f"statement expected (name = …, return, or a frame \"title\" {{ … }}), found {describe(t)}")

    def at_frame(self):
        """A frame starts: `{`, a color or `..`, after its title or not."""
        return self.at("{") or self.at("COLOR") or self.at("..") or \
            self.at("STRING") and self.peek().kind in ("{", "COLOR", "..")

    def return_statement(self, t):
        """After `return` at `t`: a record `(name: value, …)` or a value, then its look."""
        if self.at("(") and (self.peek().kind == ")" or
                             self.peek().kind in ("IDENT", "STRING") and self.peek(2).kind == ":"):
            self.advance()
            fields = self.args(named_only=True)
            return self.annotated(ast.Return(ast.Record(fields, t.line, t.col), t.line, t.col), "statement")
        return self.annotated(ast.Return(self.expr(), t.line, t.col), "statement")

    def assign(self, t):
        """`name = value` at `t`: a nameless graph, a call with a body or an expression."""
        if t.text in WORDS:
            self.fail(f"'{t.text}' is reserved for {'dot' if t.text == 'dot' else 'cross'} product: "
                      "choose another name")
        self.advance()
        self.advance()
        if self.at("KEYWORD", "graph"):
            value = self.nameless()
        elif self.at_body_call():
            value = self.body_call()
        else:
            value = self.expr()
            self.values.add(t.text)
            return self.annotated(ast.Assign(t.text, value, t.line, t.col), "statement")
        self.values.add(t.text)
        # What a body makes shows its look on the return of that body
        return self.annotated(ast.Assign(t.text, value, t.line, t.col), "body")

    def annotated(self, s, owner):
        """A statement `s` given what follows it: its look, its annotations, and a frame around it
        when `@frame` follows."""
        s.look, frame, s.annotations = self.annotations(owner)
        if frame is None:
            return s
        f = ast.Frame(frame["title"], frame["color"], [s], s.line, s.col, self.tokens[self.i - 1].line,
                      frame["continues"])
        return f

    def annotations(self, owner):
        """`@ …` and `@name …` after a statement or a frame's `}`: (its look or None, its `@frame` or
        None, the others). `owner` is "statement", "body" (a call with a body, a graph with no
        name: no look) or "frame" (a frame's `}`: no look). After a body or a frame, an `@` that
        is no `@name` is left: the next statement refuses it."""
        look = frame = None
        others = []
        while self.at("@"):
            name = self.peek()
            if not (name.kind == "IDENT" and name.text not in ast.LOOK_FLAGS and name.line == self.tok.line):
                if owner != "statement":
                    break
                if look is not None:
                    self.fail(LOOK_ONCE)
                look = self.look()
                continue
            at = self.advance()
            self.advance()
            entries = self.annotation_entries(at)
            if name.text == "look":
                if owner == "frame":
                    self.fail('a frame\'s look is @frame: { … } @frame title: "Title"', name)
                if owner == "body":
                    self.fail("a call with a body shows its look on the return of its body", name)
                if look is not None:
                    self.fail(LOOK_ONCE, at)
                look = self.core_look(at, entries)
            elif name.text == "frame":
                if frame is not None:
                    self.fail("@frame is written once", at)
                frame = self.core_frame(entries)
            else:
                others.append(ast.Annotation(name.text, entries, at.line, at.col))
        return look, frame, others

    def annotation_entries(self, at):
        """The entries of `@name` at `at`: in parentheses, where they may spread over lines, or
        without, on the line of the `@`, up to its end or the next `@`."""
        entries = []
        if self.at("(") and self.tok.line == at.line:
            self.advance()
            self.enter()
            while not self.accept(")"):
                entries.append(self.annotation_entry(entries))
                if self.ends_list(")", what="',' or ')' after an entry"):
                    break
            self.leave()
            return entries
        while self.at("IDENT") and self.tok.line == at.line:
            entries.append(self.annotation_entry(entries))
            if not self.accept(","):
                break
            if not (self.at("IDENT") and self.tok.line == at.line):
                self.fail("an entry after ',', on the line of its @: or the entries in parentheses, @name(…)")
        return entries

    def annotation_entry(self, entries):
        """`name: value` or `name`, a flag."""
        self.not_reserved()
        t = self.expect("IDENT", what="an entry (name, or name: value)")
        if any(e.name == t.text for e in entries):
            self.fail(f"'{t.text}' given twice", t)
        if not self.accept(":"):
            return ast.Setting(t.text, None, t.line, t.col)
        if self.at("COLOR"):
            c = self.advance()
            return ast.Setting(t.text, ast.Color(c.text, c.line, c.col), t.line, t.col)
        # An entry holds no wire: a name there is a word, even one that holds a value
        values, self.values = self.values, set()
        value = self.setting_value()
        self.values = values
        return ast.Setting(t.text, value, t.line, t.col)

    def core_look(self, at, entries):
        """`@look label: "Height", color: teal, hide, mute`: the look `@ "Height" #teal hide mute` reads to."""
        look = ast.Look([], at.line, at.col)
        for e in entries:
            if e.name == "label":
                look.label = self.text_entry(e, '@look label: "Height"')
            elif e.name == "color":
                look.color = self.color_entry(e)
            elif e.name in ast.LOOK_FLAGS:
                if self.flag_entry(e):
                    look.flags.append(e.name)
            else:
                self.fail(f"@look takes label, color, hide and mute: '{e.name}'", e)
        if not entries:
            self.fail("@look with nothing: label, color, hide or mute", at)
        return look

    def core_frame(self, entries):
        """`@frame title: "Noise", color: teal, continues`: what a frame's head says."""
        frame = {"title": None, "color": None, "continues": False}
        for e in entries:
            if e.name == "title":
                frame["title"] = self.text_entry(e, '@frame title: "Title"')
            elif e.name == "color":
                frame["color"] = self.color_entry(e)
            elif e.name == "continues":
                frame["continues"] = self.flag_entry(e)
            else:
                self.fail(f"@frame takes title, color and continues: '{e.name}'", e)
        if frame["continues"] and frame["color"] is not None:
            self.fail('a continued frame keeps its color: write @frame title: "Title", continues',
                      next(e for e in entries if e.name == "color"))
        return frame

    def text_entry(self, e, example):
        if not isinstance(e.value, ast.String):
            self.fail(f"{e.name} is a string: {example}", e)
        return e.value.value

    def color_entry(self, e):
        """`color: teal` or `color: #e07030`: the color's text with its `#`, as `#teal` reads."""
        if isinstance(e.value, ast.Color):
            return e.value.text
        if isinstance(e.value, ast.Ref):
            if colors.rgb(e.value.name) is None or colors.HEX.fullmatch(e.value.name):
                self.fail(f"'{e.value.name}' is no color: a CSS name, such as teal, or #e07030", e.value)
            return "#" + e.value.name
        self.fail("color is a CSS name or #e07030: color: teal", e)

    def flag_entry(self, e):
        """`hide`, or `hide: true` / `hide: false`."""
        if e.value is None:
            return True
        if not isinstance(e.value, ast.Bool):
            self.fail(f"{e.name} is a flag: {e.name}, or {e.name}: true", e)
        return e.value.value

    def look(self):
        """`@ "Label" #color hide mute` at the end of a statement, each part optional, or None.

        The parts are on the line of the `@`: what the next line starts is the next statement.
        """
        at = self.accept("@")
        if at is None:
            return None
        label = self.accept("STRING") if self.tok.line == at.line else None
        color = self.accept("COLOR") if self.tok.line == at.line else None
        flags = []
        while self.at("IDENT") and self.tok.text in ast.LOOK_FLAGS and self.tok.line == at.line:
            if self.tok.text in flags:
                self.fail(f"'{self.tok.text}' given twice")
            flags.append(self.advance().text)
        if label is None and color is None and not flags:
            self.fail(f"after @ on the same line: a \"label\", a #color, {', '.join(ast.LOOK_FLAGS)}", at)
        return ast.Look(flags, at.line, at.col, label and label.text, color and color.text)

    def frame(self):
        t = self.tok
        label = self.accept("STRING")
        continued = self.accept("..") is not None
        color = None if continued else self.accept("COLOR")
        if continued and self.at("COLOR"):
            self.fail("continued frame keeps its color: write only \"title\" .. {")
        self.expect("{")
        body, end = self.block()
        f = ast.Frame(label and label.text, color and color.text, body, t.line, t.col, end.line, continued)
        at = self.tok
        _look, frame, f.annotations = self.annotations("frame")
        if frame is not None:
            if label or color or continued:
                self.fail("a frame's title and color are written once: before its '{' or in @frame after its '}'", at)
            f.label, f.color, f.continued = frame["title"], frame["color"], frame["continues"]
        return f

    def at_body_call(self):
        """`name(…) -> {` or `name[…](…) -> {`, the name qualified or not: a call that takes a body.
        The arrow tells it from `x = f(a)` followed by a frame with no title."""
        if not self.at("IDENT"):
            return False
        i = self.i + 1
        while self.tokens[i].kind == "::" and self.tokens[i + 1].kind in ("IDENT", "STRING"):
            i += 2
        if self.tokens[i].kind == "[":
            j = self.matching(i)
            if j is None:
                return False
            i = j + 1
        if self.tokens[i].kind != "(":
            return False
        j = self.matching(i)
        return j is not None and self.tokens[j + 1].kind == "->" and self.tokens[j + 2].kind == "{"

    def body_call(self):
        t = self.advance()
        name = t.text
        while self.accept("::"):
            name = f"{name}::{self.advance().text}"
        settings = self.settings() if self.at("[") else []
        self.advance()
        args = self.args()
        self.advance()
        self.advance()
        # Its body sees the names around, its items by their keys and the names its zone gives it:
        # `r = repeat(n, v: 0.0) -> {` sees `v` and `iteration`
        items = {a.alias or ast.key(a.name) for a in args if a.name is not None}
        body, end = self.block(items | set(ZONE_NAMES.get(name, ())))
        return ast.BodyCall(name, args, body, t.line, t.col, end.line, settings)

    def block(self, names=None):
        """Statements up to `}`, which is consumed: (body, the closing token).

        With `names`, the body of a call or of a nameless graph: it sees the names around and
        those, and its own stay inside. A frame's names are those of the block it is in."""
        self.enter()
        outer = self.values
        if names is not None:
            self.values = outer | names
        body = []
        while not self.at("}"):
            if self.at("EOF"):
                self.fail("'}' expected before end of file")
            body.append(self.statement())
        if names is not None:
            self.values = outer
        self.leave()
        return body, self.advance()

    def matching(self, i):
        """Index of the `)` closing the `(` at token i, or of the `]` closing a `[`, or None.

        All are paired in one pass: looking ahead from each `(` in turn would read a
        text of nested calls once per level."""
        if self.closing is None:
            self.closing, opened = {}, {"(": [], "[": []}
            for j, tok in enumerate(self.tokens):
                if tok.kind in opened:
                    opened[tok.kind].append(j)
                elif tok.kind in CLOSES and opened[CLOSES[tok.kind]]:
                    self.closing[opened[CLOSES[tok.kind]].pop()] = j
        return self.closing.get(i)

    def nameless(self):
        """`graph(x: Float, …) -> Float { … }`: `graph` followed by `(` has no name."""
        t = self.advance()
        self.expect("(", what="'(' after graph: a graph with no name is written graph(x: Float) -> Float { … }")
        params = self.typed_list(")")
        self.expect("->")
        outputs, single = self.outputs()
        self.expect("{", what="'{' after graph(…) -> …")
        body, end = self.block({p.key for p in params})
        return ast.NamelessGraph(params, outputs, single, body, t.line, t.col, end.line)

    def outputs(self):
        """After `->`: `(name: Type, …)`, or one Type named as itself."""
        tree, single = self.output_tree()
        return ast.flatten(tree), single

    def output_tree(self, header=False):
        """The same, its panels kept (`header`: those of a graph's header); whether it is one Type."""
        if self.accept("("):
            return self.typed_list(")", header=header), False
        t = self.expect("IDENT", what="return type")
        return [ast.Param(t.text, t.text, t.line, t.col)], True

    def expr(self):
        """A pipe, or `cond ? then : orelse`, which binds loosest: its branches are whole
        expressions, the last one a ternary again without parentheses (`a ? x : b ? y : z`).

        In .bny, `a if c else b`: the value first, then the condition, a pipe, then the other
        value, a ternary again without parentheses (`x if a else y if b else z`)."""
        if self.value_first:
            return self.python_ternary()
        start = self.i
        cond = self.piped()
        if not self.at("?"):
            return cond
        height = self.height
        at = self.i
        self.advance()
        self.enter()
        then = self.expr()
        height = max(height, self.height)
        self.expect(":", what="':' and the value when the condition is false, cond ? a : b")
        return self.orelse(cond, then, start, at, height)

    def python_ternary(self):
        start = self.i
        then = self.piped()
        if not self.at("KEYWORD", "if"):
            return then
        height = self.height
        at = self.i
        self.advance()
        self.enter()
        cond = self.piped()
        height = max(height, self.height)
        self.expect("KEYWORD", "else", what="else and the value when the condition is false, a if c else b")
        return self.orelse(cond, then, start, at, height)

    def orelse(self, cond, then, start, at, height):
        """After `:` or `else`: the value when the condition is false, which ends the conditional whose
        first token is `start` and first operator `at`, entered, `height` the tallest of its other parts."""
        op, other = self.tokens[at], self.i - 1
        orelse = self.expr()
        self.ternaries[start] = at, other, self.i
        self.leave()
        self.tall(max(height, self.height) + 1, op)
        return ast.Cond(cond, then, orelse, op.line, op.col)

    def piped(self):
        """Pipes and `with`s, one strength, left to right: `p with (a: 1) |> f()` pipes the copy."""
        left = self.disjunction()
        height = self.height
        while self.at("|>") or self.at_with():
            op = self.advance()
            if op.kind == "IDENT":
                left = self.with_fields(left, op)
                height = self.tall(max(height, self.height) + 1, op)
                continue
            rhs = self.postfix()
            height = self.tall(max(height, self.height) + 1, op)
            call = rhs.target if isinstance(rhs, ast.Member) else rhs
            if not isinstance(call, ast.Call):
                self.fail("node call expected after |>", op)
            left = ast.Pipe(left, rhs, op.line, op.col)
        return left

    def at_with(self):
        """`with (` after a value: nothing else may follow one, so `with` stays a name elsewhere."""
        return self.at("IDENT", "with") and self.peek().kind == "("

    def with_fields(self, target, op):
        """`(lives: 2, …)` after `with`: the fields changed, by name. Leaves their height."""
        self.advance()
        fields = self.args(named_only=True)
        if not fields:
            self.fail("with changes fields: p with (lives: 2)", op)
        for f in fields:
            if f.type is not None or f.options:
                self.fail("a field of with is written name: value", f)
        return ast.With(target, fields, op.line, op.col)

    def disjunction(self):
        left = self.conjunction()
        height = self.height
        while self.at("KEYWORD", "or") or self.at("KEYWORD", "xor"):
            op = self.advance()
            left = ast.BinOp(op.text, left, self.conjunction(), op.line, op.col)
            height = self.tall(max(height, self.height) + 1, op)
        return left

    def conjunction(self):
        left = self.negation()
        height = self.height
        while self.at("KEYWORD", "and"):
            op = self.advance()
            left = ast.BinOp("and", left, self.negation(), op.line, op.col)
            height = self.tall(max(height, self.height) + 1, op)
        return left

    def negation(self):
        if self.at("KEYWORD", "not"):
            op = self.advance()
            self.enter()
            value = self.negation()
            self.leave()
            self.tall(self.height + 1, op)
            return ast.Not(value, op.line, op.col)
        return self.comparison()

    def comparison(self):
        left = self.additive()
        if self.tok.kind in COMPARE:
            height = self.height
            op = self.advance()
            left = ast.BinOp(op.text, left, self.additive(), op.line, op.col)
            self.tall(max(height, self.height) + 1, op)
            if self.tok.kind in COMPARE:
                self.fail("only one comparison at a time; assign to a name for multiple")
        return left

    def additive(self):
        left = self.multiplicative()
        height = self.height
        while self.at("+") or self.at("-"):
            op = self.advance()
            left = ast.BinOp(op.text, left, self.multiplicative(), op.line, op.col)
            height = self.tall(max(height, self.height) + 1, op)
        return left

    def multiplicative(self):
        left = self.unary()
        height = self.height
        # After an operand, `dot` and `cross` can only be products: they are reserved names
        while self.tok.kind in ("*", "/", "⋅", "·", "×") or \
                self.at("IDENT") and self.tok.text in WORDS and self.peek().kind != "=":
            op = self.advance()
            left = ast.BinOp(WORDS.get(op.text, op.text), left, self.unary(), op.line, op.col)
            height = self.tall(max(height, self.height) + 1, op)
        return left

    def unary(self):
        if self.at("-"):
            op = self.advance()
            self.enter()
            value = self.unary()
            self.leave()
            if isinstance(value, ast.Number):
                return ast.Number(-value.value, value.is_int, op.line, op.col)
            self.tall(self.height + 1, op)
            return ast.Neg(value, op.line, op.col)
        return self.postfix()

    def postfix(self):
        node = self.primary()
        if isinstance(node, ast.Call) and self.at("->"):
            if self.peek().kind == "{":
                self.fail(f"a call with a body is the value of an assignment: r = {node.name}(…) -> {{ … }}", node)
            # The outputs a node declares end it: `(… -> (a: Float)).a` takes parentheses
            self.advance()
            node.outputs, node.single_output = self.outputs()
            return node
        while self.at("."):
            dot = self.advance()
            if self.at("IDENT") or self.at("STRING"):
                node = ast.Member(node, self.advance().text, dot.line, dot.col)
                self.tall(self.height + 1, dot)
            else:
                self.fail("output socket name expected after '.'")
        return node

    def primary(self):
        t = self.tok
        self.height = 1
        if self.at_match():
            return self.match()
        if self.accept("NUMBER"):
            return self.number(t)
        if self.accept("STRING"):
            return ast.String(t.text, t.line, t.col)
        if self.accept("KEYWORD", "true") or self.accept("KEYWORD", "false"):
            return ast.Bool(t.text == "true", t.line, t.col)
        if self.at("KEYWORD", "graph"):
            self.fail("a graph with no name is the value of an assignment: f = graph(x: Float) -> Float { … }")
        if self.at("KEYWORD", "xor") and self.peek().kind == "(":
            # `xor(a, b)`: the function form of the operator
            self.advance()
            self.advance()
            args = self.args()
            self.tall(self.height + 1, t)
            return ast.Call("xor", args, t.line, t.col)
        if self.accept("IDENT"):
            return self.name_or_call(t)
        if self.accept("("):
            return self.group(t)
        self.fail(f"expression expected, found {describe(t)}")

    def number(self, t):
        """The number `t` holds, read."""
        if t.text in WORD_NUMBERS:
            return ast.Number(float(t.text), False, t.line, t.col)
        is_int = not any(c in t.text for c in ".eE")
        # Digits are counted first: Python refuses to read an integer of thousands of them
        if is_int and (len(t.text) > 19 or int(t.text) > MAX_INT) or not is_int and math.isinf(float(t.text)):
            self.fail("number too large", t, LIMIT)
        return ast.Number(int(t.text) if is_int else float(t.text), is_int, t.line, t.col)

    def name_or_call(self, t):
        """After the name `t`: the rest of a qualified name `a::b`, then a call's types, settings and
        inputs, or nothing for a reference to a value."""
        name = t.text
        while self.accept("::"):
            part = self.accept("STRING") or self.expect("IDENT", what="identifier or name after '::'")
            name = f"{name}::{part.text}"
        type_args = self.type_args() if self.at_type_args(name) else None
        settings, height = [], 0
        if self.at("["):
            # Right after a call's name, brackets are its settings: its inputs follow
            settings = self.settings()
            height = self.height
            self.expect("(", what="'(' and the inputs after the settings: Name[SETTING](…)")
        elif not self.accept("("):
            return ast.Ref(name, t.line, t.col)
        args = self.args()
        self.tall(max(height, self.height) + 1, t)
        return ast.Call(name, args, t.line, t.col, type_args=type_args, settings=settings)

    def type_args(self):
        """`<Vector, Float>`: the types a call is called with."""
        self.advance()
        types = [self.advance().text]
        while self.accept(","):
            types.append(self.advance().text)
        self.expect(">")
        return types

    def group(self, t):
        """After `(` at `t`: an expression in parentheses, or a tuple of several."""
        self.enter()
        items = [self.expr()]
        height = self.height
        while self.accept(","):
            if self.at(")"):
                break
            items.append(self.expr())
            height = max(height, self.height)
        self.expect(")")
        self.leave()
        if len(items) == 1:
            return items[0]
        self.tall(height + 1, t)
        return ast.Tuple(items, t.line, t.col)

    def at_match(self):
        """`match subject {`, the subject a name and its outputs: `match(m) {}` stays a call and a frame,
        `match dot n` a product, `x = match` before `y = …` a name."""
        if not (self.at("IDENT", "match") and self.peek().kind == "IDENT" and self.peek().text not in NOT_A_SUBJECT):
            return False
        i = 2
        while self.peek(i).kind in (".", "::") and self.peek(i + 1).kind in ("IDENT", "STRING"):
            i += 2
        return self.peek(i).kind == "{"

    def match(self):
        """`match mode { Walk: 4.0, Spawn(object, at): at.x, _: 0.0 }`: a value chosen by case. The
        fields a case binds hold a value in its own value."""
        t = self.advance()
        subject = self.postfix()
        height = self.height
        self.expect("{")
        self.enter()
        cases = []
        while not self.accept("}"):
            c = self.expect("IDENT", what="case name, or _ for the others")
            bindings = self.case_bindings(c) if self.accept("(") else None
            self.expect(":", what=f"':' and the value of the case, {c.text}: value")
            outer = self.values
            self.values = outer | set(bindings or ())
            value = self.expr()
            self.values = outer
            height = max(height, self.height)
            cases.append(ast.MatchCase(c.text, bindings, value, c.line, c.col))
            if self.ends_list("}", what="',' or '}' after a case"):
                break
        end = self.tokens[self.i - 1]
        self.leave()
        if not cases:
            self.fail("a match has cases: match mode { Walk: 1.0, _: 0.0 }", t)
        self.tall(height + 1, t)
        return ast.Match(subject, cases, t.line, t.col, end.line)

    def case_bindings(self, c):
        """After `(` of the case `c`: the names of the fields it binds, up to `)`, which is consumed."""
        bindings = []
        while not self.accept(")"):
            bindings.append(self.expect("IDENT", what="name of a field the case binds").text)
            if self.ends_list(")"):
                break
        if not bindings:
            self.fail(f"a case that binds no field writes no parentheses: {c.text}", c)
        return bindings

    def args(self, named_only=False):
        """Arguments up to `)`, which is consumed. Leaves the height of the tallest, 0 for none."""
        self.enter()
        args = []
        height = 0
        while not self.accept(")"):
            self.height = 0
            args.append(self.arg(named_only, positional=not any(a.name for a in args)))
            height = max(height, self.height)
            if self.ends_list(")"):
                break
        self.leave()
        self.height = height
        return args

    def arg(self, named_only, positional):
        """One argument: `name: value`, `name as key(options): value`, `name(options): value`, or a
        value alone where `positional`. Leaves its height, its options' included."""
        t = self.tok
        if self.peek().kind == ":" or t.kind in ("IDENT", "STRING") and self.peek().text == "as":
            self.not_reserved(self.peek(2) if self.peek().text == "as" else t)
        if t.kind in ("IDENT", "STRING") and self.peek().text == "as" and self.peek().kind == "IDENT" \
                and self.peek(2).kind == "IDENT" and self.peek(3).kind in (":", "("):
            # `Selection as captured: m`, an item under a key of its own
            self.advance()
            self.advance()
            alias = self.advance()
            if named_only:
                self.fail("'as' aliases an item in an item node call or an input in a graph header", alias)
            options = self.args(named_only=True) if self.accept("(") else []
            arg = self.item_after_options(t, options)
            arg.alias = alias.text
            return arg
        if t.kind in ("IDENT", "STRING") and self.peek().kind == ":":
            self.advance()
            self.advance()
            return self.item(t, [])
        if not named_only and self.at_item_options():
            # `Smooth(description: "…"): a`, an item and its options
            self.advance()
            self.advance()
            return self.item_after_options(t, self.args(named_only=True))
        if named_only:
            self.fail("named field expected (name: value)")
        if not positional:
            self.fail("positional argument after named argument")
        return ast.Arg(None, self.expr(), t.line, t.col)

    def item_after_options(self, t, options):
        """After an item's options: `:` and its value. Leaves the taller of the two."""
        height = self.height
        self.expect(":")
        arg = self.item(t, options)
        self.height = max(height, self.height)
        return arg

    def settings(self):
        """`[ADD, use_clamp: true]` after a call's name, `[` the current token: its settings, up to
        `]`, which is consumed. A setting is `name: value` or a value, the positional ones first.
        Leaves the height of the tallest value."""
        start = self.advance()
        self.enter()
        if self.at("]"):
            self.fail("empty settings: a call with none writes no brackets, Name(…)", start)
        items = self.named_values("]", "',' or ']' after a setting", ("IDENT",), "setting")
        self.leave()
        return [ast.Setting(name, value, t.line, t.col) for name, value, t in items]

    def setting_value(self):
        """What a setting holds: a literal, a name (an enum value, a template's type, `_`), a tuple
        of them or a call of them, such as `Ramp(…)`. No wire feeds a setting: a name that holds
        a value is refused. Leaves the height of the value."""
        t = self.tok
        self.height = 1
        if t.kind in ("NUMBER", "STRING") or t.kind == "KEYWORD" and t.text in ("true", "false"):
            return self.primary()
        if t.kind == "-" and self.peek().kind == "NUMBER":
            self.advance()
            n = self.primary()
            return ast.Number(-n.value, n.is_int, t.line, t.col)
        if t.kind == "IDENT":
            self.advance()
            return self.setting_name(t)
        if self.accept("("):
            return self.setting_tuple(t)
        self.fail(f"expected a setting's value (a literal, an enum value, a tuple), found {describe(t)}")

    def setting_name(self, t):
        """After the name `t` in a setting: a call of setting values, or a name that holds no value."""
        if self.accept("("):
            args = self.setting_args()
            self.tall(self.height + 1, t)
            return ast.Call(t.text, args, t.line, t.col)
        if t.text in self.values:
            self.fail(f"'{t.text}' holds a value, and no wire feeds a setting: "
                      "give it in the parentheses, Name[SETTING](input: value)", t)
        return ast.Ref(t.text, t.line, t.col)

    def setting_tuple(self, t):
        """After `(` at `t` in a setting: a value in parentheses, or a tuple of values, a set of enum
        values."""
        # A set of enum values is a tuple too: `(LEFT, RIGHT)`, `(LEFT,)`, `()`
        self.enter()
        items, height, comma = [], 0, False
        while not self.at(")"):
            items.append(self.setting_value())
            height = max(height, self.height)
            if not self.accept(","):
                break
            comma = True
        self.expect(")")
        self.leave()
        if len(items) == 1 and not comma:
            return items[0]
        self.tall(height + 1, t)
        return ast.Tuple(items, t.line, t.col)

    def setting_args(self):
        """The arguments of a call in a setting, `Ramp((0.0, (0.0, 0.0, 0.0)), interpolation: EASE)`,
        up to `)`, which is consumed: values as a setting holds. Leaves the height of the tallest."""
        self.enter()
        items = self.named_values(")", None, ("IDENT", "STRING"), "argument")
        self.leave()
        return [ast.Arg(name, value, t.line, t.col) for name, value, t in items]

    def named_values(self, close, what, names, item):
        """`name: value` or a value, as a setting holds, the positional ones first, up to `close`,
        which is consumed: (name or None, value, first token) each, a name a token of a kind in
        `names`. Leaves the height of the tallest."""
        items, height = [], 0
        while not self.accept(close):
            t = self.tok
            name = None
            if self.peek().kind == ":":
                self.not_reserved()
            if t.kind in names and self.peek().kind == ":":
                name = t.text
                self.advance()
                self.advance()
            elif any(n for n, _value, _t in items):
                self.fail(f"positional {item} after named {item}")
            items.append((name, self.setting_value(), t))
            height = max(height, self.height)
            if self.ends_list(close, what=what):
                break
        self.height = height
        return items

    def at_item_options(self):
        """`name(` … `):` ahead: an item with options, not a call given as a value."""
        if self.tok.kind not in ("IDENT", "STRING") or self.peek().kind != "(":
            return False
        j = self.matching(self.i + 1)
        return j is not None and self.tokens[j + 1].kind == ":"

    def item(self, t, options):
        """`name: value`, or `name: Type = value`, an item given its type, once `name:` and its options are read."""
        value = self.expr()
        arg = ast.Arg(t.text, value, t.line, t.col, options)
        if self.at("="):
            eq = self.advance()
            arg.type = self.item_type(t.text, value, eq)
            # `name: Type(option: …) = value` reads as `name(option: …): Type = value`
            arg.options = arg.options + arg.type.options
            arg.type.options = []
            height = self.height
            arg.value = self.expr()
            self.height = max(height, self.height)
        return arg

    def item_type(self, name, e, at):
        """The type written before `=`: `Float`, or `Float(structure_type: SINGLE)`."""
        if isinstance(e, ast.Ref):
            return ast.Param(name, e.name, e.line, e.col)
        if isinstance(e, ast.Call) and e.outputs is None and not e.settings and \
                all(a.name and a.type is None for a in e.args):
            return ast.Param(name, e.name, e.line, e.col, options=e.args)
        self.fail("type expected before '=': name: Type = value", at)


CLOSES = {")": "(", "]": "["}

LOOK_ONCE = "a look is written once: @ … or @look …"  # what each closing bracket closes


def reserved(tok):
    """A word the language keeps, never a name: a keyword, or `inf` and `nan`, which are numbers."""
    return tok.kind == "KEYWORD" or tok.kind == "NUMBER" and tok.text in WORD_NUMBERS


def describe(tok):
    if tok.kind == "EOF":
        return "end of file"
    if tok.kind == "}" and tok.width == 0:
        return "the end of the block"  # of a .bny, which writes no brace
    return f"'{tok.text}'"
