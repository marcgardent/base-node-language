# `.pybn`: Base Node in Python's syntax, read and never run — proposal

**State:** rejected, 2026-12-08: the author does not keep a second syntax; see the study
[`../studies/pybn.md`](../studies/pybn.md). Before that, third version, 2026-12-07. Marc accepted the principle (one syntax tree, several
syntaxes, as .NET has C# and VB). The reader and the printer are written in Python
(`python/base_node/pybn.py`) and in Rust (`rust/src/pybn/`), and `base-node convert` converts a
file. The `.bn` language and its parser do not change; `conformance/` gains a `.pybn` twin of each
`.bn`.

**Role.** `.bn` stays the reference, the syntax the documentation and the examples are written in.
`.pybn` is a bridge for those who come from Python (an IDE, a language model, a script): every
tree, both ways, but less readable. [`../studies/pybn.md`](../studies/pybn.md) shows the two
side by side, form by form, and what `.pybn` loses (2026-12-08, Marc).

**Question.** Python is what Blender users and language models already write. Can Base Node take
Python's *syntax* without taking Python's *execution*: a text that every Python editor, highlighter
and formatter accepts, but that a reader turns into the same syntax tree as a `.bn`, with the same
meaning, the same limits and the same safety?

**Short answer.** Yes, for nearly all of the language. A `.pybn` file is a module that Python's own
grammar parses (checked with CPython 3.14's `ast.parse` on the examples below), restricted to a
white list of forms. Each form maps one to one onto a node of the core's syntax tree
(`python/base_node/ast.py`). Python's semantics play no part. A name is a name, as it is in `.bn`,
and the host gives it its meaning, so `.pybn` needs nothing from nodebpy or any other Python library.
The forms that `.bn` writes with punctuation go through one reserved name, `bn` (`bn.frame`,
`bn.look`…), so a node name never collides with a helper.

**Measured.** On the 1,083 `.bn` files at hand (the corpus, examples and standard library of
base-node-for-blender, and this repository's conformance suite), `.bn → .pybn → tree` gives the
same tree for all 1,083, comments and local names included. Brought back to `.bn`, 1,070 of them
are the very same text; the 13 others differ only in where a long line breaks.

## 1. Ground rules

- **Same tree, other spelling.** `.pybn` is a second surface syntax of the core's syntax tree, not
  a new language. A host never sees which one a text was written in. Everything the reference says
  about meaning (which names are nodes, which are settings, what a default is) stays the host's.
- **Read, never run.** The reader walks the parse tree; it never imports, compiles or evaluates
  anything. A form outside the white list is an error at its line and column, as in `.bn`. The
  limits of the reference, §7 (source size, nesting, expression height, integers), apply unchanged.
- **Bijective at the tree level.** `.bn → tree → .pybn → tree` gives the same tree, comments and
  local names included. The texts themselves may differ in parentheses and layout, as they already
  may between a `.bn` and its formatted form.
- **No Python defaults.** A left-out argument means what it means in `.bn`: the host's value (for
  Blender, the value of a new node). Nothing in a `.pybn` file is a Python default argument, except
  a graph's input defaults, which are the interface's own values.
- **Not executable by accident.** The extension is `.pybn`, so `import` never picks one up. Run by
  hand with `python file.pybn`, it stops at its first name.

## 2. The example: `tuple_tiles`

`.bn`, as in `base-node-for-blender/examples/tuple_tiles.bn`:

```bn
// @showcase camera=0.0,-4.9,5.3 rotation=43.0,0.0,0.0 lens=40
// Tuples choose the type: no input_type and no data_type is written for the switches below.
// A 3-tuple makes a Vector Switch, a 4-tuple a Color IndexSwitch and a Color Mix.
geometry graph "tuple tiles"(count: Int = 14 in 2.., phase: Float = 0.0 in 0.0..1.0) -> Geometry {
  "A board of tiles: their colours and sizes are tuples"
  p = Position()
  // A checker of cells, by the index of each point of the Grid
  cell = mod(Index(), count) + floor(Index() / count)
  r = length(CombineXYZ(x: p.x, y: p.y))
  // Four colours, a 4-tuple each: a Color IndexSwitch
  tint = IndexSwitch(
    mod(cell, 4.0),
    (1.0, 0.3, 0.04, 1.0),
    (0.02, 0.5, 0.75, 1.0),
    (1.0, 0.72, 0.06, 1.0),
    (0.75, 0.06, 0.24, 1.0))
  // Darker towards the rim: a Color Mix
  shade = Mix(factor: Clamp(value: r * 0.42 - 0.1), a: tint, b: (0.04, 0.05, 0.08, 1.0))
  // Tall in the middle, flat around: a Vector Switch
  size = r < 1.15 ? (0.2, 0.2, 0.5) : (0.24, 0.24, 0.08)
  lift = sin(phase * 6.283185 - r * 2.6) * 0.12
  return Grid(size_x: 3.9, size_y: 3.9, vertices_x: count, vertices_y: count)
    |> StoreNamedAttribute[FLOAT_COLOR](name: "tint", value: shade)
    |> SetPosition(offset: CombineXYZ(z: lift))
    |> InstanceOnPoints(instance: Cube(size: (1.0, 1.0, 1.0)), scale: size)
    |> RealizeInstances()
    |> SetMaterial(material: TupleTiles)
}
```

`.pybn`:

```python
# @showcase camera=0.0,-4.9,5.3 rotation=43.0,0.0,0.0 lens=40
# Tuples choose the type: no input_type and no data_type is written for the switches below.
# A 3-tuple makes a Vector Switch, a 4-tuple a Color IndexSwitch and a Color Mix.
@geometry("tuple tiles")
def tuple_tiles(count: Int[2:] = 14, phase: Float[0.0:1.0] = 0.0) -> Geometry:
    """A board of tiles: their colours and sizes are tuples"""
    p = Position()
    # A checker of cells, by the index of each point of the Grid
    cell = mod(Index(), count) + floor(Index() / count)
    r = length(CombineXYZ(x=p.x, y=p.y))
    # Four colours, a 4-tuple each: a Color IndexSwitch
    tint = IndexSwitch(
        mod(cell, 4.0),
        (1.0, 0.3, 0.04, 1.0),
        (0.02, 0.5, 0.75, 1.0),
        (1.0, 0.72, 0.06, 1.0),
        (0.75, 0.06, 0.24, 1.0),
    )
    # Darker towards the rim: a Color Mix
    shade = Mix(factor=Clamp(value=r * 0.42 - 0.1), a=tint, b=(0.04, 0.05, 0.08, 1.0))
    # Tall in the middle, flat around: a Vector Switch
    size = (0.2, 0.2, 0.5) if r < 1.15 else (0.24, 0.24, 0.08)
    lift = sin(phase * 6.283185 - r * 2.6) * 0.12
    return (
        Grid(size_x=3.9, size_y=3.9, vertices_x=count, vertices_y=count)
        >> StoreNamedAttribute[FLOAT_COLOR](name="tint", value=shade)
        >> SetPosition(offset=CombineXYZ(z=lift))
        >> InstanceOnPoints(instance=Cube(size=(1.0, 1.0, 1.0)), scale=size)
        >> RealizeInstances()
        >> SetMaterial(material=TupleTiles)
    )
```

This is what `bn_to_pybn` prints. The `.bn` text is 28 lines and the `.pybn` text 31.

## 3. The mapping

### 3.1 File and graph

| `.bn` | `.pybn` | Tree |
|---|---|---|
| `// comment`, `// @module waves` | `# comment`, `# @module waves` | Comments and the file head, kept where they are |
| `use curves2d as c2` | `import curves2d as c2` | `Use` |
| `use math (bump)` | `from math import bump` | `Use` with symbols |
| `use curves2d as c2 (relief)` | `import curves2d as c2; from curves2d import relief` | One `Use`: the two statements of one line merge, in either order |
| `use math from "lib/math.bn"` | `math = bn.use("lib/math.bn")` | `Use` with a source: the name it binds is the module's |
| `use math as m from "lib/math.bn"` | `m = bn.use("lib/math.bn", name="math")` | The same with an alias: `name=` gives the module's name. With symbols, `from math import bump` follows on the same line |
| `geometry graph relief(…) -> Geometry {` | `@geometry` + `def relief(…) -> Geometry:` | `Graph`: the decorator is the kind |
| `geometry(is_tool: true) graph …` | `@geometry(is_tool=True)` | Graph options: named arguments of the decorator |
| `graph "tuple tiles"(…)` | `@geometry("tuple tiles")` + `def tuple_tiles(…)` | A quoted name: the decorator's one positional argument; the function's name is its key |
| `"Docstring"` (first statement) | `"""Docstring"""` | Docstring |
| `count: Int = 14 in 2..` | `count: Int[2:] = 14` | `Param`: the range is a slice on the type |
| `d: Float(subtype: DISTANCE) = 1.0 in 0.0..` | `d: Float(subtype=DISTANCE)[0.0:] = 1.0` | Type options, then the range |
| `"Group ID": Int` | `group_id: Int("Group ID")` | A name that is no Python name: the type's first argument; the parameter is its key |
| `"Scale" as random_scale: Float` | `random_scale: Float("Scale")` | The same, the alias being the parameter |
| A parameter without a default after one with | a lone `*` first: `def f(*, a: Int = 1, b: Geometry)` | Python's rule lifted, the order kept |
| `-> (mesh: Geometry, "Is Valid": Bool)` | `-> {"mesh": Geometry, "Is Valid": Bool}` | Named outputs, a dict |
| `-> Geometry` | `-> Geometry` | One unnamed output |
| `"Size"(default_closed: true) { w: Float, … }` | `@kind(panels=[bn.panel("Size", default_closed=True)])` and `w: Float(panel="Size")` | Panels: declared on the decorator, parents first; each input names its panel. A panel in a panel is a path, `panel=("Size", "Random")`. Outputs: `output_panels=[…]` |
| `"Empty" {}, a: Float, "Size" { w: Float }` | `panels=[bn.panel("Empty", at=0), bn.panel("Size", at=2)]` | Where the inputs do not place a panel, every panel of the list gives its rank among the items of what holds it; the printer writes `at=` only then |
| `<T: Float \| Vector>` | `def f[T: (Float, Vector)](…)` (PEP 695) | `TypeParam` |

### 3.2 Statements

| `.bn` | `.pybn` | Tree |
|---|---|---|
| `x = expr` | `x = expr` | `Assign` |
| `return expr` | `return expr` | `Return` |
| `return (a: e1, "B": e2)` | `return {"a": e1, "B": e2}` | `Return` of a `Record` |
| `return e @ "Label" #e07030 hide` | `return bn.look(e, "Label", "#e07030", hide=True)` | `Return` with a `Look`: the value first, as in `bn.item` and `bn.declare` |
| `x = e @ "Label" #e07030 hide mute` | `x: bn.look("Label", "#e07030", hide=True, mute=True) = e` | `Assign` with a `Look`: the annotation |
| `"Title" #teal { … }` | `with bn.frame("Title", "#teal"):` | `Frame` |
| `"Title" .. { … }` | `with bn.frame("Title", ...):` | Continued `Frame` |
| `.. { … }` | `with bn.frame(...):` | Continued `Frame` without a title |
| `"Note" #teal {}` | `with bn.frame("Note", "#teal"): pass` | Empty `Frame` |
| `r = repeat(n, ground: g) -> { … }` | `@repeat(n, ground=g)` + `def r():` | `BodyCall`: the decorated function's name is the bound name |
| `r = foreach[FACE](g, item: f) -> { … }` | `@foreach[FACE](g, item=f)` + `def r():` | `BodyCall` with settings (PEP 614 decorator) |
| `f = graph(t: Float) -> Float { … }` | `def f(t: Float) -> Float:` (nested, no decorator) | `NamelessGraph` |

The body of a `repeat`, a `simulate` or a `foreach` sees the names the call gives it (`iteration`,
`delta_time`, `index`, `element`) as in `.bn`. The inner function takes no parameters: they would
only repeat what the call already says.

### 3.3 Expressions

| `.bn` | `.pybn` | Tree |
|---|---|---|
| `F(a, socket: v)` | `F(a, socket=v)` | `Call`, `Arg` |
| `F[ADD](…)`, `F[INT, CURVE](…)` | `F[ADD](…)`, `F[INT, CURVE](…)` | Settings by position |
| `F[ADD, use_clamp: true](…)` | `F[ADD, use_clamp: True](…)` | Named settings, written as slices |
| `F[(LEFT, RIGHT)](…)` | `F[(LEFT, RIGHT),](…)` | One setting that is a tuple keeps a comma |
| `F("Is Valid": v)` | `F(**{"Is Valid": v})` | A socket name that is no Python name |
| `F(from: v)` | `F(from_=v)` | A socket named by a Python keyword takes a trailing `_`, as a local name does |
| `F(x(description: "d"): v)` | `F(x=bn.item(v, description="d"))` | An argument with options |
| `SeparateBundle(b) -> (m: Int)` | `bn.declare(SeparateBundle(b), {"m": Int})` | A call that declares its outputs |
| `attribute_or<Vector>[POINT](…)` | `bn.typed(attribute_or, Vector)[POINT](…)` | A template called with its types |
| `F[object: "Thing"]()` | `F[object: "Thing"]()` | The same |
| `node.output`, `v.x` | `node.output`, `v.x` | `Member` |
| `n."from"`, `n."Is Valid"` | `getattr(n, "from")` | A member that is no Python name |
| `from`, `in`, `bn` as a name | `from_`, `in_`, `bn_` | Python's keywords and `bn` take a trailing `_` (PEP 8); a name already ending so takes one more (`from_` is `from__`) |
| `inf`, `nan` as names | `bn.ref("inf")` | A name Python would read as the number |
| `c2::relief(…)` | `c2.relief(…)` | Qualified call: `c2` is bound by an `import` or a `bn.use` |
| `c2::"parallel contour 2d"(…)` | `getattr(c2, "parallel contour 2d")(…)` | A graph of a module whose name is no Python name |
| `a \|> f(b)` | `a >> f(b)` | `Pipe` (the right-hand side must be a call) |
| `c ? a : b` | `a if c else b` | `Cond` |
| `+ - * /`, comparisons | the same | `BinOp` |
| `and`, `or`, `not` | the same | `BinOp`, `Not` |
| `xor` | `^` | `BinOp` |
| `u ⋅ v`, `u dot v` | `u @ v` | `BinOp` (dot product: Python's matrix product operator) |
| `u × v`, `u cross v` | `u.cross(v)` | `BinOp`: `.bn` has no method calls, so this form is free |
| `-x` | `-x` | `Neg` |
| `(1.0, 2.0)`, `(LEFT,)`, `()` | the same | `Tuple` |
| `true`, `false`, `inf`, `nan` | `True`, `False`, `inf`, `nan` | Literals (`inf` and `nan` stay names in Python's tree, numbers in Base Node's) |
| `"text"` | `"text"` | `String`; Python's escapes are read, the printer writes the subset both share |

The printer parenthesises by Python's precedence, not `.bn`'s. For example, `|>` binds more
loosely than `or` in `.bn`, but `>>` binds more tightly than comparisons in Python, so the printer
adds whatever parentheses the tree needs.

### 3.4 Refused

The reader refuses every form below, at its place, with a message saying what to write instead:
`for`, `while`, `if` statements, comprehensions, `lambda`, `class`, `try`, `global`, `nonlocal`,
`del`, `assert`, `yield`, `await`, the walrus operator, augmented assignment (`+=`), assignment
to an attribute or a subscript, `*args`, `**kwargs`, f-strings, set literals, dicts outside the
places above (outputs, a record, `bn.declare`, `**{…}`), chained
comparisons (`a < b < c`), `is`, `in`, `%`, `//`, `**`, `<<`, `|`, `&`, `~`, an `import` after the
first graph, a subscript anywhere but right after a call's name or in an annotation, and a
decorator that is not a kind or a call with a body.

So there are no loops, no conditions at build time, and no helper functions run while the tree is
built. `.bn` has none of these either; its templates and nameless graphs remain.

## 4. Costs

- **One reserved name.** `bn` and the `.cross` method. A graph, a local or an input called `bn`
  is written `bn_`, as Python's keywords are (`from_`); in the corpus, `stdlib/sdf2d.bn` has a
  local `bn`, and `stdlib/merge.bn` a graph and an input named `from`.
- **Quoted names of another module's graphs are written in full.** `c2::"parallel contour 2d"(…)`
  becomes `getattr(c2, "parallel contour 2d")(…)`, as a member that is no Python name does. The
  name is kept as written: no key for the host to resolve.
- **Two statements on one line.** `use m as a (x)` is `import m as a; from m import x`, the one place
  where `.pybn` joins two statements with `;`. The reader merges the uses of one line by their
  module; two of the same module on one line that do not make one use are refused.
- **Two syntaxes to keep alike, in two languages.** Every change to the grammar needs a `.pybn`
  form too. The conformance suite must hold each case in both syntaxes.
- **The IDE does not know the nodes.** Pyright will flag every node name as undefined. Stubs
  generated from a host's target (`Math`, `IndexSwitch`…) would give completion for calls and
  named arguments, but not for subscript settings.

## 5. Parsers

- **Python.** The standard library's `ast` gives the tree, and `tokenize` gives the comments.
  There is no new dependency, and nothing is compiled to bytecode or run. `ast.parse` follows the
  Python running it, so the reader pins the grammar it accepts to the white list, which is the same
  on 3.11 to 3.14 (PEP 614 decorators, PEP 695 type parameters from 3.12; to be checked for
  Blender 4.5's Python 3.11).
- **Rust (and wasm).** A hand-written reader, with no dependency: an indentation lexer
  (`lex.rs`), a recursive descent over Python's grammar that gives the parse tree Python's `ast`
  would give (`syntax.rs`), the same white list as the Python reader (`read.rs`) and the same
  printer (`write.rs`). It compiles to `wasm32`. Ruff's parser (`ruff_python_parser`) was not
  taken: it is not on crates.io, and every form it reads would still need checking.
- **The same answers.** On the 1,130 `.bn` files at hand, both printers write the very same
  `.pybn`, and both bring it back to the very same `.bn`; none is refused. On 87 texts that the
  readers refuse, and 32 more around the forms of §6, both give the same message at the same place,
  but for texts that are not Python at all, where Python's own wording of a syntax error may differ.
  `python/tests/fixtures/pybn_forms.bn` holds each form of §6 once.
- **Limits.** The limits of the reference (§7) hold for `.pybn` too, with the messages of `.bn`:
  4 MiB of source, 32 brackets, blocks and prefix operators open at once, an expression 256 high,
  integers up to 2⁶³ − 1 and finite floats.
- **Conformance.** Every `.bn` of `conformance/` has its `.pybn` twin. Both test suites check that
  their printer writes the twin and their reader reads it into the `.bn`'s tree, and that
  `.bn → .pybn → .bn` keeps the tree of every conformance text and fixture.
- **Layout.** The printer breaks a line over 100 characters at its outermost call, tuple or pipe,
  one item per line with a trailing comma, as ruff does. A statement's condition too long for its
  line goes in parentheses, `then`, `if` and `else` on a line each; a decorator too long takes one
  argument per line, and a list of panels too long one panel per line. `.pybn → .bn` keeps the comments, and the
  blank lines where they were.

## 6. Questions settled, and those still open

1. **`use … from "path"`.** Settled: `math = bn.use("lib/math.bn")`, an assignment in the file
   head, rather than the directive in a comment first proposed (`# @use math from "lib/math.bn"`).
   It is in Python's tree, so it is checked at its place like any other form, and it binds the
   name, so an editor sees where `math` in `math.bump(…)` comes from.
2. **A look on a `return`.** Settled: `return bn.look(value, "Label", "#e73", hide=True)`, the
   value first, as `bn.item` and `bn.declare` take it, rather than `return bn.look(…)(value)`.
3. **An empty panel.** Settled: a panel with no input (it holds only outputs, for example) stands
   just before the next panel; when that rule does not give the tree back, the printer writes
   `at=`, the rank of each panel among the items of what holds it, on every panel of the list.
4. **Where it lives.** *Recommendation:* in the core, beside the `.bn` parser and printer, as a
   minor version of the specification. The host libraries (Blender, Blade) get it for free: a
   `.pybn` file opens where a `.bn` does.

## 7. Relation to nodebpy

`.pybn` is **not** nodebpy, and does not aim to read nodebpy files. That is deliberate: Marc does
not want the two projects to converge. They share Python's grammar and nothing else.

| | nodebpy | `.pybn` |
|---|---|---|
| A file is | a Python program, run in Blender | a text, read |
| A node | a generated class per Blender version (`g.Math.truncated_modulo`) | a name the host resolves (`mod`, `Math[WRAP]`) |
| A setting | a keyword argument, a factory or a socket method | the call's brackets, apart from the wires |
| A left-out argument | the Python signature's default, written into the socket | the host's value |
| `>>` | picks "the most compatible socket pair" at run time | the first unnamed argument, as `\|>` |
| Comments and local names | not in the built tree, lost on export | kept |
| Loops and functions while building | yes | no |
| Outside Blender | no (needs `bpy`) | yes (Rust, wasm, Blade) |

A nodebpy file goes into Base Node the way any tree does: run it in Blender, then read the tree as
`.bn` or `.pybn`. That path exists today.
