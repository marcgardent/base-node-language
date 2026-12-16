# Study: a frame as a plain block, its look after it, and `@` as named annotations

**State:** decided, 2026-12-16: variant E, with the recommended answer to every decision at the
end. A study, no code: it structures a proposal of the author, weighs it against the frames of
Edition 2026 and other languages, and lays out a path; the implementation is work of its own.

## The question

Today a frame says what it is before its block: `"Noise" #teal { … }`. The author finds it more
fluid to write a frame as a plain block, nested like any block, and to say what it is after the
closing brace, with "standard" annotations:

```bn
{ // body
  { // inner
  } @title: "Mon", color: Red // "standard" annotations
}
```

Is that a better frame? What exactly would the grammar be, what does it break or make ambiguous,
how do other languages place such metadata, and how would Edition 2026 move to it without breaking
a text?

## The proposal, structured

**One reading of the example.** The outer braces are any block: a graph's body, a frame, the body
of a call. The inner braces are a frame. A frame is nothing but a block, `{ … }`; what it shows, its
title and its color, is written after its `}`, behind one `@`, as a list of `name: value` separated
by commas. (Another reading puts an `@` before each name, `@title: "Mon", @color: Red`; it changes
nothing below but the spelling.)

**Three ideas in it**, which can be taken apart:

1. **Position.** What a frame shows follows the block instead of leading it.
2. **One mark.** The `@` that already gives a node its look (`h = sin(p.x) @ "Height" #e07030`)
   gives a frame its look too: one sign, at the end of what it presents.
3. **Named annotations.** `title: "Mon"` and `color: Red` are entries of an open list. The ones the
   language knows ("standard") are checked by the core; others could follow, kept for a host, as the
   directives of a file's head are (`// @title …`, [reference 1.1](../../spec/reference.md#11-file-head)).

**Grammar, as written by the author.**

```
frame       := '{' statement* '}' annotations?
annotations := '@' annotation (',' annotation)*          on the line of the '}'
annotation  := IDENT ':' value
standard    := title: STRING | color: COLOR-or-name | (continuation, see below)
```

**Every frame of Edition 2026, both ways.**

| Edition 2026 | Proposal |
|---|---|
| `"Noise" #teal { … }` | `{ … } @title: "Noise", color: #teal` |
| `"Noise" { … }` | `{ … } @title: "Noise"` |
| `#teal { … }`, a color and no title | `{ … } @color: #teal` |
| `{ … }`, no title | `{ … }`, unchanged |
| `"Noise" .. { … }`, more of an earlier frame | `{ … } @title: "Noise", continues: true` (or a flag, see variants) |
| `"Check the scale" #tomato {}`, a note | `{} @title: "Check the scale", color: #tomato` |
| `"Outer" { "Inner" { … } }` | `{ { … } @title: "Inner" } @title: "Outer"` |

The syntax tree does not change: both columns read to the same `Frame` (title, color, continued,
body). The proposal is a spelling, not a feature.

## What the corpus says

Measured with the Python parser on the Blender host's corpus: 889 texts converted from 17 add-ons,
2,068 frames.

| | Frames | Share |
|---|---|---|
| With a title | 1,646 | 80 % |
| With no title | 422 | 20 % |
| With a color | 109 | 5 % |
| Continued (`..`) | 219 | 11 % |
| Notes (empty) | 39 | 2 % |
| Inside another frame | 240 | 12 % (depth 2: 19, depth 3: 2) |
| Around one statement only | 970 | 47 % |

Lines from `{` to `}`: median 5, 90 % at most 21, 99 % at most 46, the longest 141; 210 frames
are longer than 20 lines.

So a frame almost always has a title, rarely a color, and is short. One frame in ten is long
enough that its last line is off the screen when its first one is read: there, a title at the end is
a title the reader finds last. And almost one frame in two holds a single statement: there, the
braces are all the block there is.

## `@` in Base Node today

The language already gives `@` one meaning, the look of what a statement makes, and uses it in
two other places as plain text:

