"""Source -> canonical source, keeping the comments and the blank lines between statements."""

import re
from bisect import bisect_left, bisect_right

from . import ast
from .lexer import tokenize
from .parser import Parser, read, too_deep
from .places import Places
from .printer import PARAM_STEP, Printer, sorted_uses
from .syntax import Syntax
from .turn import Turned


# A line of a .bny holding a `pass` alone and its comment
LONE_PASS = re.compile(r"\s*pass\s*#")


def format_source(source, filename="<text>", edit=None, syntax=Syntax.BN, to=None):
    """The canonical text of `source`. Raises BnError when it does not parse.

    `edit(file)`, when given, changes the parsed ast.File in place before it is printed: a tool that
    knows more than the syntax (the names of a node's inputs) writes through the formatter, which
    keeps the comments and the blank lines.

    `syntax` is the source's; `to`, the printed text's, by default the source's:
    a .bn becomes its .bny and back, comments and blank lines kept."""
    try:
        return _format(source, filename, edit, syntax, to or syntax)
    except RecursionError:
        raise too_deep(filename) from None


def _format(source, filename, edit, syntax, to):
    file, parser = read(source, filename, syntax)
    rows = source.split("\n")
    tokens = tokenize(source, filename, strict=False, syntax=syntax)
    comments = [t for t in tokens if t.kind == "COMMENT"]
    alone = {c.line for c in comments if not rows[c.line - 1][:c.col - 1].strip()}
    tokens = [t for t in tokens if t.kind != "COMMENT"]
    if syntax is not to and comments and parser.ternaries:
        # The parts of a ternary are printed in another order there: the comments follow them
        turned = Turned(parser.tokens, parser.ternaries, comments, alone, rows, to.spelling.ternary)
        rows, tokens, comments, alone = turned.rows, turned.tokens, turned.comments, turned.alone
        file = Parser(tokens, filename, syntax, turned=True).file()
    if edit is not None:
        edit(file)
    return Layout(rows, tokens, [respell(c, syntax, to) for c in comments], alone, to).text(file)


