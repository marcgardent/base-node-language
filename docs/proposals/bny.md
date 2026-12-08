# Proposal: `.bny`, Base Node with a Pythonic layout

**State:** draft, 2026-12-08, for the author's review. Nothing is implemented.

## The idea

[`.pybn`](../studies/pybn.md) tried to make Base Node *valid Python*, and every form that Python
cannot say became plumbing (`bn.frame`, `bn.look`, `bn.typed`…). `.bny` takes the other road: it is
**not Python**. It is `.bn` itself, its grammar, its calls, its settings, its templates, with
Python's *look* where Python's look costs nothing:

| `.bn` | `.bny` | Why |
|---|---|---|
| `{ … }` blocks | a line ending with `:`, then an indented body | the shape every Python reader knows |
| `\|>` | `>>` | the author's choice; Python's own operator for "send to" in many libraries |
| `// comment` | `# comment` | Python's comment |
| `"doc"` first statement | `"""doc"""` | Python's docstring, multi-line when needed |
| `c ? a : b` | `a if c else b` | Python's conditional expression |
| `true`, `false` | `True`, `False` | Python's booleans |
| `"Note" #tomato {}` | `"Note" color(tomato): pass` | Python's empty block |
| `#teal`, `#e07030` (frames, looks) | `color(teal)`, `color("#e07030")` | `#` now starts a comment |

Everything else is written as in `.bn`, unchanged: `name: value` for named arguments, `@` for looks,
`in 2..` for bounds, `[…]` for settings, `<T>` for templates, `::` for modules, `.` for outputs,
`->` for outputs, `⋅`/`×`/`and`/`or`/`xor`/`not`, `use`, `graph`, `return`, `_`.

### Principles

1. **One syntax tree.** A `.bny` text reads to the very tree its `.bn` reads to, and prints back from
   it. `.bn → .bny → .bn` gives the same text, comments and layout included, and the other way round.
   `.bny` adds no meaning, no node, no operator: what `.bn` cannot say, `.bny` cannot either.
