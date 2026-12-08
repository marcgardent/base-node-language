# Study: `.pybn`, Base Node in Python's syntax — a dead end

**State:** closed, 2026-12-08. Not kept: the author refuses to carry a second syntax. The work,
proposal, code and tests, is kept on the branch
[`experimental/pybn`](https://github.com/marcgardent/base-node-language/tree/experimental/pybn)
of this repository, and was taken out of `main`; nothing of it goes further.

## The question

Python is what Blender users, IDEs and language models already write. Could Base Node take
Python's *syntax* without Python's *execution*: a `.pybn` text that every Python tool accepts, but
that a reader turns into the very syntax tree of a `.bn`, never run?

## What was built

A reader and a printer, in Python and in Rust (wasm included), giving the same text and the same
errors: about 6,400 lines of code, plus tests and a `.pybn` twin of each conformance text. Every
`.bn` tree has its `.pybn` and comes back from it unchanged: 1,130 files of the corpus, examples
and standard library round trip, comments and layout included. Technically, it works.

## Why it is not kept

Python has no block expression, no annotation after a value, no pipe of its own and no type
arguments. Each of these becomes a helper of a `bn` toolbox (`bn.frame`, `bn.look`, `bn.typed`,
`bn.declare`, `bn.item`, `bn.use`…), a decorator, a `with`, or a quoted string. The sections below
show it form by form: the `.pybn` is always longer and reads as plumbing, the meaning of the graph
hidden behind the helpers. And the cost does not stop at the code: every change to the grammar
would need a `.pybn` form too, in two languages, for ever.

A bridge that degrades every form is not worth a second language. If Base Node is to feel closer
to Python, it should be in `.bn` itself, with no compromise on what `.bn` says well: a possible
next study, not started.

## Side by side

Each section shows a short graph, taken from or modelled on the corpus, as `.bn` then as the
`.pybn` the branch `experimental/pybn` prints, and says what the reader loses. Every pair is what
that branch prints, both ways: its Python and Rust tests check it.

## A graph and its inputs

```bn
geometry graph "Tile Grid"(size: Float = 1.0 in 0.0.., "Group ID": Int) -> Geometry {
  return Grid(size_x: size, size_y: size)
}
```

```python
@geometry("Tile Grid")
def tile_grid(*, size: Float[0.0:] = 1.0, group_id: Int("Group ID")) -> Geometry:
    return Grid(size_x=size, size_y=size)
```

The name is written twice when it is no Python name: once as Blender shows it, in the decorator,
once as its key, `tile_grid`, which Python needs for the function. A quoted input does the same,
`group_id: Int("Group ID")`. A range moves from the default to the type, `Float[0.0:]`, Python's
slice.

## Named outputs and a record

```bn
geometry graph split(g: Geometry) -> (mesh: Geometry, "Is Valid": Bool) {
  return (mesh: g, "Is Valid": true)
}
```

```python
@geometry
def split(g: Geometry) -> {"mesh": Geometry, "Is Valid": Bool}:
    return {"mesh": g, "Is Valid": True}
```

Outputs and records become dicts: every name is a quoted string, even `mesh`.

## The pipe

```bn
geometry graph hud(size: Float = 3.6) -> Geometry {
  return Grid(size_x: size, size_y: size).mesh
    |> SetMaterial(material: Hud)
    |> SetShadeSmooth()
    |> Transform(translation: (0.0, 0.0, size * 0.5))
}
```

```python
@geometry
def hud(size: Float = 3.6) -> Geometry:
    return (
        Grid(size_x=size, size_y=size).mesh
        >> SetMaterial(material=Hud)
        >> SetShadeSmooth()
        >> Transform(translation=(0.0, 0.0, size * 0.5))
    )
```

`|>` is `>>`, which binds more tightly in Python: a long chain needs parentheses around it to break
over lines.

## A frame

```bn
shader(material: true) graph Sand() -> (surface: Shader) {
  "Grain" #e73 {
    n = NoiseTexture(scale: 40.0)
  }
  {
    rough = n.fac * 0.9
  }
  .. {
    bsdf = PrincipledBSDF(base_color: n.color, roughness: rough)
  }
  return (surface: bsdf)
}
```

```python
@shader(material=True)
def Sand() -> {"surface": Shader}:
    with bn.frame("Grain", "#e73"):
        n = NoiseTexture(scale=40.0)
    with bn.frame():
        rough = n.fac * 0.9
    with bn.frame(...):
        bsdf = PrincipledBSDF(base_color=n.color, roughness=rough)
    return {"surface": bsdf}
```

A block becomes `with bn.frame(…):`, one more indentation level, a helper call, and `...` for a
frame continued.

## A look

```bn
geometry graph wave(geometry: Geometry, t: Float) -> Geometry {
  p = Position() @ hide
  h = sin(p.x + t) * 0.2 @ "Height" #e07030
  return SetPosition(geometry, offset: CombineXYZ(z: h)) @ "End"
}
```

```python
@geometry
def wave(geometry: Geometry, t: Float) -> Geometry:
    p: bn.look(hide=True) = Position()
    h: bn.look("Height", "#e07030") = sin(p.x + t) * 0.2
    return bn.look(SetPosition(geometry, offset=CombineXYZ(z=h)), "End")
```

`@ "Label" #color hide` after the value becomes a type annotation before it, `x: bn.look(…) = …`; on
a return, a call around the value. The color is a string.

## repeat, simulate, foreach

```bn
geometry graph table(n: Int, mesh: Geometry) -> Float {
  rows = repeat(n, total: 0.0) -> {
    return total + iteration
  }
  e = foreach[FACE](mesh, centre: Position()) -> {
    return (double: index * 2.0)
  }
  return rows + e.double
}
```

```python
@geometry
def table(n: Int, mesh: Geometry) -> Float:
    @repeat(n, total=0.0)
    def rows():
        return total + iteration
    @foreach[FACE](mesh, centre=Position())
    def e():
        return {"double": index * 2.0}
    return rows + e.double
```

A zone is an expression in `.bn`, bound by `=`. Python has no block expression: it becomes a
decorated function whose name is the bound name, and the body's items (`total`, `iteration`,
`index`) appear out of nowhere, as in `.bn`, but now inside a `def` that takes no parameters.

