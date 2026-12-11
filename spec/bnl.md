# The `.bnl` format, version 1

A `.bnl` file holds a whole graph: its code, and what its canvas shows that the code leaves out. It
sits beside the `.bn` of the same stem (`ripples.bn`, `ripples.bnl`). The `.bn` is the truth of the
code, the `.bnl` the truth of the canvas: nothing in the layout part changes what a graph computes.
Why it exists and how it was decided: [docs/proposals/bnl.md](../docs/proposals/bnl.md).

This version is independent of the `.bn` language's version: the language is untouched by it.

## The file

```
// bnl 1 code sha256:6b7e…c210
geometry graph ripples(mesh: Geometry, height: Float = 0.4) -> Geometry {
  …
}
// layout
graph ripples color_tag GEOMETRY node_width 140
node ripples::h at (360, 160) width 180 name "Math.003"
frame ripples::"Waves" at (-400, 300) size (900, 500) name "Frame"
wire ripples::h(Value) -> ripples::<reroute> -> ripples::return/0(Offset)
```

1. **The head**, the first line: `// bnl`, the version (`1`), then `code` and the hash of the code
   the layout was written for: `sha256:` and the hex SHA-256 of the code as the `.bn` formatter
   prints it (UTF-8). A `.bn` and a `.bny` of one tree, and a code formatted by hand, hash the same.
2. **The code**: the graph's code in canonical `.bn`, the graphs it calls first, as the host's
   exporter writes it. Every line of it reads as `.bn`.
3. **The layout**, after a line `// layout`: one line per fact.

A file whose head does not read, or of another version, is not a `.bnl` of this version: a reader
ignores it.

### In step or not

A tool that reads a `.bnl` beside a `.bn` compares the hash of the head with the hash of the `.bn`'s
code. Same hash: the `.bnl` is read as it is. Another hash: the `.bn` was edited since and wins; its
layout is carried over from the `.bnl`'s code to the `.bn`'s, and the host arranges what has no line.
Nobody is asked anything.

Carrying over pairs the nodes of the old code with those of the new one, as a diff does, then moves
each line from the old node's address to its partner's. Two nodes pair, the most certain first, when:

1. they compute the same thing: the same node (callee or operator, settings) fed by the same
   inputs, a name standing for the expression it is bound to, so that a statement renamed, inlined or
   split still pairs;
2. the same, but for the values of their literals;
3. they are of one kind and most of the nodes that feed them or that they feed are paired together;
4. they are of one kind at the same address;
5. each is the one node of its kind left in its graph.

A graph keeps its name; when one graph of each code is left unpaired, they are the same one renamed.
A line that names a node with no partner is dropped. A line that names no node of the code (a Group
Input, a reroute, a frame, a graph) keeps its place, the scope it sits in moved with its node. A
code that does not parse is matched by address alone.

A `.bnl` alone is complete: its code is built, then its layout applied.

## Layout lines

```
<kind> <place> [<attribute> [<value>]]…
```

- `kind`: `graph`, `node`, `frame` or `wire`.
- `place`: the address of what the line places (below); for a wire, its points ` -> ` apart.
- Each attribute is a word, followed by its value, except for a flag, which stands alone:
  `collapsed`, `custom_color`, `free`, `mute`, `preview`, `texture`.
- A value is a number (`140`, `-12.5`), a string in `.bn`'s quotes (`"Math.001"`), a bare word
  (`GEOMETRY`, `off`), an address (`ripples::"Waves"`), or a tuple of them in parentheses,
  `, ` apart (`(-200, 40)`, `("Socket_2", "Name")`).
- A coordinate or a size is written with the fewest digits that read back as the same 32-bit float:
  `311.1086`, `140`.

