# `.pybn`: Base Node in Python's syntax, read and never run — proposal

**State:** proposal, first version, 2026-12-07, for Marc to decide. Nothing in the language, the
parsers or the conformance suite changes with this document.

**Question.** Python is what Blender users and language models already write. Can Base Node take
Python's *syntax* without taking Python's *execution*: a text that every Python editor, highlighter
and formatter accepts, but that a reader turns into the same syntax tree as a `.bn`, with the same
meaning, the same limits and the same safety?

**Short answer.** Yes, for nearly all of the language. A `.pybn` file is a module that Python's own
grammar parses (checked with CPython 3.14's `ast.parse` on the examples below), restricted to a
white list of forms. Each form maps one to one onto a node of the core's syntax tree
(`python/base_node/ast.py`). Python's semantics play no part. A name is a name, as it is in `.bn`,
and the host gives it its meaning, so `.pybn` needs nothing from nodebpy or any other Python library.
Three things need a decision: the reserved helper names (§4), how to write a named setting (§3.3),
and how to call a template with explicit types (§6).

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

The `.bn` text is 28 lines and the `.pybn` text 33. `ruff format --line-length 100` leaves the
`.pybn` unchanged.

## 3. The mapping

### 3.1 File and graph

| `.bn` | `.pybn` | Tree |
|---|---|---|
| `// comment`, `// @module waves` | `# comment`, `# @module waves` | Comments and the file head, kept where they are |
| `use curves2d as c2` | `import curves2d as c2` | `Use` |
| `use math (bump)` | `from math import bump` | `Use` with symbols |
| `use math from "lib/math.bn"` | `import math  # from "lib/math.bn"`? | open question, §6 |
| `geometry graph relief(…) -> Geometry {` | `@geometry` + `def relief(…) -> Geometry:` | `Graph`: the decorator is the kind |
| `geometry(is_tool: true) graph …` | `@geometry(is_tool=True)` | Graph options: named arguments of the decorator |
| `graph "tuple tiles"(…)` | `@geometry("tuple tiles")` + `def tuple_tiles(…)` | A quoted name: the decorator's one positional argument; the function's name is its key |
| `"Docstring"` (first statement) | `"""Docstring"""` | Docstring |
| `count: Int = 14 in 2..` | `count: Int[2:] = 14` | `Param`: the range is a slice on the type |
| `d: Float(subtype: DISTANCE) = 1.0 in 0.0..` | `d: Float(subtype=DISTANCE)[0.0:] = 1.0` | Type options, then the range |
| `"Scale" as random_scale: Float` | `random_scale: Float(name="Scale")`? | open question, §6 |
| `-> (mesh: Geometry, centers: Geometry)` | `-> Out[mesh: Geometry, centers: Geometry]` | Named outputs, as slices |
| Panels `"Size"(…) { … }` | none yet | open question, §6 |
| `<T: Float \| Vector>` | `def f[T: (Float, Vector)](…)` (PEP 695) | `TypeParam` |

### 3.2 Statements

| `.bn` | `.pybn` | Tree |
|---|---|---|
| `x = expr` | `x = expr` | `Assign` |
| `return expr` | `return expr` | `Return` |
| `return (a: e1, b: e2)` | `return outputs(a=e1, b=e2)` | `Return` of a `Record` |
| `"Title" #teal { … }` | `with frame("Title", color=teal):` | `Frame` |
| `"Title" .. { … }` | `with frame("Title", more=True):` | Continued `Frame` |
| `"Note" #teal {}` | `with frame("Note", color=teal): pass` | Empty `Frame` |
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
| `F[ADD, use_clamp: true](…)` | `F[ADD, use_clamp: True](…)` | Named settings, written as slices; open question, §6 |
| `F[object: "Thing"]()` | `F[object: "Thing"]()` | The same |
| `node.output`, `v.x` | `node.output`, `v.x` | `Member` |
| `c2::relief(…)` | `c2.relief(…)` | Qualified call: `c2` is bound by an `import` |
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
| `expr @ "Label" #e07030 hide mute` | `look(expr, "Label", color="#e07030", hide=True, mute=True)` | `Look` |

The printer parenthesises by Python's precedence, not `.bn`'s. For example, `|>` binds more
loosely than `or` in `.bn`, but `>>` binds more tightly than comparisons in Python, so the printer
adds whatever parentheses the tree needs.

### 3.4 Refused

The reader refuses every form below, at its place, with a message saying what to write instead:
`for`, `while`, `if` statements, comprehensions, `lambda`, `class`, `try`, `global`, `nonlocal`,
`del`, `assert`, `yield`, `await`, the walrus operator, augmented assignment (`+=`), assignment
to an attribute or a subscript, `*args`, `**kwargs`, f-strings, dict and set literals, chained
comparisons (`a < b < c`), `is`, `in`, `%`, `//`, `**`, `<<`, `|`, `&`, `~`, an `import` after the
first graph, a subscript anywhere but right after a call's name or in an annotation, and a
decorator that is not a kind or a call with a body.

So there are no loops, no conditions at build time, and no helper functions run while the tree is
built. `.bn` has none of these either; its templates and nameless graphs remain.

## 4. Costs

- **Reserved names.** `.pybn` needs a few helper names that `.bn` writes with punctuation:
  `outputs`, `frame`, `look`, `Out` and the `.cross` method. A node, a graph or a module with one
  of these names cannot be called by it in `.pybn`. `.bn` reserves only its keywords. Today's
  targets have no node with these names (to be checked on the 1,161 local `.bn` files, as the
  games proposal did).
- **Quoted names are written by their key.** `c2::"parallel contour 2d"(…)` becomes
  `c2.parallel_contour_2d(…)`. The reader gives the host the key and the host resolves it. Two
  graphs of a module whose names share one key cannot both be called from `.pybn`.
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
- **Rust (and wasm).** My recommendation is a hand-written parser for the white list, like the
  `.bn` one: an indentation lexer and a recursive descent over about 25 forms. It gives the same
  errors and limits as `.bn`, and compiles to wasm with nothing more. Ruff's parser
  (`ruff_python_parser`) would read full Python, but it is not published on crates.io (it would
  be a git dependency), and every form it accepts would still need checking against the list.
- **Conformance.** Every case in `conformance/` gets a `.pybn` twin. Two checks run on every twin:
  CPython's `ast.parse` must accept it, so it stays valid Python, and `ruff format` must leave it
  unchanged.

## 6. Open questions, each with a recommendation

1. **Named settings.** `F[ADD, use_clamp: True]` is valid Python, but `ruff format` prints the
   slice as `use_clamp:True`, with no space. *Recommendation:* keep it and print what ruff prints,
   so formatting stays a no-op. The other spellings (a dict in the brackets, a second call) read
   worse.
2. **Reserved helper names.** *Recommendation:* `outputs`, `frame`, `look`, `Out`, all lowercase
   but `Out`, and list them in the reference. Count first how often they occur in today's corpus.
3. **`use … from "path"`.** Python cannot import from a path. *Recommendation:* a directive in the
   file head, `# @use math from "lib/math.bn"`, which the reader turns into the same `Use`.
4. **Input keys (`"Scale" as random_scale`) and panels.** *Recommendation:* a `name="Scale"`
   option on the type, and panels as `with panel("Size", …):` blocks in the docstring's place, at
   the top of the body. Both need a trial on `erosion.bn`, which has panels.
5. **A template called with explicit types** (`attribute_or<Vector>(…)`). Python's brackets
   already hold the settings. *Recommendation:* refuse it in the first version. The host infers the
   type when the call writes none.
6. **Where it lives.** *Recommendation:* in the core, beside the `.bn` parser and printer, as a
   minor version of the specification. It adds a reader and a printer, and no `.bn` text changes
   meaning. The host libraries (Blender, Blade) get it for free.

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
