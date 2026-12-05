# Reserved words for games? — proposal

**State:** proposal, 2026-12-05, for Marc to decide. Nothing in the language, the parsers or the
conformance suite changes with this document.

**Question.** Should Base Node gain reserved words (`state`, `tick`, `on`, `input`, `emit`…) so that
a video game can be written in `.bn`, while `.bn` stays a functional language, with no imperative
mutable state?

**Short answer.** No reserved word. Every need of a game loop is already written with what the
language has (graph kinds and options, calls with a body, nameless graphs, named tuples, the
ternary, templates) and with a host's vocabulary. Two pieces of syntax may earn a place later,
`record` and perhaps `match`, and both can come as *contextual* syntax in a 1.x minor, without
reserving a word and without a new edition. Details in [section 6](#6-recommendation).

## 1. Facts this proposal stands on

From [`spec/reference.md`](../../spec/reference.md) and [`spec/versioning.md`](../../spec/versioning.md),
specification 1.0.0 (LTS), Edition 2026:

| Fact | Where |
|---|---|
| Reserved words: `graph`, `return`, `true`, `false`, `and`, `or`, `xor`, `not`, `dot`, `cross`, `inf`, `nan`. Contextual: `use`, `from`, `_` | reference, 2 |
| The core knows no destination. `repeat`, `simulate`, `foreach` are **not** words: they are names a host gives to calls with a body. This was a condition of 1.0.0 ("no zone is a word of the language") | reference, 2 and 6; versioning, 3 |
| A tree kind is any identifier (`geometry graph`, `shader graph`), its options are the host's (`geometry(is_tool: true) graph`) | reference, 3 |
| A nameless graph is a value, captures what it sees: Blender makes it a Closure | reference, 6; base-node-for-blender `spec/blender.md` 6.1 |
| An edition only grows after 1.0.0. A text that was read and is now refused is a **MAJOR**, i.e. a new edition. New syntax that every older text ignores (was an error before) is a **MINOR** | versioning, 3 |
| Precedent: templates (`<T: …>`) came in a minor, because a `<` after a graph's name was a syntax error before | reference, 3.4 |

In Blender (targets of base-node-for-blender, 4.5, 5.2, 5.3), the pieces a game loop needs exist as
nodes: the Simulation zone (state carried from frame to frame, `delta_time`), `SceneTime`,
`MenuSwitch` / `IndexSwitch`, `RandomValue` with a seed, `Raycast`, Bundles (`CombineBundle`,
`SeparateBundle`, `GetBundleItem`), Closures (`EvaluateClosure`), Lists from 5.2 (`FieldToList`,
`FilterList`, `GetListItem`, `ListLength`, `SortList`), `MousePosition` (tools only). Blender has no
keyboard, gamepad or collision event node: it is not a game runtime.

## 2. What a game needs, said functionally

A game is a fold over time. Each tick is a pure function:

```
tick : (state, inputs, dt) -> (state', commands)
```

The host owns the loop: it keeps `state`, reads the inputs, calls `tick` at a fixed rate, applies the
commands in order (move, spawn, play a sound, go to a scene), then draws. This is the Elm
architecture (`update : Msg -> Model -> (Model, Cmd Msg)`), and the synchronous dataflow languages
(Lustre, Esterel: a program is a function of the current inputs and the previous values) say the
same. It is also what Blade's Interactive Scene proposal recommends for its Logic trees: "a tick is
a function (state, inputs, dt) → (new state, commands)".

So the language must let a text write: a tick function, a state of several fields, the previous
value of something, inputs, events, commands, choices between modes, timers, randomness. Section 4
takes them one by one.

## 3. What a reserved word costs

1. **A new edition.** A reserved word refuses every text that uses it as a name, so after 1.0.0 it
   is a MAJOR, an Edition 2028, with every reader and printer knowing both.
2. **Names already in use.** The 1,161 `.bn` files on this machine (base-node-for-blender corpus,
   stdlib and examples, base-node-studio, Blade) use these candidates as names, counted as
   identifiers by the core's lexer:

   | Word | Uses | Files |
   |---|---|---|
   | `type` | 110 | 44 |
   | `input` | 58 | 11 |
   | `on` | 13 | 4 |
   | `match` | 10 | 10 |
   | `prev` | 10 | 3 |
   | `every` | 7 | 4 |
   | `previous` | 4 | 2 |
   | `self` | 2 | 1 |
   | `update` | 1 | 1 |
   | `state`, `tick`, `event`, `when`, `emit`, `init`, `pre`, `let`, `var`, `mut`, `spawn`, `signal` | 0 | 0 |

   Most come from Blender's socket names (`Type`, `Input`, `Match`), which a host cannot rename: a
   reserved word would push them to `type_`, `input_` everywhere.
3. **The core would name a destination.** `tick` or `input` mean something only to a host with a
   game loop. Blender has none. The core was made destination-free on purpose before 1.0.0; a game
   word breaks that line as `simulate` would have.

A *contextual* form (a word that is a keyword only where the grammar used to refuse the text) costs
none of this: it is a minor, the word stays a name everywhere else. The core's parser at `5ddb7bb`
refuses all of these today, so each could be added this way:

```
x = match m { WALK: 1.0, RUN: 2.0 }    2:13  statement expected (…), found 'm'
record Player(pos: Vector, vel: Vector) 1:8  expected graph, found 'Player'
on g { … }                             2:3  statement expected (…), found 'on'
```

while these already parse, as plain names and calls: `logic(rate: 60) graph tick(…)`,
`p = prev(v, 0.0)`, `state = 1.0`.

## 4. The candidates

Each one: the need, the keyword it would be, its functional meaning, the `.bn` it would allow, the
mapping to Blender, the way to write it without a keyword, and a verdict.

### K1. `tick` / `update`: the entry point of a frame

- **Keyword form.** `tick(state, dt) { … }` as a top-level declaration.
- **Meaning.** The pure function the host calls each frame.
- **Without a keyword.** It is a graph of a kind the host defines, with options for the loop:

  ```bn
  // @target blade
  logic(rate: 60) graph tick(position: Vector, velocity: Vector, dt: Float)
    -> (position: Vector, velocity: Vector) {
    "Moves the player with the arrow keys, with a little inertia"
    wish = CombineXYZ(x: ActionAxis[name: "move_x"](), y: ActionAxis[name: "move_y"]())
    v = velocity + (wish * 8.0 - velocity) * min(dt * 10.0, 1.0)
    return (position: position + v * dt, velocity: v)
  }
  ```

  `logic`, its option `rate`, the entry points `start` / `tick` / `end` and `ActionAxis` are Blade's
  (its `blade` target), as the Interactive Scene proposal already places them.
- **Blender.** No game loop. The same function is a geometry group run inside a Simulation zone,
  which is a deterministic replay over frames (see K2).
- **Verdict.** No keyword. A tree kind is already open to any host.

### K2. `state` / `var`: what lives from frame to frame

- **Keyword form.** `state score: Int = 0` inside a graph, updated by `score = score + 1`.
- **Meaning.** That second line is a mutation; to stay functional it must mean "the value of `score`
  at the next tick", which is exactly a fold.
- **Without a keyword.** Two ways, both existing:
  1. The state is the tick's inputs and outputs (K1), and the host carries it. This is the Elm way,
     and what Blade's loop does.
  2. Inside a graph, the host's call with a body that folds over time: `simulate`.

  ```bn
  geometry graph replay(geometry: Geometry, move: Vector) -> Geometry {
    s = simulate(position: (0.0, 0.0, 0.0), velocity: (0.0, 0.0, 0.0)) -> {
      v = velocity + (move * 8.0 - velocity) * min(delta_time * 10.0, 1.0)
      return (position: position + v * delta_time, velocity: v)
    }
    return geometry |> TransformGeometry(translation: s.position)
  }
  ```
- **Blender.** `simulate` is the Simulation zone, its states the zone's items, `delta_time` its
  Delta Time. Bakeable, so a played sequence is a cache.
- **Verdict.** No keyword. The language already says "the next value" with `return` in a body.

### K3. `pre` / `prev`: the value at the previous tick

- **Keyword form.** Lustre's `pre x` and `init -> x`: `jumped = pressed and not pre pressed`.
- **Meaning.** A delay of one tick, the one primitive of synchronous languages. Pure.
- **Without a keyword.** A host function, `previous(x, init)`. Its host turns each one into a state
  of the tick (Blade) or an item of the Simulation zone around the graph (Blender). Or, simpler and
  explicit: the previous value is a field of the state (K2), and a library function compares:

  ```bn
  // @module game
  logic graph rising(now: Bool, before: Bool) -> Bool { return now and not before }
  ```

  A named graph always has a kind, so a helper shared by Blade and Blender is written once per
  kind (`logic graph rising`, `geometry graph rising`), as the standard library already does for
  `geometry` and `compositor`.
- **Blender.** A Simulation zone item; or nothing to map when it is a state field.
- **Verdict.** No keyword. `previous` as a host function is worth trying in Blade after lot 1;
  `prev` and `previous` are used as names in 5 files, so a word is out anyway.

### K4. `input` / `pressed`: reading the player

- **Keyword form.** `input.pressed("jump")`.
- **Meaning.** A value of the current tick, read-only: an input of the function.
- **Without a keyword.** Host nodes reading the input map by action name (`ActionPressed[name:
  "jump"]()`, `ActionAxis[…]()`), or plain inputs of the tick with an implicit default, as
  `p: Vector = Position()` is today:

  ```bn
  logic graph tick(lives: Int, jump: Bool = ActionPressed[name: "jump"]()) -> (lives: Int) {
    return (lives: jump ? lives + 1 : lives)
  }
  ```
- **Blender.** No input node but `MousePosition` in tools. An input of the group, fed by a keyframed
  or recorded track: the replay of a played session.
- **Verdict.** No keyword. `input` is used 58 times as a name.

### K5. `on` / `when`: reacting to an event

- **Keyword form.** `on collision(other) { … }`, `when timer > 3.0 { … }`.
- **Meaning.** A block that runs when the event happens is imperative control flow: it implies
  statements that act. Functionally an event is a value: a `Bool` for this tick, or a list of what
  happened (collisions, messages), and reacting is choosing a value.
- **Without a keyword.**

  ```bn
  hit = Collided[with: "Enemy"]()            // Bool this tick
  lives_next = hit ? lives - 1 : lives
  hits = Collisions() |> FilterList(selection: s)     // a list, Blender 5.2+
  ```
- **Blender.** `Switch`; lists of events as Lists (5.2+).
- **Verdict.** No keyword, on principle: it would bring imperative blocks into the language.

### K6. `emit` / `spawn`: acting on the world

- **Keyword form.** `emit spawn("Bullet", at: p)`.
- **Meaning.** An effect. Functionally, a command is data returned by the tick and applied by the
  host after it, in order.
- **Without a keyword.** Outputs of the tick, named (`-> (state…, fire: Bool, fire_at: Vector)`),
  or a list of command values built by host nodes (`SpawnCommand[object: "Bullet"](at: p)`), joined
  into one output.
- **Blender.** Named outputs; a list of Bundles in 5.2+ (`CombineBundle` per command).
- **Verdict.** No keyword.

### K7. `match`: choosing by mode (state machines)

- **Keyword form.** `speed = match mode { WALK: 2.0, RUN: 5.0, JUMP: 3.0 }`.
- **Meaning.** A pure choice by an enum value: an expression, the multi-way ternary.
- **Without a keyword.** Already written, with Blender's names as the items:

  ```bn
  speed = MenuSwitch(menu: mode, Walk: 2.0, Run: 5.0, Jump: 3.0)
  next = IndexSwitch(state, idle_next, walk_next, jump_next)
  ```
- **Blender.** `MenuSwitch`, `IndexSwitch`.
- **Verdict.** No keyword. `MenuSwitch` reads as a `match` already. If a host-neutral form is ever
  wanted, it can be contextual (refused today, see section 3), never reserved (`match` names 10
  files).

### K8. `record`: naming the shape of a state

- **Keyword form.** `record Player(position: Vector, velocity: Vector, lives: Int = 3)` at the top
  of a file, then `Player` as a type, `Player(…)` to build, `p.lives` to read, `p with (lives: 2)`
  to copy with a change.
- **Meaning.** An immutable product type: functional, no mutation; `with` is a new value.
- **Without a keyword.** Named tuples in returns, and a Bundle in Blender, whose shape is written
  again at every use today:

  ```bn
  // the corpus, adding two exponents read from two bundles of one shape
  e = Math[ADD](
    Value: (SeparateBundle(a_value) -> (m: Int, e: Int, s: Bool)).e,
    Value_001: (SeparateBundle(b_value) -> (m: Int, e: Int, s: Bool)).e)
  ```

  A game state of ten fields makes this the real pain: the tick's signature, the `simulate` states
  and every `SeparateBundle` repeat it.
- **Blender.** `CombineBundle` / `SeparateBundle` / `GetBundleItem`, the record's fields as the
  bundle's items; on 4.5, Bundles are there too.
- **Verdict.** The one real gap, and not a game-only one. Not now: wait for game texts to show it,
  then add it as contextual top-level syntax in a 1.x minor (refused today: `expected graph`),
  with `record` remaining a name elsewhere. `type` cannot be the word (110 uses).

### K9. `every` / `after`: timers

- **Meaning.** A timer is state: a remaining time decremented by `dt`.
- **Without a keyword.** A library function on a state field:
  `graph cooldown(left: Float, dt: Float, fire: Bool, period: Float) -> (left: Float, ready: Bool)`.
- **Verdict.** No keyword; stdlib (`every` names 4 files).

### K10. `random`: randomness

- **Meaning.** Determinism needs a seeded source: random of (seed, tick index, id).
- **Without a keyword.** `RandomValue(seed: …, id: …)`, or `HashValue`, with the tick index.
- **Verdict.** No keyword.

### Summary

| # | Need | Word | Today | Verdict |
|---|---|---|---|---|
| K1 | Frame entry point | `tick` | tree kind `logic graph tick(…)` | no word |
| K2 | State across frames | `state` | tick inputs/outputs; `simulate` | no word |
| K3 | Previous value | `pre` | state field; host `previous(x, init)` | no word |
| K4 | Player input | `input` | host nodes; implicit defaults | no word |
| K5 | Events | `on`, `when` | `Bool` / lists + `? :`, `Switch` | no word, on principle |
| K6 | Effects | `emit` | named outputs, command lists | no word |
| K7 | Modes | `match` | `MenuSwitch`, `IndexSwitch` | no word; contextual later if wanted |
| K8 | State shape | `record` | Bundles, shape repeated | gap: contextual syntax later |
| K9 | Timers | `every` | stdlib on a state field | no word |
| K10 | Randomness | `random` | seeded `RandomValue` | no word |

## 5. Where each piece goes

| Piece | Where | Why |
|---|---|---|
| Grammar | nothing now | section 3 |
| `logic` kind, `start` / `tick` / `end`, action and command nodes, collisions, `previous` | Blade, its `blade` target | game runtime is Blade's; base-node stays generic |
| Pure helpers: `rising`, `falling`, `cooldown`, `approach`, `spring` | a `game` module of the standard library, written in `.bn` with math only | portable: the same body in Blade and in Blender, one graph per kind |
| Replay of a tick in Blender | base-node-for-blender, later: a tick written as a geometry group inside `simulate` | Blender as a viewer of a game's logic, deterministic and bakeable |
| `record` (and maybe `match`) | the language, a 1.x minor, contextual | only once real game texts ask for it |

## 6. Recommendation

**Do not add reserved words.** A game in `.bn` is a pure tick function in a host's tree kind; state,
events, commands and modes are values, which the language already writes. Reserving `state`, `on`,
`input` or `tick` would cost an Edition 2028, would push names used in up to 80 of the 1,161 files to `type_`, `input_`…, and
would make the destination-free core name a game runtime.

Keep one door open: **`record`**, an immutable product type, as contextual syntax in a minor, once
Blade's Interactive Scene lot 1 has real game texts. `match` only if `MenuSwitch` turns out not to be
enough outside Blender.

## 7. Questions for Marc

1. No reserved word for games: agreed? *Recommended: yes.*
2. The tree kind's name for game logic in Blade: `logic` or `game`? *Recommended: `logic`, as in
   the Interactive Scene proposal; a game is the file, its logic is the tree.*
3. State in lot 1: explicit inputs and outputs of the tick (Elm), or a host `previous(x, init)`
   (Lustre)? *Recommended: explicit first; `previous` after lot 1 if texts get heavy.*
4. `record`: open it as a language ticket once lot 1 has game texts, or never? *Recommended: wait
   for lot 1, then decide on real texts.*
5. Blender: replay of a tick inside a Simulation zone (logic previewed in Blender), later, or not
   at all? *Recommended: later, after Blade's lot 1.*
