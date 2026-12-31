# Changelog

What changed for a user of the Base Node language and its core, by version. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the versions follow
[Semantic Versioning](https://semver.org/) as [`spec/versioning.md`](spec/versioning.md) says.
Versions below 1.0.0 are pre-releases: the text format can change between them.

## [Unreleased]

## [2.0.0] - 2026-12-31

### Changed: breaking

The Rust and Python interfaces of the core change in a way that breaks code written for 1.x
([versioning](spec/versioning.md)). The language (Edition 2026), what a text reads to and the output
of the formatter are the same as before these changes; some error messages are reworded (below). The
old names are gone, with no deprecated version left.

- Changed (Rust): a token is told apart by its type. `TokenKind::Punct` holds a `Punct`, an enum of
  the marks, in place of a `String`.
- Changed (Rust): `TokenKind` has `Newline`, `Docstring` and `BlockEnd`, and is `Copy`. A `match` on
  it names the new cases. The end of a block of a `.bny` text is `BlockEnd`, no longer a `}` of
  width 0.
- Changed (Rust): `Token::is` and `Token::is_with_text` take a `TokenKind` or a `Punct`, no longer a
  string: `t.is("IDENT")` becomes `t.is(TokenKind::Ident)`, `t.is("(")` becomes
  `t.is(Punct::LParen)`.
- Removed (Rust): `tokens::PUNCT`; `Punct::ALL` lists the marks and `Punct::as_str` gives their text.
- Changed (Rust): each function that reads a text takes a `ReadOptions`, which has a `Default`:
  `syntax`, and for the head of a file `targets`, `refuse` and `extra`. The variants named `_with`,
  `_in` and `_by` are removed:

  | 1.x | 2.0.0 |
  |---|---|
  | `parse(s, f)` | `parse(s, f, ReadOptions::default())` |
  | `parse_with(s, f, syntax)` | `parse(s, f, ReadOptions { syntax, ..Default::default() })` |
  | `tokenize(s, f, strict)` | `tokenize(s, f, strict, ReadOptions::default())` |
  | `tokenize_with(s, f, strict, syntax)` | `tokenize(s, f, strict, ReadOptions { syntax, ..Default::default() })` |
  | `format_source(s, f)` | `format_source(s, f, ReadOptions::default(), Syntax::Bn)` |
  | `format_source_with(s, f, syntax, to)` | `format_source(s, f, ReadOptions { syntax, ..Default::default() }, to)` |
  | `format_file(file)` | `format_file(file, Syntax::Bn)` |
  | `format_file_in(file, syntax)` | `format_file(file, syntax)` |
  | `header(s, f, targets)` | `header(s, f, ReadOptions { targets, ..Default::default() })` |
  | `header_in(s, f, targets, syntax)` | `header(s, f, ReadOptions { syntax, targets, ..Default::default() })` |
  | `read_head(s, f, targets, extra)` | `read_head(s, f, ReadOptions { targets, extra, ..Default::default() })` |
  | `read_head_in(s, f, targets, extra, syntax)` | `read_head(s, f, ReadOptions { syntax, targets, extra, ..Default::default() })` |
  | `read_head_by(s, f, refuse, extra)` | `read_head(s, f, ReadOptions { refuse: Some(refuse), extra, ..Default::default() })` |
  | `read_head_by_in(s, f, refuse, extra, syntax)` | `read_head(s, f, ReadOptions { syntax, refuse: Some(refuse), extra, ..Default::default() })` |
  | `directives(s)` | `directives(s, ReadOptions::default())` |
  | `directives_in(s, syntax)` | `directives(s, ReadOptions { syntax, ..Default::default() })` |
  | `edition_error(s, f)` | `edition_error(s, f, ReadOptions::default())` |
  | `edition_error_in(s, f, syntax)` | `edition_error(s, f, ReadOptions { syntax, ..Default::default() })` |

- Removed (Rust): `tokens::KEYWORDS` and `lexer::BNY_KEYWORDS`. Nothing replaces them.
- Removed (Rust): `format::format_param`, `format_statement`, `format_settings`, `format_args` and
  `format_arg`, which printed a part of a tree. No function replaces them; `format::format_expr`
  still prints an expression and `format_file` a whole tree.
- Changed (Python): the syntax of a text is a `Syntax`, an enum, no longer a string: `"bn"` becomes
  `Syntax.BN` and `"bny"` becomes `Syntax.BNY`, or `Syntax("bny")` from a string, in `parse`,
  `tokenize`, `format_source` (`syntax` and `to`), `to_source`, `header`, `read_head`, `directives`,
  `edition_error` and `Printer`. `syntax_of(filename)` returns one. A string fails with an
  `AttributeError`; a misspelled one was read as `.bn`.
- Removed (Python): the tables of each syntax. They are fields of `Syntax.BN.spelling` and
  `Syntax.BNY.spelling`: `lexer.KEYWORDS` and `lexer.BNY_KEYWORDS` are `keywords`,
  `lexer.BNY_REFUSED` and `lexer.BNY_ONLY_REFUSED` are `refused`, `printer.BNY_RESERVED` is
  `reserved`, `header.COMMENT[syntax]` is `comment`.
- Removed (Python): `printer.PRINTERS` and `printer.BNY`; write `Printer(Syntax.BN)` and
  `Printer(Syntax.BNY)`.
- Changed (Python): the attributes `pipe`, `opens` and `reserved` of a `Printer` are those of its
  `spelling`, `bny` is `not spelling.braces`, `param_step` is `printer.PARAM_STEP`. `indent` stays.
  The attribute `bny` of a `Parser` is `docstrings`.
- Changed (Rust): a `Diagnostic` has a `code`, which a struct literal must give, and `BnError::new`
  takes it before the message: `BnError::new(filename, line, col, code, message)`.

- Changed (Rust): the wording of some error messages is now that of Python, so that both say the
  same ([versioning](spec/versioning.md): the text of a message is outside the promise, read the
  `code`). `empty file: no graphs found` is `no graph found`; `expected '}' before end of file` is
  `'}' expected before end of file`, and likewise for a statement, a node call after `|>` and an
  output socket name; the messages on `use`, a description, a panel, `as`, an empty range, a look, a
  continued frame, a flag given twice, chained comparisons and named fields are reworded.
- Changed (Rust): a flag given twice, `@ hide hide`, is reported on the second flag, not on the token
  after it.
- Changed (Python): an empty look, `@` with nothing after it, is reported on the `@`, not on the
  token after it.

### Added

- A `Diagnostic` has a `code`, in Rust and in Python, which tells what kind of error it is without
  reading its message: `syntax`, `limit`, the directive of the head it is on (`@edition`,
  `@written`…), or, in Rust, `unwritable` ([reference, 9](spec/reference.md#9-errors)). The codes are
  stable, the messages are not. A host gives its own, `host.name`; in Python `code` is the last
  field, empty by default. The constants are in `base_node.errors` and `base_node::errors`.

### Changed

- The formatter keeps a list that holds a comment one item per line, even when it would fit on one
  ([reference, 5.1](spec/reference.md#51-canonical-layout)): parameters, outputs, options, the fields
  of a record, the cases of an enum, arguments, settings, tuples, `return (…)`, `with (…)`, `match`,
  the names of a `use`, the entries of an annotation. The list came back to one line, and its comments
  went after it. An empty list, `F()` or a panel's `{}`, keeps its brackets around its comments.
- A comment after the last item of a call, before its `)`, stays there: the `)` goes on a line of its
  own, after the comment. It went after the `)`.

### Fixed

- A comment after a `}` is written in `.bny` on a line of its own under the block, which has no `}`
  there ([reference, 8](spec/reference.md#8-the-bny-spelling)). It went to the end of the last line
  of the block, after that line's comment, and came back as part of it. Back in `.bn` it stays on
  its own line under the `}`.
- A comment in a conditional keeps its place when a `.bn` is written as `.bny`, or back
  ([reference, 8](spec/reference.md#8-the-bny-spelling)): each part of `c ? a : b` takes its comments
  with it into `a if c else b`. The two syntaxes write the first two parts in another order, and the
  comments kept that of the source: they went to another part, or out of the list that held them.
- A graph, a call with a body or a nameless graph with no statement is written in `.bny` with its
  `pass`, by the formatter and by what prints a tree. It came out as a block with no body, which did
  not read back.
- A comment after a `pass` alone in its block stays with the end of that block. It moved to the line
  that opens the block, or to another one on a second formatting.
- The formatter keeps the last comment of a block indented in it when an annotation follows the
  block's `}`, `@frame` or a host's. It came out one step to the left.
- The formatter keeps the last comment of a parameter panel indented in it, before the `},` or the
  `}` that closes the panel. It came out to the left.
- The formatter keeps every comment by its code in a list laid out one item per line
  ([reference, 5.1](spec/reference.md#51-canonical-layout)). A comment before the `)` closing the
  parameters or the outputs of a graph, named or not, or the fields of an enum's case, came out after
  that line, in the body; one after the last item moved to the `)`; one before the `)` of a record or
  an enum lost its indent. Comments between the names of a `use`, the entries of `@look(…)`,
  `@frame(…)` or a host's annotation, and the operators of a tuple's item or of a ternary's last
  branch came out before or after the whole.
- An empty panel holding comments keeps its braces apart, around them: they came out after its `{}`.
- Formatting twice gives what formatting once gives, for a comment in a `record` or an `enum`
  before a graph: a blank line came up the second time.

## [1.4.0] - 2026-12-16

1.3.0 was not published on its own: its annotations, read beside the forms before, come out here
with their printing.

### Language

- Changed: the printer and the formatter write annotations, the canonical form since 1.4.0
  ([reference, 4.1](spec/reference.md#41-annotations-)). A look prints as `@look`:
  `@ "Height" #e07030 hide` is `@look label: "Height", color: #e07030, hide`. A frame around one
  statement prints as that statement and `@frame`, no braces: `"Scale" #teal { y = x }` is
  `y = x @frame title: "Scale", color: teal`; a frame of several statements, of none or around a
  frame prints `{ … } @frame …`, `"Title" .. {` with `continues`. Annotations stay on the line while
  it fits, the statement spreading first; one that does not fit takes parentheses, an entry a line.
  Every text reads to the tree it read to; the forms before are read as ever, no longer printed. A
  `.bny` keeps a frame's head before a block, `"Title" teal:`.

- Added: annotations after a statement or a frame's `}`, `@name` and its entries by name, with or
  without parentheses, several in a row ([reference, 4.1](spec/reference.md#41-annotations-);
  [study](docs/studies/frame-annotations.md), variant E):
  `a = b * 2.0 @look hide @frame title: "Scale", color: teal`. `@look` is the node's look
  (`label`, `color`, `hide`, `mute`), the long spelling of `@ "Label" #color hide mute`; `@frame`
  puts a frame around the statement before it, or after a block `{ … }` gives it its `title`,
  `color` and `continues`, as `"Title" #color { … }` does. A color in an entry is a bare CSS name
  (`teal`) or a code (`#e07030`). Any other name is a host's, kept in the tree as written. Every text
  read before reads as before.
- Added: a string first in a graph's body, then a block that `@frame` follows, is the description
  and a frame. In `.bny`, a docstring followed by a frame with no title reads as a
  description and that frame, no longer as a frame titled by the docstring.
- Added: `// @written host@version`, the tool that wrote a text and its version
  ([reference, 1.1](spec/reference.md#11-file-head)): `// @written blender@4.5`. What the version
  means is the host's: a host whose defaults change between versions gives a value the text leaves
  out the default of the version that wrote it. Every text read before reads as before.

### Core

- Added: `Annotation` (`name`, `entries`) in the tree, the `annotations` of an `Assign`, a `Return`
  and a `Frame`, in Python and in Rust. In Python an entry is a `Setting`, its value `None` for a
  flag and a `Color` for `#teal`; in Rust an `Entry`, its value an `EntryValue`, a color or a value,
  and the field is left out of the JSON of the tree when empty. In Rust, a struct literal of
  `Assign`, `Return` or `Frame` gives `annotations: Vec::new()`.
- Added: `conformance/annotation-cases.json`, read by the Python and the Rust tests, with the
  printed form of each case. The `.bn` and `.bny` texts of `conformance/` are in the forms of 1.4.0.
- Added: `Header.written`, a `Written` (`host`, `version`) in Python and in Rust; a `@written` that is
  not `host@version` is an error at its column (`@written 'blender': the tool that wrote the text and
  its version, written host@version …`). The host judges the version, through `read_head`'s `get`.
- Added: `conformance/written-cases.json`, read by the Python and the Rust tests.

## [1.2.0] - 2026-12-11

### Language

- Added: `record` and `enum` declarations beside the graphs ([reference,
  3.5](spec/reference.md#35-records-and-enums)): `record Player(position: Vector, lives: Int = 3)`,
  its fields written as a graph's inputs; `enum Mode(Idle, Walk)` and
  `enum Command(Spawn(at: Vector), Quit)`, cases with fields or none. A file of types alone is a
  module. Building, reading and choosing a value need nothing new: `Player(position: p)`, `p.lives`,
  `Mode.Walk`, `Command::Spawn(at: p)`.
- Added: `p with (lives: 2)`, a copy with fields changed, as strong as `|>` and chained with it left
  to right; `match mode { Walk: 4.0, Spawn(object, at): at.x, _: 0.0 }`, a value chosen by case, the
  fields a case binds holding a value in it ([reference, 5.2](spec/reference.md#52-with-and-match)).
- `record`, `enum`, `with` and `match` are contextual: each stays a name wherever it was one, and every
  text read before reads as before (`record graph g`, `match(m) {}`, `match dot n`). What they build is
  the host's (docs/proposals/game-dev-idioms.md, lot 1).
- Added: [`spec/bnl.md`](spec/bnl.md), the `.bnl` format, version 1: the whole graph beside its `.bn`
  (or `.bny`), its code then one line per thing its canvas shows, each line addressed by the syntax
  tree; a `.bn` edited since takes its layout carried over node by node, as a diff does. The language
  itself does not change.

### Core

- Added (Python): `ast.RecordType`, `ast.EnumType`, `ast.EnumCase`, `ast.With`, `ast.Match`,
  `ast.MatchCase`, `File.types` and `File.declarations()`.
- Added (Rust): `RecordType`, `EnumType`, `EnumCase`, `TypeDecl`, `Declaration`, `With`, `Match`,
  `MatchCase`, `File::types` and `File::declarations()`, and the variants `Expr::With` and
  `Expr::Match`: a host that matches every `Expr` adds them, and one that builds a `File` gives it
  `types`.
- Added: `conformance/game-cases.json`, and `conformance/tick.bn` (with its `.bny`), the stdlib module
  `tick` of Base Node for Blender written again with records and enums; the TextMate grammar colors
  the new words.

## [1.1.0-rc.1] - 2026-12-08

### Language

- Added: `.bny`, a second spelling of Base Node with Python's layout ([reference,
  8](spec/reference.md#8-the-bny-spelling)): blocks by `:` and indentation, `>>` for the pipe,
  `a if c else b`, `True`/`False`, `#` comments, a `"""docstring"""`, `pass` for an empty block,
  colors `teal` or `0xe07030`. A `.bny` reads to the syntax tree of its `.bn` and prints back from it,
  comments kept. `.bn` does not change.

### Core

- Added (Python): `parse(source, filename, syntax="bny")`, `to_source(file, "bny")`,
  `format_source(source, filename, syntax=…, to=…)`, `syntax_of(filename)`, `header(…, syntax=…)`,
  and the command `base-node convert`; `fmt`, `parse` and `ast` read a `.bny` by its extension.
- Added (Rust): `Syntax`, `parse_with`, `tokenize_with`, `format_source_with`, `format_file_in`,
  `header_in`, `read_head_in`, `read_head_by_in`, `directives_in`, `edition_error_in`.
- Added: `conformance/bny-cases.json` and a `.bny` twin of `all_features`, `shapes` and `tools`.

## [1.0.0] - 2026-11-23

### Language

- Changed: 1.0.0, the first stable version, the same as 1.0.0-rc.8. From now on the grammar of
  Edition 2026, the limits of the reference and the interface of the core, in Python, in Rust and
  on the command line, follow SemVer as [`spec/versioning.md`](spec/versioning.md) says: a text that
  was read is never refused, nor read as another syntax tree, before 2.0.0.

## [1.0.0-rc.8] - 2026-11-23

### Repository

- Changed: this repository is the language, for developers: its specification (`spec/`), its core in
  Python (`python/`, the distribution `base-node`: `base_node` and the command line `base_node_cli`)
  and in Rust (`rust/`, the crate `base-node`), its conformance cases (`conformance/`) and `tools/`.
- Changed: Base Node for Blender (the add-on, `base-node-blender` in Python and in Rust, `<bn-view>`,
  the targets, the standard library, the corpus, the examples and the tutorials) lives in its own
  repository, https://github.com/marcgardent/base-node-for-blender, with its own version and
  changelog. Its site is https://blender.basenode.ludopant.com/, and so is its extension index,
  https://blender.basenode.ludopant.com/extensions/index.json. Blade lives in its own sources too.
- Changed: https://basenode.ludopant.com/ is the site of the language: one page, `site/`.

### Core

- Changed: `base-node` has the commands of the language, `fmt [--check]`, `parse` and `ast`. A host
  library adds its own through an entry point of the group `base_node.cli`, a module with
  `extend(subparsers, commands)`.
- Changed: the distribution `base-node` holds `base_node` and `base_node_cli` only.
- Removed: `STDLIB_VERSION` (Python and Rust) and `base_node.manifest`: a standard library is a
  host's. `base-node --version` says the version and the edition: `base-node 1.0.0rc8 (Language
  Edition 2026)`.

### Tools

- Changed: `tools/bump.py` writes and checks the version of the core only; `make test` runs
  `python-min`, `test-python`, `test-rust`, `wasm` and `bump-check`.
- Changed: the CI tests the core (Python, Rust, wasm32, versions); Pages publishes `site/`.

## [1.0.0-rc.7] - 2026-11-22

### Tests

- Fixed: the test of the identifier tables passes on a Python of an older Unicode (3.10 to 3.12), which
  does not have the four characters Unicode 15.1 let into its identifiers; the corpus test is skipped
  on Python 3.10, which reads no TOML.

## [1.0.0-rc.6] - 2026-11-22

### Language

- Fixed: the names a zone gives its body hold a value there, as its items do, so `<` after them
  compares: `iteration < n, m > (k)` in a `repeat`, `delta_time` in a `simulate`, `index` and
  `element` in a `foreach` are comparisons, no longer a call with types. The parsers of Python and
  Rust know these names (`conformance/chevron-cases.json`).
- Fixed, in the reference: a color is written as its tuple, `(1.0, 0.5, 0.0, 1.0)`. The reference
  told of a `#rrggbb` color value that no parser reads: `#` writes the color of a frame or of a look
  alone, and a value written so is refused (`expression expected, found '#ff8800'`), by the parsers
  of Python and Rust alike, whose messages now agree.
- Fixed: a quoted value of the head is a string of the language, its escapes read: a graph named
  with a `"` is named in `// @example` and `// @modifier` (`@modifier "the \"lift\""`), and so are
  `@title`, `@author`, `@license`, `@target`, `@module`, `@edition` and `@mesh` read. The quotes were
  cut off as written, and a name holding a `"` was refused.
- Changed, a text may need an edit: an identifier is Unicode's (UAX #31, XID_Start then
  XID_Continue, of Unicode 16.0), but for `·`, the dot product: one rule, from one table
  (`python/base_node/identifiers.py`, `rust/src/identifiers.rs`), for the lexers and the printers of
  Python and Rust, which each followed rules of their own. A name the printer wrote bare is now one
  every lexer reads back as that name: `é` written with a combining accent, a Devanagari or Bengali
  word, `a‿b` were printed bare and refused by the Python lexer; `Ⅻ`, `Ⓐ` were read by Rust and not
  by Python; `x²` and `½` are no names (written `"x²"`, key `x`). The digits of a number are ASCII's:
  `²` stopped the Python parser with a crash and `٣` read as the number 3, both are now refused as
  Rust refused them (`unexpected character '²'`). A key is always a bare identifier, the same in
  both languages (`conformance/name-cases.json`); a directive's name, `@module` and `@example`,
  follows the same rule.

## [1.0.0-rc.5] - 2026-11-22

### Language

- Changed, a text needs an edit: a node's inputs are given by name, the key of their socket:
  `Math[ADD](Value: a, Value_001: b)`, `CombineXYZ(x: p.x, y: p.y)`. A position depends on Blender's
  order of the sockets, which a setting or another version of Blender changes; a name does not. By
  position go only the values a name cannot tell, as a tree reads them back: the geometry a node works
  on (its first input, linked: the pipe's; the image a compositor node works on), the items of a
  switch (`IndexSwitch(0, a, b)`), the values of a multi-input with the inputs before them
  (`MeshBoolean[DIFFERENCE](a, b, c)`), and the fixed inputs of Separate Bundle, Evaluate Closure and
  Closure to List. A pipe into a node gives the input that goes first unnamed. Graphs, groups and
  functions take their values by position or by name.
- Changed, a text needs an edit: a string has escapes, `\"`, `\\`, `\n`, `\t`, `\r` and `\u{…}`, and any
  string reads back as it was; a backslash in a string starts one (`"C:\\Users"`), an unknown one is an
  error (`unknown escape '\q': …`). Tree → Text no longer turns a `"` into `'` nor a line break into a
  space, in a string, a name, a description, a label or a frame's title.
- Changed, a text needs an edit: `inf` and `nan` are numbers, infinity and not a number (`-inf`), and
  reserved words: a name `inf` or `nan` is refused (`'inf' is a reserved word: choose another name`).
- Added: a setting that holds a set of enum values takes a tuple of them, `SetHandleType[mode: (LEFT,)]`,
  `mode: ()` for none; a one-item tuple takes a comma. Tree → Text writes them, which it left out.
- Fixed: a module's graph whose name is no identifier is printed quoted, `m::"Big Blend"(a)`.
- Changed: a graph that leaves its return out has no Group Output node; with outputs, the checker warns
  (`no return in 'g': …`). A field of the return may be a literal, the value of an output nothing feeds.

## [1.0.0-rc.4] - 2026-11-22

### Language

- Changed, a text needs an edit: a node's settings leave the parentheses for square brackets
  between its name and its inputs, `Math[ADD, use_clamp: true](a, b)`, `Object[object: "Thing"]()`,
  `r = foreach[FACE](mesh, item: f) -> { … }`, and after a call's types in the syntax,
  `f<Vector>[…](…)`. Three delimiters, three meanings: `<>` the types of a template, `[]` what no wire can feed,
  `()` what a wire can feed. A setting takes a literal, an enum value, `_`, a template's type, a
  tuple or a call of them (`Ramp(…)`), never a name that holds a value, which is refused where it
  is written; empty brackets are refused. The parsers and formatters of Python and Rust read and
  print them alike (`conformance/bracket-cases.json`).
- Fixed: a name that holds a value takes no types, so `Math(a < b, c > (d))` compares `a`, an input or a
  bound name, instead of calling it as a template `a<b, c>(d)`.
- Changed: a number Blender cannot keep as written is a warning where it is written:
  `precision lost: 16777217.0 is stored as 16777216.0 (IEEE 754 single precision)`. Every number
  with a point or an exponent lands in a 32-bit float; the warning comes when the shortest decimal
  that reads back as that float is another number (`0.1`, `1e-7`, `3.141593` read back as written).
  The tree holds Blender's value. `base-node check` and the add-on show it. Tree → Text writes each
  number as that shortest decimal, so a text read back is never warned of (rc.3 wrote 7 digits at
  least: `0.0009908871` for `0.000990887`).

## [1.0.0-rc.1] - 2026-11-22

The release candidate of 1.0.0 LTS. A text written for 0.13.1 needs an edit where it writes a zone,
a closure or a target; [`spec/versioning.md`](spec/versioning.md) says what 1.0.0 promises.

### Language

- Changed, a text needs an edit: a zone is a call that takes a body after an arrow,
  `r = repeat(8, v: 1.0) -> { … }`, and likewise `simulate(…) -> { … }` and `foreach(…) -> { … }`.
  `repeat`, `simulate` and `foreach` are no longer words of the language, and `repeat` is no longer
  reserved. The spelling of before is refused, with what to write.
- Changed, a text needs an edit: a closure is a graph with no name,
  `f = graph(x: Float) -> (y: Float) { … }`. `closure(…)` is refused, with what to write.
- Added: a reader refuses a text whose `// @edition` it does not know, at the line of the directive.
- Added: a graph marked `deprecated` still works and warns whoever calls it:
  `geometry(deprecated: "use Grid") graph plane(…)`. `base-node check` prints the warning and
  exits 0.
- Added: the ternary `c ? a : b`. In a geometry tree it is a Switch of the type of its branches;
  in a shader or a compositor tree, where a Switch takes one value for the whole image, a Mix by
  the condition (a Mix Shader for shaders), whose condition is a `Bool` or a comparison. It binds
  looser than `|>`. A tree reads back to it.
- Added: `smooth_min(a, b, k)` and `smooth_max(a, b, k)`, Math's Smooth Minimum and Smooth Maximum.
- Added: Mix Shader and Add Shader name their two Shader inputs `a` and `b`; `Shader` and
  `Shader_001` are still read.
- Changed: a comparison (`a > b`, `==`, …) builds in a tree with no Compare node, a shader tree
  and the compositor of Blender 5.2 LTS: Math nodes that give a Float, 0 or 1; `==` writes
  Compare's Epsilon, 0.001. Such a tree reads these nodes back as the comparison.

### Tools

- Changed, an import needs an edit: the Python package is three. `base_node` is the core (read,
  print, format a text) and names nothing of Blender; `base_node_blender` holds the checker and the
  targets, and exports the core's names too, so `from base_node_blender import …` replaces
  `from base_node import check, load_target, …`; `base_node_cli` holds the command line. In Rust,
  the crate `base-node` is the core and `base-node-blender` the targets.

## [0.13.1] - 2026-11-19

### Fixed

- The Python tests could not be collected before Python 3.12: a script used f-string syntax of
  3.12. `make python-min` parses every `.py` with Python 3.10.

## [0.13.0] - 2026-11-19

### Language

- Changed: a Switch takes the type of its values when the text writes none (it was RGBA in the
  compositor and shaders, Float in geometry).
- Changed: formulas take 2D and colour tuples and integer vectors; a graph named like a function
  is refused.
- Fixed: the formatter keeps comments and blank lines when it sorts the `use` lines.
- Fixed: `Ramp(...)` and `Curve(...)` no longer count as nodes for the targets.

### Tools

- Added: a Makefile: `make test`, `make extension`, `make docs`; `make help` lists the targets.
- Changed: the CI runs on version tags or by hand.

## [0.12.0] - 2026-11-17

### Language

- Changed: profiles become targets: what a destination accepts, inferred from the text, promised
  with `@target`. The targets are `blender-geometry`, `blender-shader`, `blender-compositor`,
  `blender-gp`, `gltf` (checked against Blender's glTF exporter) and a target of another
  destination, with bridges between them. A text no longer starts with `@profile`.
- Added: templates, graphs generic over a value's type, built as one group per use.
- Added: a tuple chooses the type of a Switch, Mix or Compare.
- Added: a shader graph that is a material is set by its bare name from a geometry graph of the
  same text: `SetMaterial(material: rusty)`.
- Added: a node is written and read by its UI name in one word.
- Changed: the formatter breaks every structure at 100 columns and prints each step of a pipe on
  its own line.
- Changed: a module given by a URL is refused.

## [0.11.0] - 2026-11-15

### Language

- Added: Shader and Compositor node groups, and a material's own tree as a shader graph.
- Added: Color Ramps and curves are written in the text and built back.
- Changed: a node with several outputs passes the one it picks through a pipe, in every kind of
  tree: `mesh |> TransferAttributes(…).target |> …`. Some geometry texts are written differently.
- Added: the comments of a text stay on their nodes and show above them in the Node Editor.
- Fixed: a Repeat or Simulation state named like the zone's own socket, two inputs of one name, a
  tree with no Group Output, a Group node with no tree, the components of a Color, the outer
  iteration a nested zone uses.
- Changed: a malformed or hostile `.bn` text gives an error, never a crash or a hang; modules and
  profiles are looked up only inside their own folders.

## [0.9.0] - 2026-11-14

### Language

- Changed: a tree reads back with every input named:
  `MeshCube(size: CombineXYZ(x: 1.0, y: 2.0, z: 3.0), vertices_x: 4)`. Positional values are still
  read.
- Added: a literal bound to a name builds an input node of that name, `size = 10`, and an input
  node reads back as a named constant.
- Added: two numbers build a 2D Vector node: `p = (0.5, 0.25)`.

## [0.8.2] - 2026-11-13

### Language

- Added: a repeat or simulate state takes a key of its own with `as`:
  `simulate(mesh: geometry, "Delta Time" as delta_time_2: 0.0)`.
- Fixed: a frame around nodes inside a zone and outside it reads back as one frame; a zone output
  whose key is shared is written by its name.
- Fixed: an argument that fails no longer gives type errors on the arguments after it.

0.8.0 is the first tagged version; what came before is not listed.
