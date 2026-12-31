//! `record`, `enum`, `with` and `match` in the syntax tree (spec/reference.md, 3.5 and 5.2), as
//! python/tests/test_types.py reads them. How they read and print is in
//! conformance/game-cases.json, read by both.

use base_node::ast::{AssignValue, Declaration, Expr, Stmt, TypeDecl};
use base_node::{parse, ReadOptions};

const GRAPH: &str = "logic graph g(p: Player, m: Mode, c: Command) -> Float {\n";

/// The value of the first statement of a graph's body.
fn value(text: &str) -> Expr {
    let file = parse(
        &format!("{GRAPH}{text}\n}}\n"),
        "g.bn",
        ReadOptions::default(),
    )
    .unwrap();
    match &file.graphs[0].body[0] {
        Stmt::Assign(a) => match &a.value {
            AssignValue::Expr(e) => e.clone(),
            _ => panic!("a body"),
        },
        Stmt::Return(r) => match &r.value {
            base_node::ast::ReturnValue::Expr(e) => e.clone(),
            _ => panic!("fields"),
        },
        Stmt::Frame(_) => panic!("a frame"),
    }
}

#[test]
fn types_are_kept_apart_from_graphs_in_source_order() {
    let f = parse(
        "enum Mode(Idle, Walk)\nlogic graph g() -> Float {\n  return 1.0\n}\n\
         record Player(lives: Int = 3, mode: Mode = Mode.Idle)\n",
        "g.bn",
        ReadOptions::default(),
    )
    .unwrap();
    let kinds: Vec<&str> = f
        .declarations()
        .iter()
        .map(|d| match d {
            Declaration::Graph(_) => "graph",
            Declaration::Type(TypeDecl::Record(_)) => "record",
            Declaration::Type(TypeDecl::Enum(_)) => "enum",
        })
        .collect();
    assert_eq!(kinds, ["enum", "graph", "record"]);
    let TypeDecl::Record(r) = &f.types[1] else {
        panic!("a record")
    };
    let fields: Vec<(&str, &str)> = r
        .fields
        .iter()
        .map(|p| (p.name.as_str(), p.type_name.as_str()))
        .collect();
    assert_eq!(fields, [("lives", "Int"), ("mode", "Mode")]);
    assert!(matches!(r.fields[1].default, Some(Expr::Member(_))));
}

#[test]
fn an_enum_case_has_fields_or_none() {
    let f = parse(
        "enum Command(Spawn(at: Vector), Quit)\n",
        "g.bn",
        ReadOptions::default(),
    )
    .unwrap();
    let TypeDecl::Enum(e) = &f.types[0] else {
        panic!("an enum")
    };
    assert_eq!(e.cases[0].name, "Spawn");
    assert_eq!(e.cases[0].fields.as_ref().unwrap()[0].name, "at");
    assert!(e.cases[1].fields.is_none());
}

#[test]
fn with_chains_with_pipes_left_to_right() {
    let Expr::With(w) = value("  q = p with (lives: 2) |> f() with (lives: 3)") else {
        panic!("a with")
    };
    assert_eq!(w.fields[0].name.as_deref(), Some("lives"));
    let Expr::Pipe(p) = w.target.as_ref() else {
        panic!("a pipe")
    };
    assert!(matches!(p.left.as_ref(), Expr::With(_)));
}

#[test]
fn a_case_binds_its_fields_for_its_value() {
    let Expr::Match(m) = value("  x = match c { Spawn(object, at): at < f(1), _: false }") else {
        panic!("a match")
    };
    assert!(matches!(m.subject.as_ref(), Expr::Ref(r) if r.name == "c"));
    assert_eq!(m.cases[0].name, "Spawn");
    assert_eq!(
        m.cases[0].bindings.as_deref(),
        Some(&["object".to_string(), "at".to_string()][..])
    );
    assert_eq!(m.cases[1].name, "_");
    assert!(m.cases[1].bindings.is_none());
    // `at` holds a value there: `<` compares, it opens no template's types
    assert!(matches!(&m.cases[0].value, Expr::BinOp(b) if b.op == "<"));
}

#[test]
fn match_and_with_stay_names_elsewhere() {
    assert!(matches!(value("  x = match(match)\n  {}"), Expr::Call(c) if c.name == "match"));
    assert!(matches!(value("  return with"), Expr::Ref(_)));
}
