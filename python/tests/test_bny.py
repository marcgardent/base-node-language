""".bny, the Pythonic spelling of .bn (docs/proposals/bny.md): the same tree, both ways.

conformance/bny-cases.json and the .bny twins of conformance/ are read by rust/tests/bny.rs too."""

import json
from pathlib import Path

import pytest

from base_node import BnError, format_source, header, parse, syntax_of, to_source
from base_node_cli.cli import main as cli_main

ROOT = Path(__file__).resolve().parents[2]
CONFORMANCE = ROOT / "conformance"
FIXTURES = Path(__file__).resolve().parent / "fixtures"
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
            parse(case["text"], "case.bny", "bny")
        d = e.value.diagnostics[0]
        assert f"{d.line}:{d.col}" == case["error"]
        assert d.message == case["message"]
        return
    assert format_source(case["text"], "case.bny", syntax="bny") == case["formatted"]
    assert format_source(case["text"], "case.bny", syntax="bny", to="bn") == case["bn"]
    assert format_source(case["bn"], "case.bn", to="bny") == case["formatted"]
    assert shape(parse(case["text"], "case.bny", "bny")) == shape(parse(case["bn"], "case.bn"))


@pytest.mark.parametrize("twin", TWINS, ids=[t.name for t in TWINS])
def test_conformance_twins(twin):
    """Each .bny of conformance/ is the canonical .bny of its .bn: the same tree, printed back as is,
    and its .bn the canonical .bn."""
    bny = twin.read_text(encoding="utf-8")
    bn = (CONFORMANCE / (twin.stem + ".bn")).read_text(encoding="utf-8")
    assert format_source(bny, twin.name, syntax="bny") == bny
    assert format_source(bn, twin.name, to="bny") == bny
    assert format_source(bny, twin.name, syntax="bny", to="bn") == format_source(bn, twin.name)
    assert shape(parse(bny, twin.name, "bny")) == shape(parse(bn, twin.name))


@pytest.mark.parametrize("path", sorted(FIXTURES.glob("*.bn")), ids=lambda p: p.name)
def test_fixtures_go_there_and_back(path):
    bn = format_source(path.read_text(encoding="utf-8"), path.name)
    bny = format_source(bn, path.name, to="bny")
    assert format_source(bny, path.name, syntax="bny") == bny
    assert format_source(bny, path.name, syntax="bny", to="bn") == bn
    assert to_source(parse(bny, path.name, "bny"), "bny") == to_source(parse(bn, path.name), "bny")


def test_the_head_of_a_bny():
    h = header("# @module waves\n# @edition 2026\n\ngeometry graph g() -> Float:\n    return 1.0\n",
               syntax="bny")
    assert (h.module, h.edition) == ("waves", "2026")
    with pytest.raises(BnError, match="not an edition"):
        parse("# @edition 2099\ngeometry graph g() -> Float:\n    return 1.0\n", "g.bny", "bny")


def test_a_name_bny_keeps_as_a_word_has_no_spelling_there():
    file = parse("geometry graph g(x: Float) -> Float {\n  pass = x\n  return pass\n}\n")
    with pytest.raises(ValueError, match="'pass' is a reserved word in .bny"):
        to_source(file, "bny")
    # Nor the key of an input so named, where it is used
    text = 'geometry graph g("if": Float) -> Float {\n  return if + 1.0\n}\n'
    with pytest.raises(ValueError):
        to_source(parse(text), "bny")


def test_syntax_of():
    assert syntax_of("a/b.bny") == "bny"
    assert syntax_of("a/b.bn") == "bn"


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


def test_the_printer_keeps_its_functions_of_1_0():
    """A host writes pieces of a .bn text with the printer's functions (base-node-blender does): the
    printer of either syntax is a class now, and its functions of 1.0 stay, those of .bn."""
    from base_node import printer
    for n in ("use", "name", "label", "graph", "header", "type_params", "typed", "callee", "settings",
              "setting", "setting_lines", "call_lines", "one_per_line", "last_line", "description",
              "param", "param_head", "param_lines", "param_rest", "statement", "look_text", "body_head",
              "nameless_head", "signature_outputs", "frame_head", "value", "layout", "parenthesized",
              "piped", "left_outer", "chained", "spread", "argument", "args", "arg", "expr",
              "call_name", "is_bare", "quote", "to_source"):
        assert callable(getattr(printer, n)), n
    assert printer.INDENT == "  "
    assert printer.expr(parse("geometry graph g(x: Float) -> Float {\n  return x ? 1.0 : 2.0\n}\n")
                        .graphs[0].body[0].value, 0) == "x ? 1.0 : 2.0"


BRACE_COMMENTS = """geometry graph g(x: Float) -> Float {
  "Block" #teal {
    k = x * 2.0
    // end of the frame
  }  // after its brace
  r = repeat(3, g: x) -> {
    return (g: g)
  }  // zone
  return k  // ret
}  // graph end
"""


def test_a_comment_after_a_brace_ends_its_block():
    """A .bny has no closing brace: the comment after one is the last line of the block it closed."""
    bny = format_source(BRACE_COMMENTS, "g.bn", to="bny")
    assert bny == ('geometry graph g(x: Float) -> Float:\n    "Block" teal:\n        k = x * 2.0\n'
                   "        # end of the frame\n        # after its brace\n    r = repeat(3, g: x):\n"
                   "        return (g: g)\n        # zone\n    return k  # ret\n    # graph end\n")
    assert format_source(bny, "g.bny", syntax="bny") == bny
