"""The blocks of a .bny text: its tokens made into those of the .bn text it spells.

A .bny text is .bn with Python's layout (docs/proposals/bny.md): a line ending with `:` opens a
block, its body is the lines indented further, and it ends where a line comes back. Inside
brackets, lines and indentation mean nothing; outside them, a line indented further than the
statement it follows, when that statement opened no block, goes on with it. This module reads
that layout into the braces, arrows and colors of a .bn text, each token at its place in the
.bny text: the parser reads the result as it reads a .bn, and its errors point into the .bny.
"""

from .ast import LOOK_FLAGS
from .colors import rgb
from .errors import SYNTAX, BnError, Diagnostic
from .lexer import Token
OPEN = ("(", "[", "{")
CLOSE = (")", "]", "}")
# What a line that goes on with the statement above starts with: a pipe, an operator, the branches of
# a ternary, a look. Any other line indented further is an error, as in Python
CONTINUES = {"|>", "+", "-", "*", "/", "⋅", "·", "×", "<", "<=", ">", ">=", "==", "!=", "@"}
CONTINUING_WORDS = {"and", "or", "xor", "if", "else", "dot", "cross"}
DOCSTRING_PLACE = 'a docstring """…""" is the first line of a graph\'s body, and only that'


def blocks(tokens, filename="<text>"):
    """The .bn tokens of a .bny text, from its `lexer.lex(…, syntax=Syntax.BNY)` tokens."""
    return Blocks(tokens, filename).run()


