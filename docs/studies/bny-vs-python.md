# Study: `.bny` and Python, case by case

**State:** open, 2026-12-14. A study, not a proposal: no code, grammar or parser changes with it.

## The question

[`.pybn`](pybn.md) tried to write Base Node in Python's syntax and was dropped: every form Python
lacks became plumbing, a `bn.frame`, `bn.look`, `bn.typed`, `bn.declare` or `bn.item` helper. This
study takes the question again with one change of method. Python's syntax is used where it has a
form; **what Python cannot say goes into a structured comment**, never into a helper. Does the
result read as a Base Node graph, and what exactly does Python fail to hold?

It walks every node and variant of the syntax tree (`rust/src/ast.rs`, `python/base_node/ast.py`),
each with a `.bny` example and the Python proposed for it. It is also the long answer to a question
asked on the Blender forum: why a language of its own, rather than Python?

## Method

- Every `.bny` block is printed by the formatter of this repository from a `.bn` source,
  `format_source(source, to=Syntax.BNY)`, and is a fixed point of it:
  `format_source(text, syntax=Syntax.BNY)` gives it back unchanged.
- Every `python` block passes `ast.parse(text, feature_version=(3, 12))`. The Python is never run:
  it is a spelling, read back into the same syntax tree.
- Each case ends with a mark: ✅ natural Python, ⚠️ valid but forced (a convention to learn, quotes,
  extra parentheses), 💬 carried by a structured comment, ❌ no spelling.

## Conventions

1. **`[]` is for types.** A template's type arguments: `attribute_or[Vector](x)`, and a template's
   type parameters, Python 3.12's `def attribute_or[T: (Float, Vector)](…)`.
2. **Settings are a first call; inputs a second one.** `.bn`'s `Math[ADD, use_clamp: true](a, b)`
   becomes `Math(ADD, use_clamp=True)(a, b)`. The brackets are taken by types, and a setting is
   what no wire can feed: it configures the node before anything flows into it. That is the
   constructor-then-call idiom Python users know from `torch.nn.Linear(3, 4)(x)` or
   `functools.partial`: hyperparameters to the constructor, data to the call. In Base Node a call is
   never called again, so two calls in a row always mean settings then inputs: no ambiguity. A
   node with settings and no input ends with `()`, as in `.bn`: `Object(object="Thing")()`.
3. **The pipe is `>>`**, as in `.bny`.
4. **Structured comments** hold the rest. A plain comment is `# text`, with a space; a structured
   comment is `#tag(…)`, no space, its arguments written as a Python call's. Block tags open and
   close on lines of their own; line tags end the line they qualify.

   | Tag | Holds | Kind |
   |---|---|---|
   | `#graph(kind, **options)` | the kind of a graph and its options, on the line before its `def` | line before |
   | `#name("Label")` | the name of a graph, an input or an argument, when it is no Python name or differs from its key | end of line |
   | `#in(min, max)`, `#in(min=…)`, `#in(max=…)` | the range of an input or a field | end of line |
   | `#type(Type)`, `#options(**options)` | the declared type and the options of an argument | end of line |
   | `#from("path.bn")` | the file a `use` reads | end of line |
   | `#panel("Title", **options)` … `#endpanel` | a panel of inputs or outputs | block |
   | `#frame("Title", color)` … `#endframe` | a frame; `#frame("")` untitled, `#frame("Title", ...)` continued | block |
   | `#look("Label", color, hide, mute)` | the look of a node, `@look` in `.bn` | end of line |

   A line tag needs its own line: a call holding an argument with a tag is printed one argument
   per line, its closing parenthesis alone.

5. **Names.** A declared name Python cannot write (a graph, an input, an argument) is written by its
   key with `#name("…")`. A name used, not declared, takes Python's own escape: `getattr(b, "Is
   Valid")`. A Python keyword takes a trailing `_` (`from_`, `in_`), the PEP 8 habit. `getattr` and
   `cast` become words of this spelling, as `if` and `pass` are words of `.bny`.

## File

### Head directives and comments ✅

`.bny`, printed by the formatter:

```py
# @module waves
# @edition 2026
# @title Ripples and waves

# A line comment, kept as written
geometry graph flat(geometry: Geometry) -> Geometry:
    return geometry  # the input, untouched
```

Python:

```python
# @module waves
# @edition 2026
# @title Ripples and waves

# A line comment, kept as written
#graph(geometry)
def flat(geometry: Geometry) -> Geometry:
    return geometry  # the input, untouched
```

Comments and directives are already Python's.

### `use` ✅ 💬

`.bny`, printed by the formatter:

```py
use curves2d as c2
use math (bump, smooth_step)
use noise
use shapes from "lib/shapes.bn"
use tools (offset_mesh) from "lib/tools.bn"

geometry graph relief(curve: Geometry) -> Geometry:
    return c2::ring_2d(curve) + shapes::star(5) + offset_mesh(curve, bump(noise::fbm(1.0)))
```

Python:

```python
import curves2d as c2
from math import bump, smooth_step
import noise
import shapes  #from("lib/shapes.bn")
from tools import offset_mesh  #from("lib/tools.bn")


#graph(geometry)
def relief(curve: Geometry) -> Geometry:
    return c2.ring_2d(curve) + shapes.star(5) + offset_mesh(curve, bump(noise.fbm(1.0)))
```

