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
