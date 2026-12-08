from dataclasses import dataclass

from .errors import BnError, Diagnostic
from .names import ASCII_CONTINUE, goes_on_name, starts_name

KEYWORDS = {"graph", "return", "true", "false", "and", "or", "xor", "not"}
# The keywords of a .bny text: Python's booleans, its conditional, its empty block
BNY_KEYWORDS = {"graph", "return", "True", "False", "and", "or", "xor", "not", "if", "else", "pass"}
# What a .bny text refuses, and what it writes in its place
BNY_REFUSED = {"true": "write True", "false": "write False", "|>": "write >> for the pipe",
               "?": "write a if condition else b", "//": "write # for a comment"}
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
    bny = syntax == "bny"
    keywords = BNY_KEYWORDS if bny else KEYWORDS
    tokens = []
    i, line, col = 0, 1, 1
    n = len(source)

    def fail(message):
        raise BnError([Diagnostic(filename, line, col, message)])

    while i < n:
        c = source[i]
        if c == "\n":
            if bny:
                tokens.append(Token("NEWLINE", "", line, col))
            i, line, col = i + 1, line + 1, 1
            continue
        if c == "\t" and bny and strict and not source[i - col + 1:i].strip():
            fail("indent with spaces: a tab is no indentation in .bny")
        if c in " \t\r":
            i, col = i + 1, col + 1
            continue
        if bny and c == "#":
            start = i
            while i < n and source[i] != "\n":
                i += 1
            tokens.append(Token("COMMENT", source[start:i], line, col, i - start))
            col += i - start
            continue
        if bny and strict and source.startswith(("//", "|>", "?"), i):
            word = next(w for w in ("//", "|>", "?") if source.startswith(w, i))
            fail(f"'{word}' is not .bny: {BNY_REFUSED[word]}")
        if bny and source.startswith('"""', i):
            start, start_line, start_col = i, line, col
            i += 3
            value = []
            while i < n and not source.startswith('"""', i):
                if source[i] == "\\" and i + 1 < n and source[i + 1] != "\n":
                    char, end = escape(source, i)
                    if char is None:
                        if strict:
                            raise BnError([Diagnostic(filename, line, col, f"unknown escape '{source[i:end]}': {ESCAPES_TOLD}")])
                        char = source[i:end]
                    value.append(char)
                    col += end - i
                    i = end
                    continue
                if source[i] == "\n":
                    line, col = line + 1, 0
                value.append(source[i])
                i, col = i + 1, col + 1
            if i >= n:
                if strict:
                    raise BnError([Diagnostic(filename, start_line, start_col, 'unclosed docstring: end it with \"\"\"')])
            else:
                i, col = i + 3, col + 3
            tokens.append(Token("DOCSTRING", docstring("".join(value), start_col - 1), start_line, start_col, i - start))
            continue
        if bny and source.startswith(("0x", "0X"), i):
            # A frame's or a look's color: its hex digits after 0x, kept as .bn writes them
            start = i
            i += 2
            while i < n and source[i] in ASCII_CONTINUE:
                i += 1
            digits = source[start + 2:i]
            if strict and not (len(digits) in (3, 6) and all(d in HEX for d in digits)):
                fail("a color is 0x and 3 or 6 hex digits: 0xe07030, 0xe73")
            tokens.append(Token("COLOR", "#" + digits, line, col, i - start))
            col += i - start
            continue
        if bny and source.startswith(">>", i):
            tokens.append(Token("|>", ">>", line, col, 2))
            i, col = i + 2, col + 2
            continue
        if source.startswith("//", i):
            start = i
            while i < n and source[i] != "\n":
                i += 1
            if not strict:
                tokens.append(Token("COMMENT", source[start:i], line, col, i - start))
                col += i - start
            continue

        start = i
        if starts_name(c):
            # One rule with the printer's: names.is_identifier
            while i < n and (source[i] in ASCII_CONTINUE or source[i] >= "\x80" and goes_on_name(source[i])):
                i += 1
            text = source[start:i]
            kind = "KEYWORD" if text in keywords else "NUMBER" if text in WORD_NUMBERS else "IDENT"
            if bny and strict and text in BNY_REFUSED:
                fail(f"'{text}' is not .bny: {BNY_REFUSED[text]}")
        elif c in DIGITS:
            # The digits of a number are ASCII's: `٣` and `²` are no number
            while i < n and source[i] in DIGITS:
                i += 1
            if i + 1 < n and source[i] == "." and source[i + 1] in DIGITS:
                i += 1
                while i < n and source[i] in DIGITS:
                    i += 1
            if i < n and source[i] in "eE":
                j = i + 1
                if j < n and source[j] in "+-":
                    j += 1
                if j < n and source[j] in DIGITS:
                    i = j
                    while i < n and source[i] in DIGITS:
                        i += 1
            text, kind = source[start:i], "NUMBER"
        elif c == "#" and not bny:
            # A frame color, its text with the `#`: checked later, so `#nope` gets a clear error
            i += 1
            while i < n and goes_on_name(source[i]):
                i += 1
            text, kind = source[start:i], "COLOR"
        elif c == '"':
            i += 1
            value = []
            while i < n and source[i] not in '"\n':
                if source[i] == "\\" and i + 1 < n and source[i + 1] != "\n":
                    char, end = escape(source, i)
                    if char is None:
                        if strict:
                            raise BnError([Diagnostic(filename, line, col + i - start,
                                                      f"unknown escape '{source[i:end]}': {ESCAPES_TOLD}")])
                        char = source[i:end]
                    value.append(char)
                    i = end
                else:
                    value.append(source[i])
                    i += 1
            if i < n and source[i] == '"':
                i += 1
                kind = "STRING"
            elif strict:
                fail("unclosed string")
            else:
                kind = "OPEN_STRING"
            text = "".join(value)
        else:
            for p in STARTING.get(c, ()):
                if source.startswith(p, i):
                    i += len(p)
                    text = kind = p
                    break
            else:
                if strict:
                    fail(f"unexpected character '{c}'")
                i, col = i + 1, col + 1
                continue

        tokens.append(Token(kind, text, line, col, i - start))
        col += i - start

    tokens.append(Token("EOF", "", line, col))
    return tokens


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
