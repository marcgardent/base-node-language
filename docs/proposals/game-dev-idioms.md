# Writing games in Base Node: idioms, data structures and syntactic sugar — proposal

**State:** proposal, second version, 2026-12-05, for Marc to decide. Nothing in the language, the
parsers or the conformance suite changes with this document.

**History.**

- v1 asked whether `.bn` needs reserved words (`state`, `tick`, `on`, `input`, `emit`…) to write a
  game. Answer: no, a reserved word costs a new edition and breaks names in use (section 1).
- v2, after Marc's reply: *which idioms will game developers settle on in `.bn`, and what syntactic
  sugar helps them?* Marc accepts `record` and asks for several data structures useful to a game,
  immutable and mapped onto Blender.

**Short answer.** Game code in `.bn` will be a pure tick function over a game state, and eight idioms
follow from it (section 2). What hurts today is not the control flow, which the language already
writes, but the **data**: a state of many fields, a mode, an event, a list of commands, a table of
enemies, a tile map. This proposal gives eight data structures (section 3) and the sugar for them
(section 4): two declarations, `record` and `enum`, and four expression forms, `with`, `match`,
`[…]` lists and `x[k]` indexing. Each is **contextual** syntax: the core's parser refuses every one
of them today, so they come in a 1.x minor, with no reserved word and no new edition.

## 1. Ground rules

From [`spec/reference.md`](../../spec/reference.md) and [`spec/versioning.md`](../../spec/versioning.md),
specification 1.0.0 (LTS), Edition 2026:

- **The core knows no destination.** `repeat`, `simulate` and `foreach` are names a host gives to
  calls with a body, not words. The sugar here follows the same line: the core reads `record`,
  `enum`, `with`, `match` and `[…]` into its syntax tree; what they build (a Bundle, a Menu, a List)
  is the host's.
- **A reserved word is a new edition.** It refuses every text that uses it as a name. In the 1,161
  `.bn` files on this machine, counted as identifiers by the core's lexer, `type` names something
  110 times (44 files), `input` 58 (11), `on` 13 (4), `match` 10 (10), `prev` 10 (3), `every` 7 (4),
  mostly Blender sockets a host cannot rename.
- **New syntax that old texts never had is a minor.** If the parser refused a form, giving it a
  meaning breaks nothing: templates (`<T: …>`) came that way. A contextual word stays a name
  everywhere else, as `use` and `from` do.

Every form proposed below was run through the core's parser at `5ddb7bb` (`base_node.parse`):

| Form | Today |
|---|---|
| `record Player(pos: Vector, lives: Int = 3)` | refused, `1:8 expected graph, found 'Player'` |
| `enum Mode(Idle, Walk, Jump)` | refused, `1:6 expected graph, found 'Mode'` |
| `q = p with (lives: p.lives - 1)` | refused, `statement expected (…), found 'with'` |
| `s = match m { Idle: 0.0, Walk: 2.0 }` | refused, `statement expected (…), found 'm'` |
| `l = [1.0, 2.0, 3.0]` | refused, `expression expected, found '['` |
| `xs: [Vector]` (a type) | refused, `expected type, found '['` |
| `v = xs[i]` | refused, `'i' holds a value, and no wire feeds a setting` |
| `v = bag["sword"]` | refused, `expected '(' and the inputs after the settings` |
| `v = a ?? b` | refused, `expression expected, found '?'` |
| `b = {"sword": 1}` | refused, `expression expected, found '{'` |
| `q = Player(pos: p)`, `Mode.Dead`, `Command::Spawn(at: p)`, `e: Geometry(record: Enemy)` | **parse today**: a call, an output access, a qualified call, a type option. No sugar is needed for them |

One trap: `match(m) {}` parses today, as a call of `match` followed by an empty frame. So the subject
of a `match` is written without parentheses (section 4, S4).

## 2. The idioms that will emerge

A game is a fold over time, `tick : (state, inputs, dt) -> (state', commands)`: the Elm architecture,
and the synchronous dataflow languages (Lustre, Esterel). Blade's Interactive Scene proposal already
makes its Logic trees such functions. From there, these idioms follow. Each says how it is written
today and which structure or sugar of sections 3 and 4 helps it.

