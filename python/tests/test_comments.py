"""Where the formatter puts comments back: the cases of conformance/comment-cases.json, read by
rust/tests/comments.rs too."""

import json
import re
from pathlib import Path

import pytest

from base_node import ast
from base_node.format import format_source

PATH = Path(__file__).resolve().parents[2] / "conformance" / "comment-cases.json"
CASES = json.loads(PATH.read_text(encoding="utf-8"))["cases"]
# A comment at every place of the layout: `// 3 above`, `// 3 after`
EVERYWHERE = [c for c in CASES if re.search(r"(//|#) 1 above\n", c["text"])]


@pytest.mark.parametrize("case", CASES, ids=[c["name"] for c in CASES])
def test_comments_go_where_the_case_says(case):
    assert format_source(case["text"], syntax=case["syntax"]) == case["formatted"]
    assert format_source(case["formatted"], syntax=case["syntax"]) == case["formatted"]


def each_alone(case):
    """The text of a case with one of its comments and no other, for each of them."""
    mark = "//" if case["syntax"] == "bn" else "#"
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
