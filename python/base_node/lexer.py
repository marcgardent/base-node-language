from dataclasses import dataclass

from .errors import BnError, Diagnostic
from .names import ASCII_CONTINUE, goes_on_name, starts_name

KEYWORDS = {"graph", "return", "true", "false", "and", "or", "xor", "not"}
# The keywords of a .bny text: Python's booleans, its conditional, its empty block
BNY_KEYWORDS = {"graph", "return", "True", "False", "and", "or", "xor", "not", "if", "else", "pass"}
# What a .bny text refuses, and what it writes in its place
BNY_REFUSED = {"true": "write True", "false": "write False", "|>": "write >> for the pipe",
               "?": "write a if condition else b", "//": "write # for a comment"}
BNY_ONLY_REFUSED = ("//", "|>", "?")  # the signs of BNY_REFUSED, in the order they are tried
# The numbers written as words: floats no digits write
WORD_NUMBERS = {"inf", "nan"}
# What follows a `\` in a string, and the character it stands for; `\u{…}` is any other
ESCAPES = {'"': '"', "\\": "\\", "n": "\n", "t": "\t", "r": "\r"}
ESCAPES_TOLD = "a string's escapes are \\\", \\\\, \\n, \\t, \\r and \\u{…}, a character's code in 1 to 6 hex digits"

# Longest first, so "->" wins over "-", "==" over "=" and ".." over "."
PUNCT = ("::", "|>", "|", "->", "<=", ">=", "==", "!=", "<", ">", "(", ")", "[", "]", "{", "}", ",", ":", "..", ".", "=", "+", "-", "*", "/",
         "⋅", "·", "×", "@", "?")
STARTING = {c: tuple(p for p in PUNCT if p[0] == c) for c in {p[0] for p in PUNCT}}  # in PUNCT's order


@dataclass(frozen=True)
class Token:
    kind: str  # IDENT, NUMBER, STRING, KEYWORD, COLOR, COMMENT, a PUNCT string, or EOF
    text: str  # of a string, its value: the escapes read
    line: int
    col: int
    width: int = 0  # the characters of the source it takes: a string's quotes and escapes too


def tokenize(source, filename="<text>", strict=True, syntax="bn"):
    """Tokens of the source. Not strict, for the editor: half-typed text never
    fails, comments are kept as tokens, an unclosed string runs to the line's end and an
    unknown escape stays in its value as written.

    `syntax="bny"` reads a .bny text: `#` comments, `0x` colors, `\"\"\"` docstrings (a STRING), `>>`
    and its keywords. Its tokens are as written: `bny.blocks` makes those of the .bn text out of
    them."""
    return [Token("STRING", t.text, t.line, t.col, t.width) if t.kind == "DOCSTRING" else t
            for t in lex(source, filename, strict, syntax) if t.kind != "NEWLINE" and not (strict and t.kind == "COMMENT")]


def lex(source, filename="<text>", strict=True, syntax="bn"):
    """`tokenize`'s tokens; a .bny text's also hold a NEWLINE at the end of each line, its comments
    even when strict, and its docstrings as DOCSTRING: what its blocks are read from."""
    return Lexer(source, filename, strict, syntax == "bny").run()


