"""`record`, `enum`, `with` and `match` in the syntax tree (spec/reference.md, 3.5 and 5.2).

How they read and print is in conformance/game-cases.json, read by Rust too."""

from base_node import ast, parse

GRAPH = "logic graph g(p: Player, m: Mode, c: Command) -> Float {\n%s\n}\n"


def value(text):
    """The value of the first statement of a graph's body."""
    return parse(GRAPH % text).graphs[0].body[0].value


def test_types_are_kept_apart_from_graphs_in_source_order():
    f = parse("enum Mode(Idle, Walk)\nlogic graph g() -> Float {\n  return 1.0\n}\n"
              "record Player(lives: Int = 3, mode: Mode = Mode.Idle)\n")
    assert [type(d).__name__ for d in f.declarations()] == ["EnumType", "Graph", "RecordType"]
    record = f.types[1]
    assert [(p.name, p.type) for p in record.fields] == [("lives", "Int"), ("mode", "Mode")]
    assert isinstance(record.fields[1].default, ast.Member)


def test_an_enum_case_has_fields_or_none():
    e = parse("enum Command(Spawn(at: Vector), Quit)\n").types[0]
    assert [(c.name, c.fields and [p.name for p in c.fields]) for c in e.cases] == [("Spawn", ["at"]), ("Quit", None)]


def test_with_chains_with_pipes_left_to_right():
    v = value("  q = p with (lives: 2) |> f() with (lives: 3)")
    assert isinstance(v, ast.With) and [a.name for a in v.fields] == ["lives"]
    assert isinstance(v.target, ast.Pipe) and isinstance(v.target.left, ast.With)


def test_a_case_binds_its_fields_for_its_value():
    v = value("  x = match c { Spawn(object, at): at < f(1), _: false }")
    assert isinstance(v, ast.Match) and v.subject.name == "c"
    spawn, other = v.cases
    assert (spawn.name, spawn.bindings, other.name, other.bindings) == ("Spawn", ["object", "at"], "_", None)
    # `at` holds a value there: `<` compares, it opens no template's types
    assert isinstance(spawn.value, ast.BinOp) and spawn.value.op == "<"


def test_match_and_with_stay_names_elsewhere():
    v = value("  x = match(match)\n  {}")
    assert isinstance(v, ast.Call) and v.name == "match"
    assert isinstance(parse(GRAPH % "  return with").graphs[0].body[0].value, ast.Ref)
