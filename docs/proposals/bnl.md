# Proposal: `.bnl`, the whole graph beside its `.bn`

**State:** decided 2026-12-09; implemented 2026-12-10 in base-node-for-blender (export, import,
Copy as .bnl and .bny, a `.bnl` next to a `.bn` or a `.bny`). The format is specified in [spec/bnl.md](../../spec/bnl.md),
which supersedes the line syntax sketched below: one `node` line kind for everything (Group Inputs are
`<input>`, `<input>~2`, the Group Output `<output>`, reroutes `<reroute>`, a zone's input
`<zone>::<input>`), an access `p.x` addressed after its value (`h/0.x`), sockets by identifier, and
the lines of the code's nodes in the order of the tree. Carrying the layout over to an edited `.bn`
matches the two codes node by node, as described here (spec: "In step or not"). Decided by the author on
2026-12-09:

1. The layout never goes in the `.bn`. A twin file, `.bnl`, stores the whole graph, its code and its
   layout; the `.bn` is the coders' view of it.
2. The `.bnl` is to the `.bn` what the `.pyc` is to the `.py`.
3. One `.bnl` for `.bn` and `.bny` alike: there is no `.bnyl`.

## The question

A reader of the Blender forum objected that a language for node graphs must also keep what the
canvas shows: where the nodes sit, the reroutes, the frames. They are right that a `.bn` text read back
into Blender does not give the tree that was written out: the nodes are arranged anew, the reroutes
are gone. They are also right that a graph's author cares about that layout: it is how the graph is
read on the canvas, the way indentation is how code is read.

## The idea: two files, like Python's bytecode

`ripples.bn` stays what it is: the graph as code, for whoever reads and writes code. Beside it,
`ripples.bnl` stores **the whole graph**: the same code, and everything the canvas shows that the
code leaves out. The `.bnl` alone is complete: open it and you get the tree as it was drawn. The
`.bn` alone is complete too, as code: build it and you get the same tree, computing the same values,
arranged by the host.

It works like Python's `.pyc` beside its `.py`:

| Python | Base Node |
|---|---|
| `.py`, the source people edit | `.bn` (or `.bny`), the code people edit |
| `.pyc`, what the machine keeps, written by tools | `.bnl`, what the graph editor keeps, written by tools |
| The `.pyc` records the hash of the `.py` it was made from ([PEP 552](https://peps.python.org/pep-0552/)) | The `.bnl` records the hash of the code it holds |
| `.py` edited: the `.pyc` is stale, made again at the next import | `.bn` edited: the `.bnl` takes the new code at the next read, its layout kept |
| Nobody edits a `.pyc` | Nobody edits a `.bnl` |

One difference: a `.pyc` can be thrown away, since the `.py` makes it again. A `.bnl` cannot: the
places chosen with the mouse are in it and nowhere else. It is kept, and versioned (see [Git](#git)).

A first draft put the layout in a section at the end of the `.bn`. It was dropped: a node moved with
the mouse would then change the code's file, and two people moving nodes would get a merge conflict
in it. With two files, the `.bn` changes only when the code does.

## What the text keeps today

To be fair to the language first. A `.bn` exported from Blender already holds, besides the nodes,
their links and their values:

- frames: their title, their color, their nesting, which statements they hold, a frame written in
  several blocks (`"Title" .. {}`), and notes (`"Note" #tomato {}`);
- the looks of a node that has a statement: `@ "Label" #color hide mute`;
- the names given by hand: a node named by its author becomes a named statement;
- comments, on the statement, the block or the graph they go with;
- the interface: panels, their order, the options of each item and panel (`default_closed`,
  `hide_value`, `hide_in_modifier`…), the description;
- the order of the links of a multi-input socket.

## What the text leaves out

Checked in the exporter of `base-node-for-blender` (`addon/host/reader.py`, the tree → text way,
and `addon/host/builder.py`, `addon/host/arrange.py` for the way back), against the properties of
Blender 5.3.1 (`bpy.types.Node`, `NodeFrame`, `NodeReroute`, `NodeSocket`, `NodeLink`,
`NodeTree`).

### Where things are

| What | Blender | Today |
|---|---|---|
| Position of every node | `Node.location` | Not written. The builder arranges a new tree (`arrange.py`, Sugiyama). A rebuild into the same tree keeps the place of the nodes by their name (`builder.py`, `kept`), but only inside that `.blend`: the file never holds it |
| Width of a node | `Node.width` | Not written |
| Reroutes | `NodeReroute` | Followed and dropped (`SKIP`, `source()`): the link goes straight from the source to its user. Lost: the points, their chain, a reroute feeding several inputs, a reroute's label, a reroute with no input |
| Group Input nodes | `NodeGroupInput` | The text has none: inputs are names. Lost: how many copies the tree has, where each one is, which inputs each one shows, their label, color, collapse |
| Group Output node | `NodeGroupOutput` | Its place. Extra, inactive Group Outputs are dropped, with a warning |
| Input node of a zone | `GeometryNodeRepeatInput`… | It has no statement of its own: its place, label, color, collapse are lost (with a warning) |
| Separate XYZ of `v.x` | `ShaderNodeSeparateXYZ` | The text writes `v.x`; the builder makes one Separate XYZ per vector: its place |
| A frame's box | `NodeFrame.location`, `width`, `height` | A frame around nodes shrinks to them, so its box follows. A note (a frame around no node) and a frame with `shrink` off get a place of the builder's own |
| A frame's settings | `NodeFrame.shrink`, `label_size` | Not written |
| A frame's text | `NodeFrame.text` | The Text datablock a frame shows: not written |

### How the nodes are drawn

| What | Blender | Today |
|---|---|---|
| Hidden sockets (Ctrl H) | `NodeSocket.hide` | Not written: every socket shows again |
| Settings shown or hidden | `Node.show_options` | Not written |
| Preview, texture | `Node.show_preview`, `show_texture` | Not written |
| Warnings passed up | `Node.warning_propagation` | Not written |
| Gizmo pinned | `NodeSocket.pin_gizmo` | Not written |
| Looks of nodes with no statement | `label`, `color`, `hide` | Group Inputs, zone inputs: reported lost, never written |
| Comments of nodes with no statement | | Group Inputs, reroutes, zone inputs: reported lost (`comments.UNWRITTEN`) |

### What the evaluation ignores, though it is not drawing

| What | Blender | Today |
|---|---|---|
| Muted links | `NodeLink.is_muted` | Dropped, without a warning: the link is gone after a round trip |
| Names of the other nodes | `Node.name` | `Math.001` is not kept: a node written inline gets a new name. A driver or a script that names the node breaks |
| The tree's color tag | `NodeTree.color_tag` | Not written |
| Default width of its group nodes | `NodeTree.default_group_node_width` | Not written |

### Left out on purpose (decision 7)

The editor's state, not the graph's: the selection (`select`), the active node, the view's center
and zoom. A `.blend` keeps them, but in a text they would change at every click and fill every diff.
The tree's annotation (`NodeTree.annotation`, a Grease Pencil drawing over the canvas) is a drawing,
not a layout: it would need its own format, later if ever.


## Principles

1. **The `.bn` is the truth of the code, the `.bnl` the truth of the canvas.** The `.bnl` holds a
   copy of the code so that it is a whole graph on its own; when the two disagree on the code, the
   `.bn` wins and the `.bnl` follows. Nothing in the `.bnl` can change what the graph computes.
2. **Blind to evaluation.** What the `.bnl` adds to the code is only what no evaluation reads. A
   `.bn` built alone and its `.bnl` opened compute the same thing, value for value. This is the test
   of every attribute: one the evaluation reads goes in the code, never in the layout.
3. **Kept by the tools, never by a person.** Programs write the `.bnl` and keep it in step with its
   `.bn`: the graph editor, the formatter, the language server. Nobody is asked to edit it, to fix
   it, or to read it. What no longer fits is dropped without a word to the user. See
   [Who keeps the `.bnl` true](#who-keeps-the-bnl-true).
4. **The `.bn` does not change.** No coordinate, no new form, no new keyword: the language and its
   versions are untouched. The `.bnl` is a format of its own, with its own version.
5. **One `.bnl` for every spelling.** `.bn` and `.bny` read to the same syntax tree. The `.bnl` holds
   that tree and addresses its nodes in it, not in the characters of a text: it serves a `.bn` and a
   `.bny` alike. There is no `.bnyl`.
6. **Host-neutral.** The coordinates are the canvas's, x to the right and y up, in the units of a
   node editor at scale 1 (Blender's `location_absolute`): a node's place is its top-left corner.
   Which attributes a host reads is the host's: one that does not know an attribute skips it.

## The `.bnl` file

### Name

`ripples.bn` and `ripples.bnl`, in the same folder, same stem.

`.bnl` is taken by little: an obsolete netlist format of MicroSim PCBoard (OrCAD's ancestor) and the
audio of some talking reading pens ([fileinfo](https://fileinfo.com/extension/bnl),
[filext](https://filext.com/file-extension/BNL)). Nothing in the node, Blender or 3D world uses it.

### Parts

```
// bnl 1 code sha256:9f2c…e41a
geometry graph ripples(mesh: Geometry, height: Float = 0.4, speed: Float = 1.0) -> Geometry {
  …the code, as the formatter prints it in .bn…
}
// layout
graph ripples color_tag GEOMETRY
node ripples::h at (360, 160) width 180
…
```

1. **The head**, one line: the format and its version (`bnl 1`), then the hash of the code it holds.
   The hash is taken over the code as the `.bn` formatter prints it, comments included: a `.bn` and
   a `.bny` of the same tree have the same hash, and reformatting a file by hand changes nothing.
2. **The code**: the graph's code, printed in `.bn`, canonical, whatever spelling the view uses.
   This is what makes the `.bnl` whole.
3. **The layout**, after a `// layout` line: one line per fact, each standing alone (see below).

A reader that knows `.bn` but not `.bnl` can still read a `.bnl`'s code: everything outside it is a
`//` comment.

### When the code is not the `.bn`'s

Every tool that opens a `.bnl` beside a `.bn` first compares the hash of the head with the hash of the
`.bn`'s code:

- **Same hash.** The `.bnl` is in step: it is read as it is.
- **Another hash.** The `.bn` was edited since (by hand, by a merge, by a tool that does not know
  `.bnl`). The `.bn` wins: the tool takes its code, carries the layout over from the old code to the
  new one, and writes the `.bnl` again with the new hash. Nobody is asked anything.

Carrying the layout over is where the copy of the code pays: the tool has the old tree and the new
one, and matches them node by node, as a diff does, instead of guessing:

- a statement renamed, with the same expression, keeps its lines under its new name;
- a node moved to another argument, a statement split or joined: the node is found by what it
  calls and what feeds it, and its line follows;
- a node of the new code with no match gets no line, and the host places it near the nodes that
  have one;
- a node of the old code that is gone takes its lines with it.

The worst a stale `.bnl` can do is put a node in an old place. It never changes a value, never stops
a build and never needs a person.

## The layout lines

Each line starts with what it places: `graph`, `node`, `input`, `output`, `frame`, `reroute`, `wire`.
Then comes the place it names, then the attributes, each a word and its value; the printer writes
them in the order of the tables below.

Every place starts with the graph's name, quoted when the graph's is, then `::`. `::` enters a body:
the graph's, then a zone's or a nameless graph's (`zones::r::top`, the statement `top` in the body of
`r`). No line needs another to be read: lines can be sorted, merged, dropped one by one (see
[Git](#git)).

### Addresses

A `node` line names one node of the tree:

| Address | The node |
|---|---|
| `ripples::h` | The node the statement `h = …` makes: the top of its expression |
| `ripples::h/0`, `ripples::h/offset` | The node written inline as the argument of `h` at position 0, or named `offset` |
| `ripples::h/0/1` | Again, one argument down |
| `ripples::return`, `ripples::return/0` | The top of the return's expression, then its arguments. For a return of several fields, `return/Geometry` is the node of the field `Geometry` |
| `ripples::p.x` | The node the host makes for the access `p.x` (a Separate XYZ): `p.y` names the same one |
| `zones::r::top` | The statement `top` in the body of the zone `r` |
| `"tuple tiles"::h` | A quoted name, as the text writes it |

The steps follow the syntax tree, which `.bn` and `.bny` share:

- a pipe (`a |> F()` in `.bn`, `a >> F()` in `.bny`) gives `a` to `F` as its argument 0: in
  `return mesh |> SetPosition(…) |> SetShadeSmooth()`, `return` is the Set Shade Smooth, `return/0`
  the Set Position;
- an operator is a call of its operands: in `h = a * 6.0 - t`, `h` is the subtraction, `h/0` the
  multiplication;
- a ternary is a call of its condition and branches, 0, 1, 2, however it is spelled
  (`c ? a : b` in `.bn`, `a if c else b` in `.bny`: the condition is 0 in both);
- an access the host makes a node of (`Position().z`) is a call of one argument: in
  `top = Position().z >= sum`, `top/0` is the Separate XYZ, `top/0/0` the Position;
- a step that reaches no node (a name, a literal, an input of the graph) is an address of nothing:
  the line is dropped.

A deep path (`h/0/0/1/0`) is the price of a code file that is not touched for the canvas. Nobody types
it: the exporter writes it, the formatter keeps it true.

### Node attributes

| Attribute | Blender | Example |
|---|---|---|
| `at (x, y)` | `location_absolute` | `at (-200, 40)`, whole numbers |
| `width w` | `width` | `width 180` |
| `hides in (…) out (…)` | `NodeSocket.hide` | `hides in (selection, position)`: the keys of the sockets, as the text writes them |
| `pins (…)` | `NodeSocket.pin_gizmo` | `pins (value)` |
| `options off` | `show_options` | the node's settings hidden |
| `preview`, `texture` | `show_preview`, `show_texture` | |
| `warnings NONE` | `warning_propagation` | `ALL`, `ERRORS_AND_WARNINGS`, `ERRORS`, `NONE`: the host's values |
| `name "Math.001"` | `name` | the host's name of every node the text does not name (parity) |

A node's label, color, collapse and mute stay where they are, in its `@` look in the `.bn`: the text
already holds them, and a node with a look gets a statement. The `.bnl` gives a look only to what
has no statement: Group Inputs, zone inputs, reroutes (`label "…"`, `color teal`, `collapsed`).
Colors are written without `#`, so the line reads the same next to a `.bn` or a `.bny`.

### Group Inputs and Group Output

```
input ripples at (-900, 40) shows (mesh)
input ripples i2 at (-700, -260) shows (height, speed) collapsed
output ripples at (1100, 120)
```

Each `input` line is one Group Input node of the tree, in the order of the lines; with no `input`
line the host makes one. `shows (…)` lists the inputs it shows, all of them when left out. An input
shown by several copies feeds its users from the first copy that shows it, unless a `wire` says
otherwise (`wire ripples::i2.height -> mix(factor)`): a copy gets a name, like `i2`, only when a wire
needs it. `output` places the Group Output. In a zone, `input zones::r` is the zone's input node.

### Frames

```
frame ripples::"Waves" label_size 16
frame ripples::"Tune the rings here" at (-900, -480) size (360, 120)
frame ripples::"Terrain"/"Noise" free at (-400, 300) size (900, 500)
frame ripples::"Noise"[2] text "rings.txt"
```

A frame is named by its title, then the titles of the frames inside it, `/` between them (`""` is a
frame with no title). Two frames of the same title in the same place are told apart by their order,
`[2]` for the second. A frame continued in several blocks is one frame.

| Attribute | Blender | When |
|---|---|---|
| `at (x, y)`, `size (w, h)` | `location_absolute`, `width`, `height` | A note, or a frame that does not shrink: a frame around nodes takes the box of its nodes |
| `free` | `shrink` off | |
| `label_size n` | `label_size` | |
| `text "…"` | `text` | The Text datablock shown in the frame: its name, and its content as a string (decision 6) |

### Reroutes and wires

```
reroute ripples::r1 at (480, -20)
reroute ripples::r2 at (480, -140) label "height"
wire ripples::h -> r1 -> return/0/offset(z)
wire ripples::r1 -> r2 -> mix(b)
wire ripples::muted p -> return/0(position)
```

A `reroute` is a point with a name of the `.bnl`'s own, one the graph does not use. A `wire` draws
one link of the tree: its source, written as the text writes a value (`h`, `p.x`,
`velocity.attribute`, an input's name), the points it goes through, and the input it ends at, the
address of a node then the key of its socket in parentheses. The graph's name comes once, before
the source: the rest of the wire is in the same body. A reroute that feeds several inputs is in
several wires; the first one says where it comes from. A wire must agree with the tree: if the text
has no such link, the wire is dropped. A reroute in no wire is a reroute with no input.

`muted` is a link the text does not have, and the evaluation does not read: its source and its
input, kept to be drawn.

### The graph

```
graph ripples color_tag GEOMETRY node_width 160
```

`color_tag` and `node_width` (`default_group_node_width`): what the tree is drawn with.


## An example

`ripples.bn`, as it is written today:

```bn
geometry graph ripples(mesh: Geometry, height: Float = 0.4, speed: Float = 1.0) -> Geometry {
  "Lifts a mesh in rings around its center"
  p = Position()
  "Waves" #teal {
    r = length(CombineXYZ(x: p.x, y: p.y))
    h = sin(r * 6.0 - SceneTime().seconds * speed) * height
  }
  "Tune the rings here" #tomato {}
  return mesh |> SetPosition(offset: CombineXYZ(z: h)) |> SetShadeSmooth()
}
```

`ripples.bnl`, beside it, as the graph editor writes it:

```
// bnl 1 code sha256:9f2c…e41a
geometry graph ripples(mesh: Geometry, height: Float = 0.4, speed: Float = 1.0) -> Geometry {
  "Lifts a mesh in rings around its center"
  p = Position()
  "Waves" #teal {
    r = length(CombineXYZ(x: p.x, y: p.y))
    h = sin(r * 6.0 - SceneTime().seconds * speed) * height
  }
  "Tune the rings here" #tomato {}
  return mesh |> SetPosition(offset: CombineXYZ(z: h)) |> SetShadeSmooth()
}
// layout
graph ripples color_tag GEOMETRY
input ripples at (-900, 40) shows (mesh)
input ripples i2 at (-760, -300) shows (height, speed) collapsed
node ripples::p at (-900, 220)
node ripples::p.x at (-720, 220)
node ripples::r/0 at (-540, 220)
node ripples::r at (-360, 220)
node ripples::h/0/0/1/0 at (-720, -60)
node ripples::h/0/0/1 at (-540, -60)
node ripples::h/0/0/0 at (-180, 220)
node ripples::h/0/0 at (0, 160)
node ripples::h/0 at (180, 160)
node ripples::h at (360, 160)
node ripples::return/0/offset at (560, 40) hides in (x, y)
node ripples::return/0 at (740, 120) hides in (selection, position)
node ripples::return at (920, 120)
output ripples at (1100, 120)
frame ripples::"Waves" label_size 16
frame ripples::"Tune the rings here" at (-900, -480) size (360, 120)
reroute ripples::r1 at (480, -20)
wire ripples::h -> r1 -> return/0/offset(z)
```

The same graph written as `ripples.bny` has this very `ripples.bnl`, hash included.

## Who writes what

| Who | Reads | Writes |
|---|---|---|
| The graph editor (Blender's add-on, Blade) | The `.bnl` when there is one (after the hash check), else the `.bn` | Both, together: the `.bnl` whole, and the `.bn` (or `.bny`) only when its code changed |
| A person in a text editor | The `.bn` | The `.bn`, nothing else |
| The formatter, the language server | The `.bn`, then its `.bnl` | The `.bn` as always; its `.bnl` brought in step (hash check) when there is one |
| A merge in git | Both | Both, as git merges text (see [Git](#git)); the next tool brings the `.bnl` in step |

Moving a node in the graph editor rewrites the `.bnl` only: the `.bn`'s code did not change, so it is
not written.

### When a file is missing or alone

| Case | What happens |
|---|---|
| `.bn` and `.bnl`, same hash | The graph editor opens the `.bnl`: code and canvas as they were |
| `.bn` and `.bnl`, another hash | The `.bn` wins; the `.bnl` follows, its layout carried over |
| `.bn` only | The host arranges the graph, as today; the first save in the graph editor writes the `.bnl` |
| `.bnl` only | Complete: the graph editor opens it, and writes the `.bn` from its code at the first save. This is the file to share when the canvas matters |
| A `.bnl` that does not read (an unknown version, a broken head) | Ignored, as if there were none; the next save writes it again |
| `ripples.bn` and `ripples.bny` both | Two views of one graph: they must print the same code, else the newer one wins and the other is written again from the `.bnl` |
| A `.bn` renamed by hand | Its `.bnl` stays under the old name, alone, and is complete: the next `fmt` of the folder renames it when its hash matches the renamed `.bn`, else leaves it as a graph of its own |

### `.bn` or `.bny`: which view

A project keeps one view per graph: a `.bn` or a `.bny`. The `.bnl` holds the code in `.bn`, and the
graph editor writes the view the project already has, `.bn` when there is none. Converting a view
(`bn fmt --to bny`) does not touch the `.bnl`: same tree, same hash.

## Who keeps the `.bnl` true

The `.bnl` is the tools' business. A person may open it, but is never asked to: no message, no
warning in the editor, no failed build because of it. What does not fit is cleaned up by the program
that meets it.

**The tree is the truth of the canvas.** Each save in the graph editor writes the `.bnl` anew from
the tree, whole: it never patches an old one.

**The `.bn` is the truth of the code.** The hash check above: any tool that finds the `.bnl` behind
its `.bn` brings it in step.

**Reading never fails because of it.** The layout lines are read one by one. A line that does not read
(a typo, a merge's leftovers) is dropped alone. A line that names no node, a wire the tree does not
have, a key a node no longer has: dropped. Two lines for the same node: one is kept. What is dropped
goes to the tool's debug log, nowhere the user looks.

**The formatter cleans.** `fmt` rewrites the layout lines without what does not fit, and sorts them:
graphs in the order of the code, and in each one the graph line, inputs, nodes in text order, output,
frames, reroutes, wires. An attribute no host knows is kept: another host may read it.

## Git

**Version both.** The `.bn` for the code, which people read, review and merge; the `.bnl` for the
canvas, which nothing else holds. A project that does not care about its canvas lists `*.bnl` in its
`.gitignore`, and everything still works, arranged by the host.

```
# .gitattributes
*.bnl merge=union linguist-generated
```

**Merges never stop on a `.bnl`.** `union` is a driver built into git: no `git config`, it works in
every clone that has the `.gitattributes`. On a hunk both sides changed, it keeps the lines of both
instead of a conflict:

- in the layout, a node moved by two people then has two lines: the reader keeps one, the next
  `fmt` leaves one;
- in the code, the `.bnl`'s copy may come out as a mix of both sides. It does not matter: the `.bn`
  is merged by git as any code, its conflicts are real ones and a person solves them, and the next
  tool to open the pair finds the hash changed and takes the code from the `.bn`.

So a merge stops only where two people changed the same code in the `.bn`, never on the layout.

**Reviews read the code.** `linguist-generated` folds the `.bnl` in GitHub's diffs: a pull request
shows the `.bn`. A change of code shows in both files, once readable in the `.bn` and once folded in
the `.bnl`.

## Tests

The code's round trip is already held to pixel parity: a tree exported to `.bn` and built again
renders the same pixels (author's report, 2026-12-09). The `.bnl` adds three checks on top of it,
for every graph of the conformance corpus:

1. **Blind to evaluation.** The tree built from the `.bn` alone and the tree opened from the `.bnl`
   render the same pixels. A difference is a bug in the `.bnl`: something the evaluation reads went
   into the layout.
2. **Layout round trip.** Tree → `.bnl` → tree → `.bnl` gives the same `.bnl`, byte for byte, and the
   two trees have every node, reroute and frame at the same place, the same width, the same hidden
   sockets.
3. **Carried over.** A set of edits made to the `.bn` by hand (a rename, an argument moved, a
   statement split, one removed, one added): after the hash check, every node the edit did not touch
   keeps its place, and no line of the `.bnl` names a node that is gone.

## Not adopted

| Form | Why not |
|---|---|
| A layout section at the end of the `.bn` | Moving a node changes the code's file, and two people moving nodes get a merge conflict in it. `textconv` hides the section from diffs, not from merges; a merge driver of our own needs a `git config` in each clone |
| A `.bnl` with the layout only | Then neither file is the whole graph: a canvas cannot be shared in one file, and following an edit of the `.bn` means guessing, with no old code to compare to |
| A `.bnyl` for the `.bny` | The `.bn` and the `.bny` are the same tree: one `.bnl` holds it, its code printed in `.bn` |
| The `.bnl` as the only versioned file, the `.bn` made from it | Reviews and merges of code would go through a file full of coordinates |
| `@ at(-200, 40)` in the look | Coordinates on every line of the code: it reads worse, and an inline node has no look, so it would have to become a statement |
| Blocks in the layout (`layout ripples { … }`) | A brace is a line that needs another one: a union merge or a dropped line would break the block. Each line says its graph instead |
| Nodes numbered in build order (`#12 at …`) | Short, but one statement added shifts every number after it |
| A JSON or binary `.bnl` | A merge by lines needs one fact per line; and the code inside it should stay `.bn`, readable as it is |
| Blender's node names as addresses | Only Blender has them, and a text read again makes new ones; the tree's own names are the ones every host shares |

## Decisions

Taken by the author on 2026-12-09, besides those at the top.

1. The code in the `.bnl` is canonical `.bn`, whatever the view.
2. The add-on's "Copy as text" offers the three formats: `.bn`, `.bny`, `.bnl`.
3. **Parity:** the `.bnl` is made to hold everything. A tree opened from a `.bnl` is the tree that
   was saved, property for property: every node's `name` is written (`name "Math.001"`), not only
   those a driver names.
4. Muted links go in the layout (`wire … muted`).
5. The format is specified in `spec/bnl.md`, with its own version (`bnl 1`); the `.bn` reference is
   untouched. The attributes are the host's: the spec gives the format, the addresses and the
   cleaning rules, and one table of attributes per host (Blender's first).
6. A frame that shows a Text datablock (`NodeFrame.text`, an edge case) has its name and its
   content written in the `.bnl`, so that the frame shows the same text wherever it is opened.
7. The editor's state stays out of the `.bnl`: the selection, the active node, the view's center and
   zoom, the tree's annotation. They change at every click and would fill every diff and merge, for
   no use to the graph.