class Lexer:
    """One pass over a source: `run` reads the token at the cursor until the end."""

    def __init__(self, source, filename, strict, bny):
        self.source = source
        self.filename = filename
        self.strict = strict
        self.bny = bny
        self.keywords = BNY_KEYWORDS if bny else KEYWORDS
        self.tokens = []
        self.i, self.line, self.col = 0, 1, 1
        self.n = len(source)

    def fail(self, message, line=None, col=None):
        raise BnError([Diagnostic(self.filename, self.line if line is None else line,
                                  self.col if col is None else col, message)])

    def at(self, prefixes):
        return self.source.startswith(prefixes, self.i)

    def emit(self, kind, text, start):
        """Adds the token read from `start` to the cursor, and moves the column past it."""
        self.tokens.append(Token(kind, text, self.line, self.col, self.i - start))
        self.col += self.i - start

    def run(self):
        while self.i < self.n:
            self.step(self.source[self.i])
        self.tokens.append(Token("EOF", "", self.line, self.col))
        return self.tokens

    def step(self, c):
        if c == "\n":
            self.newline()
        elif c in " \t\r":
            self.blank(c)
        elif self.bny and c == "#":
            self.comment()
        elif self.bny and self.at(BNY_ONLY_REFUSED) and self.strict:
            word = next(w for w in BNY_ONLY_REFUSED if self.at(w))
            self.fail(f"'{word}' is not .bny: {BNY_REFUSED[word]}")
        elif self.bny and self.at('"""'):
            self.docstring()
        elif self.bny and self.at(("0x", "0X")):
            self.hex_color()
        elif self.bny and self.at(">>"):
            self.tokens.append(Token("|>", ">>", self.line, self.col, 2))
            self.i, self.col = self.i + 2, self.col + 2
        elif self.at("//"):
            self.comment(keep=not self.strict)
        elif starts_name(c):
            self.word()
        elif c in DIGITS:
            self.number()
        elif c == "#" and not self.bny:
            self.frame_color()
        elif c == '"':
            self.string()
        else:
            self.punctuation(c)

    def newline(self):
        if self.bny:
            self.tokens.append(Token("NEWLINE", "", self.line, self.col))
        self.i, self.line, self.col = self.i + 1, self.line + 1, 1

    def blank(self, c):
        if c == "\t" and self.bny and self.strict and not self.source[self.i - self.col + 1:self.i].strip():
            self.fail("indent with spaces: a tab is no indentation in .bny")
        self.i, self.col = self.i + 1, self.col + 1

    def comment(self, keep=True):
        start = self.i
        while self.i < self.n and self.source[self.i] != "\n":
            self.i += 1
        if keep:
            self.emit("COMMENT", self.source[start:self.i], start)

    def docstring(self):
        source = self.source
        start, start_line, start_col = self.i, self.line, self.col
        self.i += 3
        value = []
        while self.i < self.n and not self.at('"""'):
            if source[self.i] == "\\" and self.i + 1 < self.n and source[self.i + 1] != "\n":
                end = self.i
                value.append(self.escaped(lambda: (self.line, self.col)))
                self.col += self.i - end
                continue
            if source[self.i] == "\n":
                self.line, self.col = self.line + 1, 0
            value.append(source[self.i])
            self.i, self.col = self.i + 1, self.col + 1
        if self.i < self.n:
            self.i, self.col = self.i + 3, self.col + 3
        elif self.strict:
            self.fail('unclosed docstring: end it with \"\"\"', start_line, start_col)
        self.tokens.append(Token("DOCSTRING", docstring("".join(value), start_col - 1), start_line, start_col,
                                 self.i - start))

    def escaped(self, where):
        """The character of the escape at the cursor, which moves past it. An unknown escape is an
        error at `where()`, (line, col), when strict, else stays as written."""
        char, end = escape(self.source, self.i)
        if char is None:
            if self.strict:
                self.fail(f"unknown escape '{self.source[self.i:end]}': {ESCAPES_TOLD}", *where())
            char = self.source[self.i:end]
        self.i = end
        return char

    def hex_color(self):
        """A frame's or a look's color in .bny, `0xe07030`: kept as .bn writes it, `#e07030`."""
        start = self.i
        self.i += 2
        while self.i < self.n and self.source[self.i] in ASCII_CONTINUE:
            self.i += 1
        digits = self.source[start + 2:self.i]
        if self.strict and not (len(digits) in (3, 6) and all(d in HEX for d in digits)):
            self.fail("a color is 0x and 3 or 6 hex digits: 0xe07030, 0xe73")
        self.emit("COLOR", "#" + digits, start)

    def word(self):
        """An identifier, a keyword, or `inf` and `nan`: one rule with the printer's, names.is_identifier."""
        start = self.i
        while self.i < self.n and (self.source[self.i] in ASCII_CONTINUE
                                   or self.source[self.i] >= "\x80" and goes_on_name(self.source[self.i])):
            self.i += 1
        text = self.source[start:self.i]
        kind = "KEYWORD" if text in self.keywords else "NUMBER" if text in WORD_NUMBERS else "IDENT"
        if self.bny and self.strict and text in BNY_REFUSED:
            self.fail(f"'{text}' is not .bny: {BNY_REFUSED[text]}")
        self.emit(kind, text, start)

    def number(self):
        """ASCII digits only: `٣` and `²` are no number."""
        start = self.i
        self.digits()
        if self.i + 1 < self.n and self.source[self.i] == "." and self.source[self.i + 1] in DIGITS:
            self.i += 1
            self.digits()
        if self.i < self.n and self.source[self.i] in "eE":
            j = self.i + 1
            if j < self.n and self.source[j] in "+-":
                j += 1
            if j < self.n and self.source[j] in DIGITS:
                self.i = j
                self.digits()
        self.emit("NUMBER", self.source[start:self.i], start)

    def digits(self):
        while self.i < self.n and self.source[self.i] in DIGITS:
            self.i += 1

    def frame_color(self):
        """`#e07030` or `#teal`, with its `#`: checked by the reader, so `#nope` gets a clear error."""
        start = self.i
        self.i += 1
        while self.i < self.n and goes_on_name(self.source[self.i]):
            self.i += 1
        self.emit("COLOR", self.source[start:self.i], start)

    def string(self):
        start = self.i
        self.i += 1
        value = []
        while self.i < self.n and self.source[self.i] not in '"\n':
            if self.source[self.i] == "\\" and self.i + 1 < self.n and self.source[self.i + 1] != "\n":
                value.append(self.escaped(lambda: (self.line, self.col + self.i - start)))
            else:
                value.append(self.source[self.i])
                self.i += 1
        if self.i < self.n and self.source[self.i] == '"':
            self.i += 1
            kind = "STRING"
        elif self.strict:
            self.fail("unclosed string")
        else:
            kind = "OPEN_STRING"
        self.emit(kind, "".join(value), start)

    def punctuation(self, c):
        start = self.i
        p = next((p for p in STARTING.get(c, ()) if self.at(p)), None)
        if p is None:
            if self.strict:
                self.fail(f"unexpected character '{c}'")
            self.i, self.col = self.i + 1, self.col + 1
            return
        self.i += len(p)
        self.emit(p, p, start)


