"""`.pybn`: the Python syntax of Base Node, read by `ast`, never run."""
import dataclasses
from pathlib import Path

import pytest

from base_node import BnError, parse
from base_node.format import format_source
from base_node.pybn import bn_to_pybn, parse_pybn, pybn_to_bn, to_pybn

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = Path(__file__).resolve().parent / "fixtures"
SOURCES = sorted(ROOT.glob("conformance/*.bn")) + sorted(FIXTURES.glob("*.bn"))
POSITIONS = {"line", "col", "end", "description_line"}


def shape(o):
    """A syntax tree without where its parts stand in the text."""
    if isinstance(o, (list, tuple)):
        return [shape(x) for x in o]
    if dataclasses.is_dataclass(o):
        return (type(o).__name__, {f.name: shape(getattr(o, f.name)) for f in dataclasses.fields(o)
                                   if f.name not in POSITIONS})
    return o


@pytest.mark.parametrize("path", SOURCES, ids=lambda p: p.name)
def test_same_tree_both_ways(path):
    source = path.read_text(encoding="utf-8")
    tree = parse(source, str(path))
    assert shape(parse_pybn(to_pybn(tree), str(path))) == shape(tree)
    # With its comments, and back to .bn
    assert shape(parse(pybn_to_bn(bn_to_pybn(source, str(path))), str(path))) == shape(tree)


def roundtrip(bn):
    """The .pybn of a .bn text, checked to come back to that text, made canonical."""
    py = bn_to_pybn(bn)
    assert pybn_to_bn(py) == format_source(bn)
    return py


def test_a_graph_reads_as_a_function():
    py = roundtrip("""// Tiles
geometry graph "Tile Grid"(size: Float = 1.0 in 0.0.., count: Int = 4) -> Geometry {
  "A grid of tiles"
  grid = Grid(size_x: size, size_y: size, vertices_x: count) |> SetShadeSmooth()
  return grid
}
""")
    assert py == '''# Tiles
@geometry("Tile Grid")
def tile_grid(size: Float[0.0:] = 1.0, count: Int = 4) -> Geometry:
    """A grid of tiles"""
    grid = Grid(size_x=size, size_y=size, vertices_x=count) >> SetShadeSmooth()
    return grid
'''


def test_settings_go_in_brackets():
    py = roundtrip("""shader graph s(v: Float) -> Float {
  return Math[POWER, use_clamp: true](v, 2.0)
}
""")
    assert "Math[POWER, use_clamp: True](v, 2.0)" in py


def test_python_keywords_take_a_trailing_underscore():
    py = roundtrip("""compositor graph from(in: Color, from_: Color) -> Color {
  return in
}

compositor graph twice(c: Color) -> Color {
  bn = from(c, c)
  return from(bn, bn)
}
""")
    assert "def from_(in_: Color, from__: Color) -> Color:" in py
    assert "bn_ = from_(c, c)" in py


def test_panels_are_declared_on_the_decorator():
    tree = parse("""geometry graph g(
  a: Float,
  "Size" {
    width: Float = 1.0,
    "Random"(default_closed: true) {
      seed: Int
    }
  }
) -> Geometry {
  return Points(count: seed)
}
""")
    py = to_pybn(tree)
    assert "panels=[" in py and 'panel=("Size", "Random")' in py
    assert shape(parse_pybn(py)) == shape(tree)


def test_a_template_called_with_its_types():
    tree = parse("""geometry graph g(geometry: Geometry) -> Vector {
  return attribute_or<Vector>[POINT]("rest", Position())
}
""")
    py = to_pybn(tree)
    assert 'bn.typed(attribute_or, Vector)[POINT]("rest", Position())' in py
    assert shape(parse_pybn(py)) == shape(tree)


@pytest.mark.parametrize("code", [
    "for i in range(3):\n    pass\n",
    "import os\nos.system('x')\n",
    "@geometry\ndef g() -> Geometry:\n    return (lambda: 1)()\n",
    "@geometry\ndef g() -> Geometry:\n    x = [Points() for _ in range(3)]\n    return x\n",
    "@geometry\ndef g() -> Geometry:\n    exec('1')\n",
    "@geometry\ndef g(*args) -> Geometry:\n    return Points()\n",
])
def test_anything_else_is_refused(code):
    with pytest.raises(BnError):
        parse_pybn(code)


def test_the_text_is_never_run(tmp_path):
    marker = tmp_path / "ran"
    code = f"@geometry\ndef g() -> Geometry:\n    return open({str(marker)!r}, 'w')\n"
    try:
        parse_pybn(code)
    except BnError:
        pass
    assert not marker.exists()


@pytest.mark.parametrize("path", sorted(ROOT.glob("conformance/*.bn")), ids=lambda p: p.name)
def test_the_twins_of_the_conformance_texts(path):
    """Each conformance text has its .pybn twin, which the Rust printer writes too."""
    twin = path.with_suffix(".pybn").read_text(encoding="utf-8")
    source = path.read_text(encoding="utf-8")
    assert bn_to_pybn(source, str(path)) == twin
    assert shape(parse_pybn(twin, str(path))) == shape(parse(source, str(path)))


@pytest.mark.parametrize("code", [
    "@geometry\ndef g() -> Float:\n    return " + "f(" * 40 + "1" + ")" * 40 + "\n",
    "@geometry\ndef g() -> Float:\n    return 1" + " + 1" * 300 + "\n",
    "@geometry\ndef g() -> Float:\n    return 99999999999999999999\n",
    "@geometry\ndef g() -> Float:\n    return 1e999\n",
])
def test_the_limits_of_bn(code):
    with pytest.raises(BnError, match="nested too deeply|number too large"):
        parse_pybn(code)


def test_the_command_line_converts_both_ways(tmp_path, capsys):
    from base_node_cli.cli import main

    source = (ROOT / "conformance" / "tools.bn").read_text(encoding="utf-8")
    bn, py = tmp_path / "t.bn", tmp_path / "t.pybn"
    bn.write_text(source, encoding="utf-8")
    assert main(["convert", str(bn), "-o", str(py)], plugins=[]) == 0
    assert main(["convert", str(py)], plugins=[]) == 0
    assert capsys.readouterr().out == format_source(source)