A line reads alone: no line needs another one to be read. Lines can be sorted, merged and dropped one
by one (a union merge in git keeps both sides' lines). Empty lines and lines starting with `//` are
skipped.

### Reading never fails

A line that does not read is dropped. A line that names nothing the code has, a socket a node no
longer has, a value the host does not take: dropped, the rest applied. Two lines for one place: the
last one wins. An attribute a host does not know is skipped by that host.

## Addresses

An address names one node of the tree by where the code writes it, in the syntax tree of the code,
never by the characters of a text: the `.bn` and the `.bny` of one graph share their `.bnl`.

Every address starts with the graph's name, quoted when the code quotes it, then `::`.

| Address | Names |
|---|---|
| `ripples::h` | The node of the statement `h = …`: the top of its expression |
| `ripples::h/0`, `ripples::h/offset` | The node of the argument of `h` at position 0, or named `offset` |
| `ripples::h/0/1` | Again, one argument down |
| `ripples::return` | The top of the return's expression; `ripples::return/Geometry` the field `Geometry` of a return of several fields |
| `ripples::p.x` | The node the host makes for the access `.x` on the value at `ripples::p` (a Separate XYZ). The first access in the text names it: `p.y` later is the same node |
| `zones::r::top` | `::` enters a body: the statement `top` in the body of the zone (or nameless graph) at `zones::r` |

The steps follow the syntax tree:

- a call's arguments are numbered from 0 in the order written, those without a name; a named
  argument is its name;
- a pipe `a |> F(b)` is the call `F(a, b)`: `a` is argument 0, `b` argument 1;
- an operator is a call of its operands (`a * b`: 0 and 1), a negation of its operand (0), a
  ternary of its condition and branches (0, 1, 2), a tuple of its items;
- an access `e.x` is at `<address of e>.x`, and `e` keeps its own address;
- a step that reaches no node (a name, a literal, an input of the graph) names nothing.

A name that is not a bare word is quoted as the code quotes it: `ripples::"my value"`,
`ripples::h/"Delta Time"`.

### What the code has no statement for

| Address | Names |
|---|---|
| `ripples::<input>` | The Group Input node; `<input>~2`, `<input>~3` the next copies, in the tree's order |
| `ripples::<output>` | The active Group Output |
| `ripples::<reroute>` | A reroute; `<reroute>~2`… the next ones, in the tree's order |
| `zones::r::<input>` | The input node of the zone whose output is at `zones::r` |

Two nodes the code puts at one address (a host's node made twice for one expression) are told apart
the same way: the second is `~2`, in the tree's order.

### Frames

A frame is named by its title, quoted, then the titles of the frames around it inside out, `/`
apart: `ripples::"Terrain"/"Noise"`. `""` is a frame with no title. The second frame of one title
in one place is `"Noise"[2]`. A frame the code continues in several blocks (`"Noise" .. {}`) is one
frame, at the address of its first block. A frame in a zone's body is addressed in that body:
`zones::r::"Inner"`.

### Sockets

A wire's ends and some attributes name a socket of a node:

- by its identifier, the host's stable key (`Vector_001`), on a node whose sockets are fixed;
- by its name, on a node whose sockets are made from a list (a Group Input or Output, a group
  node, a zone's nodes, a node with items): such identifiers are numbered anew when the tree is
  built again, names are not;
- by its index among the sockets of its side, from 0, when two of them share that name.

## Order

The printer writes the lines in this order, which is part of the format: a tree written twice gives
the same bytes.

1. For each graph of the code, its lines, the graphs in the order of the code:
2. its `graph` line;
3. its `node` lines for the nodes the code writes, **in the order of the tree**. A reader of a tree
   names and orders its statements by that order; a host building the code makes the nodes in the
   order of these lines, so that the tree read again gives the same code;
4. its `node` lines for the nodes the host makes after the code's (`<input>~2`, reroutes, a zone's
   input), by address;
5. its `frame` lines, in the order of the code;
6. its `wire` lines, by the address of their source, then their text.

## Wires

```
wire ripples::h(Value) -> ripples::<reroute> -> ripples::<reroute>~2 -> ripples::return/0(Offset)
wire ripples::<input>~2(height) -> ripples::mix(Factor_Float)
wire ripples::p(Position) -> ripples::return/0(Position) muted (0)
```

A wire is one link of the tree that the code alone would not draw as it is:

- through reroutes: the source, each reroute, the input it ends at;
- from another Group Input than the first;
- muted: `muted (i, …)` the segments that are, from 0.

The source and the end are an address then a socket in parentheses; a reroute has no socket. A
reroute that feeds several inputs is in several wires. A reroute nothing leaves ends a wire. A wire
replaces the link the code makes from the same source into the same input, in its place among the
links of a multi-input; a wire whose ends the code does not link adds nothing but its reroutes.

## Blender's attributes

The attributes are the host's. Blender's, as the add-on writes and reads them:

### `graph`

| Attribute | Blender |
|---|---|
| `color_tag` | `NodeTree.color_tag` |
| `node_width` | `NodeTree.default_group_node_width` |

### `node`

| Attribute | Blender | Written |
|---|---|---|
| `at (x, y)` | `Node.location_absolute` | always |
| `width` | `Node.width` | always, but on a reroute; Blender sets no width under the node type's least, which a node of an old file may have: it comes back at that least |
| `height` | `Node.height` | when not 100, but on a frame (its `size`): no editor draws it since 2.8, old files keep their own |
| `name` | `Node.name` | always |
| `hide_in (…)`, `hide_out (…)` | `NodeSocket.hide` | the hidden sockets |
| `expand_in (…)`, `expand_out (…)` | `NodeSocket.show_expanded` | the unfolded sockets |
| `pins (…)`, `pins_out (…)` | `NodeSocket.pin_gizmo` | the pinned inputs, outputs |
| `options off` | `Node.show_options` | when off |
| `preview`, `texture` | `Node.show_preview`, `show_texture` | when on; off when the line has no such word, though a new node of the type shows it (Render Layers) |
| `panels (…)` | `Node.panel_states[i].is_collapsed` | `open` or `closed`, each panel of the node |
| `active_index`, `active_input_index`, `active_output_index`, `active_generation_index`, `active_main_index` | the same | the row of an item list shown as active, when not the first |
| `warnings` | `Node.warning_propagation` | when not `ALL` |
| `color (r, g, b)` | `Node.color` | exact, when used or when not a new node's (0.608 each): the code's `#rrggbb` has 8 bits a channel |
| `parent` | `Node.parent` | the frame's address, or `none`, when it is not the frame the code puts the node in |
| `label`, `custom_color`, `collapsed`, `mute` | `label`, `use_custom_color`, `hide`, `mute` | only for what the code has no statement for (Group Inputs, reroutes, zone inputs): a node of the code has them in its `@` look |

### `frame`

| Attribute | Blender | Written |
|---|---|---|
| `at (x, y)`, `size (w, h)` | `location_absolute`, `width`, `height` | always |
| `name` | `Node.name` | always |
| `free` | `NodeFrame.shrink` off | when off |
| `label_size` | `NodeFrame.label_size` | when not 20 |
| `text`, `text_body` | `NodeFrame.text` | the Text datablock the frame shows: its name and its content. A file that has a text of that name keeps its own |

A frame the code makes and the layout leaves empty is removed: the tree had none there. So is a
Group Input the code makes that no line places and that the wires leave with nothing coming out: the
tree had none there.

### Left out

The editor's state: the selection, the active node, the view's center and zoom, the tree's
annotation, a String node's text box (`textbox_state`: how far it is scrolled and how many lines it
shows, which the editor sets as it draws and Python cannot write).

## Git

```
# .gitattributes
*.bnl merge=union linguist-generated
```

`union` is built into git: a merge keeps the lines of both sides instead of a conflict, and a reader
takes the last line of a place. `linguist-generated` folds the `.bnl` in reviews: the `.bn` shows the
code.