def docstring(text, pad):
    """The value of a docstring whose `\"\"\"` stands at column `pad`: its lines after the first lose
    the spaces of that indentation, as the printer writes them."""
    first, *rest = text.split("\n")
    return "\n".join([first] + [r[min(pad, len(r) - len(r.lstrip(" "))):] for r in rest])


def string_literal(text):
    r"""The value of `text` when it is one string literal and nothing else, its escapes read as
    in any string (`"a \"b\""` is `a "b"`), else None: what a quoted value outside the grammar
    (a directive of the head) reads by."""
    try:
        tokens = tokenize(text)
    except BnError:
        return None
    t = tokens[0]
    return t.text if len(tokens) == 2 and t.kind == "STRING" and t.width == len(text) else None


def escape(source, i):
    r"""The escape at `source[i]`, a `\`: (the character it stands for, or None when it is none
    the language knows, the index after it). An unknown one ends after its letter, or after
    the hex digits and the `}` of a `\u{…}`."""
    c = source[i + 1]
    if c in ESCAPES:
        return ESCAPES[c], i + 2
    if c != "u" or not source.startswith("{", i + 2):
        return None, i + 2
    j = i + 3
    while j < len(source) and source[j] in HEX:
        j += 1
    digits = source[i + 3:j]
    if not source.startswith("}", j):
        return None, j
    code = int(digits, 16) if 1 <= len(digits) <= 6 else -1
    if not 0 <= code <= 0x10FFFF or 0xD800 <= code <= 0xDFFF:
        return None, j + 1
    return chr(code), j + 1


HEX = set("0123456789abcdefABCDEF")
DIGITS = frozenset("0123456789")


def width(t):
    """How many characters of its line a token takes: a string's quotes and escapes too."""
    return t.width


def span_at(line, col):
    """0-based [start, end) of what a diagnostic at a 1-based column points to in one line:
    the token there, else one character. Past the line's end, its last character."""
    start = max(0, min(col - 1, len(line) - 1))
    for t in tokenize(line, strict=False)[:-1]:
        if t.col - 1 <= start < t.col - 1 + width(t):
            return t.col - 1, t.col - 1 + width(t)
    return start, start + 1
