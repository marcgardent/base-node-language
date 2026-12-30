"""Syntax tree of a .bn file. Every node keeps its source position (line, col)."""

from dataclasses import dataclass, field

from .names import key


@dataclass
class Number:
    value: float
    is_int: bool
    line: int
    col: int


@dataclass
class String:
    value: str
    line: int
    col: int


@dataclass
class Bool:
    value: bool
    line: int
    col: int


@dataclass
class Tuple:
    items: list
    line: int
    col: int


@dataclass
class Ref:
    """A bare name: a parameter, a local, or an enum value such as POWER."""
    name: str
    line: int
    col: int


@dataclass
class Arg:
    name: str | None  # None for a positional argument
    value: object
    line: int
    col: int
    # `Smooth(description: "…"): a`: an item's other settings, by the name the destination gives them
    options: list = field(default_factory=list)  # of Arg, all named
    # `height: Float = h`: an item given its type, a Param (its options are merged into `options`)
    type: object = None
    # `Selection as captured: m`: the key of an item named like an input or a setting of its node
    alias: str | None = None


@dataclass
class Setting:
    """`Math[ADD, use_clamp: true](a, b)`: a setting of a node, what no wire can feed.

    Its value is a literal, a name (an enum value, a template's type, `_`), a tuple of them or a
    call of them, such as `Ramp(…)`: never a name that holds a value. Which settings a node has,
    the host says."""
    name: str | None  # None for a setting given by position
    value: object
    line: int
    col: int


@dataclass
class Call:
    name: str
    args: list
    line: int
    col: int
    # `SeparateBundle(b) -> (height: Float)`: the output items it declares, Params
    outputs: list | None = None
    single_output: bool = False  # `-> Float` rather than `-> (name: Float)`
    # `attribute_or<Vector>(…)`: the types a template is called with, as written; None when inferred
    type_args: list | None = None
    # `Math[ADD](a, b)`: the settings written in brackets, in source order
    settings: list = field(default_factory=list)  # of Setting


@dataclass
class Member:
    """`target.socket`: picks an output of a node."""
    target: object
    socket: str
    line: int
    col: int


@dataclass
class Pipe:
    """`left |> call` means `call` with `left` as its first positional argument."""
    left: object
    call: object  # a Call, or a Member of a Call
    line: int
    col: int


@dataclass
class BinOp:
    op: str
    left: object
    right: object
    line: int
    col: int


@dataclass
class Neg:
    value: object
    line: int
    col: int


@dataclass
class Not:
    value: object
    line: int
    col: int


@dataclass
class Cond:
    """`cond ? then : orelse`: one value or the other. `line` and `col` are those of the `?`."""
    cond: object
    then: object
    orelse: object
    line: int
    col: int


@dataclass
class With:
    """`p with (lives: 2)`: a copy of a value with fields changed; on a table, its columns written.

    It chains with `|>`, left to right. `line` and `col` are those of `with`. What it builds is the host's."""
    target: object
    fields: list  # of Arg, all named
    line: int
    col: int


@dataclass
class MatchCase:
    """`Walk: 4.0`, `Spawn(object, at): at.x` or `_: 0.0` in a `match`: a case, the fields it binds, its value."""
    name: str  # `_` for the other cases
    bindings: list | None  # the fields it binds, by name; None when it writes no parentheses
    value: object
    line: int
    col: int


@dataclass
class Match:
    """`match mode { Walk: 4.0, _: 0.0 }`: a value chosen by the case of the subject.

    Which cases there are, and whether every one is handled, the host says."""
    subject: object
    cases: list  # of MatchCase
    line: int
    col: int
    end: int = 0  # line of the closing brace


# The words of a node's look after `@`, in the order they are printed
LOOK_FLAGS = ("hide", "mute")


@dataclass
class Look:
    """`@ "Label" #color hide mute` after a statement: how the node it makes is shown in the editor."""
    flags: list  # of words: hide, mute
    line: int
    col: int
    label: str | None = None
    color: object = None  # the color's text with its `#`, or None; an (r, g, b) when read from a tree


@dataclass
class Color:
    """`#teal`, `#e07030`: a color as the value of an annotation's entry, its text with its `#`."""
    text: str
    line: int
    col: int


@dataclass
class Annotation:
    """`@name key: value, flag` or `@name(…)` after a statement or a frame's `}`, of a name the core
    does not know (it knows `look` and `frame`): kept as written, for the host to read or refuse."""
    name: str
    entries: list  # of Setting, each named; a flag's value is None
    line: int
    col: int


@dataclass
class Assign:
    name: str
    value: object
    line: int
    col: int
    look: Look | None = None
    annotations: list = field(default_factory=list)  # of Annotation, a host's


@dataclass
class Record:
    """`return (mesh: a, area: b)` for a graph with several outputs."""
    fields: list  # of Arg, all named
    line: int
    col: int


@dataclass
class Return:
    value: object
    line: int
    col: int
    look: Look | None = None  # of the group output, or of what the body it ends makes
    annotations: list = field(default_factory=list)  # of Annotation, a host's


@dataclass
class Frame:
    """`"Title" #color { … }`: a frame around the nodes its statements make. Not a scope."""
    label: str | None
    color: object  # the color's text with its `#`, or None; an (r, g, b) when read from a tree
    body: list
    line: int
    col: int
    end: int = 0  # line of the closing brace
    # `"Title" .. { … }`: more of the last frame of that title in the same block, not a new one
    continued: bool = False
    annotations: list = field(default_factory=list)  # of Annotation after its `}`, a host's


