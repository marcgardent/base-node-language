# Base Node (`.bn`) Language Reference

Language Edition 2026 · Specification Version 1.4.0 (the LTS).  
See [Versioning Specification](versioning.md) for stability policies and release lifecycles.

This reference is the language: how a text is read, printed and formatted. It names no destination.
What a kind of tree, a type, a node, a setting, a formula or a call with a body means is the host's:
a host library gives a text its meaning for one destination, and holds it to its own rules. The
examples call nodes by name; to the language they are names.

## 1. File Structure

A `.bn` file is UTF-8 text containing:

1. Optional `use` imports at the top of the file:
   - `use curves2d` imports the module into the `curves2d::` namespace.
   - `use curves2d as c2` imports with an alias namespace (`c2::ring_2d(...)`).
   - `use curves2d (ring_2d)` imports selected symbols into local scope (`ring_2d(...)`).
   - `use math from "lib/math.bn"` imports from a file, by a path the host resolves. A source is a file, never a URL: reading a `.bn` makes no network request.
   - Without `from`, the host finds the module, in an order of its own.
2. One or more `graph`, `record` and `enum` declarations, in any order ([3](#3-graph-declaration), [3.5](#35-records-and-enums)). A file of records and enums alone is a module of types.

`//` starts a line comment. Whitespace and newlines are not significant outside literals; a statement ends when the next token cannot continue the current expression.

```bn
use curves2d as c2
use math (bump)

geometry graph relief(curve: Geometry, height: Float = 0.4) -> Geometry {
  "Lifts the middle of a curve, then draws its contour"
  h = bump(length(Position()) / 3.0, 0.5, 0.2) * height
  return curve
    |> SetPosition(offset: CombineXYZ(z: h))
    |> c2::"parallel contour 2d"(offset: 0.05)
}
```

### 1.1 File Head

The comment lines before the first `use` or graph may hold directives, `// @name value`, one per line. They are comments: every reader keeps them as written, and a directive a tool does not know is left for others. The core reads and checks those of the table (`base_node.header(source)` in Python, `base_node::header` in Rust). A host reads its own from the same head (`read_head`, in both), each written once and with a value, and says what they mean.

```bn
// @module waves
// @edition 2026
// @title Ripples and waves
// @author Base Node
// @license MIT
```

| Directive | Value |
|---|---|
| `@module` | The module's name, an identifier: its file is `<name>.bn`, found by `use <name>` |
| `@version` | The version of the file, as its author numbers it |
| `@edition` | The edition of the language the file is written in ([versioning, 2](versioning.md#2-tier-1-language-edition-edition)) |
| `@target` | The targets the file promises to fit, separated by commas; optional. A target is written `name`, `name@version`, or either with words after it, spaces apart: which targets there are, and what a version and a word mean, are the host's |
| `@written` | The tool that wrote the text, and its version: `host@version`, an identifier, `@`, and a version without spaces (`blender@4.5`); optional. What the version means is the host's (below) |
| `@title`, `@author`, `@license` | Free text (an SPDX identifier for the license), shown to whoever opens the file |

A value written in quotes is a string ([2](#2-identifiers-and-keywords)), its escapes read as in any string, wherever a directive is read: a name, a title, a target. Free text that is not one string (`"a" and "b"`) is read as written.

A text says where it promises to build with `@target`, and what wrote it with `@written`: a tool that writes texts (a host's Tree → Text) writes it, its own name and version. A host whose defaults change between versions gives a value the text leaves out the default of the version that wrote it, as a file saved by an older version of a tool keeps its meaning in a newer one; a text without `@written` means what the host that reads it says. The core reads the tool and the version (`Header.written`, a `Written` with `host` and `version`, in both); which versions there are, and how one is numbered, are the host's, and its errors.

A directive written twice or without a value, a `@module` that is not an identifier, a `@written` that is not `host@version`, and a target the host refuses, with its reason, are errors at their line and column. So is an `@edition` the reader does not know (`@edition '2028': not an edition this reader knows (2026)`): the parser and the formatter refuse the text too, a later edition being another language to them.

## 2. Identifiers and Keywords

- **Identifier**: `_` or a letter, then letters, digits and `_` (`height`, `frequency_2`, `p`, `ρ_θ_φ`, `Größe`): an identifier as Unicode defines it (UAX #31: `_` or a character of XID_Start, then characters of XID_Continue), of Unicode 16.0, but for `·` (U+00B7), the dot product (`a·b` is `a ⋅ b`). The digits of a number are ASCII's: `²` and `٣` are neither a number nor a name (`unexpected character '²'`). Every reader and printer holds this rule in one table (`python/base_node/identifiers.py`, `rust/src/identifiers.rs`): a name is printed bare only when it is an identifier and no reserved word, so that it reads back as that name; any other is quoted where the grammar takes a quoted name (a graph, an input, an output, a panel, an input given by name, an output picked with `.`, a graph after `::`), else written by its key (a binding, an `as` key, a name a `use` imports).
- **Quoted name**: `"Point Count"`. Referenced in expressions by its `snake_case` key (`point_count`), or given an explicit key via `as`: `"Scale" as random_scale: Float`. The key of a name that is not a bare identifier is the name lowercased, each run of characters an identifier does not hold made one `_` and those at its ends dropped, a `_` before it when it does not start as an identifier and after it when it is a reserved word: `"x²"` is `x`, `"2D"` is `_2d`, `"Rotation °"` is `rotation`, `"not"` is `not_`. A key is always a bare identifier, its own key. A graph of a module is called by its name quoted after the module when that name is not identifiers joined by `::`: `c2::"parallel contour 2d"(…)`; `m::"a::b"` is the name `m::a::b`, written so.
- **String**: `"…"` on one line, its characters as written but for `\`, which starts an escape: `\"`, `\\`, `\n` (a line feed), `\t`, `\r`, and `\u{…}`, any character by its code in 1 to 6 hex digits (`\u{1F600}`), a Unicode scalar value (at most `10ffff`, no surrogate). Another escape is an error at its `\` (`unknown escape '\q': a string's escapes are \", \\, \n, \t, \r and \u{…}, a character's code in 1 to 6 hex digits`), and so is a line break inside a string (`unclosed string`), written `\n`. A quoted name, a description, a frame's title, a look's label and the file of a `use` are strings. The printer writes `\"`, `\\`, `\n`, `\t`, `\r`, every other control character (U+0000 to U+001F, U+007F) as `\u{…}` in lowercase hex without leading zeros (`\u{1b}`), and any other character as itself: any string reads back as it was.
- **Reserved words**: `graph`, `return`, `true`, `false`, `and`, `or`, `xor`, `not`, `dot`, `cross`, `inf`, `nan`. `inf` and `nan` are floats, infinity and not a number, written so wherever a number is ([5](#5-expressions)): `-inf` is the negation of `inf` as `-1.0` is of `1.0`, a NaN of any sign is written `nan`, and `inf_x`, `Inf` are names. A reserved word names nothing: `inf = 1.0`, an input, an item or a type parameter of that name is refused at the word (`'inf' is a reserved word: choose another name`). A socket a host names like a reserved word takes a trailing `_` as its key (`not_`, `inf_`), and a label or a name that is one is written quoted (`."inf"`).
- **Contextual keywords**: `use`, `from`, `_`; `record` and `enum` at the start of a declaration, before its name ([3.5](#35-records-and-enums)); `with` after a value, before `(`, and `match` before a subject and `{` ([5.2](#52-with-and-match)). Anywhere else each is a name: `record graph g(with: Float)` is a graph of kind `record` with an input `with`, `match(m)` a call. The calls that take a body are no words of the language: `repeat`, `simulate` and `foreach` are names a host gives to such calls ([6](#6-calls-with-a-body-and-nameless-graphs)), and may name a state, a local or a graph. The parser knows the names each of them gives its body, which hold a value there: `iteration` in a `repeat`, `delta_time` in a `simulate`, `index` and `element` in a `foreach`, whatever the host's version and the call's settings ([3.4](#34-templates)).
- **Enum values**: an identifier in a call's settings is an enum value, or a template's type: `Math[POWER]`, `StoreNamedAttribute[domain: FACE]` ([5](#5-expressions)). A value that is no bare identifier, `_`, or a name that holds a value there is written as a string: `NoiseTexture[noise_dimensions: "3D"]`, `AlignEulerToVector["X"](…)` in a graph with an input `X`; so is a value named like a reserved word (`"inf"`).

## 3. Graph Declaration

```bn
[kind][(options)] graph name(inputs...) -> outputs {
  body...
}
```

A graph with a name is declared at the top of a file. Inside a body, `graph(inputs...) -> outputs { body... }`, with no name and no kind, is a value: a nameless graph ([6](#6-calls-with-a-body-and-nameless-graphs)).

- **Kind**: an identifier, the kind of tree: `geometry graph`, `shader graph`. The parser takes any word there; which kinds there are is the host's.
- **Options**: named values in parentheses after the kind, the settings of the graph, which the host defines: `geometry(is_tool: true, is_mode_edit: true) graph ...`.
- **Outputs**: Single type `-> Geometry` or named tuple `-> (Mesh: Geometry, Centers: Geometry)`.
- **Options of an input or an output**: named values in parentheses after its type, which the host defines: `distance: Float(subtype: DISTANCE)`, `-> (UV: Vector(dimensions: 2))`.
- **Docstring**: An optional string literal as the first statement of the body.

### 3.1 Types

A type is an identifier: `Float`, `Vector`, `Geometry`. Which types there are, their defaults, and which literals each takes, are the host's. A type parameter of a template ([3.4](#34-templates)) stands for a type.

### 3.2 Parameters

```bn
name as key: Type(subtype: DISTANCE) = default_value in min..max
```

- `= default_value`: a literal, or an expression the host takes as a default (an implicit input: `Position()`).
- `in min..max`: Numeric bounds (`in 0.0..1.0`, `in 0.0..`, `in ..1.0`); either side may be left open, not both (`empty range: specify at least min or max`).

### 3.3 Interface Panels

Parameters and outputs can be grouped into nested panels:

```bn
geometry graph scatter(
    geometry: Geometry,
    "Size"(description: "Scale controls") {
      scale: Float = 1.0,
      "Random"(default_closed: true) {
        enable: Bool(is_panel_toggle: true),
        scale as random_scale: Float = 0.2 in 0.0..1.0
      }
    }
) -> Geometry { ... }
```

### 3.4 Templates

*Since the specification version 0.12.0. The Python and Rust parsers read and print it; what a
template builds, and the type a call takes when it writes none, are the host's.*

A **template** is a graph generic over the type of a value, written once: a host builds it for each
type it is called with.

```bn
geometry graph attribute_or<T: Float | Int | Bool | Vector | Color | Rotation | Matrix>(
    name: String,
    fallback: T
) -> (value: T) {
  a = NamedAttribute[T](name: name)
  return (value: Switch[T](switch: a.exists, false_: fallback, true_: a.attribute))
}

geometry graph tint(geometry: Geometry, color: Color) -> Geometry {
  c = attribute_or("Col", color)
  return geometry |> StoreNamedAttribute[FLOAT_COLOR](name: "tint", value: c)
}
```

- **Type parameters**: `<T: Float | Vector | Color>` after the graph's name, one or more, separated by
  commas (`<T: Float | Vector, U: Float | Int>`). The constraint is required: it lists every type the
  template is built for (`<T>` is refused: `a type parameter lists its types: <T: Float | Vector>`).
- **In the body**, `T` stands for the type wherever a type goes: an input's or an output's type
  (`fallback: T`, `-> (value: T)`), an item's type (`repeat(n, v: T = fallback)`), and a value in a
  call's settings, by position or by name (`NamedAttribute[T](name: n)`, `Mix[data_type: T](…)`),
  which the host reads as that type.
- **The types of a call** follow its name, in chevrons, before its settings and its arguments:
  `attribute_or<Vector>("rest", p)`, `blend<Float, Color>(…)`, `index_mix<T>(value, i)` in a template.
  A name that holds a value where it is written takes no types: an input of the graph, a name an
  earlier statement bound (in a frame too), an item of the body it is in, a name a call gives its body
  (`iteration`, `delta_time`, `index`, `element`: [2](#2-identifiers-and-keywords)), an input of the
  graph with no name it is in. There `<` compares: `max(a < b, c > (d))` is two comparisons when `a` is
  one of them.

**Edition and versions.** The syntax is added to Edition 2026: every text valid before reads as before,
as a `<` after a graph's name was a syntax error, and `f<Vector>(x)` two comparisons in a row, which the
grammar refuses. Before LTS this is a minor version of the specification (0.11.0 → 0.12.0) and of the
Python and Rust packages with it ([versioning, 3](versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts)).
A text using templates is not read by a toolchain before 0.12.0: it is refused there at the `<`.

### 3.5 Records and Enums

*Since the specification version 1.2.0. The Python and Rust parsers read and print them; what a
record, an enum and their values build, and which types their fields may have, are the host's.*

A **record** is a type with named fields; an **enum**, a type of named cases, each with fields of
its own or none. Both are declared at the top of a file, beside the graphs, and are types wherever a
type is written ([3.1](#31-types)).

```bn
record Player(position: Vector, lives: Int = 3, cooldown: Float = 0.0 in 0.0..)
enum Mode(Idle, Walk, Dash, Dead)
enum Command(Spawn(object: String, at: Vector), Sound(name: String), Quit)

logic graph hurt(player: Player, mode: Mode) -> Player {
  lives = mode == Mode.Dead ? 0 : player.lives - 1
  return player with (lives: lives)
}
```

- **A record's fields** are written as a graph's inputs are ([3.2](#32-parameters)): a name, a type,
  its options, a default and a range, but no panel and no `as` key. A record has one field at least
  (`a record has fields: record Player(value: Float)`).
- **An enum's cases** are names, separated by commas; a case with fields writes them in
  parentheses, as a record's (`Spawn(object: String, at: Vector)`), and a case with none writes no
  parentheses (`a case with no fields writes no parentheses: Quit`). An enum has one case at least.
- **Values** need no syntax of their own: `Player(position: p)` builds a record (a call), `p.lives`
  reads a field (an output access), `Mode.Dead` is a case (an output access) and
  `Command::Spawn(object: "Bullet", at: p)` a case with its fields (a qualified call). `with` copies a
  value with fields changed and `match` chooses by case ([5.2](#52-with-and-match)).
- **A table of entities** is a type with a record as its option: `enemies: Geometry(record: Enemy)`
  (an option, [3](#3-graph-declaration)), its columns read as fields, `enemies.hp`, and written with
  `with`. What it builds is the host's.
- **Order**: the declarations of a file, graphs, records and enums, keep the order they are written
  in; a record or an enum may name a type declared after it.

**Edition and versions.** The syntax is added to Edition 2026: every text valid before reads as before,
as `record Player(` and `enum Mode(` at the top of a file were syntax errors, and so were `with (` after
a value and `match m {`. It is a minor version of the specification (1.1 → 1.2) and of the Python and
Rust packages with it ([versioning, 3](versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts)). A
text using them is refused by a toolchain before 1.2.0.

## 4. Statements

| Syntax | Meaning |
|---|---|
| `x = expr` | Bind expression output |
| `size = 10` | Named constant: a literal bound to a name, which the host makes a value of its own; a tuple too. A setting takes no name: no wire feeds it, so its value is written in its brackets |
| `return expr` | Single output return |
| `return (A: e1, B: e2)` | Multi-output return |
| no `return` | A graph may leave its return out: its outputs, if it has any, give nothing |
| `x = f() @frame title: "Title", color: teal` | A frame around one statement, with no braces ([4.1](#41-annotations-)); a color is a frame's or a look's, never a value, which is a tuple |
| `{ ... } @frame title: "Title", color: teal` | A frame around several statements, its look after its block |
| `{ ... } @frame title: "Title", continues` | Continuation of a previously opened frame |
| `{} @frame title: "Note", color: teal` | Standalone frame note |
| `"Title" #color { ... }`, `"Title" .. { ... }`, `"Note" #color {}` | The forms before 1.4.0 of the same frames (`#e73` or named color `#teal`): read as ever, no longer printed |

A field of the return may be a literal: the value of that output when nothing feeds it (`return (color: (0.0, 0.0, 0.0, 0.0))`).

### 4.1 Annotations (`@`)

*Named annotations since the specification version 1.3.0 ([study](../docs/studies/frame-annotations.md),
variant E): the Python and Rust parsers read them beside the forms before. Since 1.4.0 the printer
and the formatter write them: they are the canonical form, and the forms before are read only.*

What follows a statement, or the `}` of a frame, after `@`, says how what it makes is shown: the
look of its node, the frame around it, or what a host reads.

```bn
p = Position() @look hide
h = sin(p.x) @look label: "Height", color: #e07030
a = b * 2.0 @look hide @frame title: "Scale", color: teal
{
  v = velocity.attribute + Normal
  out = v - push
} @frame(title: "New Velocity", color: tomato)
r = Bake(g) @bake cache: true, fast
```

```
annotation := '@' IDENT ( '(' entries? ')' | entries? )      without ( : on the line of the @
entries    := entry (',' entry)* ','?
entry      := IDENT ':' value | IDENT                         value: a setting's value (5), or a #color
```

- **An annotation** is a name, then its entries, by name. In parentheses they may spread over lines
  as a call's arguments do; without, they are on the line of the `@`, and the list ends at the end
  of that line (`an entry after ',', on the line of its @: or the entries in parentheses, @name(…)`).
  A `(` on the line of the `@` opens the parentheses. Annotations follow each other with nothing
  between them, each `@` ending the list before it: commas separate the entries of one annotation,
  never two annotations. An entry is given once (`'a' given twice`).
- **An entry** is `name: value`, the value as a setting holds it ([5](#5-expressions)): a literal,
  a name, a tuple, a call of them, or a color, `#teal`, `#e07030`. It holds no wire: a name there is a
  word, even one that holds a value. A name alone is a flag: `hide` is `hide: true`.
- **`@look`**, the look of the node a statement makes, takes `label` (a string), `color`, and the
  flags `hide` (collapsed) and `mute` (bypassed); another entry, or none, is refused (`@look takes
  label, color, hide and mute: 'x'`, `@look with nothing: …`). A color is a CSS name, bare and case
  ignored (`color: teal`), or a code with its `#` (`color: #e07030`); a bare name that is no CSS name is
  refused, a code with no `#` too (`'e07030' is no color: a CSS name, such as teal, or #e07030`).
- **`@frame`** puts a frame around what precedes it: the statement it ends, or the block `{ … }` it
  follows. It takes `title` (a string), `color` and the flag `continues`, more of the last frame of
  that title in the same block (`"Title" .. {`); a continued frame keeps its color. Several statements
  in one frame take a block; frames nest as blocks do.
- **Any other name** is a host's: the core keeps it in the tree as written, its entries in order
  (`annotations` of the statement or of the frame, each an `Annotation` with its `entries`), and
  prints it back. What it means, and whether it is allowed there, the host says.
- **Where.** After an assignment or a `return`, every annotation. After a call with a body or a graph
  with no name, no look, which is on the `return` of its body (`a call with a body shows its look on
  the return of its body`): `@frame` and a host's are kept. After a frame's `}`, `@frame` and a host's,
  no look (`a frame's look is @frame: …`). After a `match`, `@` is the look of the statement, as
  any `@`.
- **The forms before** are read as ever: `@ "Label" #color hide mute`, the short spelling of `@look`
  (a word right after `@` that is `hide` or `mute` is its flag, any other names an annotation), and a
  frame's head before its block. A look or a frame is written once, in one of them (`a look is
  written once: @ … or @look …`, `a frame's title and color are written once: before its '{' or in
  @frame after its '}'`, `@frame is written once`).
- **A description, then a frame.** A string first in a graph's body, then a block that `@frame`
  follows, is the description and a frame: `"Doubles x"` then `{ … } @frame title: "Scale"`. A
  string followed by `{` is otherwise a frame's title, as before.
- **Printing.** Since 1.4.0 a look prints as `@look`, its entries in the order `label`, `color`,
  `hide`, `mute`: `@ "Height" #e07030` prints `@look label: "Height", color: #e07030`. A color in an
  entry is a CSS name, bare (`teal`), or a code with its `#`. After a statement, its look comes
  first, then the frame around it, then a host's annotations, in their order.
- **Frames print with `@frame`.** A frame around one statement prints as that statement and
  `@frame`, no braces: `"Scale" #teal { y = x }` prints `y = x @frame title: "Scale", color: teal`.
  A frame keeps its braces, `{ … } @frame …` after its `}`, when it holds several statements, none,
  or a frame; when it has a host's annotation of its own, which after the statement would be the
  statement's; and, in the formatter, when a comment is inside it, which would else leave it. Its
  entries are `title`, then `color`, or `continues` for more of a frame. A frame with nothing to
  say takes no `@frame` after its block, but around one statement (`y = x @frame`) and first after a
  description, where a bare `{` would read as a frame titled by it.
- **Width.** Annotations go at the end of the statement's last line, or after the `}`, one after
  the other, while that line fits in the width ([5.1](#51-canonical-layout)): the statement spreads
  first, as it does for any tail. An annotation that still does not fit takes parentheses, `@frame(`
  at the end of the line, each entry on a line of its own one indent further in than the statement,
  a comma after each but the last, and `)` after the last; what follows goes on after it. The
  parentheses are written nowhere else.

**Edition and versions.** The syntax is added to Edition 2026: every text valid before reads as
before, as `@` followed by a word other than `hide` or `mute`, and an `@` after a frame's `}`, were
errors. It is a minor version of the specification and of the Python and Rust packages with it. A
text using them is refused by a toolchain before 1.3.0. Printing them is another minor version,
1.4.0: every text reads to the tree it read to, and a text formatted by 1.4.0 is refused by a
toolchain before 1.3.0.

## 5. Expressions

A call writes up to three lists after its name, each in its own delimiters: `<>` the types of a
template ([3.4](#34-templates)), `[]` the node's settings, what no wire can feed, and `()` what a
wire can feed.

```
call      := name type_args? settings? '(' args ')' ('->' outputs)?
body_call := name settings? '(' args ')' '->' block          (6)
name      := IDENT ('::' (IDENT | STRING))*
settings  := '[' setting (',' setting)* ','? ']'
setting   := IDENT ':' value | value                          positional ones first
value     := NUMBER | '-' NUMBER | STRING | 'true' | 'false'
           | IDENT                                            an enum value, a template's type, `_`
           | '(' ')' | '(' value ',' ')'                      a tuple of none, of one: (LEFT,)
           | '(' value (',' value)+ ','? ')'                  a tuple
           | '(' value ')'                                    the value alone
           | IDENT '(' (value | IDENT ':' value) (',' …)* ')'  a call of values: Ramp(…), Curve(…)
NUMBER    := digits ('.' digits)? (('e' | 'E') ('+' | '-')? digits)? | 'inf' | 'nan'
```

```bn
x = Math[WRAP](Value: angle, Value_001: 3.141593, Value_002: -3.141593)
y = Math[ADD, use_clamp: true](Value: a, Value_001: b)
o = Object[object: "Thing"]()
c = ColorRamp[color_ramp: Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))](factor: f)
r = foreach[FACE](geometry, selection: s, item: f) -> { … }
g |> StoreNamedAttribute[INT, CURVE](name: "i", value: Index())
a = NamedAttribute[T](name: name)        // T, a template's type, as a setting's value
```

- A `[` right after a call's name, or after its types, always opens its settings; brackets
  anywhere else are an error (`expression expected, found '['`). The parentheses follow the
  settings, empty when the node takes no input: `Object[object: "Thing"]()`. Empty brackets are
  refused: a call with no settings writes none.
- A setting holds no wire: a name in brackets is an enum value or a template's type parameter,
  never a name that holds a value. A graph's input, a name a statement before bound or an item of
  the body around, as a setting, in a tuple or in a call there, is refused where it is written:
  `'a' holds a value, and no wire feeds a setting: give it in the parentheses`. Nor does a setting
  take an operator: `Math[1.0 + 2.0]` is refused at the `+`.
- The language does not know which names are settings: the brackets keep them apart in the syntax
  tree (the call's `settings`, in source order, each with its key or none), and the host says what
  each node has.
- **Call**: `Name[SETTING, setting: value](geometry, socket: value)`. What a name calls, a node, a graph of the text or of a module, a function, is the host's.
- **Settings**: what no wire can feed, in the brackets: an enum value, a boolean, a number, a string, a tuple of them (`mode: (LEFT, RIGHT)`, `(LEFT,)` for one, `()` for none), a call of values (`Ramp(…)`, `Curve(…)`). The settings by position go first (`positional setting after named setting`).
- **Inputs**: in parentheses, by position or by name (`socket: value`, the key of the socket), those by position first (`positional argument after named argument`). Which values go by position in the canonical form is the host's.
- **Output access**: `node.output_name`, and `v.x`, `v.y`, `v.z` as any name after the dot.
- **Pipe**: `a |> f(b)` is `f(a, b)`: `a` is the value that goes first unnamed. The value passed on may be one output of a call of several: `mesh |> SeparateGeometry(selection: s).selection |> SetPosition(…)` is `SetPosition(SeparateGeometry(mesh, selection: s).selection)`. Its canonical layout is in [5.1](#51-canonical-layout)
- **Operators**: `+`, `-`, `*`, `/`, the comparisons `<`, `<=`, `>`, `>=`, `==`, `!=`, the logical `and`, `or`, `xor`, `not`, and the products of two vectors, `u ⋅ v` (`u dot v`, `u·v`) and `u × v` (`u cross v`). Loosest first: `? :`, `|>` and `with` ([5.2](#52-with-and-match)), `or xor`, `and`, `not`, comparisons, `+ -`, `* / ⋅ ×`, unary `-`, then `.socket`. What each builds is the host's.
- **Ternary**: `cond ? a : b` is `a` where the condition holds, `b` elsewhere. It binds loosest, looser than `|>`: its branches are whole expressions (`big ? mesh |> SubdivideMesh() : mesh`), the last one may be a ternary again (`a > b ? 1.0 : a < 0.0 ? 2.0 : 3.0` reads `a > b ? 1.0 : (a < 0.0 ? 2.0 : 3.0)`), and it takes parentheses as a condition, as the first branch, as an operand (`(on ? a : b) * 2.0`) and before a pipe (`(on ? fine : coarse) |> SetShadeSmooth()`). What it builds is the host's.
- **Functions**: a call of a name the host gives a meaning of its own, as `sin(x)`, `max(a, b)`, `smooth_min(d1, d2, 0.1)`, is written as any call.

### 5.1 Canonical Layout

The formatter and the printer print one layout, set by a width of 100 characters per line, indentation included (rustfmt's default):

- **What fits stays on its line.** A statement, an argument, a parameter is printed on one line when that line, with the commas, parentheses and annotations (`@look …`, `@frame …`) that end it, is at most 100 characters: `CombineXYZ(x: 1.0, y: 1.0, z: 1.0)` stays whole.
- **Else the outermost structure spreads**, one item per line, one indent (two spaces) further in than the line it starts on, and each of these lines follows the same rule in turn:
  - the arguments of a call, the closing parenthesis at the end of the last one; a call ending with a chosen output keeps it after that parenthesis (`F(` … `last: x).curve`), and declared outputs too long for that line go one per line after `) -> (`;
  - the items of a tuple, and the fields of `return (x: …, y: …)`;
  - the steps of a pipe inside an expression (an argument, an operand, the target of `.output`), each on a line of its own starting with `|>`; the parentheses its precedence asks for stay around it;
  - a chain of operators of one strength (`a + b - c`, `a * b / c`, `a and b`): the first operand stays on the line, each operator starts a line of its own with its operand (`+ b`);
  - a ternary: the condition stays on the line, `? a` and `: b` each start a line of their own; a branch too long for its line follows the same rule in turn, one indent further in;
  - the options of a parameter, of a panel or of a named argument (`description: …`).
  - the settings of a call (`Name[…]`) stay with its name while that first line fits, and its
    arguments spread. When they make that line too long, they spread first, one per line, the last
    one ending with `](`; the arguments follow on that line while they fit there, else they spread
    in turn, one per line at the same indent.
- **The first item stays apart.** When the head of a pipe or the first operand of a chain spreads too, its own lines go one indent further in than the `|>` and operators that follow it, so they never line up with them.
- **A pipe that is the whole value of a statement** (`x = …`, `return …`) always puts each step, the first one included, on a line of its own, short or not.
- **Annotations** that do not fit after the statement spread last: the statement first, then an
  annotation in parentheses, one entry per line ([4.1](#41-annotations-)).
- A line stays longer than 100 only where nothing is left to spread: a single string or name longer than the room it has.
- **Comments stay by their code** in the formatter. One on a line of its own stays above the code it
  was above, at its indent; before the bracket that closes a list or a block, at the indent of what
  the list or the block holds. One after code stays at the end of its line.
- **A list holding a comment does not fit on one line**, short or not: the parameters, the outputs or
  the options of a graph, the fields of a record, the cases of an enum, the arguments, the settings or
  the outputs of a call, the items of a tuple, the fields of `return (…)` or `with (…)`, the cases of a
  `match`, the names of a `use`, the entries of an annotation. It spreads, one item per line, and what
  is around it spreads as when it is too long. An empty list, `F()` or a panel's `{}`, keeps its
  brackets apart, around the comments, as an empty frame does. A closing bracket printed at the end of
  the last item (a call's) goes on a line of its own when a comment comes after that item, at the
  indent of the line that opens the list.
- What has no layout over several lines stays on its line, and a comment in it follows that line: the
  settings of a graph's kind, the types of a template, the fields a case binds, a parameter's default,
  the value of an annotation's entry. So does a comment among operators that fit on one line; in a
  list, it stays in the list.

```bn
  moved = SetPosition(
    points,
    // half a step up
    offset: CombineXYZ(z: 0.5)
    // selection: Hairs > 0.0
  )
  transform = Cube(size: CombineXYZ(x: 2.0))
    |> TransformGeometry(translation: CombineXYZ(), scale: CombineXYZ(x: 1.0, y: 1.0, z: 1.0))
  hair = Switch[GEOMETRY](
      switch: Hairs > 0.0,
      true_: (points |> SetMaterial(material: Hair)) + (lint |> SetMaterial(material: Lint)))
    + Switch[GEOMETRY](
      switch: Cobwebs > 0.0,
      true_: cobweb
        |> InstanceOnPoints(instance: strand, rotation: align, scale: CombineXYZ(x: s, y: s, z: s))
        |> RealizeInstances())
  return hair
    |> TransformGeometry(
      translation: CombineXYZ(x: 1.0, y: 1.0, z: 1.0),
      rotation: CombineXYZ(x: 1.0, y: 1.0, z: 1.0),
      scale: CombineXYZ(x: 1.0, y: 1.0, z: 1.0))
    |> SetShadeSmooth()
```

- **Records and enums** follow a graph's header: on one line while it fits, else one field or case
  per line, four spaces in, and `)` alone on the last line; a case with fields too long for its line
  has its fields one per line, four spaces further in. Two declarations of types that follow each
  other stay together, a blank line between them where the source had one; a graph has a blank line
  before and after it.
- **`with`** spreads as a call does: the value and `with (` stay on the line, each field on a line of
  its own, the `)` after the last one.
- **`match`** spreads with `match subject {` on the line, each case on a line of its own one indent
  further in, a comma after each but the last, and `}` alone on the last line, at the indent of the
  line the match starts on.

The layout depends on the syntax tree, and in the formatter on which of its lists hold a comment:
printing the parse of a printed text gives the same text, and so does formatting it.

### 5.2 `with` and `match`

*Since the specification version 1.2.0 ([3.5](#35-records-and-enums)).*

```
with_expr  := operand 'with' '(' IDENT ':' expr (',' IDENT ':' expr)* ','? ')'
match_expr := 'match' subject '{' case ':' expr (',' case ':' expr)* ','? '}'
subject    := IDENT (('.' | '::') (IDENT | STRING))*
case       := IDENT | IDENT '(' IDENT (',' IDENT)* ')' | '_'
```

```bn
next = player with (position: player.position + move * dt, lives: player.lives - 1)
speed = match mode { Walk: 4.0, Dash: 8.0, _: 0.0 }
x = match command { Spawn(object, at): at.x, Sound(name): 0.0, Quit: 1.0 }
```

- **`with`** copies a value with the fields it names changed, by name only (`a field of with is
  written name: value`, and none is refused: `with changes fields: p with (lives: 2)`). It is as
  strong as `|>`, and chains with it left to right: `p with (lives: 2) |> f()` pipes the copy,
  `g |> f() with (lives: 3)` changes what `f` gives. It is looser than every operator: as an operand
  it takes parentheses, `(p with (lives: 2)).lives`. On a record it makes a record; on a table, it
  writes its columns; what it builds is the host's.
- **`match`** is a value: the value of the case the subject is in. The subject is a name, or a name
  and its outputs (`match player.mode {`), written without parentheses, as `match(m) {}` is a call and
  a frame with no title; a subject that is anything else is bound to a name first. A case is a case's
  name, `_` for the cases left, or a case's name and the fields it binds, by name: in its value they
  hold a value (`Spawn(object, at): at.x`), so a `<` after them compares. A match has one case at
  least. Which cases a subject has, and whether a match handles every one of them or writes `_`, the
  host says.
- `with` and `match` are words only there: `with` stays a name where no `(` follows it after a value,
  and `match` where no subject and `{` follow it, or where the word after it goes on with a value
  named `match` (`match dot n`, a product; `in`, `as`, `with`).

## 6. Calls with a Body, and Nameless Graphs

Two forms hold a body of statements. Both are written only as the value of an assignment (`name = …`), and their body sees the names outside it.

```bn
name = call[settings...](arguments...) -> {
  body...
}

name = graph(inputs...) -> outputs {
  body...
}
```

- **A call with a body**: a call, its name qualified or not, its settings in brackets if any and its arguments as any call's, then `->` and the body in braces. The arrow makes the body: `x = f(a)` followed by `{ … }` on the next line is a call, then a frame with no title ([4](#4-statements)). Which names take a body, what their arguments are, what the body sees beside the names outside and what it returns, the host says, and it refuses a body given to any other name. The parser knows the names `repeat`, `simulate` and `foreach` give their body ([2](#2-identifiers-and-keywords)).
- **A nameless graph**: `graph` followed by `(`. It writes no tree kind: it has the kind of the graph that holds it. Its inputs and outputs are written as a graph's (`-> Float` or `-> (name: Type, …)`, quoted names, options), without panels or `as` keys. In the body the inputs are names; the names outside are seen too, and their values are captured. The value is called by the name it is assigned to, its inputs by name: `shape(t: 0.25)`.

Elsewhere than as the value of an assignment, both are errors: `a call with a body is the value of an assignment: r = repeat(…) -> { … }`, `a graph with no name is the value of an assignment: f = graph(x: Float) -> Float { … }`.

## 7. Limits

A `.bn` text may come from anyone. Reading one ends with a tree or an error, never a crash or a hang: every reader refuses, with an error at the place it happens, a text past one of these limits.

| Limit | Value | What counts |
|---|---|---|
| Source size | 4 MiB | The bytes of the text, in UTF-8 |
| Nesting | 32 | What is open at once: `(…)`, the arguments or options of a call, the entries of an annotation in parentheses, a `{…}` block (frame, panel, the body of a call or of a nameless graph, the cases of a `match`), each prefix `-` or `not`, and the branches of each `? :` (a chain `a ? x : b ? y : …` opens one per `?`) |
| Expression height | 256 | The nodes one inside another in an expression: a name or a literal is 1, and each operator, call, tuple, `.socket`, `with` or `match` is one more than the tallest of what it holds. A chain counts for its length: `a + b + c` is 3, and so is a pipe of two steps |
| Integer | 2⁶³ − 1 | The digits of an integer literal; a float literal written with digits must be finite (`1e999` is refused), infinity is written `inf` |

A host that reads the file a `use` names reads a regular file no larger than a source, inside the roots the modules resolve in (§1).

## 8. The `.bny` spelling

A `.bny` file is a Base Node text with Python's layout. It is not Python: it reads to the very syntax tree its `.bn` reads to, and prints back from it, comments and blank lines kept, so that `.bn → .bny → .bn` gives the same text, but for the comments that have no place in a `.bny` (below) ([proposal](../docs/proposals/bny.md)). Everything this reference says holds, but for these spellings:

| `.bn` | `.bny` |
|---|---|
| `{ … }` around a body | `:` at the end of the opening line, the body indented one level further |
| `{ … } @frame title: "Wet", color: teal`, a frame of several statements | `"Wet" teal:`, the frame's head before its block |
| `{} @frame title: "Note", color: tomato` | `"Note" tomato: pass` |
| `{ … }`, a frame with no title | `"":` |
| `\|>` | `>>` |
| `c ? a : b` | `a if c else b` |
| `true`, `false` | `True`, `False` |
| `// comment` | `# comment`; a directive of the head is `# @module …` |
| `"description"`, first statement | `"""description"""`, first line of the graph's body, on several lines when it holds line breaks |
| `#teal`, `#e07030`, `#e73` (frame, look) | `teal`, `0xe07030`, `0xe73` |

Kept as in `.bn`: `name: value`, `@` looks and annotations (`@look hide`, `@frame title: "A", color: teal` after a statement, a color by its code `0xe07030` there), `in 2..` bounds, `[…]` settings, `<T>` templates, panels and their braces in a signature, `use`, `graph`, `return`, `_`, `record` and `enum` declarations, `with (…)`, `match subject { … }` and its braces, and the precedence: `a < b >> f()` is `(a < b) >> f()`, and the printer writes these parentheses.

**Layout.** A graph, a frame, a call with a body and a nameless graph open a block with `:`; its body is the lines indented further, to the first line back at the opener's level or less. An empty block is `pass` on the opener's line, or alone in the body. Indentation is spaces (a tab is refused); a line indented to no open level is refused (`unindent does not match any outer level`). Inside `(…)`, `[…]` and `{…}`, line breaks and indentation mean nothing. Outside them, a line indented further than a statement that opened no block continues it when it starts with `>>`, an operator (`+ - * / ⋅ × < <= > >= == != and or xor dot cross`), `if`, `else` or `@`; any other is refused (`unexpected indent`).

**Annotations.** A word right after `@` that is a CSS name is the color of a look as before (`@ teal`); any other names an annotation, `hide` and `mute` aside. A `.bny` block has no `}`: an annotation after a frame or a call with a body has no `.bny` spelling, and printing it as `.bny` fails (`an annotation after a frame has no .bny spelling: @group`); a frame that keeps its braces in `.bn` keeps its head, `"Title" teal:`, and so does a frame around a call with a body; a frame around one other statement prints `@frame` after it, as in `.bn`. A docstring, a string alone on its line, is the description, a frame with no title after it too.

**Words.** `if`, `else`, `pass`, `True` and `False` are reserved in `.bny`, beside the words of §2; `true` and `false` stay reserved too. A `.bn` text that uses `if`, `else` or `pass` as a name has no `.bny` spelling, and printing it as `.bny` fails. `|>`, `?`, `//`, `true` and `false` are refused, each with the `.bny` spelling in its message.

**Docstring.** `"""…"""` may span lines; its lines after the first lose the indentation of the column where it starts, no more. It is the description's spelling only: anywhere else, or a plain string as the description, is refused.

**Canonical layout.** §5.1, with 4 spaces a level where `.bn` puts 2, `>> ` where it puts `|> `, and `if` / `else` lines where it puts `?` / `:` lines; 100 columns.

**Comments of a conditional.** `c ? a : b` and `a if c else b` write their first two parts in another order. Written from one to the other, each part takes its comments with it: those in it, those of its lists included, and the one after its code, at the end of its line.

```bn
  x = c  // the condition
    // between the first two parts
    ? F(
      // in F
      a)  // the value
    // above the last part
    : b
```

```bny
    x = F(
            # in F
            a)  # the value
        # between the first two parts
        if c  # the condition
        # above the last part
        else b
```

One place has no equivalent: a comment on a line of its own above the second part. That part comes first in the other syntax, after `x = `, where a line above it is above the whole statement. The comment stays between the first two parts, and so comes back to its place. A conditional that fits on one line in the syntax it is written to has no place for comments between its parts: they follow that line (§5.1), and do not come back. This happens from `.bny` to `.bn`, whose lines are shorter.

**Comments after a `}`.** A `.bny` closes a block by its indentation, so it has no line for the `}`, and no equivalent for the comment at the end of that line. The formatter writes such a comment on a line of its own right under the block, at the indent of the line that opened it, never at the end of the line before. It does not go back to the end of the `}`: in `.bn` it stays on its own line under the `}`. As any comment between two graphs or types, one after the `}` of a graph that another follows takes a blank line around it. A frame of one statement that held no other comment needs its block no more, and is written `… @frame …`. The `pass` of an empty block has a line, and keeps the comment of its `}`, both ways.

```bn
  r = repeat(n) -> {
    x = F()  // the last of the body
  }  // of the body
```

```bny
    r = repeat(n):
        x = F()  # the last of the body
    # of the body
```

## 9. Errors

An error is a `Diagnostic`: its place (file, line, column), a `message` for the reader of the text, and a `code` for a program, which tells what kind of error it is without reading the message.

| Code | The error |
|---|---|
| `syntax` | The text does not read: a character, a token or a layout the grammar does not take |
| `limit` | The text is past a limit of [7](#7-limits) |
| `@edition`, `@module`, `@target`… | A directive of the head is wrong: the code is the directive's name with its `@`, those a host reads with `read_head` included |
| `unwritable` | The text reads, and holds a name the `.bny` asked for cannot write ([8](#8-the-bny-spelling)). In Rust only: Python raises a `ValueError` there |

The codes are the same in Python and in Rust. They are stable, the messages are not: a message may be reworded in any version ([versioning, 3](versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts)).

A host gives its own errors its own codes, written `host.name`: `blender.missing-datablock`. No code of the core holds a dot. In Python `code` is empty when whoever made the `Diagnostic` gave none; the core always gives one.