The four forms are Python's `import`, `import … as`, `from … import`. Python has no syntax for the
file a module comes from: `#from(…)`. `c2::ring_2d` is `c2.ring_2d`: a call of a dotted name is
always a module's graph, since no `.bn` call is made on an output.

## Declarations

### Graph: kind, options, name, description 💬

`.bny`, printed by the formatter:

```py
geometry(is_tool: True, is_mode_edit: True) graph "Tile Grid"(size: Float) -> Geometry:
    """A grid of square tiles"""
    return Grid(size_x: size, size_y: size).mesh

shader graph sand() -> (surface: Shader):
    return (surface: PrincipledBSDF(roughness: 0.9))
```

Python:

```python
#graph(geometry, is_tool=True, is_mode_edit=True)
def tile_grid(size: Float) -> Geometry:  #name("Tile Grid")
    """A grid of square tiles"""
    return Grid(size_x=size, size_y=size).mesh


#graph(shader)
def sand() -> {"surface": Shader}:
    return {"surface": PrincipledBSDF(roughness=0.9)}
```

`def` and the docstring are natural. The kind of tree has no place in a `def`: it is meaning, not
presentation, yet it can only go into `#graph(…)`. A decorator would hold it (`@geometry`), which
`.pybn` did; this study keeps to comments.

### Inputs: type, options, default, implicit input, range, quoted name, `as` key ⚠️ 💬

`.bny`, printed by the formatter:

```py
geometry graph inputs(
    geometry: Geometry,
    strength: Float(subtype: FACTOR) = 0.25 in 0.0..1.0,
    "Turn Count": Int = 3 in 1..,
    p: Vector = Position(),
    tint: Color = (1.0, 0.5, 0.0),
    Scale as random_scale: Float = 0.2 in ..1.0,
    material: Material
) -> Geometry:
    return SetMaterial(geometry, material: material)
```

Python:

```python
#graph(geometry)
def inputs(
    geometry: Geometry,
    strength: Float(subtype=FACTOR) = 0.25,  #in(0.0, 1.0)
    turn_count: Int = 3,  #name("Turn Count") #in(min=1)
    p: Vector = Position(),
    tint: Color = (1.0, 0.5, 0.0),
    random_scale: Float = 0.2,  #name("Scale") #in(max=1.0)
    *,
    material: Material
) -> Geometry:
    return SetMaterial(geometry, material=material)
```

A Python annotation is any expression, so the options fit the type naturally:
`Float(subtype=FACTOR)`. The default is Python's, the implicit input too (`= Position()`).

Three forced points:

- **Order of defaults.** Python refuses an input without default after one with a default. A `*`
  goes before the first such input: the inputs after it are keyword-only, which Python allows in any
  order. The syntax is valid; the reader has a `*` that means nothing in Base Node.
- **The range** has no Python syntax: `#in(…)`.
- **Names.** `"Turn Count"` and `Scale as random_scale` become one form: the key in the code, the
  label in `#name`. The reader goes back without loss: the key of `"Turn Count"` is `turn_count`,
  so no `as`; the key of `Scale` is `scale`, not `random_scale`, so `as random_scale`.

### Panels 💬

`.bny`, printed by the formatter:

```py
geometry graph scatter(
    geometry: Geometry,
    "Size"(description: "Scale controls") {
        scale: Float = 1.0,
        "Random"(default_closed: True) {
            enable: Bool(is_panel_toggle: True),
            seed: Int
        }
    }
) -> (
    Geometry: Geometry,
    "Debug" {
        Points: Geometry
    }
):
    points = DistributePointsOnFaces(geometry, seed: seed).points
    return (Geometry: geometry, Points: points)
```

Python:

```python
#graph(geometry)
def scatter(
    geometry: Geometry,
    #panel("Size", description="Scale controls")
    scale: Float = 1.0,
    #panel("Random", default_closed=True)
    *,
    enable: Bool(is_panel_toggle=True),
    seed: Int,
    #endpanel
    #endpanel
) -> {
    "Geometry": Geometry,
    #panel("Debug")
    "Points": Geometry,
    #endpanel
}:
    points = DistributePointsOnFaces(geometry, seed=seed).points
    return {"Geometry": geometry, "Points": points}
```

Python's parameters are a flat list. The tree of panels survives as tags between them, in the
signature and in the dict of outputs, but it is no longer seen by indentation, and the `*` of the
order of defaults lands inside a panel.

### Outputs and the return of several ⚠️

`.bny`, printed by the formatter:

```py
geometry graph split(
    g: Geometry
) -> (mesh: Geometry, "Is Valid": Bool, Height: Float(description: "Per point")):
    return (mesh: g, "Is Valid": True, Height: Position().z)
```

Python:

```python
#graph(geometry)
def split(g: Geometry) -> {"mesh": Geometry, "Is Valid": Bool, "Height": Float(description="Per point")}:
    return {"mesh": g, "Is Valid": True, "Height": Position().z}
```

One output is Python's return annotation. Several are a dict, in the annotation and in `return`:
valid, and any name fits a key, but every name is quoted, `mesh` too. The anonymous record of
`return (A: …, B: …)` is the same dict.