@dataclass
class BodyCall:
    """`name[settings](arguments) -> { … return … }`: a call that takes a body, its settings optional.

    Written only as the value of an assignment. The name may be qualified, as any call's.
    Which names take a body, what their arguments are, what the body sees beside the names
    outside and what it returns, the host says.
    """
    name: str
    args: list  # of Arg
    body: list
    line: int
    col: int
    end: int = 0  # line of the closing brace
    settings: list = field(default_factory=list)  # of Setting: `name[SETTING](…) -> {`


@dataclass
class NamelessGraph:
    """`graph(x: Float, …) -> Float { … return … }`: a graph with no name, a value.

    Written only as the value of an assignment. It writes no kind: it has the kind of the
    graph that holds it. In the body the inputs are names, and the names outside are seen
    too: their values are captured.
    """
    params: list   # of Param
    outputs: list  # of Param
    single_output: bool
    body: list
    line: int
    col: int
    end: int = 0  # line of the closing brace


# What holds a body of statements, written as the value of an assignment
BODIES = (BodyCall, NamelessGraph)


@dataclass
class Param:
    """`name: Type = default in lo..hi`; the default and the range are optional."""
    name: str
    type: str
    line: int
    col: int
    default: object = None  # a literal, or a call such as Position() for an implicit input
    range: tuple | None = None  # (lo, hi) literals, None for an open side
    # `x: Float(subtype: FACTOR, description: "…")`: other interface settings, by the name the destination gives them
    options: list = field(default_factory=list)  # of Arg, all named
    # `"Seed" as guide_seed: Int`: the name the text gives it, when two sockets share a name
    alias: str | None = None

    @property
    def key(self):
        """How the body and the callers name it."""
        return self.alias or key(self.name)


@dataclass
class Panel:
    """`"Title"(default_closed: true) { a: Float, … }` in a parameter or output list: an interface panel.

    Its items are Params, then nested Panels. A panel holding inputs and outputs is
    written in both lists, its settings in the first.
    """
    name: str
    items: list
    line: int
    col: int
    options: list = field(default_factory=list)  # of Arg, all named: description, default_closed
    end: int = 0  # line of the closing brace


def first_line(e):
    """The line an expression starts on: its own is that of its operator, `a + b` that of the `+`."""
    while True:
        if isinstance(e, (Pipe, BinOp)):
            e = e.left
        elif isinstance(e, (Member, With)):
            e = e.target
        elif isinstance(e, Cond):
            # The condition first in .bn, the value in .bny
            return min(first_line(e.cond), first_line(e.then))
        else:
            return e.line


def flatten(items):
    """The Params of a parameter list, panels opened, in order."""
    out = []
    for i in items:
        out += flatten(i.items) if isinstance(i, Panel) else [i]
    return out


@dataclass
class TypeParam:
    """`T: Float | Vector | Color`: a template's type parameter and the types it is built for."""
    name: str
    types: list  # of str, as written
    line: int
    col: int


@dataclass
class Graph:
    kind: str
    name: str
    params: list   # every input, panels opened: see `inputs` for the list as written
    outputs: list
    single_output: bool  # `-> Float` rather than `-> (name: Float)`
    body: list
    line: int
    col: int
    end: int = 0  # line of the closing brace
    description: str | None = None  # a string first in the body: the group's tooltip
    description_line: int = 0
    # `kind(is_tool: true) graph …`: the tree's own settings, by the name the destination gives them
    settings: list = field(default_factory=list)  # of Arg, all named
    # The lists as written, with their Panels; None when they have none
    param_tree: list | None = None
    output_tree: list | None = None
    # `graph attribute_or<T: Float | Vector>(…)`: a template, built once for each type it is called with
    type_params: list = field(default_factory=list)  # of TypeParam

    def tree(self, side):
        """The inputs ("INPUT") or outputs as written: Params and Panels."""
        if side == "INPUT":
            return self.param_tree if self.param_tree is not None else self.params
        return self.output_tree if self.output_tree is not None else self.outputs


@dataclass
class RecordType:
    """`record Player(position: Vector, lives: Int = 3)`: a type with named fields, beside the graphs.

    Its fields are written as a graph's inputs are. `Player(position: p)` builds one, `p.lives` reads
    a field, `p with (lives: 2)` copies it with a change: what each builds is the host's."""
    name: str
    fields: list  # of Param
    line: int
    col: int
    end: int = 0  # line of the closing parenthesis


@dataclass
class EnumCase:
    """`Idle`, or `Spawn(object: String, at: Vector)`: a case of an enum and its fields, if any."""
    name: str
    fields: list | None  # of Param; None for a case with no fields
    line: int
    col: int


@dataclass
class EnumType:
    """`enum Mode(Idle, Walk)`, `enum Command(Spawn(at: Vector), Quit)`: a type of named cases.

    `Mode.Walk` is a case, `Command::Spawn(at: p)` builds one with its fields, `match` chooses by
    case: what each builds is the host's."""
    name: str
    cases: list  # of EnumCase
    line: int
    col: int
    end: int = 0  # line of the closing parenthesis


# The types a file declares beside its graphs
TYPES = (RecordType, EnumType)


@dataclass
class Use:
    """`use math as m (fbm, bump) from "//lib/math.bn"`: alias, list and source are optional.

    With no source, the host finds the module: in an add-on, the text `math.bn` of the open file,
    else `math.bn` next to the imported file or in the module folder of the preferences.
    """
    name: str
    names: list | None  # graph keys; None imports every graph of the module
    source: str | None
    line: int
    col: int
    alias: str | None = None


@dataclass
class File:
    graphs: list = field(default_factory=list)
    uses: list = field(default_factory=list)
    # `record` and `enum` declarations, in source order
    types: list = field(default_factory=list)

    def declarations(self):
        """Its graphs and its types in source order; a type first, of two built on one line."""
        return sorted(self.types + self.graphs, key=lambda d: d.line)
