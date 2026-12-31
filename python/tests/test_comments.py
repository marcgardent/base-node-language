"""Where the formatter puts comments back: the cases of conformance/comment-cases.json, read by
rust/tests/comments.rs too."""

import json
import re
from pathlib import Path

import pytest

from base_node import Syntax, ast
from base_node.format import format_source

PATH = Path(__file__).resolve().parents[2] / "conformance" / "comment-cases.json"
CORPUS = json.loads(PATH.read_text(encoding="utf-8"))
CASES = CORPUS["cases"]
for c in [*CASES, *CORPUS["conversions"]]:
    c["syntax"] = Syntax(c["syntax"])
# A comment at every place of the layout: `// 3 above`, `// 3 after`
EVERYWHERE = [c for c in CASES if re.search(r"(//|#) 1 above\n", c["text"])]


@pytest.mark.parametrize("case", CASES, ids=[c["name"] for c in CASES])
def test_comments_go_where_the_case_says(case):
    assert format_source(case["text"], syntax=case["syntax"]) == case["formatted"]
    assert format_source(case["formatted"], syntax=case["syntax"]) == case["formatted"]


def each_alone(case):
    """The text of a case with one of its comments and no other, for each of them."""
    mark = "//" if case["syntax"] is Syntax.BN else "#"
    comment = re.compile(rf" *{mark} (\d+ (above|after)|end)$")
    lines = case["text"].split("\n")
    for keep, line in enumerate(lines):
        if comment.search(line):
            bare = [(k, l if k == keep else comment.sub("", l)) for k, l in enumerate(lines)]
            yield "\n".join(l for k, l in bare if l or not lines[k])


@pytest.mark.parametrize("case", EVERYWHERE, ids=[c["name"] for c in EVERYWHERE])
def test_a_comment_alone_stays_in_its_place(case):
    texts = list(each_alone(case))
    assert len(texts) > 10
    for text in texts:
        assert format_source(text, syntax=case["syntax"]) == text


def test_what_an_edit_adds_has_no_place_in_the_source():
    """The names, the params and the frames a tool adds print beside the comments, which stay."""
    names = ", ".join(f"a_name_that_takes_some_room_{i}" for i in range(4))
    source = f"use m ({names})\n\ngeometry graph g(a: Float) -> Float {{\n  // above x\n  x = a\n  // above return\n  return x\n}}\n"

    def edit(file):
        file.uses[0].names.append("one_more")
        g = file.graphs[0]
        g.params += [ast.Param(f"a_param_that_takes_some_room_{i}", "Float", 0, 0) for i in range(3)]
        g.body[0] = ast.Frame("A long title " * 7, "#teal", [g.body[0]], 0, 0)

    assert format_source(source, edit=edit) == f"""use m (
  {names.replace(", ", ",{0}  ").format(chr(10))},
  one_more,
)

geometry graph g(
    a: Float,
    a_param_that_takes_some_room_0: Float,
    a_param_that_takes_some_room_1: Float,
    a_param_that_takes_some_room_2: Float
) -> Float {{
  // above x
  x = a @frame(
    title: "{'A long title ' * 7}",
    color: teal)
  // above return
  return x
}}
"""


# One short list of each kind, that would fit on one line
LISTS = {
    "names of a use": "use m (a, b)\n\ngeometry graph g() -> Float {\n  return 1.0\n}\n",
    "fields of a record": "record R(a: Float, b: Float)\n",
    "cases of an enum": "enum E(A, B)\n",
    "parameters": "geometry graph g(a: Float, b: Float) -> Float {\n  return a\n}\n",
    "outputs": "geometry graph g() -> (a: Float, b: Float) {\n  return (a: 1.0, b: 2.0)\n}\n",
    "arguments": "geometry graph g(a: Float) -> Float {\n  return Math(a, 2.0)\n}\n",
    "no argument": "geometry graph g() -> Float {\n  return Value()\n}\n",
}