class Blocks:
    def __init__(self, tokens, filename):
        self.tokens = tokens
        self.filename = filename
        self.comments = [t for t in tokens if t.kind == "COMMENT"]
        self.out = []
        # The blocks open: the indent of their body, what opened them, how many statements they hold
        self.stack = [{"indent": 0, "kind": "file", "count": 0, "pass": None}]
        self.last_line = 0

    def fail(self, message, tok):
        raise BnError([Diagnostic(self.filename, tok.line, tok.col, message, code=SYNTAX)])

    def statements(self):
        """(indent, tokens) of each statement: its lines, continued ones and bracketed ones too."""
        out, current, indent = [], None, 0
        depth, line_start = 0, True
        for t in self.tokens:
            if t.kind in ("COMMENT", "EOF"):
                continue
            if t.kind == "NEWLINE":
                line_start = line_start or depth == 0
                continue
            if line_start:
                line_start = False
                if current is None or opens(current) or t.col - 1 <= indent or not continues(t):
                    if current is not None:
                        out.append((indent, current))
                    current, indent = [], t.col - 1
            current.append(t)
            if t.kind in OPEN:
                depth += 1
            elif t.kind in CLOSE:
                depth = max(0, depth - 1)
        if current:
            out.append((indent, current))
        return out

    def run(self):
        pending = None
        for indent, toks in self.statements():
            first = toks[0]
            if pending is not None:
                if indent <= self.stack[-1]["indent"]:
                    self.fail("expected an indented block after ':'", first)
                self.stack.append({"indent": indent, "kind": pending, "count": 0, "pass": None})
                pending = None
            else:
                if indent > self.stack[-1]["indent"]:
                    self.fail("unexpected indent", first)
                while indent < self.stack[-1]["indent"]:
                    self.close(first.line)
                if indent != self.stack[-1]["indent"]:
                    self.fail("unindent does not match any outer level", first)
            pending = self.statement(toks)
        eof = self.tokens[-1]
        if pending is not None:
            self.fail("expected an indented block after ':'", eof)
        while len(self.stack) > 1:
            self.close(eof.line)
        self.out.append(eof)
        return self.out

    def close(self, next_line):
        """Ends the innermost block with a `}` after its last line, its comments indented within it
        included: those of the block stay in it, those before the next line at its level do not."""
        self.stack.pop()
        outer = self.stack[-1]["indent"]
        last = self.last_line
        for c in self.comments:
            if last < c.line < next_line and c.col - 1 > outer:
                last = c.line
        # Width 0: no brace is written there (parser.describe)
        self.out.append(Token("}", "}", last + 1, 1))

    def statement(self, toks):
        """Writes one statement's .bn tokens; what kind of block it opens, or None."""
        if self.lone_pass(toks):
            return None
        block = self.stack[-1]
        block["count"] += 1
        self.last_line = max(self.last_line, toks[-1].line)

        empty = len(toks) >= 2 and toks[-2].kind == ":" and is_pass(toks[-1])
        if empty:
            toks = toks[:-1]
        opener = toks[-1].kind == ":"
        if not opener and empty:
            self.fail("pass is the body of an empty block", toks[-1])
        body = toks[:-1] if opener else toks
        if block["kind"] == "file":
            kind = "graph"
        elif opener and body[0].kind == "STRING":
            kind = "frame"
            body = self.frame_head(body)
        else:
            kind = "body"
        body = self.description(body, opener, block["kind"] == "graph" and block["count"] == 1)
        if opener and kind == "body" and len(body) > 2 and body[1].kind == "=" and \
                not (body[2].kind == "KEYWORD" and body[2].text == "graph"):
            # `r = repeat(n, v: 0.0):` is `r = repeat(n, v: 0.0) -> {`
            colon = toks[-1]
            body = body + [Token("->", "->", colon.line, colon.col, 1)]
        self.out.extend(spell(t) for t in self.look(body))
        if opener:
            colon = toks[-1]
            self.out.append(Token("{", "{", colon.line, colon.col, 1))
            if empty:
                self.out.append(Token("}", "}", colon.line, colon.col))
                return None
            return kind
        return None

    def lone_pass(self, toks):
        """Whether `toks` is a `pass` alone, then kept as its block's body: an error where a `pass`
        does not stand alone in its block."""
        block = self.stack[-1]
        if block["pass"] is not None or (is_pass(toks[0]) and block["count"]):
            self.fail("pass stands alone in its block, for a block with no statement", block["pass"] or toks[0])
        if not (len(toks) == 1 and is_pass(toks[0])):
            return False
        if block["kind"] == "file":
            self.fail("pass is the body of an empty block", toks[0])
        block["pass"] = toks[0]
        return True

    def description(self, body, opener, first):
        """A statement's tokens, a docstring as the string of a graph's description: only the
        `first` line of a graph's body, alone, holds one, and a string there is written as a
        docstring."""
        d = next((t for t in body if t.kind == "DOCSTRING"), None)
        if d is not None:
            if len(body) > 1 or opener or not first:
                self.fail(DOCSTRING_PLACE, d)
            return [Token("STRING", d.text, d.line, d.col, d.width)]
        if len(body) == 1 and body[0].kind == "STRING" and not opener and first:
            self.fail('a graph\'s description is written """…"""', body[0])
        return body

    def frame_head(self, body):
        """`"Title" teal`, `"Title" 0xe73`, `"Title" ..` or `""` before a frame's `:`: its color a
        COLOR, as .bn writes it, and an empty title none, a frame with no title."""
        title, rest = body[0], body[1:]
        if len(rest) == 1 and rest[0].kind == "IDENT":
            rest = [Token("COLOR", "#" + rest[0].text, rest[0].line, rest[0].col, rest[0].width)]
        return ([title] if title.text else []) + rest

    def look(self, body):
        """`@ "Label" teal hide`: the word after the label, when no flag, is the look's color; so is
        a CSS name right after `@`, `@ teal`. Any other word right after `@` names an annotation,
        `@look hide`, `@frame title: "A", color: teal`: its entries are read as written."""
        depth = 0
        for i, t in enumerate(body):
            if t.kind in OPEN:
                depth += 1
            elif t.kind in CLOSE:
                depth -= 1
            elif t.kind == "@" and depth == 0:
                j = i + 1
                if j < len(body) and body[j].kind == "STRING":
                    j += 1
                elif not (j < len(body) and body[j].kind == "IDENT" and rgb(body[j].text) is not None):
                    continue
                if j < len(body) and body[j].kind == "IDENT" and body[j].text not in LOOK_FLAGS:
                    c = body[j]
                    body = body[:j] + [Token("COLOR", "#" + c.text, c.line, c.col, c.width)] + body[j + 1:]
        return body


def opens(toks):
    """Whether a statement's tokens end with the `:` of a block, or with `: pass`."""
    return not is_pass(toks[-1]) and toks[-1].kind == ":"


def is_pass(t):
    return t.kind == "KEYWORD" and t.text == "pass"


def continues(t):
    """Whether a line starting with `t` goes on with the statement above it."""
    return t.kind in CONTINUES or t.kind in ("KEYWORD", "IDENT") and t.text in CONTINUING_WORDS


def spell(t):
    """A .bny token as .bn writes it: `True` is `true`."""
    if t.kind == "KEYWORD" and t.text in ("True", "False"):
        return Token("KEYWORD", t.text.lower(), t.line, t.col, t.width)
    return t