| Where | Form | What it is |
|---|---|---|
| After an assignment | `h = sin(p.x) @ "Height" #e07030 hide` | The look of the node the statement makes: its label, its color, `hide`, `mute` ([reference 4.1](../../spec/reference.md#41-node-presentation-)) |
| After a `return` | `return g \|> SetShadeSmooth() @ mute` | The same look, on the node the return makes; a call with a body shows its look on the `return` of its body |
| After a `match` | `s = match m { … } @ "Speed"` | The statement's look again, after the `}` of the match |
| A file's head | `// @module waves`, `// @title Ripples` | Directives, inside comments: not a token of the grammar |
| `.bny` | a line starting with `@`, indented | Continues the statement above with its look |

So `@` is postfix already, and only ever marks presentation. The proposal stays in that line.

## Precedents

Where do languages put the metadata of a block or a declaration?

| Language | Form | Position |
|---|---|---|
| Base Node, a node's look | `x = f() @ "Label" #teal hide` | **after** |
| GraphQL directives | `name @deprecated(reason: "…")` | **after**, named arguments |
| GCC attributes | `struct S { … } __attribute__((packed));` | **after the closing brace** |
| Graphviz DOT, nodes and edges | `a -> b [label="x", color=red]` | **after**, `key=value` list |
| kramdown block attributes | `{: .note title="…"}` on the line after a block | **after** (or before) |
| Pandoc headings and spans | `# Title {#id .note}`, `[text]{.note}` | **after** |
| Graphviz DOT, a cluster | `subgraph cluster_a { label="A"; color=red; … }` | **inside**, first lines |
| Rust inner attributes | `mod m { #![allow(…)] … }` | **inside**, first line |
| Rust, Python, Java, C#, TypeScript | `#[…]`, `@decorator`, `@Annotation`, `[Attr]` | **before** |
| HCL (Terraform) | `resource "kind" "name" { … }` | **before**: Base Node's frame today |
| Figures in print (LaTeX, HTML) | `\caption{…}`, `<figcaption>` | before or **after**: a caption |

Two families. **Before** is the rule for declarations a reader must know before reading them
(decorators, attributes, HCL labels): it says what the block *is*. **After** is the rule for
presentation and side notes on something already read (GraphQL directives, DOT attributes, kramdown
and Pandoc attributes, captions): it says how the thing *looks*. Base Node already chose "after"
for presentation: a node's look follows its statement.

A frame is both. Its color is presentation, and fits after. Its title is the frame's name: the
address that `.bnl` gives it is its title ([`.bnl`, Frames](../../spec/bnl.md#frames)), and the
continuation `..` finds the earlier frame by it. A name at the end is a caption: natural for a
note or a short frame, less so for a frame of 40 lines, or for a continuation, where the reader
learns only at the `}` that the block belongs to a frame opened earlier.

## Edge cases

1. **`} @` is free today.** After a frame's `}`, an `@` is a syntax error (`statement expected …,
   found '@'`), checked with the parser. The form is purely additive: no text of Edition 2026 reads
   differently.
2. **`} @` already means something after a `match`.** `speed = match m { … } @ "Speed" #teal` is
   valid today: the `@` is the look of the statement, after the `}` of the match. After a call
   with a body (`r = repeat(…) -> { … } @ hide`) it is an error, the zone's look being on its
   `return`. The same two characters would mean three things: the frame's look, the statement's
   look, an error. Each is decided by what the `}` closes, which the parser knows; a reader must
   know it too.
3. **The line rule is required.** A node's look keeps its parts on the line of the `@`: what the
   next line starts is the next statement. A frame's annotations need the same rule while the old
   form is read: in `} @ #red` followed by `"B" { … }` on the next line, `"B"` is a new frame,
   not the first one's title. A list that spreads after a trailing comma would need its own rule.
4. **A description, then a frame.** Today a string as a graph's first statement followed by `{`
   is a frame's title, whatever the lines: `"Doubles x"` then `{` on the next line is one frame
   titled `Doubles x`, never a description and a frame with no title (the printer writes
   `"Doubles x" {`). That gap exists already, and no text of the corpus hits it. The postfix form
   makes it bite: a graph with a description whose first statement is a titled frame (71 of the
   542 graphs with a description in the corpus) would print as `"desc"`, then `{ … } @ "Title"`,
   which a reader of both forms takes as the frame `"desc" {` given a second title, and refuses
   (edge case 5). The canonical form would not read back. Two ways out while the old form is read:
   - **a reader rule**: a string first in a body, then a block whose `}` carries a title, is the
     description and that frame; the parser looks ahead to the matching `}`, in both languages;
   - **a printer rule**: a frame right after a description keeps the old form, `"Title" {`; two
     canonical spellings, one of them for that place only.

   Only an edition that drops the old form closes the gap for good, frames with no title included.
5. **Both forms on one frame.** `"A" { … } @title: "B"` must be refused (`a frame's title is
   written once: before its block or after it`), as must a key given twice.
6. **Colors.** `color: Red` writes the color as a bare name. Today a color is a token of its own,
   `#red`, `#e07030`, `#e73`, case-insensitive for the 148 CSS names; a bare identifier is an enum
   value elsewhere. Keeping the token (`color: #red`) keeps one color literal for frames and
   looks; a bare name would make the core map identifiers to colors, and `color: Red` would read
   while `color: e07030` would not.
7. **Continuation.** `..` has no `name: value` form; it needs a key (`continues: true`), a flag
   (`@ "Noise" ..`), or a new idea: a frame with the title of an earlier one in the same block is
   its continuation. The last changes the tree's meaning (today two `"A" {}` blocks are two frames)
   and is out of scope.
8. **Open annotations.** "Standard" implies others. A frame's other settings (`label_size`,
   `shrink`, its text, its box) were put in the layout file, not in the code
   ([proposal `.bnl`](../proposals/bnl.md)). An open list in the code would reopen that decision, or
   be a list with no use yet.
9. **`.bny`.** Python's layout closes a block by its indentation: there is no `}` line to put an
   annotation on. `.bny` would keep its spelling, `"Noise" teal:`, which reads to the same tree; its
   table ([reference 8](../../spec/reference.md#8-the-bny-spelling)) gains one row. Nothing is lost,
   but the two spellings drift apart.
10. **Comments.** The author's `{ // inner` shows the habit the form invites: a comment on the
    opening line to say what the block is, the title repeated at the end. The printer keeps
    comments where they are; it does not fold one into the other.
11. **Limits, `.bnl`, hosts.** Nothing changes: a frame is still a `{…}` block for the nesting limit,
    `.bnl` addresses a frame by its title from the tree, and a host reads the same `Frame`.

## Variants

The position and the list of annotations can be taken apart. Five variants:

**A. The proposal as written.** Named entries only, for frames:
`{ … } @title: "Noise", color: #teal`. Self-describing and open to more keys. But a frame's look and
a node's look become two grammars behind one `@`: `@ "Height" #teal hide` on a node,
`@title: "Height", color: #teal` on a frame.

**B. The node's look, after the block.** A frame takes exactly the look a node takes:
`{ … } @ "Noise" #teal`, with `..` as one more part for a continuation, `{ … } @ "Noise" ..`.
One grammar for every look, nothing new to learn, short. Not open to more keys; a key would come
later, for nodes and frames at once, when a host needs one.

**C. One look, two spellings.** B, plus named entries for both nodes and frames, as a call's
settings take values by position and by name: `@ "Noise" #teal` is `@title: "Noise", color: #teal`,
and `p = Position() @ label: "P", hide` is valid too. Open, uniform, but two spellings of one thing:
the printer must pick one, and the language says which, as it does for arguments.

| | A | B | C |
|---|---|---|---|
| New grammar | a list of `name: value` | none (the look, one place more) | the look and a list of `name: value` |
| Node and frame looks alike | no | yes | yes |
| Open to other keys | yes | later | yes |
| Spellings of one frame | 1 | 1 | 2 (one canonical) |
| Matches the author's example | yes | not the keys | yes |

**D. A frame as an annotation, on a block or on one statement.** The author's follow-up: if a
frame's look follows what it holds, any statement can be a frame without braces. The frame is then
named in the annotation, written as a call:

```bn
a = b * 2.0 @frame(title: "Scale", color: #teal)
h = sin(p.x) @ "Height" #e07030 @frame(title: "Waves")
{
  v = velocity.attribute + Normal
  out = v - push
} @frame(title: "New Velocity")
```

- **What it frames** is what precedes the `@frame`: the nodes of one statement (all of them, as a
  block around that statement frames them today), or a block. Several statements still take a block.
- **Why a call** rather than `@frame title: …, color: …`: the parentheses close the list, so it may
  spread over lines as any call does (edge case 3 disappears), and it reads as the rest of the
  language, `name(key: value)`, as GraphQL's `@deprecated(reason: …)` and Java's
  `@Annotation(key = value)`.
- **The name says what is annotated.** `@ "Label" #teal` stays the node's look; `@frame(…)` is
  always a frame around what precedes. After a `match`, `} @frame(…)` frames the statement:
  edge case 2 becomes two names instead of three meanings of one sign.
- **Gain**: 970 frames of the corpus (47 %) lose their braces and a level of indentation.
- **Limits**: two statements in a row with `@frame(title: "X")` are two frames, as two blocks of one
  title are today; one frame around them takes a block, or `continues: true` on the second.
  Inside an expression (`f(x @frame(…))`) a frame would be a new feature: a look, today, is only
  on a statement. A color stays the token (`color: #teal`), not a string (`"testse"`), which would
  accept any text.
- **Open by its name**: other annotations could follow the same shape later (`@group(…)`), each a
  name the core knows or a host's.

**E. Named annotations everywhere: `@name(…)` or `@name …`.** The author's second follow-up: make
every `@` a named annotation, the node's look included, so that `@` is less obscure and an editor
can complete it. D is then one case of a general rule.

```bn
p = Position() @look hide
h = sin(p.x) @look label: "Height", color: #e07030
a = b * 2.0 @frame title: "Scale", color: teal
out = v - push @look hide @frame title: "New Velocity"
{
  v = velocity.attribute + Normal
  out = v - push
} @frame(
  title: "A title long enough that the list spreads over lines",
  color: teal)
```

```
annotation := '@' IDENT ( '(' entries? ')' | entries? )      without ( : on the line of the @
entries    := entry (',' entry)* ','?
entry      := IDENT ':' value                                  value: a setting's value (5), or a #color
            | IDENT                                            a flag: hide is hide: true
```

- **One rule for every `@`.** An annotation is a name, then its entries, by name: in parentheses,
  where they may spread over lines as a call's arguments do, or without, to the end of the line
  (edge case 3's rule, kept only there). A `(` right after the name, a space between or not, opens
  the parentheses: no entry starts with `(`. Several annotations follow each other with nothing between them, each `@`
  ending the list before it: `@look hide @frame title: "Scale", color: teal`. Commas separate the
  entries of one annotation, never two annotations.
- **Less obscure.** `@ "Height" #e07030 hide` says what it is only to who knows §4.1;
  `@look label: "Height", color: #e07030, hide` says it. The name is the documentation.
- **Completion.** After `@`, an editor lists the names (`look`, `frame`, a host's); after `@look `,
  the keys of `look` (`label`, `color`, `hide`, `mute`); after `color: `, the colors. Today's look has
  nothing to complete: a string, a `#`, a flag, by position.
- **The core's names and a host's.** The core knows `look` (`label`, `color`, `hide`, `mute`) and
  `frame` (`title`, `color`, `continues`), and refuses an unknown key or a key given twice there. Any
  other name is kept in the tree, its entries as written, for a host to read or refuse, as the
  directives of a file's head are (edge case 8): `@bake(cache: true)` means nothing to the core.
- **Colors.** A bare name, `color: teal`, reads as an enum value does in a call's settings; the
  core takes it for one of the 148 CSS names, case ignored, and refuses another. A color by its code
  keeps the token, `color: #e07030`. The canonical form is the name where there is one, as the
  printer does today.
- **Cost.** Longer: 4,722 of the corpus's 5,710 looks are a lone `hide`, `@ hide` becoming
  `@look hide`, four characters more; a labelled look takes about twenty more. And during Edition
  2026, the old look is read too: `@ "Height" #e07030 hide` is the short spelling of
  `@look label: "Height", color: #e07030, hide`, deprecated as the prefix frame is.
- **Canonical layout.** Without parentheses while the statement fits on its line, with parentheses
  when the list spreads (§5.1): one layout, decided by the width, as for a call.

**Recommendation: E.** It keeps D's gains (no braces for the 47 % of frames around one statement, a
name that tells a frame from a look, a list that may spread) and makes them the rule for every `@`:
one shape to learn, written in the language's own `name: value`, that an editor can complete and a
host can extend without a new grammar. Its price is a few characters on each look and a second
spelling of the look while Edition 2026 is read.

## Migration

The versioning rules frame it ([versioning 3](../../spec/versioning.md#3-lifecycle--stability-policy-pre-lts-vs-lts)):
in the LTS, a minor version may add syntax that every older text ignores; nothing is removed from
Edition 2026; a deprecation lasts one minor version at least; a change that breaks a text is a new
edition.

1. **1.3.0, Edition 2026: read both.** The parser, in Python and in Rust, reads the annotations
   after a frame's `}` and after a statement (with D and E, a `Frame` around that one statement;
   with E, `@look …` too, to the same `Look` as `@ …`). Both forms read to the same tree; a frame or
   a look written both ways is refused (edge case 5). A name the core does not know is kept for the
   host: the tree gains a list of annotations, an addition. This is additive: `} @` was an error
   (edge case 1). The conformance corpus gains the new form beside the old.
2. **1.3.0 or 1.4.0: the new form is canonical.** The printer and `base-node fmt` write the postfix
   form, with the rule of edge case 4 so that every printed text reads back; a text formatted again
   is migrated in one pass, comments kept. The tree does not change,
   so this breaks no text under the promise; it does change what `fmt --check` accepts, which is why
   it may wait one minor version after step 1, for hosts and editors to follow. The prefix form is
   deprecated: still read, a warning from the formatter. A host's Tree → Text writer prints through
   the core and follows by itself. `.bny` keeps its spelling (edge case 9).
3. **While Edition 2026 lasts, both are read.** An edition only grows: the prefix form is never
   refused in a 2026 text.
4. **Edition 2028, if ever: drop the prefix form.** `"Title" {` becomes an error with the new
   spelling in its message, and a formatter run migrates a 2026 text (`// @edition 2028`). This is
   also what closes edge case 4 for good: a string followed by `{` would then always be a
   description and a frame.

The editors' grammars (`editors/`) highlight `@name` and its keys, and gain the completion of E;
the reference changes in §4 (the table of statements, and §4.1, which would describe annotations,
`look` and `frame` among them) and §8.

## Decisions for the author

Taken on 2026-12-16: each one as recommended below. Variant E; annotations read with and without
parentheses, the printer choosing by the width; the new form canonical one minor version after it is
read (1.4.0); `continues: true`; a bare CSS name for a color, the token for a code; the reader rule
for a description followed by a frame.

1. **Which variant?** A (named entries, frames only), B (the node's look after the block),
   C (one look for nodes and frames, both spellings), D (`@frame(…)` after a block or one
   statement) or E (every `@` a named annotation, `@look` and `@frame` included, recommended).
2. **Parentheses.** Read with and without (recommended, E), the printer choosing by the width; or
   always with them, one spelling and no line rule.
3. **When is the new form canonical?** In 1.3.0, with reading both (one step), or in 1.4.0, one
   minor version after, so that hosts and editors read the new form before they meet it
   (recommended).
4. **Continuation.** A part of the look, `@ "Noise" ..` (with B), or a key, `continues: true`
   (with A, C, D or E, recommended).
5. **Colors.** A bare CSS name, `color: teal`, and the token for a code, `#e07030` (recommended
   with E); or the token only, `color: #teal`.
6. **A description, then a frame** (edge case 4). The reader rule, one canonical form
   (recommended), or the printer rule, no lookahead in the parsers.

## Out of scope

A look after a call with a body (`repeat(…) -> { … } @ "Loop"`), which today is on the zone's
`return`; a look after a graph's `}`; frames that merge by title; the frame settings that live in
`.bnl`.
