# Study: constants in `()` and `{}`, tokens apart by a space

**State:** open, 2026-12-15. A study: no code is changed. It ends with a recommendation, for the
author to decide.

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

## Recommendation

**Take variant C; do not take variant B.**

- C gives the note's `clamp=true` and its space-separated tokens where they are safe: the settings
  and the options, every list of constants. It makes `=` mean one thing, a fixed value, as in a
  default, and `:` another, a socket fed.
- C is a minor version: a 1.3 reads both and prints the new one, as the author asked. No edition,
  no `@edition` to write in every file, no text refused. The old form then warns in 1.x and is
  taken out in 2.0.
- B moves 72,420 inputs into braces that mean "block" everywhere else in the language, collides
  with 422 frames with no title and with `match`, and needs a new edition and a change of the
  default edition rule. It buys a shape close to KDL and `.usda`, which are data formats, at the
  price of what makes `.bn` read as code to its readers and to the models that write it.

If B is still wanted, the study's advice is to prototype it on the branch of a 2028 edition with the
corpus as the test, before any decision: it is the frames with no title and the `match` cases that
will say whether it holds.

## Before and after (variant C)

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

And variant B, for comparison, on the same lines:

```bn
y = Math(ADD use_clamp=true) { Value: a, Value_001: b }
o = Object(object="Thing") {}
g |> StoreNamedAttribute(INT CURVE) { name: "i", value: Index {} }
r = foreach(FACE) { geometry, selection: s, item: f } -> { … }
"" { … }   // a frame with no title, which `{ … }` alone can no longer be
```

## Open points

- Whether the options of a graph, an input, an output and a panel follow the settings (this study
  says yes: they are constants too) or stay as they are.
- Whether the warning comes in 1.3 itself or in the minor version after it (this study says after:
  one version to migrate in peace).
- The host's own printer (Tree → Text of base-node-for-blender) prints through the core: it follows
  with no change of its own, but its text baselines are written again.

## Sources

- Base Node: [reference](../../spec/reference.md), [versioning](../../spec/versioning.md); corpus
  figures measured with `base_node.parse` on base-node-for-blender `main`, 2026-12-15.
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
