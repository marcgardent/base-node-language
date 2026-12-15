# Study: constants in `()` and `{}`, tokens apart by a space

**State:** open, 2026-12-15, revised the same day after the author's answer (C#, VB, `const`):
see [Reconsidered](#reconsidered-c-vb-and-const) and variant D. A study: no code is changed. It ends
with a recommendation, for the author to decide.

## The question

The author's note: a node's constants could be written in `()` and `{}`, for instance
`() with clamp=True -> geometry {}`, and their tokens kept apart by a space, not a comma. Look at
whether other languages do it. It may be a 2.0 of the language; or a 1.x that reads both forms and
prints the new one as canonical.

This study reads the note as: **the settings of a node go in `()`, written `name=value` and
separated by spaces; the values of its inputs go in `{}`.** It weighs that reading (variant B
below) and a smaller one that keeps today's brackets but takes the spaces and the `=` (variant C),
says where each is ambiguous with the grammar of Edition 2026, how each migrates, and what other
languages do.

## Where the language stands

A call writes up to three lists after its name, each in its own delimiters
([reference, 5](../../spec/reference.md#5-expressions)): `<>` a template's types, `[]` the settings,
what no wire can feed, and `()` the inputs, what a wire can feed. Inside them, items are separated
by commas and a named item is written `name: value`.

```bn
y = Math[ADD, use_clamp: true](Value: a, Value_001: b)
```

The syntax tree already keeps settings and inputs apart (`Call.settings`, `Call.args`), so any
spelling of them is a question of the reader and the printer, not of the tree.

**What the corpus writes.** Measured with the Python parser on the 1,082 `.bn` files of `corpus/`,
`examples/` and `stdlib/` of base-node-for-blender, all of which parse:

| Count | Value |
|---|---|
| Calls | 36,747 |
| Calls with settings | 8,489 (23 %) |
| … with one setting | 7,443 (88 % of them); two: 1,015; three or more: 31 |
| Settings by position (`Math[ADD]`) | 8,677 (91 %), every one a bare name, an enum value |
| Settings by name (`use_clamp: true`) | 901 (9 %): 591 booleans, 169 strings, 71 names, 65 value calls (`Ramp(…)`), 5 numbers |
| Settings that are a tuple by position | 0 |
| Inputs | 72,420, of which 22,619 (31 %) a literal; 9,624 calls have at least one literal input |
| Frames with no title (`{ … }`) | 422 of 2,183 frames |
| Pipes | 3,808 |

So commas between settings are rare (the 12 % of calls with two settings or more), named settings
are mostly booleans (`clamp`, `use_clamp`, `clamp_factor`, `invert`, `keep_last_segment`), and
`{` after a statement is common.

**`=` already means "a constant fixed here".** A graph's input writes its default with `=`
(`height: Float = 0.4`), as does a record's field. A statement `x = …` binds a name.

## The variants

| | Settings | Inputs | Example |
|---|---|---|---|
| A, today | `[…]`, commas, `:` | `(…)`, commas, `:` | `Math[ADD, use_clamp: true](Value: a, Value_001: b)` |
| B, the note | `(…)`, spaces, `=` | `{…}` | `Math(ADD use_clamp=true) { Value: a, Value_001: b }` |
| C, spaces in the brackets | `[…]`, spaces, `=` | `(…)`, commas, `:` | `Math[ADD use_clamp=true](Value: a, Value_001: b)` |
| D, B with its braces always written | `(…)`, spaces, `=` | `{…}`, always, commas, `:` | `Math(ADD use_clamp=true) { Value: a, Value_001: b }` |
| E, `const` after the inputs | after `const`, spaces, `=` | `(…)`, commas, `:` | `Math(Value: a, Value_001: b) const(ADD use_clamp=true)` |

Two other spellings came up and are set aside at once:

- **Settings in a first pair of parentheses**, `Math(ADD use_clamp=true)(a, b)`: in every language
  with calls, `f(x)(y)` calls what `f(x)` returns. It reads wrong.
- **Only the literal inputs in `{}`**, the wires in `()`: an input of a node is one socket whether
  a wire feeds it or a value does, in Blender as in the tree. Wiring a socket would move it from
  `{}` to `()`, a diff on two places for one change, and the writer of a text (Tree → Text) would
  decide by the link, not by the node. 31 % of the inputs of the corpus would move.

## Variant B: settings in `()`, inputs in `{}`

### What it reads like

```bn
x = Math(WRAP) { Value: angle, Value_001: 3.141593, Value_002: -3.141593 }
c = ColorRamp(color_ramp=Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))) { factor: f }
o = Object(object="Thing") {}
return curve
  |> SetPosition { offset: CombineXYZ { z: h } }
  |> c2::"parallel contour 2d" { offset: 0.05 }
r = foreach(FACE) { geometry, selection: s, item: f } -> { … }
```

It is close to KDL, Nuke's `.nk`, QML and OpenUSD's `.usda` (below): a node, its fixed values,
then a block of what it holds. It is far from what Python, Blender's own scripting, and the
language models that write `.bn` write: `f(a, b)`.

### Where it is ambiguous with Edition 2026

1. **`f(x)` changes meaning.** Today `Math(ADD)` is a call with an input `ADD` (a name holding a
   value); in B it is a call with the setting `ADD`. The same text gives two trees: B cannot be
   read beside A in one edition ([versioning, 3](../../spec/versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts):
   "a change that breaks a text is a new edition").
2. **`{` is a block everywhere.** A graph's body, a frame, a panel, the cases of a `match`, the body
   of a call or of a nameless graph: every `{…}` of the language holds statements or cases. Today
   `x = f(a)` then `{ … }`, on the same line or the next (whitespace means nothing), is a call and a
   frame with no title, and the corpus has 422 of them. B must give the frame with no title another
   spelling (`"" { … }`). Rust met the same clash: a struct literal `Foo { x: 1 }` is refused in an
   `if`, `while` or `match` head, because `{` there opens the block; the parser asks for
   parentheses.
3. **`{ a: x }` already reads as a match case** (`match m { Walk: 4.0 }`), and `{ x = 1 }` as a
   frame binding `x`. If the inputs were written `name=value` too, one could not tell a block from
   a list without looking back at what comes before the brace.
4. **Spaces between expressions are ambiguous.** Inputs are expressions, with operators: if they
   were separated by spaces, `{ a -b }` is `a - b` or `a` and `-b`; `{ f (x) }` a call or two
   values; `{ p .x }` an output or two items; `{ m <T> (x) }` a template or comparisons. Nix has it
   in its lists (`[ f x ]` is two elements, and `[ 1 -2 ]` needs care); Swift resolves it by making
   whitespace around an operator significant (`a -b` is a prefix `-`). The reference says
   whitespace is not significant (§1): B would keep commas between inputs, and only the settings
   take spaces.
5. **A node with nothing.** `Position()` becomes `Position {}` or `Position()`: a bare `Position` is
   a name. Either way the empty pair stays, as today.
6. **`with` is a word.** The note's `() with clamp=True` cannot use `with`: since 1.2 it copies a
   record with fields changed (`player with (lives: 0)`, [5.2](../../spec/reference.md#52-with-and-match)).
7. **`True` is `.bny`.** `.bn` writes `true`; `.bny` writes `True` ([8](../../spec/reference.md#8-the-bny-spelling)).
   Both stay as they are.

### Migration

*Revised: variant D, [below](#variant-d-the-notes-shape-the-braces-as-the-marker), lifts (1) and
(2) by always writing the braces, and so follows the 1.x plan. What follows holds for B as first
read, where `f(x)` alone may be the new form.*

Because of (1) and (2), B is a new edition (`// @edition 2028`), not a minor version. A 1.x
toolchain could still read both, one per file, by its `@edition`, and print 2028; but today a text
without `@edition` is read as the latest edition the reader knows
([versioning, 2](../../spec/versioning.md#2-tier-1-language-edition-edition)), so every unmarked
file of 2026 would be misread the day 2028 ships. The migration would have to write `@edition` in
every file first, or the rule would change to "unmarked is 2026". Since the tree is the same, the
rewrite itself is mechanical (parse in 2026, print in 2028), but every host's printer, the `.bny`
spelling, the TextMate grammar and every text in the wild move at once.

## Variant C: spaces and `=` in the brackets

### The rule

**A list of constants is written `name=value`, its items apart by spaces. A list of values a wire
can feed keeps `name: value` and commas.** The lists of constants are those no wire feeds:

- a call's settings: `Math[ADD use_clamp=true](a, b)`;
- a graph's options: `geometry(is_tool=true is_mode_edit=true) graph …`;
- the options of an input, an output or a panel: `distance: Float(subtype=DISTANCE) = 1.0`,
  `"Random"(default_closed=true) { … }`.

The inputs of a call, the fields of a record value, of `with` and of `return (…)` keep `name: value`
and commas: they are expressions. `=` then says what it already says in a default: this value is
fixed here. `:` says: this socket is fed by that.

### Why it is not ambiguous

A setting's value is a literal, a name, a tuple or a call of values, never an operator
([reference, 5](../../spec/reference.md#5-expressions): `Math[1.0 + 2.0]` is refused at the `+`). So
a space can only end a setting: `[ADD MULTIPLY]` is two, `[a -1.0]` is `a` and `-1.0`. Today both
`[ADD MULTIPLY]` and `[use_clamp=true]` are syntax errors (`expected ',' or ']' after a setting`),
checked with the parser: accepting them changes no text that reads today.

One case needs a rule: `[LEFT (1.0, 2.0)]` could be a call of values `LEFT(…)` or two settings. As
today, a name followed by `(` is a call of values; two settings there take a comma, which stays
accepted. The corpus has no tuple setting by position, so the printer never meets it in practice.

Options are read today as named arguments (`args(named_only=True)` in `parser.py`), whose values
may be expressions. Spaces stay safe there because every option is named: the expression of one
ends where the next `name=` starts, as no expression goes on with a bare name
(`(min=x - 1.0 max=2.0)` is two options). A host may still hold its options to literals.

Tuples and calls of values keep their commas inside: they are values, written as everywhere else
(`color_ramp=Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))`).

A bare name stays an enum value, never a flag: `[clamp]` is not `clamp=true` (DOT and HTML read a
bare attribute as true). The language does not know which names are settings, or which are
booleans: the host does. The 591 boolean settings keep `=true`.

### Migration, within 1.x

C only adds: every text of Edition 2026 reads to the same tree, and the new forms were errors. So:

1. **1.3.0, a minor version.** The Python and Rust readers take `,` or a space between the items of
   a list of constants, and `:` or `=` before a value there. The tree does not change. The printer
   and the formatter write the new form: that is the canonical layout from then on
   ([5.1](../../spec/reference.md#51-canonical-layout) gets its line). The `.bny` spelling follows
   (`Math[ADD use_clamp=True](a, b)`, the very form of a Python keyword argument), and so does the
   TextMate grammar in `editors/`.
2. **Proof.** Every file of the corpus parses in the old form, prints in the new, parses back to the
   same tree, and prints identically: the round trip the conformance tests already run, on 1,082
   files. `base-node fmt` rewrites a folder in one command.
3. **What moves for others.** `fmt --check` fails once on every text formatted before, until it is
   run again; the round-trip baselines of the non-regression tests of base-node-for-blender are
   written again. No text is refused.
4. **Deprecated in 1.x.** A comma between two settings or options, and `:` before a setting's or an
   option's value, read as before but with a warning at its place, which gives the new spelling
   (`'use_clamp: true' is deprecated: write use_clamp=true`). `base-node fmt` takes every warning
   away. The versioning asks one minor version at least between the warning and the removal
   ([versioning, 3](../../spec/versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts)).
5. **Taken out in 2.0.** The old form is refused: a text that was read is refused, so it is a major
   version and a new edition (`2028`). A 2.0 reader still reads a text marked `// @edition 2026` as
   that edition promises, the old form included; an unmarked text is read as the latest edition, so
   it must be in the new form.

The plan, decided by the author on 2026-12-15:

| Version | Reads | Prints | Old form |
|---|---|---|---|
| 1.2 (today) | old | old | — |
| 1.3 | both | new | accepted |
| 1.x after 1.3 | both | new | accepted, with a warning |
| 2.0, Edition 2028 | new; old in a text marked `@edition 2026` | new | refused |

## What other languages do

| Language | Fixed values | Connected values, children | Separator | What it teaches |
|---|---|---|---|---|
| Graphviz DOT | `a [shape=box color=red]` | edges, apart | `,` `;` or none | `=` in brackets, separators optional: C exactly. A bare `ID` is `ID=true` |
| HTML | `<input type="text" disabled>` | child elements | space | Attributes apart by spaces; a bare attribute is a boolean |
| JSX, Svelte | `<Math clamp={true} />`, strings bare | `{expr}` | space | `{}` marks an *expression*, a wire; the opposite of B |
| KDL 2 | `node ADD clamp=#true` | `{ child … }` | space | Arguments and `key=value` mixed, children in braces: B's shape. Keywords take `#` |
| Nuke `.nk` | `Blur { size 10 name Blur1 }` | inputs by stack order | space, newline | A node graph serialized as name and braces of knobs |
| OpenUSD `.usda` | `def Xform "a" ( kind = "component" )` | `{ … }`, attributes and `.connect` | newline | Metadata, never animated, in `()`; properties, connectable, in `{}`: B's split in a 3D format |
| QML | `Rectangle { width: 100; color: "red" }` | child objects in the same braces | `;` or newline | Properties and children share one block |
| HCL | `block "label" { key = value }` | nested blocks | newline | `=` for values, one per line |
| Pkl | `new { name = "x"; size = 1 }` | nested objects | `;` or newline | `=` for values; one line takes `;` |
| Nix | `{ a = 1; b = 2; }` | lists `[ a b ]` | `;`, spaces in lists | Spaces between expressions: `[ f x ]` is two elements, a known trap |
| Elm | `{ x = 1, y = 2 }`, `{ p \| x = 1 }` | `f a b` | `,` | Records with `=` and commas; application by juxtaposition |
| Haskell | `P { x = 1, y = 2 }` | `f a b` | `,` | Record syntax binds tighter than application: `f P { x = 1 }` is `f (P {x = 1})` |
| Kotlin DSL | `node(clamp = true)` | trailing lambda `{ … }` | `,` | `()` then `{}`: the block is code, not a list |
| Swift, SwiftUI | `Slider(value: v)` | trailing closure `{ … }` | `,` | A trailing closure is refused in an `if` head without parentheses; `a -b` and `a - b` differ by whitespace |
| Rust | `Foo { x: 1 }` | — | `,` | A struct literal is refused where `{` opens a block |
| OpenSCAD | `cube(size=10, center=true)` | `translate(v) { cube(1); }` | `,` | `=` for named arguments in `()`, children in `{}`; what 3D hobbyists know |
| Python (`.bny`) | `f(a, clamp=True)` | — | `,` | `=` names a keyword argument |

**What comes out of it.** Two families. Serialization formats of node graphs and scenes (KDL, Nuke,
`.usda`, DOT, HTML) separate by spaces, put fixed values as `key=value` or `key value`, and use
braces for what a node holds: they have no expressions inside, or keep them apart (`.usda`
connections are paths). Languages with expressions (Rust, Swift, Kotlin, Haskell, Elm, Python) keep
commas between arguments, and every one of them that puts a literal in braces after a name has had
to forbid it where a block can follow. Base Node is of the second family: its inputs are
expressions, its braces are blocks. Its settings, which hold no expression, are of the first: they
can take the first family's spaces and `=` safely.

## Reconsidered: C#, VB and `const`

*Added on 2026-12-15, after the author's answer to the first version of this study.*

The author's answer: the note's syntax is in no language as such, but putting information at that
place, between a name and its body, is common: a class in C#, a stored procedure in VB, and `const`
in another language. This section takes those precedents one by one, then asks again whether the
note's shape (variant B) can be made to work.

### The precedents

**Constants before the values, in a list of their own.** Every language that tells a value fixed
when the program is built from a value given when it runs writes the fixed ones first, in their own
delimiters, and keeps `()` for the others:

| Language | Declared | Called | The constants are |
|---|---|---|---|
| Mojo | `fn repeat[count: Int](msg: String)` | `repeat[3]("hi")` | *parameters*, known at compile time, in `[]`; *arguments* in `()` |
| Rust | `fn f<const N: usize>(x: [f32; N])` | `f::<3>(x)` | `const` generics, in `<>` |
| C++ | `template<int N> float f(float x)` | `f<3>(x)` | non-type template parameters, in `<>` |
| D | `float f(int n)(float x)` | `f!3(x)`, `f!(3)(x)` | template arguments, after `!` |
| Verilog | `module adder #(parameter WIDTH = 8) (input a, …)` | `adder #(.WIDTH(8)) u1 (.a(x), .b(y));` | *parameters* in `#()`, *ports*, the wires, in `()` |
| VHDL | `generic (WIDTH : natural); port (a : in …)` | `generic map (WIDTH => 8) port map (a => x)` | *generics*, then *ports*, each list named |
| Zig | `fn f(comptime n: u32, x: f32)` | `f(3, x)` | one list, the constant marked `comptime` |
| Pascal, Delphi | `procedure p(const s: string; var n: Integer)` | `p('a', n)` | one list, each parameter marked `const`, `var` or `out` |
| Nim | `proc f(n: static int, x: float)`, or `proc f[N: static int](x: float)` | `f(3, x)`, `f[3](x)` | either marked `static` in the one list, or in `[]` |
| Scala 3 | `inline def f(inline n: Int, x: Float)` | `f(3, x)` | one list, marked `inline` |
| Swift 6.2 | `struct InlineArray<let count: Int, Element>` | `InlineArray<5, Int>` | value generics, `let` in `<>` |
| Julia | `struct V{N, T} … end` | `NTuple{3, Float64}`, `V{3, Float32}(x)` | type parameters, values among them, in `{}`, then the values in `()` |
| Chisel (Scala) | `class Adder(width: Int) extends Module { val io = IO(…) }` | `Module(new Adder(8))`, then `adder.io.a := x` | elaboration-time values in `()`, the wires connected apart |
| GLSL | `layout(local_size_x = 8, constant_id = 0) const int N = 8;` | — | qualifiers `name = value` in `layout(…)` |

Mojo is the closest: a language of Python's family that writes `f[constants](values)`, which is
Base Node today (`Math[ADD](a, b)`). The hardware languages are the closest in meaning: a circuit is
a graph of nodes, its *parameters* are fixed when it is built and no wire feeds them, its *ports*
are wired; they are Base Node's settings and inputs, and both languages keep them in two lists,
the constants first. Zig's `comptime` and Pascal's `const` mark a constant inside the one list
instead: in a call, it would cost a word on each of the 8,489 calls with settings
(`Math(const ADD, a, b)`), for what the brackets say today with two characters.
Julia is the one language where `{}` holds constants, and it puts them before the values in `()`:
`V{3, Float32}(x)`, the reverse of the note's order.

**A body, or a list of properties, in `{}` after a call.** The other family, the one the author
points at, writes the name, its fixed values in `()`, then braces:

| Language | Example | The braces hold |
|---|---|---|
| C# 12, a class with a primary constructor | `class Point(double x, double y) { … }` | the class's members: a body |
| C#, an object initializer | `new Slider(0, 10) { Value = 3, Clamp = true }` | properties set after the constructor |
| C#, `with` on a record | `p with { Lives = 0 }` | fields changed: Base Node's `with (…)` |
| Visual Basic | `New Slider(0, 10) With { .Value = 3, .Clamp = True }` | properties, after the word `With` |
| VB, a procedure | `Sub Blend(ByVal mode As Mode, ByRef v As Double) … End Sub` | a body, closed by `End Sub` |
| T-SQL, a stored procedure | `CREATE PROCEDURE blend @mode INT = 0 AS BEGIN … END`, called `EXEC blend @mode = 1` | a body; `=` gives a parameter its value |
| Kotlin, a builder | `slider(0, 10) { value = 3 }` | a lambda, code |
| OpenSCAD | `translate([1, 0, 0]) { cube(1); }` | the children, statements |

So the note's shape exists: C#'s object initializer and VB's `With { … }` are exactly "the fixed
values in `()`, the others in `{}`", and they map onto a node well (`new Math(ADD) { Value = a }`:
the constructor's arguments make the kind of node, the properties feed it). Two things come with
it in every one of these languages:

1. **A word or a place says that the braces belong to the call.** C# needs `new` before an object
   initializer: `Slider(0, 10) { … }` without it is a call, then a block. VB needs `With`. Kotlin
   and Swift allow a trailing block only where a statement's block cannot start (Swift refuses it in
   an `if` head). Base Node has the same clash: a call, then a frame with no title.
2. **The braces never hold what the parentheses would.** In C# and VB the constructor's arguments
   stay in `()`, and `f(x)` keeps its meaning. Variant B moves what is in `()` today into `{}`, and
   gives `()` to the settings: the same text, `Math(ADD)`, would mean two things.

### Variant D: the note's shape, the braces as the marker

Both conditions can be met inside Base Node, without a word, if **a call in the new form always
writes its braces**, empty when the node takes no input, as C#'s `new` always comes first:

```bn
y = Math(ADD use_clamp=true) { Value: a, Value_001: b }
p = Position() {}
o = Object(object="Thing") {}
g |> StoreNamedAttribute(INT CURVE) { name: "i", value: Index() {} }
return curve |> SetPosition() { offset: CombineXYZ() { z: h } }
```

The settings take variant C's rule inside their parentheses (`name=value`, apart by spaces; empty
`()` when there are none). The inputs keep `name: value` and commas: they are expressions.

**Reading both forms in a 1.x.** The reader tells the forms apart by the brace, not by the file:

- a call **not** followed by `{` is the old form: its `()` are its inputs, its `[]` its settings;
- a call followed by `{` is the new form: its `()` are its settings, the braces its inputs; inside
  an expression (an argument, an operand, a pipe), a `{` can only be that;
- at the end of a statement, where a frame with no title may follow, the reader looks at what the
  braces open with: a frame holds statements, which open with `name =`, `return`, a title or a
  brace; inputs open with a value, `name:`, `name,` or `}`.

Measured again on the same 1,082 files: 112 frames with no title follow a binding or a `return`,
90 of them after a call, a name or an output, where a `{` could go on with the value. Every one of
them holds statements, so the rule reads them as frames, as today. The only text whose meaning
changes is a call or a name followed by an **empty** frame with no title (`x = f(a) {}`): the
corpus has one empty frame with no title, and it follows no value. `match(m) {}`, a call and an
empty frame today ([5.2](../../spec/reference.md#52-with-and-match)), becomes a call with no input.

So, contrary to what this study said of B, the note's shape **can** follow the plan the author
decided: 1.3 reads both and prints D; a later 1.x warns on the old form; 2.0 refuses it. The one
text that changes meaning, the empty frame with no title after a value, gets a warning in 1.3
before it does, or the rule takes 2.0.

**What D costs, beside C.**

- **Every call moves.** 36,747 calls take braces, 72,420 inputs move into them; with C, only the
  8,489 calls with settings change, inside their brackets. Every diff of the migration, every
  baseline, every text a model learnt, changes on almost every line.
- **The declaration and the call differ.** A graph declares its inputs in `()`
  (`graph lift(distance: Float)`) and is called with them in `{}` (`lift() { distance: 1.0 }`). No
  language of the table above declares a list in one pair of delimiters and fills it in another,
  but C#'s properties, which are declared in the class's braces. The declaration could move too
  (`graph lift { distance: Float }`), which is a larger change again.
- **`.bny` leaves Python.** `.bny` writes Python's layout, and a model writes it as Python:
  `Math[ADD use_clamp=True](a, b)` (C) is Mojo's very form and a Python subscript then call;
  `Math(ADD, use_clamp=True) { Value: a }` (D) is no Python at all.
- **Empty pairs.** `Position() {}`, `Index() {}`: two empty pairs where today has one.

**What D gains.** The two kinds of value read apart at a glance on every call, with nothing to
learn but the braces; the shape of C#'s initializer, of KDL, Nuke and `.usda`; `name: value` in
braces, Rust's and JavaScript's spelling of a record, for the inputs.

### Variant E: `const` after the parentheses

*Added on 2026-12-15, the author's form: `Math() const CLAMP=True { }`.*

The inputs stay in `()`, as today; the settings follow the parentheses, after the word `const`,
written `name=value` apart by spaces; braces may follow.

```bn
y = Math(Value: a, Value_001: b) const ADD use_clamp=true
```

**The precedent is C++.** `int size() const { … }`: a word after the parameter list, then the body.
The same place takes `noexcept`, `override` and `-> T` in C++, `throws` in Java, `where` clauses in
C#, Rust and Swift, `WITH RECOMPILE` in a T-SQL procedure (`CREATE PROCEDURE p @x INT WITH
RECOMPILE AS BEGIN … END`), `IMMUTABLE` and `LANGUAGE sql` in a PostgreSQL function, a semantic
in HLSL (`float4 main(…) : SV_Target`). Two things hold for every one of them:

1. **They are declarations, never calls.** At a call, no language writes anything after the
   arguments: the compile-time values of a call go before its `()` in all the languages of the
   [table above](#the-precedents) (`f<3>(x)`, `f::<3>(x)`, `f[3](x)`, `f!(3)(x)`, `#(8)`,
   `V{3}(x)`), or in the same list with a word (`comptime`, `static`, `inline`).
2. **Something closes them**: the body's `{` or a `;`.

**Where Base Node needs it closed.** Measured on the same 1,082 files, of the 8,494 calls with
settings only 2,901 (34 %) are the whole value of a statement; the others sit inside an expression:
1,661 are an argument of another call, 1,529 have an output picked (`.x`), 912 are an operand, 744 a
field of a `return (…)`, 715 a stage of a pipe. Without a closing token, a list of constants apart by
spaces has no end:

- `x = Math(a) const ADD` then, on the next line, `y = f(b)`: whitespace means nothing, so `y=f(b)`
  reads as a second setting, a call of values (`Ramp(…)` is one).
- `Separate(v) const XYZ .x`: the output of the call, or a setting `XYZ.x`.
- `f(Math(a) const ADD, b)`: the comma ends the list here, but would not if settings took commas.

So E needs a closer, three ways:

| | Example | Closed by | Cost |
|---|---|---|---|
| E1, the end of the line | `y = Math(a, b) const ADD use_clamp=true` | a line break, made significant there | 66 % of the calls with settings, the nested ones, must be bound to a name first |
| E2, parentheses | `y = Math(a, b) const(ADD use_clamp=true)`, `Separate(v) const(XYZ).x` | `)` | a word and a pair of parentheses where today has a pair of brackets |
| E3, the braces, the author's literal form | `y = Math(a, b) const ADD use_clamp=true {}` | `{` | `{}` on every node with settings, nested ones too (`Separate(v) const XYZ {}.x`), and `{ … }` on the next line is a frame with no title today |

E2 is the sound one. It only adds (a name right after a call is an error today), so it follows the
1.x plan like C. Beside C (`Math[ADD use_clamp=true](a, b)`), it is the same list, its place moved
from before the inputs to after them, and a word.

### And `const`

`const` has no call to mark in Base Node: the brackets, or D's parentheses, already say which values
are constant. Where it would add something is a graph's declaration: today only a host's nodes have
settings, and a graph of the text has none but its template's types (`<T: …>`). A
`const` input, as Rust's `const N: usize` or Mojo's `[count: Int]`, would let a graph declare a
setting of its own, an enum or a boolean no wire feeds, that its callers write in the brackets:
`graph blur(const mode: Mode, v: Float)` called `blur[mode=BOX](v)`. That is a feature of its own,
with its own study (what a host builds for each value, as for a template); it does not depend on the
spelling chosen here.

## Recommendation

*Revised on 2026-12-15.*

**Take variant C. Variant D is sound too, and is the author's call.**

- The author is right that the note's shape exists: C#'s `new T(…) { … }`, VB's `New T(…) With
  { … }`, C#'s primary constructors, VB's and T-SQL's procedures all put fixed values in `()` right
  after a name and something else in braces. The first version of this study missed them, and was
  wrong that the shape needs a new edition: written with its braces always (D), a 1.3 reads it
  beside today's form and prints it, as the author decided, and only an empty frame with no title
  right after a value changes meaning (none in the corpus).
- The `const` family (Mojo, Rust, C++, D, Verilog, VHDL) is the closest in meaning, values fixed
  when the graph is built against values wired, and it writes the constants first in a list of
  their own and keeps `()` for the wired values. That is today's `Math[ADD](a, b)`, and C.
- So the choice is no longer about what can be parsed: both C and D can, within 1.x. It is about
  cost. C changes the 8,489 calls with settings, inside their brackets, keeps `.bny` a Python form
  (Mojo's), and keeps a graph declared and called with the same `()`. D changes all 36,747 calls,
  writes two empty pairs on a node with nothing (`Position() {}`), and parts the declaration from
  the call, for two kinds of value that read apart at a glance.
- Either way, C's rule for the constants holds: `name=value`, apart by spaces, for the settings and
  for the options of a graph, an input, an output and a panel.
- Variant E (`const` after the inputs, the author's last form) has C++'s `() const` as its
  precedent, in a declaration. At a call, every language puts compile-time values before the `()`,
  none after. Written `const(…)` (E2) it is sound and fits the 1.x plan; without a closer it has
  no end inside an expression, where 66 % of the calls with settings are.
- Variant B as first read (`f(x)` alone in the new form, no braces required) stays not recommended:
  `f(x)` would mean two things.

If D is taken, the study's advice is to prototype the reading rule (the brace after a call, and what
the braces open with) in the Python parser first, with the corpus as the test: every file read in
the old form and printed in D must read back to the same tree.

## Before and after

```bn
// Edition 2026, canonical up to 1.2
y = Math[ADD, use_clamp: true](Value: a, Value_001: b)
m = Mix[RGBA, OVERLAY](a: combine_color, b: mix)
n = NoiseTexture[normalize: false](detail: 1.0, roughness: math_3, lacunarity: 1.0)
o = Object[object: "Thing"]()
c = ColorRamp[color_ramp: Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))](factor: f)
g |> StoreNamedAttribute[INT, CURVE](name: "i", value: Index())

geometry(is_tool: true, is_mode_edit: true) graph lift(
    distance: Float(subtype: DISTANCE) = 1.0 in 0.0..,
    "Random"(default_closed: true) { seed: Int }
) -> Geometry { … }
```

```bn
// Edition 2026, canonical from 1.3: both read, this one printed
y = Math[ADD use_clamp=true](Value: a, Value_001: b)
m = Mix[RGBA OVERLAY](a: combine_color, b: mix)
n = NoiseTexture[normalize=false](detail: 1.0, roughness: math_3, lacunarity: 1.0)
o = Object[object="Thing"]()
c = ColorRamp[color_ramp=Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))](factor: f)
g |> StoreNamedAttribute[INT CURVE](name: "i", value: Index())

geometry(is_tool=true is_mode_edit=true) graph lift(
    distance: Float(subtype=DISTANCE) = 1.0 in 0.0..,
    "Random"(default_closed=true) { seed: Int }
) -> Geometry { … }
```

The same in `.bny`:

```python
y = Math[ADD use_clamp=True](Value: a, Value_001: b)
n = NoiseTexture[normalize=False](detail: 1.0, roughness: math_3, lacunarity: 1.0)
```

And variant D, the note's shape with its braces always written, on the same lines; a 1.3 would read
it beside the form above:

```bn
y = Math(ADD use_clamp=true) { Value: a, Value_001: b }
m = Mix(RGBA OVERLAY) { a: combine_color, b: mix }
n = NoiseTexture(normalize=false) { detail: 1.0, roughness: math_3, lacunarity: 1.0 }
o = Object(object="Thing") {}
c = ColorRamp(color_ramp=Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))) { factor: f }
g |> StoreNamedAttribute(INT CURVE) { name: "i", value: Index() {} }
r = foreach(FACE) { geometry, selection: s, item: f } -> { … }
```

And variant B as first read, for comparison, on the same lines:

```bn
y = Math(ADD use_clamp=true) { Value: a, Value_001: b }
o = Object(object="Thing") {}
g |> StoreNamedAttribute(INT CURVE) { name: "i", value: Index {} }
r = foreach(FACE) { geometry, selection: s, item: f } -> { … }
"" { … }   // a frame with no title, which `{ … }` alone can no longer be
```

## Open points

- C, D or E: the spelling of a call (see [Recommendation](#recommendation)); for E, how the list of
  constants is closed (E1, E2, E3).
- If D: whether a graph's declaration moves its inputs into braces too, and whether the empty frame
  with no title right after a value warns in 1.3 or keeps its meaning until 2.0.
- A `const` input, for a graph of the text to declare settings of its own: a study of its own.

- Whether the options of a graph, an input, an output and a panel follow the settings (this study
  says yes: they are constants too) or stay as they are.
- Whether the warning comes in 1.3 itself or in the minor version after it (this study says after:
  one version to migrate in peace).
- The host's own printer (Tree → Text of base-node-for-blender) prints through the core: it follows
  with no change of its own, but its text baselines are written again.

## Sources

- Base Node: [reference](../../spec/reference.md), [versioning](../../spec/versioning.md); corpus
  figures measured with `base_node.parse` on base-node-for-blender `main`, 2026-12-15.
- [Mojo, parameters and compile-time metaprogramming](https://docs.modular.com/mojo/manual/parameters/)
- [Rust reference, const generics](https://doc.rust-lang.org/reference/items/generics.html#const-generics)
- [C++, template parameters](https://en.cppreference.com/w/cpp/language/template_parameters)
- [D, template functions](https://dlang.org/spec/template.html#function-templates)
- [Zig, comptime](https://ziglang.org/documentation/master/#comptime)
- [Verilog, IEEE 1364-2005, module parameters (12.2)](https://ieeexplore.ieee.org/document/1620780)
- [VHDL, generic map and port map](https://en.wikipedia.org/wiki/VHDL)
- [C#, primary constructors](https://learn.microsoft.com/en-us/dotnet/csharp/whats-new/tutorials/primary-constructors)
- [C#, object and collection initializers](https://learn.microsoft.com/en-us/dotnet/csharp/programming-guide/classes-and-structs/object-and-collection-initializers)
- [Visual Basic, object initializers](https://learn.microsoft.com/en-us/dotnet/visual-basic/programming-guide/language-features/objects-and-classes/object-initializers-named-and-anonymous-types)
- [T-SQL, CREATE PROCEDURE](https://learn.microsoft.com/en-us/sql/t-sql/statements/create-procedure-transact-sql)
- [Delphi, parameters (const, var, out)](https://docwiki.embarcadero.com/RADStudio/en/Parameters_(Delphi))
- [Graphviz, the DOT language](https://graphviz.org/doc/info/lang.html)
- [KDL specification](https://github.com/kdl-org/kdl/blob/main/SPEC.md)
- [Foundry, example Nuke scripts](https://learn.foundry.com/nuke/content/example_scripts/example_scripts.html)
- [OpenUSD glossary](https://openusd.org/dev/glossary.html)
- [Pkl style guide](https://pkl-lang.org/main/latest/style-guide/index.html)
- [Rust, struct literals in invalid places (parser test)](https://rust.googlesource.com/rust/+/HEAD/tests/ui/parser/struct-literals-in-invalid-places.rs)
- [QML syntax basics](https://doc.qt.io/qt-6/qtqml-syntax-basics.html)
- [HCL native syntax specification](https://github.com/hashicorp/hcl/blob/main/hclsyntax/spec.md)
- [Nix language syntax](https://nix.dev/manual/nix/stable/language/syntax)
- [Elm guide, core language](https://guide.elm-lang.org/core_language.html)
- [Haskell 2010 report, expressions (3.15, records)](https://www.haskell.org/onlinereport/haskell2010/haskellch3.html)
- [Kotlin, type-safe builders](https://kotlinlang.org/docs/type-safe-builders.html)
- [Swift, lexical structure (operators)](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/lexicalstructure/)
- [OpenSCAD user manual](https://en.wikibooks.org/wiki/OpenSCAD_User_Manual)
- [React, passing props to a component](https://react.dev/learn/passing-props-to-a-component)
- [HTML, attributes](https://html.spec.whatwg.org/multipage/syntax.html#attributes-2)