### Templates: type parameters and type arguments ✅

`.bny`, printed by the formatter:

```py
geometry graph attribute_or<T: Float | Int | Vector>(name: String, fallback: T) -> (value: T):
    a = NamedAttribute[T](name: name)
    return (value: Switch[T](switch: a.exists, false_: fallback, true_: a.attribute))

geometry graph pick<T: Float | Vector, U: Int | Bool>(a: T, b: T, i: U) -> T:
    return IndexSwitch[T](i, a, b)

geometry graph rest(geometry: Geometry) -> Vector:
    r = attribute_or<Vector>("rest", Position())
    return pick<Vector, Int>(r.value, Position(), 1)
```

Python:

```python
#graph(geometry)
def attribute_or[T: (Float, Int, Vector)](name: String, fallback: T) -> {"value": T}:
    a = NamedAttribute(T)(name=name)
    return {"value": Switch(T)(switch=a.exists, false_=fallback, true_=a.attribute)}


#graph(geometry)
def pick[T: (Float, Vector), U: (Int, Bool)](a: T, b: T, i: U) -> T:
    return IndexSwitch(T)(i, a, b)


#graph(geometry)
def rest(geometry: Geometry) -> Vector:
    r = attribute_or[Vector]("rest", Position())
    return pick[Vector, Int](r.value, Position(), 1)
```

The best fit of the study. Python 3.12's type parameters say exactly what a template says:
`T: (Float, Int, Vector)` is a *constrained* type variable, one of these types and no other, the
types the template is built for (`T: Float | Vector` would be a bound, any subtype: not the same).
A call's types are `attribute_or[Vector](…)`, as `list[int]`. `NamedAttribute[T]` in `.bn` is a
setting whose value is a type, so it is the settings call: `NamedAttribute(T)(…)`.

### Records ✅ 💬

`.bny`, printed by the formatter:

```py
record Player(position: Vector, lives: Int = 3, cooldown: Float = 0.0 in 0.0..)
record Enemy(hp: Float = 10.0)

logic graph spawn(p: Vector, enemies: Geometry(record: Enemy)) -> (player: Player, hp: Float):
    player = Player(position: p)
    return (player: player, hp: enemies.hp)
```

Python:

```python
@dataclass
class Player:
    position: Vector
    lives: Int = 3
    cooldown: Float = 0.0  #in(min=0.0)


@dataclass
class Enemy:
    hp: Float = 10.0


#graph(logic)
def spawn(p: Vector, enemies: Geometry(record=Enemy)) -> {"player": Player, "hp": Float}:
    player = Player(position=p)
    return {"player": player, "hp": enemies.hp}
```

A record is a dataclass: Python's own word for a type of named fields, the standard library's, not
a helper. Building one, `Player(position=p)`, and reading a field are Python's. Only the range is a
comment. One `.bny` line becomes five.

### Enums, with and without fields ⚠️

`.bny`, printed by the formatter:

```py
enum Mode(Idle, Walk, Dash, Dead)
enum Command(Spawn(object: String, at: Vector), Sound(name: String), Quit)

logic graph start(p: Vector) -> (mode: Mode, command: Command):
    return (mode: Mode.Walk, command: Command::Spawn(object: "Bullet", at: p))
```

Python:

```python
class Mode(Enum):
    Idle = auto()
    Walk = auto()
    Dash = auto()
    Dead = auto()


class Command(Enum):
    @dataclass
    class Spawn:
        object: String
        at: Vector

    @dataclass
    class Sound:
        name: String

    Quit = auto()


#graph(logic)
def start(p: Vector) -> {"mode": Mode, "command": Command}:
    return {"mode": Mode.Walk, "command": Command.Spawn(object="Bullet", at=p)}
```

A plain enum is Python's `Enum` (or `Enum("Mode", "Idle Walk Dash Dead")` on one line). Python has
no enum whose cases hold fields, Rust's: the nearest is a dataclass per case, nested in the enum.
Valid and readable, but a pattern to know, and the cases with and without fields are written two
ways. `Command::Spawn(…)` is `Command.Spawn(…)`, `Mode.Walk` stays `Mode.Walk`.

## Statements

### Assignment, named constant, return, no return ✅

`.bny`, printed by the formatter:

```py
geometry graph wave(geometry: Geometry, t: Float) -> Geometry:
    size = 10
    up = (0.0, 0.0, 1.0)
    h = sin(Position().x + t) * size
    return SetPosition(geometry, offset: up * h)

geometry graph later(geometry: Geometry) -> Geometry:
    note = 1.0
```

Python:

```python
#graph(geometry)
def wave(geometry: Geometry, t: Float) -> Geometry:
    size = 10
    up = (0.0, 0.0, 1.0)
    h = sin(Position().x + t) * size
    return SetPosition(geometry, offset=up * h)


#graph(geometry)
def later(geometry: Geometry) -> Geometry:
    note = 1.0
```

Identical, but for `name=value` in place of `name: value` in the arguments.

### Frames: titled, colored, nested, untitled, continued, note 💬

`.bny`, printed by the formatter:

