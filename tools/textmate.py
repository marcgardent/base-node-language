"""Write the TextMate grammar of `.bn`, for the editors and the highlighters that read one.

    make textmate          # writes editors/textmate/base-node.tmLanguage.json
    make textmate-check    # the file holds what this script writes

A TextMate grammar colors a text line by line with regular expressions (Oniguruma's): it knows no
syntax tree, so it reads the layout the formatter prints (spec/reference.md, 5.1), as in
`name: value` for a named argument and `a ? b : c` for a ternary. The words it knows come from the
Python core (the reserved words, the names a call with a body gives it, the escapes of a string),
so that a word added to the language is a word this grammar colors once written again.

GitHub (Linguist), VS Code, Sublime Text and shiki read the same file.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))

from base_node.lexer import ESCAPES, WORD_NUMBERS  # noqa: E402
from base_node.names import RESERVED  # noqa: E402
from base_node.parser import TYPE_WORDS, ZONE_NAMES  # noqa: E402
from base_node.syntax import Syntax  # noqa: E402

OUT = ROOT / "editors" / "textmate" / "base-node.tmLanguage.json"
SCOPE = "source.bn"

# An identifier (UAX #31) in Oniguruma's classes: a letter or `_`, then letters, marks, digits and
# connectors; `·`, the dot product, is punctuation, not a letter, so it stays out
IDENT = r"[_\p{L}\p{Nl}][_\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}]*"
# A quoted name or any string, on one line
STRING = r'"(?:[^"\\]|\\.)*"'
# A type: a capital then a small letter somewhere (`Float`, `Geometry`), or one capital (`T`); a
# name in capitals only (`DISTANCE`) is an enum value
TYPE = r"[A-Z](?:[_\p{L}\p{Nd}]*[a-z][_\p{L}\p{Nd}]*)?(?![_\p{L}\p{Nd}])"
# The types of a call, `<Vector>`, `<Float, Color>`, right before its settings or its arguments
TYPE_ARGS = rf"<\s*{TYPE}(?:\s*,\s*{TYPE})*\s*>"
NUMBER = r"(?<![_\p{L}\p{Nd}])\d+(?:\.\d+)?(?:[eE][+-]?\d+)?(?![_\p{L}\p{Nd}])"

OPERATOR_WORDS = sorted((Syntax.BN.spelling.keywords | RESERVED) - {"graph", "return", "true", "false"} - WORD_NUMBERS)
BOOLEANS = ["true", "false"]
BODY_NAMES = sorted({name for names in ZONE_NAMES.values() for name in names})
ESCAPE_CHARS = "".join("\\\\" if c == "\\" else c for c in sorted(ESCAPES))


def words(names):
    return r"(?<![_\p{L}\p{Nd}])(?:" + "|".join(sorted(names)) + r")(?![_\p{L}\p{Nd}])"


def include(*names):
    return [{"include": f"#{n}"} for n in names]


REPOSITORY = {
    # A comment, and the directives of a file's head: `// @module waves`
    "comment": {
        "patterns": [
            {
                "match": r"(//)\s*(@[_\p{L}][-_\p{L}\p{Nd}]*)(.*)$",
                "name": "comment.line.double-slash.directive.bn",
                "captures": {
                    "1": {"name": "punctuation.definition.comment.bn"},
                    "2": {"name": "keyword.other.directive.bn"},
                    "3": {"name": "string.unquoted.directive.bn"},
                },
            },
            {
                "match": r"(//).*$",
                "name": "comment.line.double-slash.bn",
                "captures": {"1": {"name": "punctuation.definition.comment.bn"}},
            },
        ]
    },
    "string": {
        "begin": '"',
        "end": r'"|$',
        "name": "string.quoted.double.bn",
        "beginCaptures": {"0": {"name": "punctuation.definition.string.begin.bn"}},
        "endCaptures": {"0": {"name": "punctuation.definition.string.end.bn"}},
        "patterns": [
            {"match": rf"\\(?:[{ESCAPE_CHARS}]|u\{{[0-9a-fA-F]{{1,6}}\}})", "name": "constant.character.escape.bn"},
            {"match": r"\\.?", "name": "invalid.illegal.escape.bn"},
        ],
    },
    "number": {
        "patterns": [
            {"match": NUMBER, "name": "constant.numeric.bn"},
            {"match": words(WORD_NUMBERS), "name": "constant.numeric.bn"},
        ]
    },
    "constant": {
        "patterns": [
            {"match": words(BOOLEANS), "name": "constant.language.boolean.bn"},
            {"match": words(BODY_NAMES), "name": "variable.language.bn"},
        ]
    },
    # `use curves2d as c2`, `use math (bump)`, `use math from "lib/math.bn"`
    "use": {
        "begin": rf"^\s*(use)(?![_\p{{L}}\p{{Nd}}])",
        "end": "$",
        "beginCaptures": {"1": {"name": "keyword.control.import.bn"}},
        "name": "meta.import.bn",
        "patterns": [
            *include("comment", "string"),
            {"match": words(["as", "from"]), "name": "keyword.control.import.bn"},
            {"match": IDENT, "name": "entity.name.namespace.bn"},
            {"match": "[(),]", "name": "punctuation.separator.bn"},
        ],
    },
    # The kind of a graph: `geometry graph`, `geometry(is_tool: true) graph`
    # `record Player(…)`, `enum Mode(…)`: a type declared at the top of a file
    "declaration": {
        "match": rf"^\s*({words(TYPE_WORDS)})\s+({IDENT})(?=\s*\()",
        "captures": {"1": {"name": "storage.type.declaration.bn"}, "2": {"name": "entity.name.type.bn"}},
    },
    "kind": {
        "match": rf"({IDENT})(?=\s*(?:\([^()]*\))?\s*graph(?![_\p{{L}}\p{{Nd}}]))",
        "captures": {"1": {"name": "storage.type.kind.bn"}},
    },
    # A graph's head, named or not, up to its body: name, types, inputs, outputs
    "signature": {
        "begin": rf"(?<![_\p{{L}}\p{{Nd}}])(graph)(?![_\p{{L}}\p{{Nd}}])\s*({IDENT}|{STRING})?",
        "beginCaptures": {
            "1": {"name": "storage.type.graph.bn"},
            "2": {"name": "entity.name.function.graph.bn"},
        },
        "end": r"(?=\{)",
        "name": "meta.graph.signature.bn",
        "patterns": [
            *include("comment", "type-parameters", "parameters"),
            {
                "match": rf"(->)\s*({TYPE})?",
                "captures": {
                    "1": {"name": "keyword.operator.arrow.bn"},
                    "2": {"name": "entity.name.type.bn"},
                },
            },
        ],
    },
    # `<T: Float | Vector, U: Int>` after a graph's name
    "type-parameters": {
        "begin": "<",
        "end": ">",
        "beginCaptures": {"0": {"name": "punctuation.definition.typeparameters.begin.bn"}},
        "endCaptures": {"0": {"name": "punctuation.definition.typeparameters.end.bn"}},
        "patterns": [
            {
                "match": rf"({IDENT})\s*(:)",
                "captures": {
                    "1": {"name": "entity.name.type.parameter.bn"},
                    "2": {"name": "punctuation.separator.bn"},
                },
            },
            {"match": TYPE, "name": "entity.name.type.bn"},
            {"match": r"\|", "name": "keyword.operator.union.bn"},
        ],
    },
    # Inputs, outputs and panels: `name as key: Type(options) = default in min..max`
    "parameters": {
        "begin": r"\(",
        "end": r"\)",
        "beginCaptures": {"0": {"name": "punctuation.section.parameters.begin.bn"}},
        "endCaptures": {"0": {"name": "punctuation.section.parameters.end.bn"}},
        "patterns": [
            *include("comment"),
            {
                "match": rf"({IDENT}|{STRING})(?=\s+as\s)",
                "captures": {"1": {"name": "variable.parameter.bn"}},
            },
            {"match": words(["as"]), "name": "keyword.other.as.bn"},
            {
                "match": rf"({IDENT}|{STRING})\s*(:)\s*({TYPE})?",
                "captures": {
                    "1": {"name": "variable.parameter.bn"},
                    "2": {"name": "punctuation.separator.bn"},
                    "3": {"name": "entity.name.type.bn"},
                },
            },
            {"match": words(["in"]), "name": "keyword.operator.range.bn"},
            {"begin": r"\{", "end": r"\}", "name": "meta.panel.bn", "patterns": include("parameters-body")},
            *include("parameters", "expression"),
        ],
    },
    # `[SETTING, setting: value]`: enum values, a template's types, values; no wire
    "settings": {
        "begin": r"\[",
        "end": r"\]",
        "beginCaptures": {"0": {"name": "punctuation.section.settings.begin.bn"}},
        "endCaptures": {"0": {"name": "punctuation.section.settings.end.bn"}},
        "name": "meta.settings.bn",
        "patterns": [
            *include("comment", "string", "number", "constant", "call"),
            {
                "match": rf"({IDENT})(:)(?!:)",
                "captures": {
                    "1": {"name": "variable.parameter.setting.bn"},
                    "2": {"name": "punctuation.separator.bn"},
                },
            },
            {"match": IDENT, "name": "constant.other.enum.bn"},
            {"match": "[(),]", "name": "punctuation.separator.bn"},
        ],
    },
    # A call: `Grid(…)`, `sin(x)`, `Math[ADD](…)`, `attribute_or<Vector>(…)`, `c2::"ring 2d"(…)`
    "call": {
        "patterns": [
            {
                "match": rf"({IDENT})(::)({STRING})?",
                "captures": {
                    "1": {"name": "entity.name.namespace.bn"},
                    "2": {"name": "punctuation.separator.namespace.bn"},
                    "3": {"name": "entity.name.function.bn"},
                },
            },
            {
                "match": rf"({IDENT})(?=\s*(?:{TYPE_ARGS})?\s*[\[(])",
                "captures": {"1": {"name": "entity.name.function.bn"}},
            },
            {
                "match": rf"(<)\s*({TYPE}(?:\s*,\s*{TYPE})*)\s*(>)(?=\s*[\[(])",
                "captures": {
                    "1": {"name": "punctuation.definition.typeparameters.begin.bn"},
                    "2": {"patterns": [{"match": TYPE, "name": "entity.name.type.bn"}]},
                    "3": {"name": "punctuation.definition.typeparameters.end.bn"},
                },
            },
        ]
    },
    # An item of a call with a body, its type written: `repeat(n, g: Geometry = mesh)`
    "item": {
        "match": rf"({IDENT})(:)\s*({TYPE})(?=\s*=)",
        "captures": {
            "1": {"name": "variable.parameter.bn"},
            "2": {"name": "punctuation.separator.bn"},
            "3": {"name": "entity.name.type.bn"},
        },
    },
    # An input given by name: `offset: v`; the formatter writes no space before its colon, and one
    # on each side of a ternary's
    "named-argument": {
        "match": rf"({IDENT}|{STRING})(:)(?!:)",
        "captures": {
            "1": {"name": "variable.parameter.bn"},
            "2": {"name": "punctuation.separator.bn"},
        },
    },
    # A frame's or a look's color: `#e73`, `#e07030`, `#teal`
    "color": {
        "match": r"(#)(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3}|\p{L}+)(?![_\p{L}\p{Nd}])",
        "name": "constant.other.color.bn",
        "captures": {"1": {"name": "punctuation.definition.constant.bn"}},
    },
    # A node's look: `@ "Label" #color hide mute`
    "look": {
        "begin": "@",
        "end": r"$|(?=[)\]}])",
        "beginCaptures": {"0": {"name": "storage.modifier.look.bn"}},
        "name": "meta.look.bn",
        "patterns": [
            *include("comment", "string", "color"),
            {"match": words(["hide", "mute"]), "name": "storage.modifier.look.bn"},
        ],
    },
    # `node.output`, `v.x`, `n."inf"`
    "accessor": {
        "match": rf"(?<!\.)(\.)({IDENT}|{STRING})",
        "captures": {
            "1": {"name": "punctuation.accessor.bn"},
            "2": {"name": "variable.other.member.bn"},
        },
    },
    "keyword": {
        "patterns": [
            {"match": words(["return"]), "name": "keyword.control.return.bn"},
            # `p with (lives: 2)`, `match mode { … }`: words only where the grammar reads them so
            {"match": words(["with"]) + r"(?=\s*\()", "name": "keyword.operator.with.bn"},
            {"match": words(["match"]) + rf"(?=\s+{IDENT}(?:\s*(?:\.|::)\s*(?:{IDENT}|{STRING}))*\s*\{{)",
             "name": "keyword.control.match.bn"},
            {"match": words(OPERATOR_WORDS), "name": "keyword.operator.word.bn"},
        ]
    },
    "operator": {
        "patterns": [
            {"match": r"\|>", "name": "keyword.operator.pipe.bn"},
            {"match": "->", "name": "keyword.operator.arrow.bn"},
            {"match": r"\.\.", "name": "keyword.operator.range.bn"},
            {"match": "<=|>=|==|!=|<|>", "name": "keyword.operator.comparison.bn"},
            {"match": r"[-+*/⋅·×]", "name": "keyword.operator.arithmetic.bn"},
            {"match": r"[?:]", "name": "keyword.operator.ternary.bn"},
            {"match": "=", "name": "keyword.operator.assignment.bn"},
        ]
    },
    "expression": {
        "patterns": include(
            "comment", "string", "number", "keyword", "constant", "kind", "signature", "call",
            "settings", "item", "named-argument", "color", "look", "accessor", "operator",
        )
    },
}

# A panel holds parameters as the list of inputs does, panels in it too
REPOSITORY["parameters-body"] = {"patterns": REPOSITORY["parameters"]["patterns"]}


def grammar():
    return {
        "$schema": "https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json",
        "name": "Base Node",
        "scopeName": SCOPE,
        "fileTypes": ["bn"],
        "comment": "Written by tools/textmate.py from the core of the language: edit the script, not this file.",
        "patterns": include("use", "declaration", "expression"),
        "repository": REPOSITORY,
    }


def text():
    return json.dumps(grammar(), indent=2, ensure_ascii=False) + "\n"


def main(argv):
    if argv == ["--check"]:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != text():
            sys.exit(f"{OUT.relative_to(ROOT)} is not what tools/textmate.py writes: run make textmate")
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text(), encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main(sys.argv[1:])
