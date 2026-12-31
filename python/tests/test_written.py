"""`@written host@version`, the tool that wrote a text and its version, as the core reads it from the
head (spec/reference.md, 1.1). conformance/written-cases.json holds the cases rust/tests/header.rs
reads too: the Written, or the errors, each `line:col message`."""

import json
from pathlib import Path

import pytest

from base_node import BnError, Syntax, Written, header
from base_node.header import read_head

ROOT = Path(__file__).resolve().parents[2]
CASES = json.loads((ROOT / "conformance" / "written-cases.json").read_text(encoding="utf-8"))["cases"]
GRAPH = "kind graph g() -> Float {\n  return 1.0\n}\n"


def source(case):
    return case["head"] + "\n" + (GRAPH if case["syntax"] == "bn" else "")


@pytest.mark.parametrize("case", CASES, ids=[c["head"].strip() or "none" for c in CASES])
def test_a_head_reads_as_the_cases_say(case):
    h, _get, diags = read_head(source(case), "t.bn", syntax=Syntax(case["syntax"]))
    want = case["written"]
    assert h.written == (None if want is None else Written(want["host"], want["version"]))
    assert [f"{d.line}:{d.col} {d.message}" for d in diags] == case["errors"]
    assert all(d.code == "@written" for d in diags)


def test_header_refuses_a_malformed_one():
    with pytest.raises(BnError) as e:
        header("// @written 4.5\n\n" + GRAPH)
    assert "@written '4.5'" in str(e.value)
    assert header("// @written tool@2\n\n" + GRAPH).lines["written"] == 1


def test_a_host_finds_where_its_version_is_written():
    """The host judges the version: get gives the value as written, and its column."""
    _h, get, _diags = read_head("// @target x\n// @written  tool@9\n\n" + GRAPH)
    assert get("written") == ("tool@9", 2, 14)
