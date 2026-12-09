# Proposal: the layout section, what the canvas shows and the evaluation never reads

**State:** proposal, 2026-12-09. Nothing implemented. Open questions at the end.

## The question

A reader of the Blender forum objected that a language for node graphs must also keep what the
canvas shows: where the nodes sit, the reroutes, the frames. They are right that a `.bn` text read back
into Blender does not give the tree that was written out: the nodes are arranged anew, the reroutes
are gone. They are also right that a graph's author cares about that layout: it is how the graph is
read on the canvas, the way indentation is how code is read.

This proposal adds an **optional layout section** to `.bn`: everything the evaluation does not read
and the text leaves out today, written apart from the graph, so that the base text stays as it is
and a reader can drop the whole section without losing a node, a link or a value.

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

### Left out on purpose, and proposed to stay so

The editor's state, not the graph's: the selection (`select`), the active node, the view's center
and zoom. A `.blend` keeps them, but in a text they would change at every click and fill every diff.
The tree's annotation (`NodeTree.annotation`, a Grease Pencil drawing over the canvas) is a drawing,
not a layout: it would need its own format, later if ever.

## Principles

1. **Blind to evaluation.** The layout section holds only what no evaluation reads. A text and the
   same text without its layout section build trees that compute the same thing, value for value.
   This is the test of every attribute: an attribute the evaluation reads does not go there.
2. **Apart.** The graph's text does not change: no coordinate in a statement, no new form in an
   expression. The section comes after the last graph, the formatter keeps it there, an editor
   folds it, and a tool removes it or moves it to a file of its own in one step.
