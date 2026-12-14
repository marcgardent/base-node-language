"""The layout the printer gives a text: the cases of conformance/printer-cases.json, read by
rust/tests/printer.rs too, and the corpus of conformance/ printed as a fixed point."""

import json
from pathlib import Path

import pytest

from base_node import parse
from base_node.format import format_source
from base_node.printer import to_source

ROOT = Path(__file__).resolve().parents[2]
CASES = json.loads((ROOT / "conformance" / "printer-cases.json").read_text(encoding="utf-8"))["cases"]


@pytest.mark.parametrize("case", CASES, ids=[c["name"] for c in CASES])
def test_a_text_prints_as_written_in_the_case(case):
    assert format_source(case["text"], "case.bn") == case["formatted"]
    assert format_source(case["formatted"], "case.bn") == case["formatted"]


def test_no_line_is_wider_than_the_limit_but_for_one_long_token():
    case = next(c for c in CASES if c["name"] == "no_line_wider_than_the_limit_but_one_long_token")
    assert max(len(line) for line in case["formatted"].split("\n")) <= 100


FITS = [c for c in CASES if c["name"].startswith("what_fits_stays")]


@pytest.mark.parametrize("case", FITS, ids=[c["name"] for c in FITS])
def test_what_fits_stays_on_its_line(case):
    assert case["formatted"].count("\n") == case["text"].count("\n")


def corpus():
    return sorted((ROOT / "conformance").glob("*.bn"))


@pytest.mark.parametrize("path", corpus(), ids=lambda p: str(p.relative_to(ROOT)))
def test_printing_is_a_fixed_point(path):
    once = to_source(parse(path.read_text(encoding="utf-8"), str(path)))
    assert to_source(parse(once, str(path))) == once
    formatted = format_source(path.read_text(encoding="utf-8"), str(path))
    assert format_source(formatted, str(path)) == formatted