def in_brackets(source):
    """The places in `source` after a `(` or a `,`, and before a `)`."""
    return [k + (c != ")") for k, c in enumerate(source) if c in "(,)"]


@pytest.mark.parametrize("source", LISTS.values(), ids=LISTS)
def test_a_comment_in_a_short_list_stays_in_it(source):
    assert format_source(source) == source
    for at in in_brackets(source):
        for comment in ("  // kept\n", "\n// kept\n"):
            text = source[:at] + comment + source[at:]
            printed = format_source(text)
            assert format_source(printed) == printed
            assert printed.count("// kept") == 1
            depth = [t[:t.index("// kept")].count("(") - t[:t.index("// kept")].count(")") for t in (text, printed)]
            assert depth[0] == depth[1], printed


OTHER = {Syntax.BN: Syntax.BNY, Syntax.BNY: Syntax.BN}


@pytest.mark.parametrize("twin", CORPUS["twins"], ids=[c["name"] for c in CORPUS["twins"]])
@pytest.mark.parametrize("syntax", OTHER)
def test_each_of_two_twins_is_written_from_the_other(twin, syntax):
    other = OTHER[syntax]
    text = twin[syntax.value]
    assert format_source(text, syntax=syntax) == text
    assert format_source(text, syntax=syntax, to=other) == twin[other.value]


@pytest.mark.parametrize("case", CORPUS["conversions"], ids=[c["name"] for c in CORPUS["conversions"]])
def test_comments_go_where_the_case_says_in_the_other_syntax(case):
    other = OTHER[case["syntax"]]
    assert format_source(case["text"], syntax=case["syntax"], to=other) == case["written"]
    assert format_source(case["written"], syntax=other) == case["written"]


# The annotations after a `}` have no .bny spelling; a comment after one goes under its block (the
# cases `comment_after_the_brace_…`), and so does not come back to its line
ROUND = [c for c in EVERYWHERE if c["name"] != "frames"]


@pytest.mark.parametrize("case", ROUND, ids=[c["name"] for c in ROUND])
def test_a_text_comes_back_from_the_other_syntax(case):
    """With a comment at every place of its layout, and with each one alone."""
    syntax, other = case["syntax"], OTHER[case["syntax"]]
    text = re.sub(r"(?m)^( *\}.*?)  // \d+ after$", r"\1", case["text"]) if syntax is Syntax.BN else case["text"]
    for t in [text, *each_alone({**case, "text": text})]:
        written = format_source(t, syntax=syntax, to=other)
        assert format_source(written, syntax=other) == written
        assert format_source(written, syntax=other, to=syntax) == t


TERNARY = {
    Syntax.BN: "geometry graph g(c: Bool) -> Float {\n  return c ? F(\n    // kept\n    1.0\n  ) : G(2.0)\n}\n",
    Syntax.BNY: "geometry graph g(c: Bool) -> Float:\n    return F(\n        # kept\n        1.0\n    ) if c else G(2.0)\n",
}


@pytest.mark.parametrize("syntax, other", OTHER.items())
def test_a_text_with_comments_changes_syntax_into_a_formatted_text(syntax, other):
    """A ternary writes its parts in another order in the other syntax."""
    # The case "frames" has a note after a frame, which has no .bny spelling
    texts = [c["text"] for c in CASES if c["syntax"] is syntax and c["name"] != "frames"]
    for text in [TERNARY[syntax], *texts]:
        written = format_source(text, syntax=syntax, to=other)
        assert format_source(written, syntax=other) == written


def test_a_comment_in_the_annotation_of_a_frame_of_one_statement():
    source = 'geometry graph g() -> Float {\n  {\n    x = 1.0\n  } @frame(title:  // kept\n "Z", color: red)\n  return x\n}\n'
    printed = format_source(source)
    assert printed.count("// kept") == 1
    assert format_source(printed) == printed
