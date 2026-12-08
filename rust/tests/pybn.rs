//! `.pybn`: the syntax tree of `.bn` in Python's syntax, read and never run. The same checks as
//! python/tests/test_pybn.py, and the twins of `conformance/`, which the Python printer wrote.

use std::fs;
use std::path::{Path, PathBuf};

use base_node::{bn_to_pybn, format_source, parse, parse_pybn, pybn_to_bn, to_pybn, File};

/// A syntax tree without where its parts stand in the text
fn shape(file: &File) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                for k in ["line", "col", "end", "description_line"] {
                    m.remove(k);
                }
                m.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(file).unwrap();
    strip(&mut v);
    v
}

fn sources() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in ["../conformance", "../python/tests/fixtures"] {
        for e in fs::read_dir(dir).unwrap().flatten() {
            if e.path().extension().and_then(|s| s.to_str()) == Some("bn") {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_same_tree_both_ways() {
    for path in sources() {
        let name = path.to_str().unwrap();
        let src = fs::read_to_string(&path).unwrap();
        let tree = parse(&src, name).unwrap();
        let py = to_pybn(&tree).unwrap();
        let back = parse_pybn(&py, name).unwrap_or_else(|e| panic!("{name}: {e}\n{py}"));
        assert_eq!(shape(&back), shape(&tree), "{name}");
        // With its comments, and back to .bn
        let text = pybn_to_bn(&bn_to_pybn(&src, name).unwrap(), name).unwrap();
        assert_eq!(shape(&parse(&text, name).unwrap()), shape(&tree), "{name}");
    }
}

#[test]
fn the_twins_of_the_conformance_texts() {
    for path in sources()
        .into_iter()
        .filter(|p| p.starts_with("../conformance"))
    {
        let twin = Path::new(&path).with_extension("pybn");
        let name = path.to_str().unwrap();
        let src = fs::read_to_string(&path).unwrap();
        let expected =
            fs::read_to_string(&twin).unwrap_or_else(|_| panic!("{} has no .pybn twin", name));
        assert_eq!(bn_to_pybn(&src, name).unwrap(), expected, "{name}");
        assert_eq!(
            shape(&parse_pybn(&expected, name).unwrap()),
            shape(&parse(&src, name).unwrap()),
            "{name}"
        );
    }
}

fn roundtrip(bn: &str) -> String {
    let py = bn_to_pybn(bn, "<text>").unwrap();
    assert_eq!(
        pybn_to_bn(&py, "<text>").unwrap(),
        format_source(bn, "<text>").unwrap()
    );
    py
}

#[test]
fn a_graph_reads_as_a_function() {
    let py = roundtrip(
        r#"// Tiles
geometry graph "Tile Grid"(size: Float = 1.0 in 0.0.., count: Int = 4) -> Geometry {
  "A grid of tiles"
  grid = Grid(size_x: size, size_y: size, vertices_x: count) |> SetShadeSmooth()
  return grid
}
"#,
    );
    assert_eq!(
        py,
        r#"# Tiles
@geometry("Tile Grid")
def tile_grid(size: Float[0.0:] = 1.0, count: Int = 4) -> Geometry:
    """A grid of tiles"""
    grid = Grid(size_x=size, size_y=size, vertices_x=count) >> SetShadeSmooth()
    return grid
"#
    );
}

#[test]
fn python_keywords_take_a_trailing_underscore() {
    let py = roundtrip(
        "compositor graph from(in: Color, from_: Color) -> Color {\n  return in\n}\n\n\
         compositor graph twice(c: Color) -> Color {\n  bn = from(c, c)\n  return from(bn, bn)\n}\n",
    );
    assert!(
        py.contains("def from_(in_: Color, from__: Color) -> Color:"),
        "{py}"
    );
    assert!(py.contains("bn_ = from_(c, c)"), "{py}");
}

#[test]
fn panels_are_declared_on_the_decorator() {
    let tree = parse(
        r#"geometry graph g(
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
"#,
        "<text>",
    )
    .unwrap();
    let py = to_pybn(&tree).unwrap();
    assert!(
        py.contains("panels=[") && py.contains(r#"panel=("Size", "Random")"#),
        "{py}"
    );
    assert_eq!(shape(&parse_pybn(&py, "<text>").unwrap()), shape(&tree));
}

#[test]
fn a_template_called_with_its_types() {
    let tree = parse(
        "geometry graph g(geometry: Geometry) -> Vector {\n  return attribute_or<Vector>[POINT](\"rest\", Position())\n}\n",
        "<text>",
    )
    .unwrap();
    let py = to_pybn(&tree).unwrap();
    assert!(
        py.contains(r#"bn.typed(attribute_or, Vector)[POINT]("rest", Position())"#),
        "{py}"
    );
    assert_eq!(shape(&parse_pybn(&py, "<text>").unwrap()), shape(&tree));
}

#[test]
fn anything_else_is_refused() {
    for (code, message) in [
        (
            "for i in range(3):\n    pass\n",
            "a .pybn file holds imports, then graphs",
        ),
        (
            "import os\nos.system('x')\n",
            "a .pybn file holds imports, then graphs",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return (lambda: 1)()\n",
            "a call's name is a name",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    x = [Points() for _ in range(3)]\n    return x\n",
            "listcomp: not an expression",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    exec('1')\n",
            "expr: not a statement",
        ),
        (
            "@geometry\ndef g(*args) -> Geometry:\n    return Points()\n",
            "a graph's inputs are plain parameters",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    for x in y:\n        pass\n",
            "for: not a statement",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    x += 1\n",
            "augassign: not a statement",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return f\"{x}\"\n",
            "joinedstr: not an expression",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return a < b < c\n",
            "comparisons do not chain",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return a % b\n",
            "not operators of Base Node",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return 99999999999999999999\n",
            "number too large",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n  return 1\n x = 2\n",
            "not Python's syntax",
        ),
    ] {
        let err = parse_pybn(code, "<text>").expect_err(code).to_string();
        assert!(err.contains(message), "{code}: {err}");
    }
}

#[test]
fn nesting_has_the_limits_of_bn() {
    let deep = format!(
        "@geometry\ndef g() -> Float:\n    return {}1{}\n",
        "f(".repeat(40),
        ")".repeat(40)
    );
    assert!(parse_pybn(&deep, "<text>")
        .unwrap_err()
        .to_string()
        .contains("nested too deeply"));
    let tall = format!(
        "@geometry\ndef g() -> Float:\n    return 1{}\n",
        " + 1".repeat(300)
    );
    assert!(parse_pybn(&tall, "<text>")
        .unwrap_err()
        .to_string()
        .contains("nested too deeply"));
}

#[test]
fn which_syntax_a_text_is_in() {
    assert!(base_node::looks_like_pybn(
        "# head\n\n@geometry\ndef g() -> Geometry:\n    pass\n"
    ));
    assert!(base_node::looks_like_pybn("import curves\n"));
    assert!(!base_node::looks_like_pybn(
        "// head\nuse curves\ngeometry graph g() -> Geometry {\n}\n"
    ));
}

#[test]
fn its_tokens_cover_the_source() {
    use base_node::{tokenize_pybn, TokenKind};
    let src = "# head\n@geometry\ndef g(s: Float = 1.5) -> Geometry:\n    \"\"\"Doc\"\"\"\n    return Points(count=r'x') >> F()\n";
    let toks = tokenize_pybn(src, "<text>").unwrap();
    let rows: Vec<Vec<char>> = src.lines().map(|l| l.chars().collect()).collect();
    let text = |t: &base_node::Token| -> String {
        rows[t.line - 1][t.col - 1..t.col - 1 + t.width]
            .iter()
            .collect()
    };
    let seen: Vec<(TokenKind, String)> = toks
        .iter()
        .filter(|t| t.kind != TokenKind::Eof)
        .map(|t| (t.kind.clone(), text(t)))
        .collect();
    for want in [
        (TokenKind::Comment, "# head"),
        (TokenKind::Keyword, "def"),
        (TokenKind::Ident, "geometry"),
        (TokenKind::Number, "1.5"),
        (TokenKind::String, "\"\"\"Doc\"\"\""),
        (TokenKind::String, "r'x'"),
        (TokenKind::Punct(">>".into()), ">>"),
        (TokenKind::Punct("->".into()), "->"),
    ] {
        assert!(
            seen.iter().any(|(k, t)| *k == want.0 && t == want.1),
            "{want:?} in {seen:?}"
        );
    }
    assert_eq!(toks.last().unwrap().kind, TokenKind::Eof);
}

#[test]
fn a_use_from_a_file_binds_its_name() {
    let py = roundtrip(
        "use math from \"lib/math.bn\"\nuse noise as nz from \"lib/noise.bn\"\nuse waves as w (swell) from \"lib/waves.bn\"\n\n\
         geometry graph g() -> Float {\n  return math::bump(nz::fbm(swell()))\n}\n",
    );
    assert!(py.contains(r#"math = bn.use("lib/math.bn")"#), "{py}");
    assert!(
        py.contains(r#"nz = bn.use("lib/noise.bn", name="noise")"#),
        "{py}"
    );
    assert!(
        py.contains(r#"w = bn.use("lib/waves.bn", name="waves"); from waves import swell"#),
        "{py}"
    );
}

#[test]
fn an_alias_and_names_are_one_line() {
    let py = roundtrip(
        "use curves2d as c2 (relief)\n\ngeometry graph g(c: Geometry) -> Geometry {\n  return c2::smooth(relief(c))\n}\n",
    );
    assert!(
        py.contains("import curves2d as c2; from curves2d import relief"),
        "{py}"
    );
    // Either order, on one line
    let tree = parse_pybn(
        "from curves2d import relief; import curves2d as c2\n",
        "<text>",
    )
    .unwrap();
    let uses: Vec<_> = tree
        .uses
        .iter()
        .map(|u| (u.name.as_str(), u.alias.as_deref(), u.names.clone()))
        .collect();
    assert_eq!(
        uses,
        [("curves2d", Some("c2"), Some(vec!["relief".to_string()]))]
    );
}

#[test]
fn a_look_on_a_return_wraps_the_value() {
    let py = roundtrip(
        "geometry graph g() -> Geometry {\n  return Grid() @ \"Tile\" #e07030 hide\n}\n\n\
         geometry graph h() -> (mesh: Geometry) {\n  return (mesh: Grid()) @ \"Result\"\n}\n",
    );
    assert!(
        py.contains(r##"return bn.look(Grid(), "Tile", "#e07030", hide=True)"##),
        "{py}"
    );
    assert!(
        py.contains(r#"return bn.look({"mesh": Grid()}, "Result")"#),
        "{py}"
    );
}

#[test]
fn a_graph_of_a_module_by_a_name_that_is_no_python_name() {
    let py = roundtrip(
        "use curves2d as c2\n\ngeometry graph g(c: Geometry) -> Geometry {\n  return c2::\"parallel contour 2d\"(c) |> c2::from()\n}\n",
    );
    assert!(
        py.contains(r#"getattr(c2, "parallel contour 2d")(c) >> c2.from_()"#),
        "{py}"
    );
}

#[test]
fn a_panel_takes_its_rank_only_when_its_inputs_do_not_give_it() {
    let py = roundtrip(
        "geometry graph g(\n  \"Empty\" {},\n  a: Float,\n  \"Size\" {\n    width: Float = 1.0\n  }\n) -> Geometry {\n  return Points(radius: a * width)\n}\n",
    );
    assert!(
        py.contains(r#"panels=[bn.panel("Empty", at=0), bn.panel("Size", at=2)]"#),
        "{py}"
    );
    let plain = parse(
        "geometry graph g(a: Float, \"Size\" { width: Float }) -> Geometry {\n  return Points(radius: a * width)\n}\n",
        "<text>",
    )
    .unwrap();
    assert!(!to_pybn(&plain).unwrap().contains("at="));
}

#[test]
fn the_forms_refuse_what_they_cannot_say() {
    for (code, message) in [
        (
            "math, x = bn.use(\"lib/math.bn\")\n",
            "a module from a file is one name",
        ),
        (
            "math = bn.use(3)\n",
            "bn.use takes the module's file, a string",
        ),
        (
            "m = bn.use(\"lib/math.bn\", name=\"a b\")\n",
            "bn.use takes the module's name as name=",
        ),
        (
            "from m import x; from m import y\n",
            "one use of 'm' per line",
        ),
        (
            "@geometry\ndef g() -> Geometry:\n    return bn.look()\n",
            "bn.look on a return takes the value first",
        ),
        (
            "@geometry(panels=[bn.panel(\"A\", at=0), bn.panel(\"B\")])\ndef g(a: Float(panel=\"A\"), b: Float(panel=\"B\")) -> Geometry:\n    return Points()\n",
            "at= on every panel of the list, or on none",
        ),
        (
            "@geometry(panels=[bn.panel(\"A\", at=5)])\ndef g(a: Float(panel=\"A\")) -> Geometry:\n    return Points()\n",
            "at=5: no such free place among the 1 items",
        ),
    ] {
        let err = parse_pybn(code, "<text>").expect_err(code).to_string();
        assert!(err.contains(message), "{code}: {err}");
    }
}

#[test]
fn a_long_decorator_breaks_one_argument_per_line() {
    let py = roundtrip(
        r#"geometry(is_modifier: true) graph "Scatter Stones"(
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
"#,
    );
    assert!(
        py.starts_with(
            r#"@geometry(
    "Scatter Stones",
    is_modifier=True,
    panels=[
        bn.panel("Distribution", description="Where the stones fall, and how many"),
        bn.panel(("Distribution", "Randomness"), default_closed=True),
    ],
)
def scatter_stones("#
        ),
        "{py}"
    );
}

#[test]
fn a_long_condition_breaks_in_parentheses() {
    let py = roundtrip(
        "geometry graph g(valid: Bool, u: Vector, v: Vector, a: Float) -> Vector {\n  return valid ? normalize(u × v) * smooth_min(a, 0.5, 0.1) : normalize(u - v) * smooth_max(a, 0.5, 0.1)\n}\n",
    );
    assert!(
        py.contains(
            "    return (\n        normalize(u.cross(v)) * smooth_min(a, 0.5, 0.1)\n        if valid\n        else normalize(u - v) * smooth_max(a, 0.5, 0.1)\n    )\n"
        ),
        "{py}"
    );
}

#[test]
fn a_frame_continued_without_a_title() {
    let py = roundtrip(
        "geometry graph g() -> Geometry {\n  {\n    p = Position()\n  }\n  .. {\n    q = p * 2.0\n  }\n  return Points(position: q)\n}\n",
    );
    assert!(
        py.contains("    with bn.frame():\n") && py.contains("    with bn.frame(...):\n"),
        "{py}"
    );
}

#[test]
fn a_socket_named_by_a_keyword_takes_a_trailing_underscore() {
    let py = roundtrip(
        "geometry graph g(a: Float) -> Float {\n  return unit_convert(from: a, in: a, from_: a, \"Is Valid\": a)\n}\n",
    );
    assert!(
        py.contains(r#"unit_convert(from_=a, in_=a, from__=a, **{"Is Valid": a})"#),
        "{py}"
    );
}

/// The (.bn, .pybn) pairs of docs/pybn-compared.md, as the core prints them both ways
#[test]
fn the_comparison_shows_what_the_core_prints() {
    let text = fs::read_to_string("../docs/pybn-compared.md").unwrap();
    let mut pairs = 0;
    for chunk in text.split("```bn\n").skip(1) {
        let (bn, rest) = chunk.split_once("```\n\n```python\n").unwrap();
        let (py, _) = rest.split_once("```").unwrap();
        assert_eq!(bn_to_pybn(bn, "<doc>").unwrap(), py);
        assert_eq!(pybn_to_bn(py, "<doc>").unwrap(), bn);
        pairs += 1;
    }
    assert!(pairs >= 10);
}