```py
geometry graph pebbles(geometry: Geometry, density: Float) -> Geometry:
    "Scatter" yellowgreen:
        points = DistributePointsOnFaces(geometry, density: density)
        pebble = IcoSphere(
            radius: 0.1,
            subdivisions: 2).mesh @frame title: "Nested", color: 0xee7733
    scattered = InstanceOnPoints(points.points, instance: pebble) @frame
    smooth = SetShadeSmooth(scattered) @frame title: "Scatter", continues
    "To Adjust" tomato: pass
    return geometry + smooth
```

Python:

```python
#graph(geometry)
def pebbles(geometry: Geometry, density: Float) -> Geometry:
    #frame("Scatter", yellowgreen)
    points = DistributePointsOnFaces(geometry, density=density)
    #frame("Nested", 0xee7733)
    pebble = IcoSphere(radius=0.1, subdivisions=2).mesh
    #endframe
    #endframe
    #frame("")
    scattered = InstanceOnPoints(points.points, instance=pebble)
    #endframe
    #frame("Scatter", ...)
    smooth = SetShadeSmooth(scattered)
    #endframe
    #frame("To Adjust", tomato)
    #endframe
    return geometry + smooth
```

The tags read well, and the frame stays out of the code's way, as a frame is out of the graph's
meaning. But Python refuses an indent that no block opened: the statements of a frame stay at the
level of the graph's, and a nested frame is seen only by counting `#endframe`. `...` is Python's
"goes on", for a frame continued.

### Looks ✅ 💬

`.bny`, printed by the formatter:

```py
geometry graph wave(geometry: Geometry, t: Float) -> Geometry:
    p = Position() @look hide
    h = sin(p.x + t) * 0.2 @look label: "Height", color: 0xe07030
    o = CombineXYZ(z: h) @look color: orange, hide, mute
    return SetPosition(geometry, offset: o) @look label: "End"
```

Python:

```python
#graph(geometry)
def wave(geometry: Geometry, t: Float) -> Geometry:
    p = Position()  #look(hide)
    h = sin(p.x + t) * 0.2  #look("Height", 0xe07030)
    o = CombineXYZ(z=h)  #look(orange, hide, mute)
    return SetPosition(geometry, offset=o)  #look("End")
```

The cleanest use of a comment: a look is presentation, it trails the statement as `@look` does, and a
reader skips it. On a statement over several lines, it ends the last one.

## Expressions

### Literals: numbers, `inf`, `nan`, strings, booleans, tuples ✅

`.bny`, printed by the formatter:

```py
geometry graph literals() -> (a: Float, b: Float, c: Int, s: String, t: Bool, v: Vector):
    return (a: 0.0015, b: -inf, c: 42, s: "tab\there 😀", t: True, v: (0.0, 0.5, nan))
```

Python:

```python
#graph(geometry)
def literals() -> {"a": Float, "b": Float, "c": Int, "s": String, "t": Bool, "v": Vector}:
    return {"a": 0.0015, "b": -inf, "c": 42, "s": "tab\there 😀", "t": True, "v": (0.0, 0.5, nan)}
```

All Python's. `inf` and `nan` are names to Python (`math.inf`), read back as the numbers: they are
reserved words of Base Node, so no name of a graph can be confused with them. `\u{1F600}` is
`\U0001F600`.

### Names, outputs, quoted outputs ✅ ⚠️

`.bny`, printed by the formatter:

```py
geometry graph rest(geometry: Geometry, v: Vector) -> Float:
    b = SeparateBundle(geometry.bundle) -> (offset: Vector, "Is Valid": Bool)
    return b.offset.z if b."Is Valid" else v.x
```

Python:

```python
#graph(geometry)
def rest(geometry: Geometry, v: Vector) -> Float:
    b: {"offset": Vector, "Is Valid": Bool} = SeparateBundle(geometry.bundle)
    return b.offset.z if getattr(b, "Is Valid") else v.x
```

`b.offset`, `v.x` are Python's attributes. An output that is no Python name is `getattr`: valid,
heavier than `b."Is Valid"`. Brackets, `b["Is Valid"]`, would read as a type argument.

### Calls: positional, named, empty input, modules, keyword names ✅ ⚠️ 💬

`.bny`, printed by the formatter:

```py
use curves2d as c2

geometry graph calls(geometry: Geometry, i: Int) -> Geometry:
    c = CaptureAttribute(geometry, height: Position().z, "Rest Position": Position())
    choice = IndexSwitch(i, c.geometry, _, Cube().mesh)
    ring = c2::ring_2d(radius: 1.0)
    contour = c2::"parallel contour 2d"(ring, offset: 0.05)
    u = unit_convert(from: c.height, to: 2.0)
    return choice + contour
```

Python:

```python
import curves2d as c2


#graph(geometry)
def calls(geometry: Geometry, i: Int) -> Geometry:
    c = CaptureAttribute(
        geometry,
        height=Position().z,
        rest_position=Position(),  #name("Rest Position")
    )
    choice = IndexSwitch(i, c.geometry, _, Cube().mesh)
    ring = c2.ring_2d(radius=1.0)
    contour = getattr(c2, "parallel contour 2d")(ring, offset=0.05)
    u = unit_convert(from_=c.height, to=2.0)
    return choice + contour
```

