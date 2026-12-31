# Base Node Language

Base Node (`.bn`) is a text format for node graphs: a graph is a function, a node a call. This
repository is the language: its specification, and its core, which reads a text into a syntax tree,
prints it and formats it, in Python and in Rust. The core knows no destination: a host library says
what a kind of tree, a type or a node means, and checks a text against it.

Site: https://basenode.ludopant.com/

```bn
use math (bump)

geometry graph relief(geometry: Geometry, height: Float = 0.4 in 0.0..2.0) -> Geometry {
  "Displaces vertices along Z using a radial bump"
  h = bump(length(Position()) / 3.0, 0.5, 0.2) * height
  return SetPosition(geometry, offset: CombineXYZ(z: h))
}
```

To the core, `geometry`, `SetPosition` and `Geometry` are names. They mean something to a host:
[Base Node for Blender](https://github.com/marcgardent/base-node-for-blender), the host of Blender's
node trees, gives them Blender's nodes (site: https://blender.basenode.ludopant.com/).

The same text has a second spelling, `.bny`, with Python's layout: blocks by indentation, `>>` for the
pipe, `#` comments, a `"""docstring"""`. It is not Python: it reads to the same syntax tree, and
converts both ways ([reference, 8](spec/reference.md#8-the-bny-spelling)).

```python
use math (bump)

geometry graph relief(geometry: Geometry, height: Float = 0.4 in 0.0..2.0) -> Geometry:
    """Displaces vertices along Z using a radial bump"""
    h = bump(length(Position()) / 3.0, 0.5, 0.2) * height
    return SetPosition(geometry, offset: CombineXYZ(z: h))
```

## Layout

| Path | Holds |
|---|---|
| [`python/`](python/) | The Python package `base-node`: `base_node` (lexer, parser, printer, formatter, head of a file), `base_node_cli` (the `base-node` command line) |
| [`rust/`](rust/) | The crate `base-node`, `wasm32`-compatible: the same parser, printer and formatter |
| [`conformance/`](conformance/) | `.bn` cases and their expected syntax trees, read by the Python and the Rust tests |
| [`spec/`](spec/) | The language: [`reference.md`](spec/reference.md), [`versioning.md`](spec/versioning.md) |
| [`editors/`](editors/) | [`textmate/`](editors/textmate/): the TextMate grammar of `.bn`, for GitHub, VS Code and other highlighters |
| [`tools/`](tools/) | `bump.py` (writes the version everywhere it is written), `identifiers.py` (the characters of an identifier, from Unicode), `textmate.py` (the TextMate grammar) |
| [`site/`](site/) | The site, https://basenode.ludopant.com/: one page, served as it is |

## Make

`make help` lists the targets. Those of the core:

| Target | Does |
|---|---|
| `make test` | `python-min`, `test-python`, `test-rust`, `wasm`, `textmate-check`, `bump-check` |
| `make python-min` | Every tracked `.py` parses with the oldest Python `pyproject.toml` accepts (3.10, fetched by `uv`) |
| `make test-python` | The Python package (pytest) |
| `make test-rust` | The crate: `cargo fmt --check`, clippy, tests |
| `make wasm` | The crate builds for `wasm32-unknown-unknown` |
| `make identifiers` | Writes `python/base_node/identifiers.py` and `rust/src/identifiers.rs` from the Unicode of this Python |
| `make textmate` | Writes `editors/textmate/base-node.tmLanguage.json` from the words of the core |
| `make textmate-check` | The grammar holds what `tools/textmate.py` writes |
| `make bump VERSION=x.y.z` | Writes the version everywhere it is written |
| `make bump-check` | Every place holds the version of `rust/Cargo.toml` |
| `make release` | Tags the head of `main` `vVERSION` and pushes the tag: the CI runs on it |
| `make ci` | Runs the CI on the pushed head of the current branch (`BRANCH=…`) |

## Python (`python/`)

No dependency; Python 3.10 or later.

```bash
# From GitHub (pip / uv)
pip install "base-node @ git+https://github.com/marcgardent/base-node-language.git#subdirectory=python"

# From a local checkout
pip install -e ./python
```

```python
import base_node as bn

ast = bn.parse(source)                  # raises bn.BnError, its .diagnostics: line, column, message, code
formatted = bn.format_source(source)    # the canonical layout, comments kept
head = bn.header(source)                # @module, @version, @edition, @target, @title, @author, @license

bny = bn.format_source(source, to=bn.Syntax.BNY)   # a .bn printed as its .bny, comments kept
tree = bn.parse(bny, "f.bny", bn.Syntax.BNY)       # the same tree from a .bny
```

```bash
base-node fmt file.bn
base-node fmt --check file.bn
base-node parse file.bn
base-node ast file.bn
base-node convert file.bn               # writes file.bny beside it; a .bny gives its .bn
base-node --version
```

## Rust (`rust/`)

```toml
[dependencies]
# From GitHub
base-node = { git = "https://github.com/marcgardent/base-node-language.git", branch = "main" }

# Or from a local checkout
# base-node = { path = "../base-node-language/rust" }
```

```rust
use base_node::{format_source, parse, ReadOptions, Syntax};

let file = parse(src, "example.bn", ReadOptions::default())?;
let formatted = format_source(src, "example.bn", ReadOptions::default(), Syntax::Bn)?;
// .bny: Syntax::of(name) by the extension
let bny = format_source(src, "example.bn", ReadOptions::default(), Syntax::Bny)?;
let options = ReadOptions { syntax: Syntax::Bny, ..Default::default() };
let tree = parse(&bny, "example.bny", options)?;
```

## A host

A host library depends on the core and gives a text its meaning for one destination.

- **Python**: its distribution depends on `base-node`, and adds its commands to `base-node` by an
  entry point of the group `base_node.cli`: a module with `extend(subparsers, commands)`, which adds
  its own subcommands to `subparsers` and its options to the core's (`commands["fmt"]`).

  ```toml
  [project]
  dependencies = ["base-node"]

  [project.entry-points."base_node.cli"]
  myhost = "myhost.cli"
  ```

- **Rust**: its crate depends on `base-node`, by git or by path.

A host reads its own directives from the head of a file with `read_head`
([reference, 1.1](spec/reference.md#11-file-head)). It has a version of its own and says the version
of the core it needs ([versioning](spec/versioning.md)).

[Base Node for Blender](https://github.com/marcgardent/base-node-for-blender) is a host: its Python
distribution `base-node-blender` adds `check`, `fmt --names` and `docs` to `base-node`, its crate
`base-node-blender` checks a text against Blender's targets, and its add-on embeds the core. It takes
this repository as a git submodule.

## Conformance

[`conformance/manifest.json`](conformance/manifest.json) lists `.bn` files, each with its graphs and
its expected syntax tree (`<name>.json`); the `*-cases.json` files hold texts, each with how it prints
back or the error that refuses it, at its line and column. The Python tests
(`python/tests/test_conformance.py`) and the Rust tests (`rust/tests/conformance.rs`) read the same
files: both implementations agree on every case. A `.bny` beside a `.bn` there is its twin, read
to the same tree; `bny-cases.json` holds the cases of the `.bny` spelling.

## License

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).

<p align="center">
  <a href="https://ludopant.com/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="site/brand/ludopant-white.svg">
      <img src="site/brand/ludopant.svg" alt="Ludopant Creative Studio" width="120">
    </picture>
  </a>
  <br>
  Hosted and sponsored by <a href="https://ludopant.com/">Ludopant Creative Studio</a>.
</p>
