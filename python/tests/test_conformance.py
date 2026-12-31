"""Multi-implementation conformance tests (conformance/manifest.json)."""

import json
from pathlib import Path

import pytest

from base_node import BnError, Syntax, format_source, header, parse
from base_node_cli.cli import main as cli_main

MANIFEST_PATH = Path(__file__).resolve().parents[2] / "conformance" / "manifest.json"
CONFORMANCE_DIR = MANIFEST_PATH.parent


def load_manifest():
    assert MANIFEST_PATH.exists(), f"Manifest not found: {MANIFEST_PATH}"
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def test_conformance_manifest_matches_bn_files():
    """Verify that every .bn file in the corpus matches the manifest."""
    manifest = load_manifest()
    assert manifest["version"] == "1.0"
    assert len(manifest["files"]) >= 3

    for entry in manifest["files"]:
        bn_path = CONFORMANCE_DIR / entry["file"]
        assert bn_path.exists(), f"Missing conformance file: {bn_path}"
        text = bn_path.read_text(encoding="utf-8")

        # 1. Parsing
        ast = parse(text, entry["file"])
        assert [t.name for t in ast.types] == entry.get("types", [])
        assert len(ast.graphs) == entry["graphs_count"], (
            f"{entry['file']}: expected {entry['graphs_count']} graphs, got {len(ast.graphs)}"
        )

        # 2. Check graphs, inputs, and outputs
        for expected_g, g in zip(entry["graphs"], ast.graphs):
            assert g.name == expected_g["name"]
            assert g.kind == expected_g["kind"]
            actual_inputs = [{"name": p.name, "type": p.type} for p in g.params]
            assert actual_inputs == expected_g["inputs"], (
                f"{entry['file']} graph {g.name}: non-conforming inputs"
            )
            actual_outputs = [{"name": r.name, "type": r.type} for r in g.outputs]
            assert actual_outputs == expected_g["outputs"], (
                f"{entry['file']} graph {g.name}: non-conforming outputs"
            )

        # 3. Check canonical formatting
        formatted = format_source(text)
        is_formatted = (text == formatted)
        assert is_formatted == entry["canonically_formatted"], (
            f"{entry['file']}: canonical_formatted mismatch (expected {entry['canonically_formatted']}, got {is_formatted})"
        )

        # 4. Format idempotency
        re_formatted = format_source(formatted)
        assert re_formatted == formatted, f"{entry['file']}: canonical formatting is not idempotent"


def test_conformance_manifest_lists_every_bn_file():
    """A text added to conformance/ without an entry would be checked by nothing that reads the manifest."""
    listed = sorted(entry["file"] for entry in load_manifest()["files"])
    assert listed == sorted(p.name for p in CONFORMANCE_DIR.glob("*.bn"))


def test_cli_on_conformance_corpus():
    """Verify CLI behavior on the conformance corpus."""
    manifest = load_manifest()

    for entry in manifest["files"]:
        bn_path = str(CONFORMANCE_DIR / entry["file"])

        # parse
        ret_parse = cli_main(["parse", bn_path])
        assert ret_parse == 0

        # fmt --check
        ret_fmt = cli_main(["fmt", "--check", bn_path])
        expected_ret = 0 if entry["canonically_formatted"] else 1
        assert ret_fmt == expected_ret


CHEVRON_CASES = json.loads((CONFORMANCE_DIR / "chevron-cases.json").read_text(encoding="utf-8"))["cases"]


BRACKET_CASES = json.loads((CONFORMANCE_DIR / "bracket-cases.json").read_text(encoding="utf-8"))["cases"]


GAME_CASES = json.loads((CONFORMANCE_DIR / "game-cases.json").read_text(encoding="utf-8"))["cases"]


EXACT_CASES = json.loads((CONFORMANCE_DIR / "exact-cases.json").read_text(encoding="utf-8"))["cases"]


@pytest.mark.parametrize("case", CHEVRON_CASES, ids=lambda c: c["name"])
def test_chevrons_read_as_rust_reads_them(case):
    """`name < … > (`: a call with types, or comparisons where name holds a value (rust/tests/conformance.rs)."""
    read_as_written(case)


@pytest.mark.parametrize("case", BRACKET_CASES, ids=lambda c: c["name"])
def test_settings_in_brackets_read_as_rust_reads_them(case):
    """`Name[SETTING, key: value](inputs)`: a call's settings, read and laid out as rust/tests/conformance.rs does."""
    read_as_written(case)


@pytest.mark.parametrize("case", EXACT_CASES, ids=lambda c: c["name"])
def test_exact_values_read_as_rust_reads_them(case):
    """Strings with escapes, inf and nan, sets of enum values: read and printed back as rust/tests/conformance.rs does."""
    read_as_written(case)


@pytest.mark.parametrize("case", GAME_CASES, ids=lambda c: c["name"])
def test_records_enums_with_match_read_as_rust_reads_them(case):
    """`record`, `enum`, `with` and `match`: read and laid out as rust/tests/conformance.rs does, and
    their .bny goes there and back."""
    read_as_written(case)
    if "formatted" in case:
        bny = format_source(case["formatted"], to=Syntax.BNY)
        assert format_source(bny, syntax=Syntax.BNY, to=Syntax.BN) == case["formatted"]


ANNOTATION_CASES = json.loads((CONFORMANCE_DIR / "annotation-cases.json").read_text(encoding="utf-8"))["cases"]


@pytest.mark.parametrize("case", ANNOTATION_CASES, ids=lambda c: c["name"])
def test_annotations_read_as_rust_reads_them(case):
    """`@look`, `@frame` and a host's annotations: read and printed as rust/tests/conformance.rs
    does, and their .bny goes there and back."""
    if case.get("syntax") == "bny":
        assert format_source(case["text"], syntax=Syntax.BNY, to=Syntax.BN) == case["formatted"]
        return
    read_as_written(case)
    if "formatted" in case and case.get("bny", True):
        bny = format_source(case["formatted"], to=Syntax.BNY)
        assert format_source(bny, syntax=Syntax.BNY, to=Syntax.BN) == case["formatted"]


MESSAGE_CASES = json.loads((CONFORMANCE_DIR / "message-cases.json").read_text(encoding="utf-8"))["cases"]


CODE_CASES = json.loads((CONFORMANCE_DIR / "code-cases.json").read_text(encoding="utf-8"))["cases"]


@pytest.mark.parametrize("case", CODE_CASES, ids=lambda c: c["name"])
def test_errors_have_the_codes_rust_gives_them(case):
    """Each error with its code, as rust/tests/conformance.rs reads it."""
    read = {"parse": parse, "header": header}[case["read"]]
    with pytest.raises(BnError) as err:
        read(case["text"], "case", syntax=Syntax(case["syntax"]))
    assert [f"{d.line}:{d.col} {d.code}" for d in err.value.diagnostics] == case["errors"]


def read_as_written(case):
    """A case of conformance/: it prints back as `formatted`, or is refused at `error` with `message` and `code`."""
    if "error" in case:
        with pytest.raises(BnError) as err:
            parse(case["text"], "case.bn")
        d = err.value.diagnostics[0]
        assert f"{d.line}:{d.col}" == case["error"]
        assert d.message == case.get("message", d.message)
        assert d.code == case.get("code", "syntax")
    else:
        assert format_source(case["text"]) == case["formatted"]


@pytest.mark.parametrize("case", MESSAGE_CASES, ids=lambda c: c["name"])
def test_errors_are_worded_as_rust_words_them(case):
    read_as_written(case)