Positional then named arguments are Python's, `_` for an input left empty is a valid name. An item
named `"Rest Position"` is written by its key with `#name`, which forces one argument per line;
`**{"Rest Position": Position()}` would stay on one line, at the price of a second way to name. A
module's graph that is no Python name is `getattr(c2, "…")(…)`. A socket named `from`, a Python
keyword, is `from_=`.

### Settings ✅

`.bny`, printed by the formatter:

```py
geometry graph settings(geometry: Geometry, f: Float) -> Geometry:
    angle = Math[WRAP, use_clamp: False](Value: f, Value_001: 3.141593, Value_002: -3.141593)
    ramp = ColorRamp[color_ramp: Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0)))](
        factor: angle)
    noise = NoiseTexture[noise_dimensions: "3D", mode: (LEFT,)]()
    rest = attribute_or<Vector>[POINT]("rest", Position())
    return geometry
        >> StoreNamedAttribute[FLOAT_COLOR, FACE](name: "ramp", value: ramp.color)
        >> TransformGeometry(translation: rest)
```

Python:

```python
#graph(geometry)
def settings(geometry: Geometry, f: Float) -> Geometry:
    angle = Math(WRAP, use_clamp=False)(Value=f, Value_001=3.141593, Value_002=-3.141593)
    ramp = ColorRamp(color_ramp=Ramp((0.0, (0.0, 0.0, 0.0)), (1.0, (1.0, 0.5, 0.0))))(factor=angle)
    noise = NoiseTexture(noise_dimensions="3D", mode=(LEFT,))()
    rest = attribute_or[Vector](POINT)("rest", Position())
    return (
        geometry
        >> StoreNamedAttribute(FLOAT_COLOR, FACE)(name="ramp", value=ramp.color)
        >> TransformGeometry(translation=rest)
    )
```

By position then by name, an enum value (`WRAP`, a bare name), a string, a tuple (`(LEFT,)`), a
call of values (`Ramp(…)`): all are Python arguments, in the first call (convention 2). With a
template, the three lists keep their order: types, settings, inputs,
`attribute_or[Vector](POINT)("rest", …)`. The `>>` chain that is a whole statement needs
parentheses in Python to span lines.

### Declared outputs of a call ⚠️

`.bny`, printed by the formatter:

```py
geometry graph apply(geometry: Geometry, f: Closure, b: Bundle) -> Geometry:
    s = SeparateBundle(b) -> (height: Float, nested: Bundle)
    h = EvaluateClosure[define_signature: True](f, x: Position().z) -> Float
    n = h + Math(SeparateBundle(s.nested) -> (n: Int))
    return SetPosition(geometry, offset: CombineXYZ(z: n + s.height))
```

Python:

```python
#graph(geometry)
def apply(geometry: Geometry, f: Closure, b: Bundle) -> Geometry:
    s: {"height": Float, "nested": Bundle} = SeparateBundle(b)
    h: Float = EvaluateClosure(define_signature=True)(f, x=Position().z)
    n = h + Math(cast({"n": Int}, SeparateBundle(s.nested)))
    return SetPosition(geometry, offset=CombineXYZ(z=n + s.height))
```

When the call is the whole value of an assignment, its outputs are the annotation of the name, as a
graph's are of its `def`: natural. Inside an expression Python has no annotation; `typing.cast`
says "this value has this type", the right meaning, but it is one more word to reserve.

### Arguments with a type, options, a key ⚠️ 💬

`.bny`, printed by the formatter:

```py
geometry graph items(geometry: Geometry, f: Closure, m: Bool) -> Geometry:
    b = CombineBundle(
        height: 2.0,
        "Pin Positions": Rotation = (0.0, 0.0, 0.0),
        nid: CombineBundle(n: 3))
    h = EvaluateClosure(f, x: Position().z, "Point Count"(structure_type: SINGLE): 4)
    c = CaptureAttribute(geometry, Selection as captured: m)
    return c.geometry
```

Python:

```python
#graph(geometry)
def items(geometry: Geometry, f: Closure, m: Bool) -> Geometry:
    b = CombineBundle(
        height=2.0,
        pin_positions=(0.0, 0.0, 0.0),  #name("Pin Positions") #type(Rotation)
        nid=CombineBundle(n=3),
    )
    h = EvaluateClosure(
        f,
        x=Position().z,
        point_count=4,  #name("Point Count") #options(structure_type=SINGLE)
    )
    c = CaptureAttribute(
        geometry,
        captured=m,  #name("Selection")
    )
    return c.geometry
```

An item a call declares (a bundle's field, a closure's input, a captured attribute) may carry a
type, options and a key of its own. A Python keyword argument holds a value and nothing else: all
of it goes to comments, and the call spreads one argument per line for them.

### Pipe ✅ ⚠️

`.bny`, printed by the formatter:

```py
geometry graph hud(size: Float, mesh: Geometry, s: Bool) -> Geometry:
    part = mesh
        >> SeparateGeometry(selection: s).selection
        >> SetShadeSmooth()
    return Grid(size_x: size, size_y: size).mesh
        >> SetMaterial(material: Hud)
        >> Transform(translation: (0.0, 0.0, size * 0.5))
```

Python:

