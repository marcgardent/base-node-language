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


def test_a_use_from_a_file_binds_its_name():
    py = roundtrip("""use math from "lib/math.bn"
use noise as nz from "lib/noise.bn"
use waves as w (swell) from "lib/waves.bn"

geometry graph g() -> Float {
  return math::bump(nz::fbm(swell()))
}
""")
    assert 'math = bn.use("lib/math.bn")' in py
    assert 'nz = bn.use("lib/noise.bn", name="noise")' in py
    assert 'w = bn.use("lib/waves.bn", name="waves"); from waves import swell' in py


def test_an_alias_and_names_are_one_line():
    py = roundtrip("""use curves2d as c2 (relief)

geometry graph g(c: Geometry) -> Geometry {
  return c2::smooth(relief(c))
}
""")
    assert "import curves2d as c2; from curves2d import relief" in py
    # Either order, on one line
    tree = parse_pybn("from curves2d import relief; import curves2d as c2\n")
    assert [(u.name, u.alias, u.names) for u in tree.uses] == [("curves2d", "c2", ["relief"])]


def test_a_look_on_a_return_wraps_the_value():
    py = roundtrip("""geometry graph g() -> Geometry {
  return Grid() @ "Tile" #e07030 hide
}

geometry graph h() -> (mesh: Geometry) {
  return (mesh: Grid()) @ "Result"
}
""")
    assert 'return bn.look(Grid(), "Tile", "#e07030", hide=True)' in py
    assert 'return bn.look({"mesh": Grid()}, "Result")' in py


def test_a_graph_of_a_module_by_a_name_that_is_no_python_name():
    py = roundtrip("""use curves2d as c2

geometry graph g(c: Geometry) -> Geometry {
  return c2::"parallel contour 2d"(c) |> c2::from()
}
""")
    assert 'getattr(c2, "parallel contour 2d")(c) >> c2.from_()' in py


def test_a_panel_takes_its_rank_only_when_its_inputs_do_not_give_it():
    py = roundtrip("""geometry graph g(
  "Empty" {},
  a: Float,
  "Size" {
    width: Float = 1.0
  }
) -> Geometry {
  return Points(radius: a * width)
}
""")
    assert 'panels=[bn.panel("Empty", at=0), bn.panel("Size", at=2)]' in py
    assert "at=" not in to_pybn(parse("""geometry graph g(a: Float, "Size" { width: Float }) -> Geometry {
  return Points(radius: a * width)
}
"""))


def test_a_long_decorator_breaks_one_argument_per_line():
    py = roundtrip("""geometry(is_modifier: true) graph "Scatter Stones"(
    geometry: Geometry,
    "Distribution"(description: "Where the stones fall, and how many") {
        density: Float = 10.0,
        "Randomness"(default_closed: true) {
            seed: Int
        }
    }
) -> Geometry {
  return DistributePointsOnFaces(geometry, density: density, seed: seed).points
}
""")
    assert py.startswith('''@geometry(
    "Scatter Stones",
    is_modifier=True,
    panels=[
        bn.panel("Distribution", description="Where the stones fall, and how many"),
        bn.panel(("Distribution", "Randomness"), default_closed=True),
    ],
)
def scatter_stones(''')


def test_a_long_condition_breaks_in_parentheses():
    py = roundtrip("""geometry graph g(valid: Bool, u: Vector, v: Vector, a: Float) -> Vector {
  return valid ? normalize(u × v) * smooth_min(a, 0.5, 0.1) : normalize(u - v) * smooth_max(a, 0.5, 0.1)
}
""")
    assert """    return (
        normalize(u.cross(v)) * smooth_min(a, 0.5, 0.1)
        if valid
        else normalize(u - v) * smooth_max(a, 0.5, 0.1)
    )
""" in py


def test_a_frame_continued_without_a_title():
    py = roundtrip("""geometry graph g() -> Geometry {
  {
    p = Position()
  }
  .. {
    q = p * 2.0
  }
  return Points(position: q)
}
""")
    assert "    with bn.frame():\n" in py and "    with bn.frame(...):\n" in py


def test_a_socket_named_by_a_keyword_takes_a_trailing_underscore():
    py = roundtrip("""geometry graph g(a: Float) -> Float {
  return unit_convert(from: a, in: a, from_: a, "Is Valid": a)
}
""")
    assert 'unit_convert(from_=a, in_=a, from__=a, **{"Is Valid": a})' in py


@pytest.mark.parametrize("code, message", [
    ('math, x = bn.use("lib/math.bn")\n', "a module from a file is one name"),
    ('math = bn.use(3)\n', "bn.use takes the module's file, a string"),
    ('m = bn.use("lib/math.bn", name="a b")\n', "bn.use takes the module's name as name="),
    ("from m import x; from m import y\n", "one use of 'm' per line"),
    ("@geometry\ndef g() -> Geometry:\n    return bn.look()\n", "bn.look on a return takes the value first"),
    ('@geometry(panels=[bn.panel("A", at=0), bn.panel("B")])\ndef g(a: Float(panel="A"), b: Float(panel="B")) -> Geometry:\n    return Points()\n',
     "at= on every panel of the list, or on none"),
    ('@geometry(panels=[bn.panel("A", at=5)])\ndef g(a: Float(panel="A")) -> Geometry:\n    return Points()\n',
     "at=5: no such free place among the 1 items"),
])
def test_the_forms_refuse_what_they_cannot_say(code, message):
    with pytest.raises(BnError, match=message):
        parse_pybn(code)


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


def comparison_pairs():
    """The (.bn, .pybn) pairs of docs/studies/pybn.md, in order."""
    import re
    text = (ROOT / "docs" / "studies" / "pybn.md").read_text(encoding="utf-8")
    return re.findall(r"```bn\n(.*?)```\n\n```python\n(.*?)```", text, re.S)


def test_the_comparison_shows_what_the_core_prints():
    pairs = comparison_pairs()
    assert len(pairs) >= 10
    for bn, py in pairs:
        assert bn_to_pybn(bn) == py
        assert pybn_to_bn(py) == bn