2. **Not Python.** No Python tool runs or checks a `.bny`. It borrows Python's look, not its rules:
   precedence, names, keywords are `.bn`'s. A form Python would write differently stays as `.bn`
   writes it when the Python form would hide what the graph means (named outputs as dicts,
   `name=value` arguments, `def` for graphs: all refused, see [Not adopted](#not-adopted)).
3. **One spelling.** Each form has one way to be written in `.bny`, as in `.bn`: the formatter prints
   it, the reader refuses the others with a hint (`true` → `write True`).
4. **Shared grammar.** The expression grammar, calls, settings, parameters and templates are `.bn`'s,
   token for token. Only the lexer (comments, indentation, `>>`, `"""`, booleans) and the forms with
   a block or a ternary differ. A new expression form in `.bn` is a `.bny` form for free; a new block
   form needs its indented spelling. This is the cost `.pybn` could not keep down.

## Side by side

Each pair below is `.bn` then `.bny`, as the printer would print them (4-space indentation,
100 columns). The `.bny` blocks are fenced as `python`, for the colors only.

### Tuple tiles

From `base-node-for-blender/examples/tuple_tiles.bn`.

```bn
// Tuples choose the type: no input_type and no data_type is written for the switches below.
geometry graph "tuple tiles"(count: Int = 14 in 2.., phase: Float = 0.0 in 0.0..1.0) -> Geometry {
  "A board of tiles: their colours and sizes are tuples"
  p = Position()
  // A checker of cells, by the index of each point of the Grid
  cell = mod(Index(), count) + floor(Index() / count)
  r = length(CombineXYZ(x: p.x, y: p.y))
  "Colours" #teal {
    tint = IndexSwitch(
      mod(cell, 4.0),
      (1.0, 0.3, 0.04, 1.0),
      (0.02, 0.5, 0.75, 1.0),
      (1.0, 0.72, 0.06, 1.0),
      (0.75, 0.06, 0.24, 1.0))
    shade = Mix(factor: Clamp(value: r * 0.42 - 0.1), a: tint, b: (0.04, 0.05, 0.08, 1.0))
  }
  // Tall in the middle, flat around: a Vector Switch
  size = r < 1.15 ? (0.2, 0.2, 0.5) : (0.24, 0.24, 0.08)
  lift = sin(phase * 6.283185 - r * 2.6) * 0.12 @ "Lift" #e07030
  return Grid(size_x: 3.9, size_y: 3.9, vertices_x: count, vertices_y: count)
    |> StoreNamedAttribute[FLOAT_COLOR](name: "tint", value: shade)
    |> SetPosition(offset: CombineXYZ(z: lift))
    |> InstanceOnPoints(instance: Cube(size: (1.0, 1.0, 1.0)), scale: size)
    |> RealizeInstances()
    |> SetMaterial(material: TupleTiles)
}
```

```python
# Tuples choose the type: no input_type and no data_type is written for the switches below.
geometry graph "tuple tiles"(count: Int = 14 in 2.., phase: Float = 0.0 in 0.0..1.0) -> Geometry:
    """A board of tiles: their colours and sizes are tuples"""
    p = Position()
    # A checker of cells, by the index of each point of the Grid
    cell = mod(Index(), count) + floor(Index() / count)
    r = length(CombineXYZ(x: p.x, y: p.y))
    "Colours" color(teal):
        tint = IndexSwitch(
            mod(cell, 4.0),
            (1.0, 0.3, 0.04, 1.0),
            (0.02, 0.5, 0.75, 1.0),
            (1.0, 0.72, 0.06, 1.0),
            (0.75, 0.06, 0.24, 1.0))
        shade = Mix(factor: Clamp(value: r * 0.42 - 0.1), a: tint, b: (0.04, 0.05, 0.08, 1.0))
    # Tall in the middle, flat around: a Vector Switch
    size = (0.2, 0.2, 0.5) if r < 1.15 else (0.24, 0.24, 0.08)
    lift = sin(phase * 6.283185 - r * 2.6) * 0.12 @ "Lift" color("#e07030")
    return Grid(size_x: 3.9, size_y: 3.9, vertices_x: count, vertices_y: count)
        >> StoreNamedAttribute[FLOAT_COLOR](name: "tint", value: shade)
        >> SetPosition(offset: CombineXYZ(z: lift))
        >> InstanceOnPoints(instance: Cube(size: (1.0, 1.0, 1.0)), scale: size)
        >> RealizeInstances()
        >> SetMaterial(material: TupleTiles)
```

The pipe needs no parentheses to span lines: in `.bny`, a line indented further than the line before
it, when that line opened no block, continues its statement ([Layout](#layout)).

### Frames, continued frames, a note

Trimmed from `sdf_collision.bn` (Cartesian Caramel's Everyday Nodes, CC0), where two frames are
opened twice. Plus a frame with no title and a note, the two other frame forms.

```bn
geometry graph "SDF Collision"(geometry: Geometry, Normal: Vector, Friction: Float = 0.5) -> Geometry {
  velocity = NamedAttribute(name: "velocity", data_type: FLOAT_VECTOR)
  "New Velocity" {
    v = velocity.attribute + Normal @ hide
  }
  "Tangent Impulse" {
    impulse = length(v) * Friction @ hide
  }
  "Tangent" #teal {
    tangent = normalize(v - Normal) @ hide
  }
  "Tangent Impulse" .. {
    push = tangent * impulse @ hide
  }
  "New Velocity" .. {
    out = v - push @ hide
  }
  {
    lifted = out * 2.0
  }
  "Check the scale" #tomato {}
  return geometry |> StoreNamedAttribute(name: "velocity", value: lifted, data_type: FLOAT_VECTOR)
}
```

```python
geometry graph "SDF Collision"(geometry: Geometry, Normal: Vector, Friction: Float = 0.5) -> Geometry:
    velocity = NamedAttribute(name: "velocity", data_type: FLOAT_VECTOR)
    "New Velocity":
        v = velocity.attribute + Normal @ hide
    "Tangent Impulse":
        impulse = length(v) * Friction @ hide
    "Tangent" color(teal):
        tangent = normalize(v - Normal) @ hide
    "Tangent Impulse" ..:
        push = tangent * impulse @ hide
    "New Velocity" ..:
        out = v - push @ hide
    "":
        lifted = out * 2.0
    "Check the scale" color(tomato): pass
    return geometry >> StoreNamedAttribute(name: "velocity", value: lifted, data_type: FLOAT_VECTOR)
```

A frame is its title then `:`. A frame with no title is `"":`, a frame whose label is empty, which
is what Blender shows. A note, a frame with no node, is `pass` after its `:`, on its line.

### Nested repeat and foreach

From `conformance/all_features.bn`, with a `foreach` inside a `repeat`.

```bn
geometry graph zones(geometry: Geometry, n: Int) -> (Geometry: Geometry, Sum: Float) {
  r = repeat(n, mesh: geometry, sum: 0.0) -> {
    top = Position().z >= sum
    extruded = ExtrudeMesh(mesh, selection: top, offset_scale: 0.1)
    return (mesh: extruded.mesh, sum: sum + 0.1)
  }
  table = repeat(n, total: 0.0) -> {
    columns = repeat(n, s: total) -> {
      return s + iteration
    }
    faces = foreach[FACE](r.mesh, lift: total) -> {
      return (height: Position().z * lift + index)
    }
    return columns + faces.height
  }
  return (Geometry: r.mesh, Sum: table)
}
```

```python
geometry graph zones(geometry: Geometry, n: Int) -> (Geometry: Geometry, Sum: Float):
    r = repeat(n, mesh: geometry, sum: 0.0):
        top = Position().z >= sum
        extruded = ExtrudeMesh(mesh, selection: top, offset_scale: 0.1)
        return (mesh: extruded.mesh, sum: sum + 0.1)
    table = repeat(n, total: 0.0):
        columns = repeat(n, s: total):
            return s + iteration
        faces = foreach[FACE](r.mesh, lift: total):
            return (height: Position().z * lift + index)
        return columns + faces.height
    return (Geometry: r.mesh, Sum: table)
```

`-> {` becomes `:`. The zone stays a value bound by `=`, which `.pybn` lost.

### A nameless graph (closure)

```bn
geometry graph ripple(geometry: Geometry, amp: Float = 0.2) -> Geometry {
  wave = graph(t: Float) -> Float {
    return sin(t * 6.283185) * amp
  }
  h = wave(t: length(Position()))
  return geometry |> SetPosition(offset: CombineXYZ(z: h))
}
```

```python
geometry graph ripple(geometry: Geometry, amp: Float = 0.2) -> Geometry:
    wave = graph(t: Float) -> Float:
        return sin(t * 6.283185) * amp
    h = wave(t: length(Position()))
    return geometry >> SetPosition(offset: CombineXYZ(z: h))
```

### Panels

```bn
geometry(is_modifier: true) graph scatter(
    geometry: Geometry,
    "Size"(description: "Scale controls") {
      scale: Float = 1.0,
      "Random"(default_closed: true) {
        enable: Bool(is_panel_toggle: true),
        scale as random_scale: Float = 0.2 in 0.0..1.0
      }
    }
) -> Geometry {
  return DistributePointsOnFaces(geometry, seed: 3).points
}
```

```python
geometry(is_modifier: True) graph scatter(
    geometry: Geometry,
    "Size"(description: "Scale controls") {
        scale: Float = 1.0,
        "Random"(default_closed: True) {
            enable: Bool(is_panel_toggle: True),
            scale as random_scale: Float = 0.2 in 0.0..1.0
        }
    }
) -> Geometry:
    return DistributePointsOnFaces(geometry, seed: 3).points
```

Panels keep their braces: they sit inside the parentheses of the signature, where Python itself
gives indentation no meaning. See [question 4](#open-questions).

### Named outputs, declared outputs, templates, a ternary chain

```bn
geometry graph attribute_or<T: Float | Vector | Color>(name: String, fallback: T) -> (value: T) {
  a = NamedAttribute[T](name: name)
  return (value: Switch[T](switch: a.exists, false_: fallback, true_: a.attribute))
}

geometry graph rest(geometry: Geometry, w: Float) -> (offset: Vector, "Is Valid": Bool) {
  b = SeparateBundle(geometry.bundle) -> (offset: Vector, "Is Valid": Bool)
  fallback = attribute_or<Vector>("rest", Position())
  picked = w > 1.0 ? b.offset : w < 0.0 ? fallback.value : (0.0, 0.0, 0.0)
  return (offset: picked, "Is Valid": b."Is Valid" and true)
}
```

```python
geometry graph attribute_or<T: Float | Vector | Color>(name: String, fallback: T) -> (value: T):
    a = NamedAttribute[T](name: name)
    return (value: Switch[T](switch: a.exists, false_: fallback, true_: a.attribute))

geometry graph rest(geometry: Geometry, w: Float) -> (offset: Vector, "Is Valid": Bool):
    b = SeparateBundle(geometry.bundle) -> (offset: Vector, "Is Valid": Bool)
    fallback = attribute_or<Vector>("rest", Position())
    picked = b.offset if w > 1.0 else fallback.value if w < 0.0 else (0.0, 0.0, 0.0)
    return (offset: picked, "Is Valid": b."Is Valid" and True)
```

`.bn` chains its ternaries in the last branch, `.bny` in the `else`, the same tree. A long one
spreads one branch per line:

```bn
  blended = valid and length(u - v) > 0.001
    ? normalize(u × v) * smooth_min(a, b, 0.1) + (0.0, 0.0, 1.0)
    : (a > 0.0 ? u : v) * smooth_max(a, b, 0.1) - (0.0, 0.0, 1.0)
```

```python
    blended = normalize(u × v) * smooth_min(a, b, 0.1) + (0.0, 0.0, 1.0)
        if valid and length(u - v) > 0.001
        else (u if a > 0.0 else v) * smooth_max(a, b, 0.1) - (0.0, 0.0, 1.0)
```

### File head and uses

```bn
// @module waves
// @edition 2026
use curves2d as c2
use math (bump)

geometry graph relief(curve: Geometry, height: Float = 0.4) -> Geometry {
  h = bump(length(Position()) / 3.0, 0.5, 0.2) * height
  return curve
    |> SetPosition(offset: CombineXYZ(z: h))
    |> c2::"parallel contour 2d"(offset: 0.05)
}
```

```python
# @module waves
# @edition 2026
use curves2d as c2
use math (bump)

geometry graph relief(curve: Geometry, height: Float = 0.4) -> Geometry:
    h = bump(length(Position()) / 3.0, 0.5, 0.2) * height
    return curve
        >> SetPosition(offset: CombineXYZ(z: h))
        >> c2::"parallel contour 2d"(offset: 0.05)
```

Directives keep their form, `# @name value`. A `use` imports a `.bn` or a `.bny` module alike: the
module is a tree, whichever spelling it is written in.

## The rules

### Layout

- **Blocks.** A graph, a frame, a call with a body and a nameless graph open a block with a `:` at
  the end of their line. Its body is the lines that follow, indented one level further; the block
  ends at the first line back at the opener's level or less. An empty block is `pass`, written on the
  opener's line (a note: `"To Adjust" color(tomato): pass`).
- **Indentation.** 4 spaces a level. A tab is refused (`indent with spaces`), and so is an indent
  that matches no open level (`unindent does not match any outer level`, Python's message).
- **Continuation.** Inside `(…)`, `[…]`, `{…}` and `<…>`, line breaks and indentation mean nothing, as
  in Python. Outside them, a line indented further than the line before it, when that line did not
  end with `:`, continues the statement: this is how a pipe, an operator chain and a ternary break
  over lines, without Python's parentheses or `\`.
- **Width.** 100 columns, as `.bn`; the layout rules of `.bn` [5.1](../../spec/reference.md#51-canonical-layout)
  apply, with 4 spaces where `.bn` puts 2, `>> ` where it puts `|> `, and `if` / `else` lines where it
  puts `?` / `:` lines.

### Lexical

- `#` starts a comment, to the end of the line, outside a string. `//` is not a comment (`write # for
  a comment`).
- `"""…"""` is a string that may span lines; it is the docstring's spelling, and only the docstring
  takes it. Its text is dedented as Python's `inspect.cleandoc` does. The printer writes it on one
  line when the text holds no line break.
- `True` and `False` are the booleans. `true` and `false` are refused with a hint; as names they stay
  reserved, so that a text moves between `.bn` and `.bny` without a rename.
- `if`, `else` and `pass` are reserved words in `.bny`, beside `.bn`'s. A `.bn` name `if`, `else` or
  `pass` takes a trailing `_` in `.bny`, as a socket named like a reserved word does in `.bn`.
- `>>` is the pipe. `|>` and `?` are refused with a hint.

### Colors

A frame's or a look's color is `color(name)` or `color("#rgb")` / `color("#rrggbb")`: `#teal` →
`color(teal)`, `#e07030` → `color("#e07030")`. `color` is a word only there: after a frame's title or
in a look, never a call.

### Precedence

`.bn`'s, unchanged: loosest first `if … else`, `>>`, `or xor`, `and`, `not`, comparisons, `+ -`,
`* / ⋅ ×`, unary `-`, `.socket`. Python binds `>>` tighter than the comparisons; `.bny` does not, so
that the tree stays `.bn`'s. `a < b >> f()` is `(a < b) >> f()` in `.bny` and `a < (b >> f())` in
Python: the printer writes the parentheses there anyway ([question 6](#open-questions)).

### Files and tools

- The extension is `.bny`. It is taken only by Binary II, an Apple II archive format long gone: no
  clash in practice. `.bnpy` is free but reads too close to the abandoned `.pybn`; `.bnp`, `.bns` and
  `.pbn` are taken by live formats.
- The Python and Rust packages read and print both spellings: `parse(text, syntax="bny")`, `print(tree,
  syntax="bny")`, the formatter choosing by the file's extension, and a conversion `bn fmt --to bny` /
  `--to bn`.
- The conformance corpus gets a `.bny` twin of each text, read to the same tree, printed back
  unchanged.
- The TextMate grammar gets a `source.bny` scope. On GitHub, `*.bny linguist-language=Python` in
  `.gitattributes` colors it as Python meanwhile, which fits it well (see the samples above).
- Versioning: `.bny` adds a spelling and changes nothing of `.bn`; a minor version of the
  specification (1.1.0) and of the packages.

## Not adopted

Each of these was weighed and left out, because it would hide what the graph says, or need a tree
`.bn` does not have.

| Python form | Why not |
|---|---|
| `name=value` arguments | `=` binds a name in `.bn`; `:` is also how parameters, outputs and options name things. One sign for "named", everywhere |
| `{"mesh": g}` for named outputs | every name becomes a quoted string; `(mesh: g)` is the record |
| `def name(…):` for graphs | a graph has a kind (`geometry graph`) and may be nameless and bound by `=`; `def` says neither |
| `lambda` | one expression only; a nameless graph holds statements |
| `import` / `from … import` | a `use` runs nothing and may name a file; `import` would promise Python's semantics. `use` already reads well |
| `'single quotes'` | a second spelling of the same string |
| `None` for an empty item | `_` says "nothing plugged here"; `None` reads as a value |
| `**`, `%`, `//` | operators `.bn` does not have (`pow`, `mod`, `floor` are calls); `.bny` adds no tree |
| `0 < x < 1` chains | Python reads `and`; `.bn` refuses it; adding it would be a new form of the tree |
| `@` at line start (decorators) | `@` is the look, after a value; a decorator has nothing to decorate in a graph |

## Open questions

1. **Extension `.bny`?** Recommended: yes (only clash: a dead Apple II format).
2. **Hex colors: `color("#e07030")`, `color(0xe07030)` or `color(e07030)`?** Recommended: the string,
   which reads like `.bn` and CSS; `0x…` is Python but loses the short `#e73`, and a bare `e07030`
   breaks on a color starting with a digit.
3. **Frame with no title: `"":`, or a word `frame:`?** Recommended: `"":`, no new word, and it is
   what Blender shows (a frame with an empty label). 20 texts of the corpus have one.
4. **Panels: keep `{ }` inside the signature, or indent them there?** Recommended: keep the braces.
   Inside parentheses, Python gives layout no meaning either; an indented panel would make `.bny` read
   indentation inside brackets, the one place where Python does not, and drop the commas of some
   parameters but not others.
5. **`a if c else b` instead of `c ? a : b`?** Recommended: yes, it is Python's and reads as English;
   but it moves the condition to the middle, where `.bn` (and a Switch node) puts it first. Judge on
   the `rest` and `blended` samples above.
6. **Parentheses around a comparison piped with `>>`**, which Python would group the other way?
   Recommended: the printer always writes them, `(a < b) >> f()`, so that no Python reader misreads
   it; the reader still takes `.bn`'s precedence.
7. **`True`/`False` with `true`/`false` refused?** Recommended: yes, one spelling.
8. **4 spaces and 100 columns?** Recommended: 4 spaces (PEP 8, and the indentation is now the block,
   it must be seen), 100 columns as `.bn`, so that both spellings break the same lines.
9. **Docstring only in `"""…"""`?** Recommended: yes, and only the docstring; a description in
   options stays a one-line string, with `\n`.