## A nameless graph (closure)

```bn
geometry graph tri(step: Int = 4) -> Bundle {
  smooth = graph(geometry: Geometry) -> Geometry {
    return Triangulate(geometry)
  }
  return make_bundle(closure: smooth, step: step)
}
```

```python
@geometry
def tri(step: Int = 4) -> Bundle:
    def smooth(geometry: Geometry) -> Geometry:
        return Triangulate(geometry)
    return make_bundle(closure=smooth, step=step)
```

`smooth = graph(…) -> … { … }` becomes a nested `def smooth(…)`. Close to Python's own idea, but the
graph is no longer visibly a value bound by `=`. A Python `lambda` holds one expression only, no
statement, so it is not offered.

## Panels

```bn
geometry(is_modifier: true) graph scatter(
    geometry: Geometry,
    "Size" {
        scale: Float = 1.0,
        "Random"(default_closed: true) {
            seed: Int
        }
    }
) -> Geometry {
  return DistributePointsOnFaces(geometry, seed: seed).points
}
```

```python
@geometry(
    is_modifier=True,
    panels=[bn.panel("Size"), bn.panel(("Size", "Random"), default_closed=True)],
)
def scatter(
    *,
    geometry: Geometry,
    scale: Float(panel="Size") = 1.0,
    seed: Int(panel=("Size", "Random")),
) -> Geometry:
    return DistributePointsOnFaces(geometry, seed=seed).points
```

The tree of panels is gone from the signature: Python's parameters are a flat list. The panels are
declared in the decorator, and each input names its own, `panel=("Size", "Random")`. Where the
inputs do not say where a panel stands, each panel takes `at=`, its rank.

## Settings, templates, declared outputs

```bn
geometry graph rest(geometry: Geometry) -> Vector {
  b = SeparateBundle(geometry.bundle) -> (offset: Vector, "Is Valid": Bool)
  a = Attribute[POINT, attribute_name: "rest"]()
  return b."Is Valid" ? attribute_or<Vector>[POINT]("rest", a.vector) : b.offset
}
```

```python
@geometry
def rest(geometry: Geometry) -> Vector:
    b = bn.declare(SeparateBundle(geometry.bundle), {"offset": Vector, "Is Valid": Bool})
    a = Attribute[POINT, attribute_name: "rest"]()
    return (
        bn.typed(attribute_or, Vector)[POINT]("rest", a.vector)
        if getattr(b, "Is Valid")
        else b.offset
    )
```

Settings keep their brackets, but `name: value` inside a subscript is a slice in Python. `<Vector>`
has no Python spelling: `bn.typed(f, Vector)`. A call that declares its outputs is wrapped in
`bn.declare`. A member that is no Python name is `getattr(b, "Is Valid")`. `c ? a : b` reads
backwards, `a if c else b`.

## Arguments

```bn
geometry graph bake(geometry: Geometry, h: Float) -> Float {
  b = Bake(Geometry: geometry, h(attribute_domain: FACE): h)
  return unit_convert(from: b.h, "Is Valid": true)
}
```

```python
@geometry
def bake(geometry: Geometry, h: Float) -> Float:
    b = Bake(Geometry=geometry, h=bn.item(h, attribute_domain=FACE))
    return unit_convert(from_=b.h, **{"Is Valid": True})
```

An argument with options is wrapped in `bn.item`. A socket named by a Python keyword takes a
trailing `_` (`from_=`), and one that is no Python name goes into `**{"…": …}`.

## Operators

```bn
geometry graph angle(u: Vector, v: Vector, a: Bool, b: Bool) -> Float {
  return a xor b ? atan2(length(u × v), u ⋅ v) : 0.0
}
```

```python
@geometry
def angle(u: Vector, v: Vector, a: Bool, b: Bool) -> Float:
    return atan2(length(u.cross(v)), u @ v) if a ^ b else 0.0
```

`xor` is `^`, `⋅` is `@` (Python's matrix product), and `×` a method, `u.cross(v)`.

## Uses

```bn
use curves2d as c2 (relief)
use math as m from "lib/math.bn"

geometry graph g(c: Geometry) -> Geometry {
  return c2::"parallel contour 2d"(relief(c), offset: m::bump(0.5))
}
```

```python
import curves2d as c2; from curves2d import relief
m = bn.use("lib/math.bn", name="math")


@geometry
def g(c: Geometry) -> Geometry:
    return getattr(c2, "parallel contour 2d")(relief(c), offset=m.bump(0.5))
```

A use with an alias and names is two Python statements on one line. A use from a file is an
assignment, `m = bn.use(…)`. A graph of a module whose name is no Python name is `getattr(c2, "…")`.
