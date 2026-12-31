""".bny, the Pythonic spelling of .bn (docs/proposals/bny.md): the same tree, both ways.

conformance/bny-cases.json and the .bny twins of conformance/ are read by rust/tests/bny.rs too."""

import json
from pathlib import Path

import pytest

from base_node import BnError, Syntax, format_source, header, parse, syntax_of, to_source
from base_node_cli.cli import main as cli_main

ROOT = Path(__file__).resolve().parents[2]
CONFORMANCE = ROOT / "conformance"
CASES = json.loads((CONFORMANCE / "bny-cases.json").read_text(encoding="utf-8"))["cases"]
TWINS = sorted(CONFORMANCE.glob("*.bny"))


def shape(o):
    """A tree without the places of its nodes, which the two spellings put on other lines."""
    if hasattr(o, "__dataclass_fields__"):
        return (type(o).__name__, tuple((k, shape(getattr(o, k))) for k in o.__dataclass_fields__
                                        if k not in ("line", "col", "end", "description_line")))
    if isinstance(o, (list, tuple)):
        return tuple(shape(x) for x in o)
    return o


@pytest.mark.parametrize("case", CASES, ids=[c["name"] for c in CASES])
def test_cases(case):
    if "error" in case:
        with pytest.raises(BnError) as e:
            parse(case["text"], "case.bny", Syntax.BNY)
        d = e.value.diagnostics[0]
        assert f"{d.line}:{d.col}" == case["error"]
        assert d.message == case["message"]
        assert d.code == "syntax"
        return
    assert format_source(case["text"], "case.bny", syntax=Syntax.BNY) == case["formatted"]
    assert format_source(case["text"], "case.bny", syntax=Syntax.BNY, to=Syntax.BN) == case["bn"]
    assert format_source(case["bn"], "case.bn", to=Syntax.BNY) == case["formatted"]
    assert shape(parse(case["text"], "case.bny", Syntax.BNY)) == shape(parse(case["bn"], "case.bn"))


@pytest.mark.parametrize("twin", TWINS, ids=[t.name for t in TWINS])
def test_conformance_twins(twin):
    """Each .bny of conformance/ is the canonical .bny of its .bn: the same tree, printed back as is,
    and its .bn the canonical .bn."""
    bny = twin.read_text(encoding="utf-8")
    bn = (CONFORMANCE / (twin.stem + ".bn")).read_text(encoding="utf-8")
    assert format_source(bny, twin.name, syntax=Syntax.BNY) == bny
    assert format_source(bn, twin.name, to=Syntax.BNY) == bny
    assert format_source(bny, twin.name, syntax=Syntax.BNY, to=Syntax.BN) == format_source(bn, twin.name)
    assert shape(parse(bny, twin.name, Syntax.BNY)) == shape(parse(bn, twin.name))


@pytest.mark.parametrize("path", sorted(CONFORMANCE.glob("*.bn")), ids=lambda p: p.name)
def test_corpus_goes_there_and_back(path):
    bn = format_source(path.read_text(encoding="utf-8"), path.name)
    bny = format_source(bn, path.name, to=Syntax.BNY)
    assert format_source(bny, path.name, syntax=Syntax.BNY) == bny
    assert format_source(bny, path.name, syntax=Syntax.BNY, to=Syntax.BN) == bn
    assert to_source(parse(bny, path.name, Syntax.BNY), Syntax.BNY) == to_source(parse(bn, path.name), Syntax.BNY)


@pytest.mark.parametrize("bn", [c["bn"] for c in CASES if c["name"].startswith("empty_")])
def test_empty_blocks_printed_from_a_tree(bn):
    """What prints a tree writes the pass of an empty block too: its .bny reads back as the same tree."""
    tree = parse(bn, "case.bn")
    assert shape(parse(to_source(tree, Syntax.BNY), "case.bny", Syntax.BNY)) == shape(tree)


def test_the_head_of_a_bny():
    h = header("# @module waves\n# @edition 2026\n\ngeometry graph g() -> Float:\n    return 1.0\n",
               syntax=Syntax.BNY)
    assert (h.module, h.edition) == ("waves", "2026")
    with pytest.raises(BnError, match="not an edition"):
        parse("# @edition 2099\ngeometry graph g() -> Float:\n    return 1.0\n", "g.bny", Syntax.BNY)


def test_a_name_bny_keeps_as_a_word_has_no_spelling_there():
    file = parse("geometry graph g(x: Float) -> Float {\n  pass = x\n  return pass\n}\n")
    with pytest.raises(ValueError, match="'pass' is a reserved word in .bny"):
        to_source(file, Syntax.BNY)
    # Nor the key of an input so named, where it is used
    text = 'geometry graph g("if": Float) -> Float {\n  return if + 1.0\n}\n'
    with pytest.raises(ValueError):
        to_source(parse(text), Syntax.BNY)


def test_syntax_of():
    assert syntax_of("a/b.bny") is Syntax.BNY
    assert syntax_of("a/b.bn") is Syntax.BN


def test_a_syntax_is_no_string():
    """A misspelled syntax fails: it was read as .bn."""
    text = "geometry graph g() -> Float {\n  return 1.0\n}\n"
    for call in (lambda: parse(text, syntax="bnY"), lambda: header(text, syntax="bny"),
                 lambda: format_source(text, to="bny"), lambda: to_source(parse(text), "bn")):
        with pytest.raises(AttributeError):
            call()


def test_cli_converts_and_formats(tmp_path, capsys):
    src = tmp_path / "wave.bn"
    src.write_text("geometry graph wave(x: Float) -> Float {\n  // half\n  return x |> F() |> G()\n}\n")
    assert cli_main(["convert", str(src)], plugins=[]) == 0
    bny = tmp_path / "wave.bny"
    assert bny.read_text() == "geometry graph wave(x: Float) -> Float:\n    # half\n    return x\n" \
                              "        >> F()\n        >> G()\n"
    assert cli_main(["fmt", "--check", str(bny)], plugins=[]) == 0
    assert cli_main(["parse", str(bny)], plugins=[]) == 0
    src.unlink()
    assert cli_main(["convert", str(bny)], plugins=[]) == 0
    assert src.read_text() == "geometry graph wave(x: Float) -> Float {\n  // half\n  return x\n" \
                              "    |> F()\n    |> G()\n}\n"
