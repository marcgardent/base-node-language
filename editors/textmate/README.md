# TextMate grammar of `.bn`

[`base-node.tmLanguage.json`](base-node.tmLanguage.json), scope `source.bn`, colors a `.bn` text in
any editor or highlighter that reads a TextMate grammar: VS Code, Sublime Text, shiki, and GitHub
through [Linguist](https://github.com/github-linguist/linguist).

`tools/textmate.py` writes it (`make textmate`) from the words of the core: the reserved words, the
names a call with a body gives it, the escapes of a string. Edit the script, never the JSON:
`make test` checks that the file holds what the script writes.

## What it colors

| Scope | Text |
|---|---|
| `storage.type.kind.bn`, `storage.type.graph.bn`, `entity.name.function.graph.bn` | `geometry graph relief`, `graph(…)` |
| `variable.parameter.bn`, `entity.name.type.bn` | `height: Float`, `-> Geometry`, `<T: Float \| Vector>` |
| `entity.name.function.bn`, `entity.name.namespace.bn` | `SetPosition(…)`, `sin(…)`, `c2::"ring 2d"(…)` |
| `meta.settings.bn`, `constant.other.enum.bn` | `[FLOAT_COLOR, domain: FACE]` |
| `keyword.operator.pipe.bn`, `keyword.control.return.bn`, `keyword.operator.word.bn` | `\|>`, `return`, `and`, `not`, `dot` |
| `constant.other.color.bn`, `storage.modifier.look.bn` | `"Frame" #teal { … }`, `@ "Label" #e07030 hide` |
| `comment.line.double-slash.directive.bn` | `// @module waves` |

A TextMate grammar reads line by line with regular expressions, not the syntax tree: it relies on
the layout the formatter prints (`name: value` for an input given by name, ` : ` in a ternary).

## GitHub

GitHub colors a language Linguist knows. Linguist adds one only once its extension is in wide use
on GitHub (its `CONTRIBUTING.md`: at least 2000 `.bn` files indexed in a year, spread over many
users, the language's authors set aside): this grammar is the one to propose then.

Until then, a repository colors its `.bn` files as a language GitHub knows, in its `.gitattributes`:

```gitattributes
*.bn linguist-language=Rust linguist-detectable=false
```

Rust's grammar colors calls, types after `:` and `->`, `use … as`, `return`, numbers and comments.
`linguist-detectable=false` keeps the `.bn` files out of the repository's language statistics.