3. **Kept by the tools, never by a person.** Programs write the section and keep it true to the
   text: the exporter, the formatter, an editor. Nobody is ever asked to fix it. An entry that no
   longer fits the text is dropped without a word to the user, a node with no entry is placed by the
   host near the nodes that have one, and the next write of the section has neither. See
   [Who keeps the section true](#who-keeps-the-section-true).
4. **Addressed by the text.** An entry names its node the way the text reaches it: by the name of
   its statement, then by the argument it is written in. No hidden numbering: an edit to one
   statement leaves the entries of the others valid.
5. **Host-neutral.** The coordinates are the canvas's, x to the right and y up, in the units of a
   node editor at scale 1 (Blender's `location_absolute`): a node's place is its top-left corner.
   Which attributes a host reads is the host's: one that does not know an attribute skips it.

## The syntax

### The section

```bn
layout ripples {
  // entries, one per line
}
```

`layout`, the name of the graph it lays out (quoted when the graph's name is), and a block. One
section per graph, after the last graph of the file, in the order of the graphs. `layout` is not a
reserved word: at the top of a file a graph starts with its kind then `graph` or `(`, and `layout`
followed by a name then `{` cannot be one. A graph or a node called `layout` stays possible.

### Entries

Each line starts with what it places: `node`, `input`, `output`, `frame`, `reroute`, `wire`, or
`graph`. Then come the attributes, each a word and its value, in any order; the printer writes them
in the order of the tables below.

```bn
node h at (360, 160) width 180
input at (-900, 40) shows (mesh)
output at (1100, 120)
frame "Waves" label_size 16
reroute r1 at (480, -20)
wire h -> r1 -> return/0/offset(z)
graph color_tag GEOMETRY
```

### Addresses

A `node` entry names one node of the text:

| Address | The node |
|---|---|
| `h` | The node the statement `h = …` makes: the top of its expression |
| `h/0`, `h/offset` | The node written inline as the argument of `h` at position 0, or named `offset` |
| `h/0/1` | Again, one argument down |
| `return`, `return/0` | The top of the return's expression, then its arguments. For a return of several fields, `return/Geometry` is the node of the field `Geometry` |
| `p.x` | The node the host makes for the access `p.x` (a Separate XYZ): `p.y` names the same one |
| `"tuple tiles"` | A quoted name, as the text writes it |

The steps follow the text as it is written:

- a pipe `a |> F()` gives `a` to `F` as its argument 0: in `return mesh |> SetPosition(…) |> SetShadeSmooth()`,
  `return` is the Set Shade Smooth, `return/0` the Set Position;
- an operator is a call of its operands: in `h = a * 6.0 - t`, `h` is the subtraction, `h/0` the
  multiplication;
- a ternary is a call of its condition and branches, 0, 1, 2;
- an access the host makes a node of (`Position().z`) is a call of one argument: in
  `top = Position().z >= sum`, `top/0` is the Separate XYZ, `top/0/0` the Position;
- a step that reaches no node (a name, a literal, an input of the graph) is an address of nothing:
  the entry is dropped.

An entry for a node that has a statement could have been written `node h`; an inline node has no
other address than its path. A deep path (`h/0/0/1/0`) is the price of a graph text that is not
touched: an author who wants a shorter one names the node in the text.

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
| `name "Math.001"` | `name` | the host's name of a node the text does not name |

A node's label, color, collapse and mute stay where they are, in its `@` look: the text already holds
them, and a node with a look gets a statement. The layout section gives a look only to what has no
statement: Group Inputs, zone inputs, reroutes (`label "…"`, `color #teal`, `collapsed`).

### Group Inputs and Group Output

```bn
input at (-900, 40) shows (mesh)
input i2 at (-700, -260) shows (height, speed) collapsed
output at (1100, 120)
```

Each `input` line is one Group Input node of the tree, in order; with no `input` line the host makes
one. `shows (…)` lists the inputs it shows, all of them when left out. An input shown by several
copies feeds its users from the first copy that shows it, unless a `wire` says otherwise
(`wire i2.height -> mix(factor)`): a copy is named, like `i2`, only when a wire needs it. `output` places the
Group Output.

### Zones and nameless graphs

The entries of a body go in a block after the entry of the zone, or of the nameless graph:

```bn
node r at (600, 0) {
  input at (-200, 0)          // the zone's input node
  node top at (0, 80)
  node extruded at (200, 40)
  node return/sum at (400, -60)
}
```

`node r` is the zone's output node, the one its statement makes; `input` in the block is its input
node. The names in the block are those of the body.

### Frames

```bn
frame "Waves" label_size 16
frame "Tune the rings here" at (-900, -480) size (360, 120)
frame "Terrain"/"Noise" free at (-400, 300) size (900, 500)
frame "Noise" [2] text "rings.txt"
```

A frame is named by its title, then the titles of the frames inside it, `/` between them (`""` is a
frame with no title). Two frames of the same title in the same place are told apart by their order,
`[2]` for the second. A frame continued in several blocks is one frame.

| Attribute | Blender | When |
|---|---|---|
| `at (x, y)`, `size (w, h)` | `location_absolute`, `width`, `height` | A note, or a frame that does not shrink: a frame around nodes takes the box of its nodes |
| `free` | `shrink` off | |
| `label_size n` | `label_size` | |
| `text "…"` | `text` | The name of the Text datablock shown in the frame (see the questions) |

### Reroutes and wires

```bn
reroute r1 at (480, -20)
reroute r2 at (480, -140) label "height"
wire h -> r1 -> return/0/offset(z)
wire r1 -> r2 -> mix(b)
wire muted p -> return/0(position)
```

A `reroute` is a point with a name of the section's own (a name the graph does not use). A `wire`
draws one link of the text: its source, written as the text writes a value (`h`, `p.x`,
`velocity.attribute`, an input's name), the points it goes through, and the input it ends at, the
address of a node then the key of its socket in parentheses. A reroute that feeds several inputs is
in several wires; the first one says where it comes from. A wire must agree with the text: if the
text has no such link, the wire is dropped. A reroute in no wire is a reroute with
no input.

`wire muted` is a link the text does not have, and the evaluation does not read: its source and its
input, kept to be drawn.

### The graph

```bn
graph color_tag GEOMETRY node_width 160
```

`color_tag` and `node_width` (`default_group_node_width`): what the tree is drawn with.

## An example

The graph first, as it is written today, then its layout section. Strip the section and the text
builds the same tree, arranged by the host.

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

layout ripples {
  graph color_tag GEOMETRY
  input at (-900, 40) shows (mesh)
  input i2 at (-760, -300) shows (height, speed) collapsed
  node p at (-900, 220)
  node p.x at (-720, 220)
  node r/0 at (-540, 220)
  node r at (-360, 220)
  node h/0/0/1/0 at (-720, -60)    // Scene Time
  node h/0/0/1 at (-540, -60)
  node h/0/0/0 at (-180, 220)
  node h/0/0 at (0, 160)
  node h/0 at (180, 160)
  node h at (360, 160)
  node return/0/offset at (560, 40) hides in (x, y)
  node return/0 at (740, 120) hides in (selection, position)
  node return at (920, 120)
  output at (1100, 120)
  frame "Waves" label_size 16
  frame "Tune the rings here" at (-900, -480) size (360, 120)
  reroute r1 at (480, -20)
  wire h -> r1 -> return/0/offset(z)
}
```

In `.bny` the section is a block like any other; the entries are written the same, colors without
`#` (`color teal`) and comments with `#`:

```python
layout ripples:
    graph color_tag GEOMETRY
    input at (-900, 40) shows (mesh)
    node p at (-900, 220)
    # …
    reroute r1 at (480, -20)
    wire h -> r1 -> return/0/offset(z)
```

## Reading, writing, keeping apart

- **Export.** The exporter writes the section with the graph, an entry for every node it places,
  whole numbers. What it still cannot write stays a warning, as today.
- **Import.** The builder places each node the section names, then arranges the others around them.
  An entry that names nothing is dropped, never a failure.
- **Rebuild in the same file.** As today, a node already in the tree keeps its place (the user just
  moved it); the section places the nodes the tree does not have yet. The next export writes the
  section anew.
- **Formatter.** `fmt` keeps the section last, cleans it (see below) and prints it in its own order:
  graph, inputs, nodes in text order, output, frames, reroutes, wires. `fmt --layout strip` removes it, `fmt --layout split`
  moves it to a file beside the text (see the questions).
- **Diffs.** Moving a node changes one line of the section, and only there: the graph's text is the
  same, so a review of the graph reads the graph.
- **Versions.** The section is new syntax, a minor version of the specification: a reader before it
  refuses the file at `layout`. A text meant for every reader is written without it, or with it
  beside the text.

## Who keeps the section true

The section is the tools' business. A person may read it, may even edit it, but is never asked to:
no message, no warning in the editor, no failed build because of it. What does not fit is cleaned
up by the program that meets it.

**The tree is the truth.** Each export writes the section anew from the tree, whole: it never
patches an old section. After a round trip through Blender, the section holds exactly what the
canvas shows, whatever it held before.

**Reading never fails because of it.** The section's grammar is read line by line. A line that does
not read (a typo, an attribute cut in half, an unclosed parenthesis) is dropped alone; a section
whose braces do not close ends at the end of the file. Whatever is wrong in the section, the graphs
read as if it were not there. What is dropped goes to the tool's debug log, nowhere the user looks.

**The formatter cleans.** Every `fmt`, and every save in an editor that formats, rewrites the
section without what no longer fits:

| What | What `fmt` does |
|---|---|
| A line that does not read | Removed |
| An address that names no node (the statement was removed or renamed) | Moved to the new address when one is certain (below), else removed |
| A wire the text no longer has | Removed; a reroute it was the only wire of goes too |
| A wire through a reroute that does not exist | The missing point is skipped |
| Two entries for the same node, frame or input copy | The last one kept |
| A `shows (…)` or `hides (…)` key the node no longer has | The key removed |
| A frame title the text no longer has | Removed |
| A reroute or input copy named like a statement of the graph | Renamed (`r1` → `r1_2`) and its wires with it |
| An attribute no host knows | Kept: another host may read it |

**Following an edit.** When a statement is renamed or an argument moves, its entries would be
lost. Two things keep them:

- A tool that makes the edit updates the section in the same step: a rename in an editor that knows
  `.bn` (the language server, the Blender add-on) renames the addresses too.
- An edit made in a plain editor is caught by the next `fmt`: an entry whose address names nothing
  moves to an address that names nothing in the section, when exactly one such node calls the same
  node type (the `SetPosition` once at `out/0` is now at `out/1`). When two candidates or none
  fit, the entry is removed and the host places the node.

The worst a stale section can do is put a node in an old place. It never changes a value, never
stops a build and never needs a person.

## Not adopted

| Form | Why not |
|---|---|
| `@ at(-200, 40)` in the look | Coordinates on every line of the graph: the text reads worse, and an inline node has no look, so it would have to become a statement. The graph's text would change for the canvas's sake |
| `// @at -200 40` comments | Old readers would skip them, but a comment that carries data is a second language hidden in the first, and inline nodes still cannot hold one |
| Nodes numbered in build order (`#12 at …`) | Short, but one statement added shifts every number after it: the section no longer matches the text after any edit |
| A JSON sidecar | Another format for the same addresses; the section's lines diff and read as well, and can live in the same file |
| Blender's node names as addresses | Only Blender has them, and a text read again makes new ones; the text's own names are the ones every host shares |

## Questions

1. **Where the section lives by default.** In the `.bn`, after the graphs, or in a file beside it
   (`ripples.bnl`), the same syntax? I recommend in the `.bn`, with `split` for who wants it apart: one
   file to share on a forum, the canvas included.
2. **What Blender's "copy as text" writes.** I recommend without the section (the text to read), and
   "Save .bn" with it (the file to keep). The add-on's preferences would change both.
3. **A frame's Text datablock.** Its name only, or its content too? I recommend the name only: the
   content is a datablock of its own, which the text does not carry for images or materials either.
4. **Node names (`name "Math.001"`).** They matter to drivers and scripts, not to the canvas. I
   recommend keeping them in the section, written only for a node something outside the tree names
   (a driver), not for every node.
5. **Muted links.** In the section (`wire muted`), as proposed, or in the graph's text as a form of
   its own? I recommend the section: the evaluation does not read them.
6. **Version.** In 1.1.0, still a release candidate, or in 1.2.0? I recommend 1.2.0, so that 1.1
   ships as it is.
7. **Paths.** `h/0/0/1/0` is exact but hard to read. Allow a callee's name as a step when it is the
   only one of its name among the arguments (`h/sin/…`)? I recommend not for now: one form of address,
   the exporter writes it and the formatter keeps it true.