| # | Idiom | Written today | Pain today | Helped by |
|---|---|---|---|---|
| I1 | **State in, state out.** The tick takes the whole state and returns a new one | inputs and outputs of a `logic graph`, or the states of a `simulate` | ten fields repeated in the signature, the `simulate` and every `SeparateBundle(b) -> (…)` | `record` (D1), `with` (S3) |
| I2 | **Copy with a change.** Most lines of a tick are "the same player, one less life" | rebuild every field with `CombineBundle` | each update names every field | `with` (S3) |
| I3 | **State machine.** A mode (Idle, Walk, Jump, Dead) picks the behaviour and the next mode | `IndexSwitch(mode, …)` on an `Int`, `MenuSwitch` | magic numbers, no check that every mode is handled | `enum` (D2), `match` (S4) |
| I4 | **Events are values.** A collision, a key pressed, a message is a `Bool` this tick or a list of what happened; reacting is choosing a value | `hit ? lives - 1 : lives` | a list of events of several kinds has no type | `enum` with payload (D3), lists (D4) |
| I5 | **Commands out.** Spawn, play a sound, go to a scene: data returned by the tick, applied by the host after it, in order | one named output per kind of command | the outputs grow with every new command | `enum` with payload (D3), lists (D4) |
| I6 | **Entities as a table.** Enemies, bullets, pickups: one row per entity, one column per component; a system is a function over every row | points of a `Geometry` with named attributes (`StoreNamedAttribute`, `NamedAttribute`), `DeleteGeometry` to despawn, `JoinGeometry` to spawn | attribute names as strings, types repeated at each read | `record` as a table schema (D6) |
| I7 | **Previous value and timers.** "Pressed this tick but not the last", cooldowns, tweens, springs | a field of the state; a graph that compares | nothing serious: library work | stdlib module `interactive` (section 6) |
| I8 | **Deterministic random.** Same inputs, same game, for replay | `RandomValue(seed: …, id: …)`, `HashValue` with the tick index | none | nothing to add |

Two more are already well served and need nothing: **behaviours as closures** (an enemy's AI is a
nameless graph, a `Closure` value kept in its record) and **parameters as inputs** (`speed: Float =
4.0` on a behaviour graph, set per object).

## 3. Data structures

All immutable: an update is a new value. The Blender nodes named are those of base-node-for-blender's
targets (4.5, 5.2, 5.3).

### D1. Record: a named product of fields

- **Use.** The player, the camera, the game settings, the state of a scene: I1, I2.
- **Written.**

  ```
  record Player(position: Vector, velocity: Vector, lives: Int = 3, cooldown: Float = 0.0)
  ```

  `Player` is a type; `Player(position: p)` builds one, fields left out take their default;
  `p.lives` reads a field (the output access the language has); `p with (lives: 2)` copies it with
  a change (S3). A record may hold a record, an enum, a list or a closure.
- **Blender.** A `Bundle`: `CombineBundle` builds it and `SeparateBundle` reads it (4.5+),
  `GetBundleItem` / `StoreBundleItem` read and change one field by path (5.2+). The host checks the
  record's shape, which Blender's Bundle socket does not.
- **Without sugar.** `SeparateBundle(b) -> (position: Vector, velocity: Vector, …)` at every read.

### D2. Enum: one of a few named cases

- **Use.** Modes of a state machine, directions, teams, tile kinds: I3.
- **Written.** `enum Mode(Idle, Walk, Dash, Dead)`; a case is `Mode.Dead` (an output access,
  parses today); `match mode { … }` chooses by case (S4), and the host checks that every case is
  handled or that `_` stands for the others.
