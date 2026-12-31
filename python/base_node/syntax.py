"""The two spellings of a Base Node text: `.bn`, and `.bny`, its Pythonic layout
(docs/proposals/bny.md). Both read to the same tree and print from it.

What the two write differently is said once, in a `Spelling` each: the lexer, the parser and the
printer read it there (rust/src/syntax.rs, the same)."""

from dataclasses import dataclass
from enum import Enum


class Syntax(Enum):
    """Which spelling a text is written in, by the extension of its files."""
    BN = "bn"  # braces, `|>`, `c ? a : b`, `//` comments
    BNY = "bny"  # indentation, `>>`, `a if c else b`, `#` comments

    @property
    def spelling(self):
        return SPELLINGS[self]


def syntax_of(filename):
    """The syntax a file is written in, by its extension: Syntax.BNY for a .bny, else Syntax.BN."""
    return Syntax.BNY if str(filename).endswith(".bny") else Syntax.BN


@dataclass(frozen=True)
class Spelling:
    """How a syntax writes what the two write differently."""
    comment: str  # what starts a comment, and so a directive of the head
    keywords: frozenset
    reserved: frozenset  # the words no name is written as, beside names.RESERVED
    refused: dict  # what the other syntax writes and this one refuses -> what to write in its place
    indent: str
    braces: bool  # a `}` ends a block, else the indentation: a block with no statement holds a `pass`
    opens: str  # what opens the block of a graph
    body_opens: str  # and that of a call with a body
    docstrings: bool  # a graph's description is a `"""` docstring, else a string
    booleans: tuple  # False, then True
    hex_color: str  # what comes before the digits of a color
    named_color: str  # and before the name of one
    pipe: str
    # The operator as strong as the pipe to who reads it: what binds looser takes parentheses before a
    # pipe. Python binds `>>` tighter than a comparison, `not`, `and` and `or`: .bny writes
    # `(a < b) >> f()`, so that none reads it the other way
    pipe_as: str
    ternary: tuple  # the two operators of a ternary, (kind, text) of the token of each
    value_first: bool  # the value comes first in a ternary, then the condition


SPELLINGS = {
    Syntax.BN: Spelling(
        comment="//",
        keywords=frozenset({"graph", "return", "true", "false", "and", "or", "xor", "not"}),
        reserved=frozenset(),
        refused={},
        indent="  ",
        braces=True,
        opens=" {",
        body_opens=" -> {",
        docstrings=False,
        booleans=("false", "true"),
        hex_color="#",
        named_color="#",
        pipe="|>",
        pipe_as="|>",
        ternary=(("?", "?"), (":", ":")),
        value_first=False,
    ),
    Syntax.BNY: Spelling(
        comment="#",
        keywords=frozenset({"graph", "return", "True", "False", "and", "or", "xor", "not", "if", "else", "pass"}),
        reserved=frozenset({"True", "False", "if", "else", "pass"}),
        refused={"true": "write True", "false": "write False", "|>": "write >> for the pipe",
                 "?": "write a if condition else b", "//": "write # for a comment"},
        indent="    ",
        braces=False,
        opens=":",
        body_opens=":",
        docstrings=True,
        booleans=("False", "True"),
        hex_color="0x",
        named_color="",
        pipe=">>",
        pipe_as="+",
        ternary=(("KEYWORD", "if"), ("KEYWORD", "else")),
        value_first=True,
    ),
}