```python
#graph(geometry)
def hud(size: Float, mesh: Geometry, s: Bool) -> Geometry:
    part = mesh >> SeparateGeometry(selection=s).selection >> SetShadeSmooth()
    return (
        Grid(size_x=size, size_y=size).mesh
        >> SetMaterial(material=Hud)
        >> Transform(translation=(0.0, 0.0, size * 0.5))
    )
```

`>>` reads as in `.bny`, and an output picked in the middle of a pipe binds as in `.bn`. But `>>`
is stronger in Python than in Base Node, where the pipe is looser than every operator: `a < b >>
f()` must be written `(a < b) >> f()`, as the `.bny` printer already does.

### Operators ✅ ⚠️

`.bny`, printed by the formatter:

```py
geometry graph formulas(
    a: Float,
    b: Float,
    u: Vector,
    v: Vector,
    i: Int,
    j: Int
) -> (n: Float, w: Vector, ok: Bool):
    n = -a + b * 2.0 - a / b + u ⋅ v
    w = normalize(u × v) * 2.0
    ok = (a < b and not i == j or a >= n) xor i > 0
    return (n: n, w: w, ok: ok)
```

Python:

```python
#graph(geometry)
def formulas(
    a: Float,
    b: Float,
    u: Vector,
    v: Vector,
    i: Int,
    j: Int
) -> {"n": Float, "w": Vector, "ok": Bool}:
    n = -a + b * 2.0 - a / b + u @ v
    w = normalize(cross(u, v)) * 2.0
    ok = (a < b and not i == j or a >= n) ^ (i > 0)
    return {"n": n, "w": w, "ok": ok}
```

Arithmetic, comparisons, `and`, `or`, `not` and unary `-` are Python's, with the same precedence.
`⋅` is `@`, the matrix product, which numpy users read as a dot product, at the strength of `*` as
in Base Node. Python has no operator for `×`: `cross(u, v)`, a call that cannot be any other since
`cross` is a reserved word of Base Node. `xor` is `^`, which Python binds tighter than a comparison:
each side takes parentheses.

### Ternary ✅

`.bny`, printed by the formatter:

```py
geometry graph pick(a: Float, b: Float, on: Bool, mesh: Geometry) -> (x: Float, g: Geometry):
    x = 1.0 if a > b else 2.0 if a < 0.0 else 3.0
    g = (mesh if on else Cube().mesh)
        >> SetShadeSmooth()
    return (x: (a if on else b) * 2.0, g: g)
```

Python:

```python
#graph(geometry)
def pick(a: Float, b: Float, on: Bool, mesh: Geometry) -> {"x": Float, "g": Geometry}:
    x = 1.0 if a > b else 2.0 if a < 0.0 else 3.0
    g = (mesh if on else Cube().mesh) >> SetShadeSmooth()
    return {"x": (a if on else b) * 2.0, "g": g}
```

`.bny` already is Python here.

### `with` ⚠️

`.bny`, printed by the formatter:

```py
record Player(position: Vector, lives: Int = 3)

logic graph hurt(player: Player, move: Vector, dt: Float) -> Player:
    next = player with (position: player.position + move * dt, lives: player.lives - 1)
    return next with (lives: 2) >> clamp_player() with (lives: 3)
```

Python:

```python
@dataclass
class Player:
    position: Vector
    lives: Int = 3


#graph(logic)
def hurt(player: Player, move: Vector, dt: Float) -> Player:
    next = player | {"position": player.position + move * dt, "lives": player.lives - 1}
    return (next | {"lives": 2}) >> clamp_player() | {"lives": 3}
```

Python has no operator to copy a value with fields changed. The dict merge, `p | {"lives": 2}`
(Python 3.9), says it: the right side wins. Its fields are quoted, and `|` is weaker than `>>` in
Python while `with` and `|>` are as strong as each other in Base Node: a parenthesis comes back.
The standard library's own word, `copy.replace(p, lives=2)` (Python 3.13), reads better, but it
looks like the graph `replace` of a module `copy`.

### `match` ⚠️ ❌

`.bny`, printed by the formatter:

```py
enum Mode(Idle, Walk, Dash, Dead)
enum Command(Spawn(object: String, at: Vector), Sound(name: String), Quit)

logic graph speed(mode: Mode, command: Command) -> (speed: Float, x: Float):
    speed = match mode { Walk: 4.0, Dash: 8.0, _: 0.0 }
    x = match command { Spawn(object, at): at.x, Sound(name): 0.0, Quit: 1.0 }
    return (speed: speed, x: x)

logic graph label(mode: Mode) -> Float:
    return match mode { Dead: 0.0, _: 1.0 }

logic graph nested(mode: Mode) -> Float:
    return 2.0 * match mode { Dead: 0.0, _: 1.0 }
```

Python:

```python
#graph(logic)
def speed(mode: Mode, command: Command) -> {"speed": Float, "x": Float}:
    match mode:
        case Walk(): speed = 4.0
        case Dash(): speed = 8.0
        case _: speed = 0.0
    match command:
        case Spawn(object, at): x = at.x
        case Sound(name): x = 0.0
        case Quit(): x = 1.0
    return {"speed": speed, "x": x}


#graph(logic)
def label(mode: Mode) -> Float:
    match mode:
        case Dead(): return 0.0
        case _: return 1.0
```