- **Blender.** In a group's interface, a `Menu` socket whose items are the cases, chosen with
  `MenuSwitch`. Carried in a state (a `simulate` item, a record's field), an `Int`, the case's
  index, chosen with `IndexSwitch`. Whether a Menu value can itself be a Simulation zone item is
  to check in Blender before the host relies on it.

### D3. Enum with payload: one of a few shapes

- **Use.** Events (`Hit(by: String, damage: Int)`, `Pickup(item: String)`), commands
  (`Spawn(object: String, at: Vector)`, `Sound(name: String)`, `Goto(scene: String)`): I4, I5.
- **Written.** The same `enum`, its cases with fields:

  ```
  enum Command(Spawn(object: String, at: Vector), Sound(name: String), Goto(scene: String), Quit)
  ```

  `Command::Spawn(object: "Bullet", at: p)` builds one (a qualified call, parses today);
  `match c { Spawn(object, at): …, Quit: … }` takes it apart (S4).
- **Blender.** A `Bundle` with an `Int` item `case` and the case's fields (`CombineBundle`);
  `match` is an `IndexSwitch` on `case` and `GetBundleItem` per field (5.2+).
- **Choice.** One word, `enum`, for both D2 and D3 (as Rust and Swift do), or a second word,
  `variant`, for D3 (question 2).

### D4. List: an ordered sequence of one type

- **Use.** The events of a tick, the commands it returns, waypoints, a history for replay or a
  trail, an inventory's slots: I4, I5.
- **Written.** The type `[Command]`, the literal `[a, b, c]` and `[]`, the item `xs[i]` (S5, S6);
  the rest are functions the host gives: `len(xs)`, `filter(xs, keep)`, `sort(xs, by)`,
  `map(xs, f)` with `f` a nameless graph, `fold(xs, start, f)`.
- **Blender (5.2+).** A socket of structure `LIST`, written today `Vector(structure_type: LIST)`:
  `CombineList` (5.3) for a literal, `GetListItem`, `ListLength`, `FilterList`, `SortList`;
  `map` is `FieldToList` over the index, `fold` a `repeat` over the length. On 4.5, no lists: the
  host refuses them, or a list of numbers is the points of a geometry (D6).

### D5. Map: values by string key

- **Use.** An inventory (`"sword": 1`), named counters, flags of a quest, values loaded from a file.
- **Written.** The type `Map`, the item `bag["sword"]` (S6), and host functions `has(bag, k)`,
  `put(bag, k, v)`, `keys(bag)`. The value of a missing key is the type's default; `bag["k"] ?? 3`
  gives another (S7).
- **Blender (5.2+).** A `Bundle` with paths for keys: `GetBundleItem(bag, path: k)` (its output
  `exists` says whether the key is there), `StoreBundleItem`, `GetNestedBundlePaths` for the keys.
  On 4.5, none.
- **Note.** A record is a map whose keys are known when the text is written: prefer it whenever
  they are.

### D6. Table: one row per entity

- **Use.** Enemies, bullets, particles, pickups, NPCs: I6. The data-oriented layout of an entity
  component system, which Blender already is: a geometry's points are the rows, its attributes the
  columns, and a field is a system run on every row at once.
- **Written.** A record names the columns; the type `Geometry(record: Enemy)` (a type option,
  parses today) says a geometry is a table of them. Then `enemies.hp` reads a column as a field,
  `enemies with (hp: enemies.hp - 1)` writes one (S3, the same form as for a record), and spawning
  and despawning are `JoinGeometry` and `DeleteGeometry(selection: …)` as today.
- **Blender (all versions).** Points with named attributes: `NamedAttribute[INT](name: "hp")` for a
  read, `StoreNamedAttribute` for a write, `Points`, `JoinGeometry`, `DeleteGeometry`,
  `SampleIndex` / `SampleNearest` for "the enemy nearest the player", `AttributeStatistic` for a
  sum or a count.
- **Why it matters.** It is the one structure that scales to thousands of entities, and one that
  both Blender and Blade run fast. Without sugar, every attribute is a string and a type written at
  each read.

### D7. Grid: values on a lattice

- **Use.** Tile maps, fog of war, navigation costs, influence maps, cellular automata.
- **Written.** A 2D or 3D grid of one type, `Int(structure_type: GRID)` today; the cell `map[x, y]`
  (S6, two indices).
- **Blender (5.x).** Volume grids: `FieldToGrid` to build, `SampleGridIndex(grid, X, Y, Z)` for a
  cell, `SampleGrid` between cells, `GridGradient` and `GridLaplacian` for flows. For a tile map
  that is also drawn, a mesh `Grid` with a face attribute per tile works on 4.5 too, read with
  `SampleIndex` at `y * width + x`.
- **Blade.** Its 2D scenes may want a tile-map node of their own later; the text stays the same.

### D8. Option: a value or nothing

- **Use.** "The enemy nearest the player, if any", "the item in slot 3, if any", a key not in a map.
- **Written.** No new type: a lookup gives a value and an `exists` (as Blender's `NamedAttribute`
  and `GetBundleItem` already do), and `a ?? b` takes `b` where `a` does not exist (S7).
- **Blender.** `Switch` on the `exists` output.

### Small structures: library, not language

The standard library module `interactive` (section 6) steps them. Its first version, written before
any sugar, takes each field as an input and gives it back as an output: `timer`, `cooldown`,
`pulse`, `approach`, `damp`, `spring`, `tween`, `random float`, `chance`, `rising`, `falling`,
`toggle`, overlaps. Once `record` exists, the same graphs take records instead: `Timer` (left,
period), `Cooldown`, `Tween` (from, to, t, easing as an enum), `Spring` (value, velocity,
stiffness, damping), `Ring` (a list and a head, for a history or a replay), `Rng` (a seed and a
counter, for I8). That rewrite is the first test of the sugar on real code.

## 4. Syntactic sugar

Each form: how it is written, what it means in the core's syntax tree, and the ambiguity to watch.
None reserves a word.

| # | Sugar | Example | Means | Today |
|---|---|---|---|---|
| S1 | `record` declaration | `record Player(lives: Int = 3)` | a type with fields, at the top of a file beside the graphs | refused |
| S2 | `enum` declaration | `enum Mode(Idle, Walk)`, cases with fields | a type of cases | refused |
| S3 | `with` | `p with (lives: 2)` | a copy with fields changed; on a table, columns written | refused |
| S4 | `match` | `match mode { Walk: 4.0, _: 0.0 }` | a choice by case, an expression | refused (but `match(m) {}`) |
| S5 | Lists | `[a, b]`, `[]`, the type `[Vector]` | a list literal, a list type | refused |
| S6 | Indexing | `xs[i]`, `bag["k"]`, `map[x, y]` | an item of a list, a map, a grid | refused |
| S7 | Default | `a ?? b` | `a` where it exists, else `b` | refused |
| S8 | Map literal | `{"sword": 1, "potion": 3}` | a map | refused |

- **S1, S2: declarations.** A file holds `use` lines, then graphs, records and enums in any order.
  The fields of a record are written as a graph's inputs are (name, type, options, default, range),
  so the parser reuses that rule. `record` and `enum` are keywords only at the start of a top-level
  declaration followed by a name: a graph's input called `record` stays a name.
- **S3: `with`.** An infix word after an operand, followed by a parenthesised list of fields:
  `p with (lives: 2)`. It binds tighter than `|>` and looser than the operators, so
  `p with (lives: p.lives - 1) |> f()` pipes the new record. Chained, `p with (a: 1) with (b: 2)`.
- **S4: `match`.** `match subject { case: value, …, _: value }`, an expression. The subject is
  written without parentheses, because `match(m) {}` already reads as a call and a frame; a
  subject that needs them is bound first. A case with fields binds them for its value:
  `Spawn(object, at): at.x`. `_` (already contextual) stands for the other cases. The host checks
  that every case is covered.
- **S5: lists.** `[` where an expression starts is a list; `[` where a type is written is a list
  type. `[` after a call's name still opens its settings, as today.
- **S6: indexing.** After a value that is no call's name, `[…]` is an index when no `(` follows
  the `]`. The parser must look past the `]`: `Math[ADD](…)` is settings because `(` follows,
  `xs[i]` is an index because nothing does. This is the delicate one, to test hard against the
  conformance suite; `get(xs, i)` is the fallback if it proves fragile.
- **S7: `??`.** A token that does not exist today; it binds tighter than `? :`.
- **S8: map literals.** `{` where an expression starts. The least needed: a record covers known
  keys, `put` builds the rest. Kept last.

What stays out, from v1: no reserved word; no `on` / `when` blocks (imperative: an event is a value,
reacting is choosing one, I4); no `emit` (a command is a returned value, I5); no `state x = …`
mutation (the state is the tick's input and output, I1); no short lambdas or `fn` (a nameless graph
is the language's function value).

## 5. A tick, with and without the sugar

The same tick of a small top-down game. The player moves, dashes and fires; enemies lose a point of
health when hit and disappear at zero. `ActionAxis`, `ActionPressed`, `Collided` and `HitByBullet`
are Blade nodes (its `blade` target), as the Interactive Scene proposal places them.

**With the sugar** (refused by today's parser):

```
// @target blade
record Player(position: Vector, lives: Int = 3, cooldown: Float = 0.0)
record Enemy(position: Vector, hp: Int = 3)
enum Mode(Idle, Walk, Dash, Dead)
enum Command(Spawn(object: String, at: Vector), Sound(name: String), Quit)

logic graph tick(
    player: Player,
    mode: Mode,
    enemies: Geometry(record: Enemy),
    dt: Float,
    move: Vector = ActionAxis[name: "move"](),
    fire: Bool = ActionPressed[name: "fire"]()
) -> (player: Player, mode: Mode, enemies: Geometry(record: Enemy), commands: [Command]) {
  speed = match mode { Walk: 4.0, Dash: 8.0, _: 0.0 }
  can_fire = fire and player.cooldown <= 0.0
  next = player with (
    position: player.position + move * speed * dt,
    lives: Collided[with: "Enemy"]() ? player.lives - 1 : player.lives,
    cooldown: can_fire ? 0.25 : max(player.cooldown - dt, 0.0))
  hurt = enemies with (hp: HitByBullet() ? enemies.hp - 1 : enemies.hp)
  return (
    player: next,
    mode: next.lives <= 0 ? Mode.Dead : length(move) > 0.0 ? Mode.Walk : Mode.Idle,
    enemies: hurt |> DeleteGeometry(selection: hurt.hp <= 0),
    commands: can_fire ? [Command::Spawn(object: "Bullet", at: player.position)] : [])
}
```

**Today** (parses; the record is a `Bundle`, the mode an `Int`, the table's columns are strings,
and the one command is two outputs):

```bn
// @target blade
logic graph tick(
    player: Bundle,
    mode: Int,
    enemies: Geometry,
    dt: Float,
    move: Vector = ActionAxis[name: "move"](),
    fire: Bool = ActionPressed[name: "fire"]()
) -> (player: Bundle, mode: Int, enemies: Geometry, fired: Bool, fire_at: Vector) {
  p = SeparateBundle(player) -> (position: Vector, lives: Int, cooldown: Float)
  speed = IndexSwitch(mode, 0.0, 4.0, 8.0, 0.0)  // Idle, Walk, Dash, Dead
  can_fire = fire and p.cooldown <= 0.0
  lives = Collided[with: "Enemy"]() ? p.lives - 1 : p.lives
  next = CombineBundle(
    position: p.position + move * speed * dt,
    lives: lives,
    cooldown: can_fire ? 0.25 : max(p.cooldown - dt, 0.0))
  hp = NamedAttribute[INT](name: "hp").attribute
  hurt = enemies |> StoreNamedAttribute[INT](name: "hp", value: HitByBullet() ? hp - 1 : hp)
  return (
    player: next,
    mode: lives <= 0 ? 3 : length(move) > 0.0 ? 1 : 0,
    enemies: hurt |> DeleteGeometry(selection: NamedAttribute[INT](name: "hp").attribute <= 0),
    fired: can_fire,
    fire_at: p.position)
}
```

The sugar removes the repeated shapes, the magic numbers, the attribute strings and the one output
per command; the nodes it builds are the same.

## 6. Where each piece goes

| Piece | Where |
|---|---|
| Grammar of S1–S8, their syntax tree, printer and formatter, conformance cases | the core (this repository), a 1.x minor, Python and Rust together |
| What they build in Blender: Bundle, Menu or Int, List, attributes, Grid, by version | base-node-for-blender, its checker and translator |
| What they build in Blade; the `logic` kind, input, collision and command nodes | Blade, its `blade` target |
| `timer`, `cooldown`, `pulse`, `approach`, `damp`, `spring`, `tween`, `random float`, `chance`, `rising`, `falling`, `toggle`, overlaps | the standard library module `interactive`, written in `.bn`: in base-node-for-blender for Blender, and the same text as a Blade plugin, as it uses arithmetic, comparisons and Random Value only |

## 7. Recommendation and lots

No reserved word. Add the sugar in three minors, each once the one before has real game texts
behind it (Blade's Interactive Scene lot 1 gives the first ones):

1. **`record`, `enum` (with payload), `with`, `match`** (S1–S4): the structures every tick uses
   (D1–D3, D6). Blender 4.5+ for records and enums, 5.2+ for field-by-path updates.
2. **Lists and indexing** (S5, S6), with D4, D5, D7. Blender 5.2+. Indexing is the delicate grammar
   point; it may ship as `get(xs, i)` first.
3. **`??` and map literals** (S7, S8), only if texts ask for them.

The stdlib module `interactive` needed no new syntax and is written: base-node-for-blender, branch
`claude/project-thread-1zsk4m`, 18 graphs, 43 values checked in Blender 4.5, 5.2 and 5.3. It is
meant to serve as a Blade plugin too. Rewriting it with `record` and `enum` is how lot 1 of the
sugar gets tested.

## 8. Questions for Marc

1. Sugar instead of reserved words, contextual and in 1.x minors: agreed? *Recommended: yes.*
2. Events and commands: one word `enum` for plain cases and cases with fields, or `enum` and a
   second word `variant`? *Recommended: one word, `enum`.*
3. Entities as tables of points (D6, `Geometry(record: Enemy)`): the main way to hold many
   entities? *Recommended: yes, it is what Blender and Blade run fast.*
4. The list type: `[Command]`, or keep `Command(structure_type: LIST)` and add only the literal?
   *Recommended: `[Command]`, it is what a reader expects.*
5. Indexing `xs[i]`, which shares `[` with settings: ship it, or `get(xs, i)` only? *Recommended:
   try it in lot 2 against the conformance suite, fall back to `get` if it is fragile.*
6. When to start the grammar: now, or after the Interactive Scene's first game texts?
   *Decided 2026-12-05: the stdlib module now (named `interactive`, also a Blade plugin), the
   grammar after, tested by rewriting that module.*