class Layout:
    """The printed lines of a file, then its comments put back where they were: `rows`, `tokens` and
    `comments` those of its source, `alone` the lines of the comments with a line of their own.

    `printed` holds (origin, text, starts): the source line the code comes from, the line, and
    whether it may follow a kept blank line. The end of a .bny block is no line: its text is None.
    `ends` keeps, for such an end and for the lines closing the lists of a signature or a type, the
    indent of what they close."""

    def __init__(self, rows, tokens, comments, alone, to):
        self.rows = rows
        self.comments = comments
        self.alone = alone
        self.printer = Printer(to, Places(tokens, comments, alone))
        self.printed = []
        self.ends = {}
        self.closed = set()  # .bny only: the lines of the `}` of the source it writes no line for
        self.gap = {}  # index into printed -> a blank line before it, in place of the source's
        self.moved = set()  # the lines of the comments printed with their use
        self.last_printed = {}  # use line -> index of the last printed line of that use

    def text(self, file):
        self.uses(file)
        self.declarations(file)
        own, trailing = self.place_comments(file)
        return self.emit(own, trailing)

    def add(self, lines):
        """Lines of one piece of code: only its first may follow a kept blank line."""
        self.printed.extend((o, t, k == 0) for k, (o, t) in enumerate(lines))

    def close(self, origin, pad, empty=False, parts=()):
        """The end of a block; `parts`, the annotations after its `}`."""
        printer = self.printer
        if printer.spelling.braces:
            lines = printer.annotate([(origin, pad + "}")], pad, list(parts))
            self.printed += [(o, t, False) for o, t in lines]
        elif empty:
            self.printed.append((origin, pad + printer.indent + "pass", False))
        else:
            self.closed.add(origin)
            self.ends[len(self.printed)] = pad + printer.indent
            self.printed.append((origin, None, False))

    def statements(self, statements, pad, described=False):
        """`described`, the statements of a graph with a description: a first frame is written with
        its `@frame`, as `"Description"` then `{` would read as a frame of that title."""
        printer = self.printer
        for i, s in enumerate(statements):
            first = described and i == 0
            if isinstance(s, ast.Frame) and printer.braceless(s) and not self.commented(s):
                self.statement(s.body[0], pad, s)
                if not printer.spelling.braces and s.line != s.body[0].line:
                    self.closed.add(s.end)  # written as a block in the source
            elif isinstance(s, ast.Frame) and (s.body or any(s.line < n < s.end for n in self.alone)):
                # An empty frame holding comments keeps its braces apart, around them
                head, parts = printer.frame_ends(s, first)
                self.printed.append((s.line, pad + head, True))
                self.statements(s.body, pad + printer.indent)
                self.close(s.end, pad, not s.body, parts)
            elif isinstance(s, ast.Frame):
                self.add(printer.statement(s, pad, described=first))
            else:
                self.statement(s, pad)

    def statement(self, s, pad, frame=None):
        """A statement that is no frame, `frame` around it written `@frame` after it."""
        printer = self.printer
        if isinstance(s, ast.Assign) and isinstance(s.value, ast.BODIES):
            parts = printer.annotation_parts(s, frame)
            if parts and not printer.spelling.braces:
                raise ValueError(f"an annotation after a call with a body has no .bny spelling: @{parts[0][0]}")
            self.add(printer.body_head(s, pad))
            self.statements(s.value.body, pad + printer.indent)
            self.close(s.value.end, pad, not s.value.body, parts)
        else:
            self.add(printer.statement(s, pad, frame=frame))

    def commented(self, f):
        """Whether a frame written as a block in the source holds a comment, which its one statement
        and `@frame` would carry away from it: it stays a block. One in the parentheses of its
        `@frame`, which may start on the line of its `}`, stays in them."""
        first, places = f.body[0], self.printer.places
        if f.line == first.line:
            return False
        after = places.inside(places.frame_list(f))
        # The line of the `}`: its comment, which a .bny writes under the block. One with a line of
        # its own there is under a block of a .bny, not in it
        return any((f.line <= c.line < f.end or c.line == f.end and c.line not in self.alone
                    and self.printer.spelling.braces) and c.line not in after for c in self.comments)

    def uses(self, file):
        """Sorted, each use keeps its own line, and so its trailing comment; one printed over several
        lines keeps the comments between its names. The comments on their own lines between two uses
        go with the use under them; the ones above the first use stay at the head of the file. The
        n-th use printed follows a blank line when the n-th use of the source did, but comments
        brought up first keep a blank line from the head comments."""
        in_order = sorted(file.uses, key=lambda u: u.line)
        above = {u.line: [] for u in in_order}
        for prev, u in zip(in_order, in_order[1:]):
            above[u.line] = self.alone_between(self.printer.use(prev)[-1][0], u.line)
        for n, u in enumerate(sorted_uses(file.uses)):
            self.gap[len(self.printed)] = (n == 0 and bool(above[u.line])) or blank(
                self.rows, (above[in_order[n].line] or [in_order[n]])[0].line - 1)
            self.printed.extend((c.line, c.text.rstrip(), True) for c in above[u.line])
            before = u.line
            for k, (origin, text) in enumerate(self.printer.use(u)):
                self.printed.extend((c.line, self.printer.indent + c.text.rstrip(), True)
                                    for c in self.alone_between(before, origin))
                self.printed.append((origin, text, k == 0))
                before = origin
            self.last_printed[u.line] = len(self.printed) - 1
        if file.uses:
            self.printed.append((max(u.line for u in file.uses), "", False))

    def alone_between(self, start, end):
        """The comments on lines of their own between two lines, which the caller prints."""
        first = bisect_right(self.comments, start, key=lambda c: c.line)
        last = bisect_left(self.comments, end, key=lambda c: c.line)
        between = [c for c in self.comments[first:last] if c.line in self.alone]
        self.moved.update(c.line for c in between)
        return between

    def declarations(self, file):
        """The graphs and the types, in source order: a blank line around each graph, and between two
        types where the source has one."""
        printer = self.printer
        before = None
        for d in file.declarations():
            if before is not None and not (isinstance(before, ast.TYPES) and isinstance(d, ast.TYPES)):
                # After the last line printed, not the last read: a type on one line now, its
                # comments after it, may have been written over several
                self.printed.append((self.printed[-1][0], "", False))
            before = d
            if isinstance(d, ast.TYPES):
                self.signature(printer.declaration(d))
                continue
            g = d
            self.signature(printer.header(g))
            self.printed.extend((o, t, True) for o, t in printer.description(g))
            self.statements(g.body, printer.indent, g.description is not None)
            self.close(g.end, "", not g.body and g.description is None)

    def signature(self, lines):
        """A graph's signature or a type. The items of its lists go a parameter's step in, not a
        block's, but options go a block's: a comment before the line that closes one takes the step of
        the items above."""
        items = {}  # the indent of a line -> that of the line after the last one at that indent
        above = None
        for k, (_origin, text) in enumerate(lines, len(self.printed)):
            pad = pad_of(text)
            if closes(text):
                step = pad + PARAM_STEP
                self.ends[k] = items.get(pad, step) if text[len(pad)] == ")" else step
            if above is not None and len(pad) > len(above):
                items[above] = pad
            above = pad
        self.add(lines)

    def place_comments(self, file):
        """(own, trailing): the comments on lines of their own, (line, text), and those after code,
        by the index of the printed line they end."""
        own, trailing = [], {}
        declarations = file.declarations()
        uses_end = declarations[0].line if declarations else len(self.rows) + 1
        closed = self.closed - {o for o, t, _s in self.printed if t}
        for c in self.comments:
            if c.line in self.moved:
                continue
            if c.line in self.alone:
                own.append((c.line, c.text.rstrip()))
            elif c.line in closed:
                # After such a `}`: a line of its own under the block, at the level that opened it
                own.append((c.line + 0.5, c.text.rstrip()))
            else:
                trailing.setdefault(self.trailing_at(file, c, uses_end), []).append(c.text.rstrip())
        return own, trailing

    def trailing_at(self, file, c, uses_end):
        """The printed line a comment after code goes to the end of: that of its code (its own line
        first: sorted uses are printed out of order), the end of a use split over several lines, or
        the last line printed before it."""
        on = [k for k, (o, t, _s) in enumerate(self.printed) if o == c.line and t]
        if on:
            return max(on)
        if LONE_PASS.match(self.rows[c.line - 1]):
            # After the `pass` of an empty block: the line printed to close that block, if one is
            after = next((k for k, (o, t, _s) in enumerate(self.printed) if o > c.line and t), None)
            if after is not None and self.printed[after][1].lstrip().startswith(("pass", "}")):
                return after
        within = [u.line for u in file.uses if u.line <= c.line < uses_end]
        if within:
            return self.last_printed[max(within)]
        return max(k for k, (o, t, _s) in enumerate(self.printed) if o <= c.line and t)

    def emit(self, own, trailing):
        """The text: each comment on its own line before the first line whose code came after it."""
        out = []
        opener = self.printer.spelling.opens.lstrip()

        def line(origin, text, starts, after_blank=None):
            if after_blank is None:
                after_blank = blank(self.rows, origin - 1)
            if starts and out and out[-1] and not out[-1].endswith(opener) and after_blank:
                out.append("")
            out.append(text)

        j = 0
        for k, (origin, text, starts) in enumerate(self.printed):
            while j < len(own) and own[j][0] < origin:
                at, comment = own[j]
                pad = self.ends[k] if k in self.ends else indent(text, self.printer.indent)
                # Half a line: under the `}` of its line, with no line between
                line(at, pad + comment, True, False if at % 1 else None)
                j += 1
            if text is not None:
                line(origin, "  ".join([text] + trailing.get(k, [])), starts, self.gap.get(k))
        for at, comment in own[j:]:
            line(at, comment, True, False if at % 1 else None)
        return "\n".join(out) + "\n"


def pad_of(text):
    return text[:len(text) - len(text.lstrip())]


def closes(text):
    """Whether a printed line starts by closing a block or a list: `}`, `} @frame`, `) -> Float {`, `](`."""
    return text.lstrip().startswith(("}", ")", "]"))


def indent(text, step):
    # Before a closing bracket, the comment belongs to what it closes
    return pad_of(text) + step if closes(text) else pad_of(text)


def respell(comment, syntax, to):
    """A comment token of a text in `syntax` as the text in `to` writes it: `// x` is `# x`."""
    if syntax is to:
        return comment
    text = to.spelling.comment + comment.text[len(syntax.spelling.comment):]
    return type(comment)(comment.kind, text, comment.line, comment.col, comment.width)


def blank(rows, line):
    return 1 <= line <= len(rows) and not rows[line - 1].strip()