`match` is a value in Base Node and a statement in Python. When it is the whole value of an
assignment or of a return, Python's `match` holds it: each case assigns the same name, or returns.
A case is a class pattern, `Walk()` (a bare `Walk` would capture), and `Spawn(object, at)` binds the
fields, by position in Python where Base Node binds them by name. **A `match` inside an expression,
`2.0 * match mode { … }` (the graph `nested`), has no Python spelling**: Python has no expression
that chooses by case and binds fields. Writing it would mean binding it to a name first, another
syntax tree.

## Bodies

### Calls with a body: `repeat`, `simulate`, `foreach` ⚠️

`.bny`, printed by the formatter:

```py
geometry graph zones(geometry: Geometry, n: Int, pause: Bool) -> (Geometry: Geometry, Sum: Float):
    r = repeat(n, mesh: geometry, sum: 0.0):
        top = Position().z >= sum
        return (mesh: ExtrudeMesh(mesh, selection: top).mesh, sum: sum + 0.1 * iteration)
    s = simulate(points: r.mesh, speed: 0.0):
        v = speed - 9.8 * delta_time
        return (
            points: SetPosition(points, offset: CombineXYZ(z: v * delta_time)),
            speed: v,
            skip: pause)
    e = foreach[FACE](s.points, selection: Index() < 3, centre: Position()):
        return (double: index * 2.0)
    return (Geometry: e, Sum: r.sum + e.double)
```

Python:

```python
#graph(geometry)
def zones(geometry: Geometry, n: Int, pause: Bool) -> {"Geometry": Geometry, "Sum": Float}:
    @repeat(n, mesh=geometry, sum=0.0)
    def r():
        top = Position().z >= sum
        return {"mesh": ExtrudeMesh(mesh, selection=top).mesh, "sum": sum + 0.1 * iteration}

    @simulate(points=r.mesh, speed=0.0)
    def s():
        v = speed - 9.8 * delta_time
        return {
            "points": SetPosition(points, offset=CombineXYZ(z=v * delta_time)),
            "speed": v,
            "skip": pause,
        }

    @foreach(FACE)(s.points, selection=Index() < 3, centre=Position())
    def e():
        return {"double": index * 2.0}

    return {"Geometry": e, "Sum": r.sum + e.double}
```

Python has no block expression. The arguments of a zone are wires, so a comment cannot hold them:
here, and only here, the call becomes a decorator, the `def` takes the bound name and holds the
body. It is the call itself, not a helper, but the body's names (`mesh`, `sum`, `iteration`) come
from nowhere a Python reader can see. `with repeat(…) as r:` was set aside: its `return` would leave
the graph, and `as` binds the context, not the result.

### Nameless graph ✅ 💬

`.bny`, printed by the formatter:

```py
geometry graph spring(force: Float) -> (f: Closure, y: Float):
    f = graph(x: Float, "Point Count": Int(structure_type: SINGLE)) -> (r: Float):
        return x * force + point_count
    return (f: f, y: f(x: 1.0, point_count: 2).r)
```

Python:

```python
#graph(geometry)
def spring(force: Float) -> {"f": Closure, "y": Float}:
    def f(
        x: Float,
        point_count: Int(structure_type=SINGLE),  #name("Point Count")
    ) -> {"r": Float}:
        return x * force + point_count

    return {"f": f, "y": f(x=1.0, point_count=2).r}
```

A nested `def` is Python's own closure: it captures `force` as the nameless graph does. It is no
longer visibly a value bound by `=`, but a Python reader does not miss it.

## Summary

| Case | `.bny` | Python | |
|---|---|---|---|
| Head, comments | `# @module waves` | `# @module waves` | ✅ |
| `use` | `use c as k`, `use m (f)` | `import c as k`, `from m import f` | ✅ |
| `use … from` | `use m from "m.bn"` | `import m  #from("m.bn")` | 💬 |
| Graph kind, options | `geometry(is_tool: True) graph` | `#graph(geometry, is_tool=True)` | 💬 |
| Graph name quoted | `graph "Tile Grid"(…)` | `def tile_grid(…):  #name("Tile Grid")` | 💬 |
| Description | `"""…"""` | `"""…"""` | ✅ |
| Input, type, options, default | `s: Float(subtype: FACTOR) = 0.25` | `s: Float(subtype=FACTOR) = 0.25` | ✅ |
| Input order | defaults anywhere | `*` before the first input without default after one with | ⚠️ |
| Range | `in 0.0..1.0` | `#in(0.0, 1.0)` | 💬 |
| Quoted input, `as` key | `"Turn Count": Int`, `Scale as k` | `turn_count: Int  #name("Turn Count")` | 💬 |
| Panels | `"Size"(…) { … }` | `#panel("Size", …)` … `#endpanel` | 💬 |
| Outputs, one | `-> Geometry` | `-> Geometry` | ✅ |
| Outputs, several; record return | `-> (a: T)`, `return (a: x)` | `-> {"a": T}`, `return {"a": x}` | ⚠️ |
| Type parameters | `<T: Float \| Vector>` | `[T: (Float, Vector)]` | ✅ |
| Type arguments | `f<Vector>(x)` | `f[Vector](x)` | ✅ |
| Record | `record P(a: Int = 3)` | `@dataclass class P: a: Int = 3` | ✅ |
| Enum | `enum Mode(Idle, Walk)` | `class Mode(Enum): Idle = auto() …` | ✅ |
| Enum with fields | `enum C(Spawn(at: Vector), Quit)` | nested `@dataclass` per case | ⚠️ |
| Assignment, constant, return | `x = …`, `return x` | `x = …`, `return x` | ✅ |
| Frame | `"T" teal:` + indented body, `@frame title: "T", color: teal` after one statement | `#frame("T", teal)` … `#endframe`, body not indented | 💬 |
| Frame continued, untitled, note | `"T" ..:`, `"":` (`@frame title: "T", continues`, `@frame` after one statement), `"T" red: pass` | `#frame("T", ...)`, `#frame("")`, empty pair | 💬 |
| Look | `@look label: "H", color: 0xe07030, hide` | `#look("H", 0xe07030, hide)` | 💬 |
| Literals, `inf`, `nan`, tuples | `1.5`, `-inf`, `True`, `(x,)` | same | ✅ |
| Name, output | `p`, `node.out`, `v.x` | same | ✅ |
| Quoted output | `b."Is Valid"` | `getattr(b, "Is Valid")` | ⚠️ |
| Call, positional and named | `F(a, k: b)` | `F(a, k=b)` | ✅ |
| Empty input | `F(i, _, x)` | `F(i, _, x)` | ✅ |
| Module graph | `c2::ring(…)` | `c2.ring(…)` | ✅ |
| Module graph quoted | `c2::"a b"(…)` | `getattr(c2, "a b")(…)` | ⚠️ |
| Enum case with fields | `C::Spawn(at: p)` | `C.Spawn(at=p)` | ✅ |
| Keyword socket | `from: x` | `from_=x` | ⚠️ |
| Settings | `Math[ADD, use_clamp: True](a)` | `Math(ADD, use_clamp=True)(a)` | ✅ |
| Types + settings + inputs | `f<Vector>[POINT](x)` | `f[Vector](POINT)(x)` | ✅ |
| Call outputs, whole value | `s = F(b) -> (h: Float)` | `s: {"h": Float} = F(b)` | ✅ |
| Call outputs, in an expression | `G(F(b) -> (n: Int))` | `G(cast({"n": Int}, F(b)))` | ⚠️ |
| Argument type, options, key | `"P P": Rotation = …`, `S as k: m` | `p_p=…,  #name("P P") #type(Rotation)` | 💬 |
| Pipe | `a >> f()` | `a >> f()`, parentheses to span lines | ✅ |
| Arithmetic, comparisons, logic | `-a + b`, `a < b and not c` | same | ✅ |
| Dot product | `u ⋅ v` | `u @ v` | ✅ |
| Cross product | `u × v` | `cross(u, v)` | ⚠️ |
| `xor` | `a xor b` | `(a) ^ (b)` | ⚠️ |
| Ternary | `a if c else b` | `a if c else b` | ✅ |
| `with` | `p with (lives: 2)` | `p \| {"lives": 2}` | ⚠️ |
| `match`, whole value | `x = match m { A: 1.0, _: 0.0 }` | `match m:` `case A(): x = 1.0` … | ⚠️ |
| `match`, in an expression | `2.0 * match m { … }` | none | ❌ |
| Call with a body | `r = repeat(n, s: 0.0):` + body | `@repeat(n, s=0.0)` `def r():` + body | ⚠️ |
| Nameless graph | `f = graph(x: Float) -> Float:` | `def f(x: Float) -> Float:` | ✅ |

Of 47 rows: 24 ✅, 12 ⚠️, 10 💬, 1 ❌.

## Verdict

**The expressions are Python.** Literals, names, calls, operators, the ternary, the pipe, templates
and their types read as Python with no help, and the settings call, `Math(ADD)(a, b)`, is an idiom
Python users already have. This part of the language does not need a language of its own.

**The graph is not.** What makes a text a *node graph* falls outside Python's syntax: the kind of
tree, the interface of the node group (ranges, panels, labels that are not identifiers, the types
and options of declared items) and the layout (frames, looks). With structured comments instead of
`bn.*` helpers, the code becomes readable again, clearly better than `.pybn`: a frame or a look in a
comment is where it belongs. But the comments do not only hold presentation, they hold meaning.
`ast.parse` drops them, so does every Python tool working on the syntax tree, a refactoring or a
code generator: half of the graph would live where Python does not look. A linter flags them too
(`#tag` without a space, PEP 8 E265).

**Three places do not fit at all.** Python has no block expression, so a zone becomes a decorated
`def` whose names come from nowhere; no `match` expression, so a `match` inside a formula has no
spelling; no copy-with operator, so `with` becomes a dict merge with its fields quoted. And the
outputs of a graph or of a call, its records, become dicts of quoted names.

For the forum: **Python can carry the formulas of a node tree, not the node tree.** A text whose
syntax tree holds the interface, the zones and the layout is what Base Node is, and `.bny` already
gives it Python's look (indentation, `if`/`else`, `>>`, `True`, docstrings) without giving any of it
to comments. A Python spelling stays possible for the expressions, which is where an editor or a
language model gains most from Python; the rest is not Python, and saying it in comments does not
make it so.
