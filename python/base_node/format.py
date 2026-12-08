"""Source -> canonical source, keeping the comments and the blank lines between statements."""

from . import ast, printer
from .header import COMMENT
from .lexer import tokenize
from .parser import parse, too_deep
from .printer import PRINTERS, sorted_uses


def format_source(source, filename="<text>", edit=None, syntax="bn", to=None):
    """The canonical text of `source`. Raises BnError when it does not parse.

    `edit(file)`, when given, changes the parsed ast.File in place before it is printed: a tool that
    knows more than the syntax (the names of a node's inputs) writes through the formatter, which
    keeps the comments and the blank lines.

    `syntax` is the source's, `"bn"` or `"bny"`; `to`, the printed text's, by default the source's:
    a .bn becomes its .bny and back, comments and blank lines kept."""
    try:
        return _format(source, filename, edit, syntax, to or syntax)
    except RecursionError:
        raise too_deep(filename) from None


def _format(source, filename, edit, syntax, to):
    file = parse(source, filename, syntax)
    if edit is not None:
        edit(file)
    rows = source.split("\n")
    printer = PRINTERS[to]

    comments = [respell(c, syntax, to) for c in tokenize(source, filename, strict=False, syntax=syntax)
                if c.kind == "COMMENT"]
    alone = {c.line for c in comments if not rows[c.line - 1][:c.col - 1].strip()}

    # (origin, text, starts): `starts` marks a line that may follow a kept blank line. The end of a
    # .bny block is no line: its text is None, and `ends` keeps the indent of the block it closes
    printed = []
    ends = {}

    def close(origin, pad, empty=False):
        if not printer.bny:
            printed.append((origin, pad + "}", False))
        elif empty:
            # An empty frame holding comments: `pass` after them
            printed.append((origin, pad + printer.indent + "pass", False))
        else:
            ends[len(printed)] = pad + printer.indent
            printed.append((origin, None, False))

    def walk(statements, pad):
        for s in statements:
            # An empty frame holding comments keeps its braces apart, around them
            if isinstance(s, ast.Frame) and (s.body or any(s.line < n < s.end for n in alone)):
                printed.append((s.line, pad + printer.frame_head(s), True))
                walk(s.body, pad + printer.indent)
                close(s.end, pad, not s.body)
            elif isinstance(s, ast.Assign) and isinstance(s.value, ast.BODIES):
                printed.extend((o, t, k == 0) for k, (o, t) in enumerate(printer.body_head(s, pad)))
                walk(s.value.body, pad + printer.indent)
                close(s.value.end, pad)
            else:
                printed.extend((o, t, k == 0) for k, (o, t) in enumerate(printer.statement(s, pad)))

    # Sorted, each use keeps its own line, and so its trailing comment. The comments on their own
    # lines between two uses go with the use under them; the ones above the first use stay at the
    # head of the file. The blank lines between uses stay where they were: the n-th use printed
    # follows a blank line when the n-th use of the source did, but comments brought up first
    # keep a blank line from the head comments of the file.
    gap = {}  # index into printed -> a blank line before it, in place of the source's
    moved = set()  # the lines of the comments printed with their use
    last_printed = {}  # use line -> index of the last printed line of that use
    in_order = sorted(file.uses, key=lambda u: u.line)
    above = {u.line: [] for u in in_order}
    for prev, u in zip(in_order, in_order[1:]):
        above[u.line] = [c for c in comments if c.line in alone and prev.line < c.line < u.line]
        moved.update(c.line for c in above[u.line])
    for n, u in enumerate(sorted_uses(file.uses)):
        gap[len(printed)] = (n == 0 and bool(above[u.line])) or blank(
            rows, (above[in_order[n].line] or [in_order[n]])[0].line - 1)
        printed.extend((c.line, c.text.rstrip(), True) for c in above[u.line])
        printed.extend((o, t, k == 0) for k, (o, t) in enumerate(printer.use(u)))
        last_printed[u.line] = len(printed) - 1
    if file.uses:
        printed.append((max(u.line for u in file.uses), "", False))

    for i, g in enumerate(file.graphs):
        if i:
            printed.append((file.graphs[i - 1].end, "", False))
        printed.extend((o, t, k == 0) for k, (o, t) in enumerate(printer.header(g)))
        printed.extend((o, t, True) for o, t in printer.description(g))
        walk(g.body, printer.indent)
        close(g.end, "")

    own, trailing = [], {}
    # A .bny writes no closing brace: a comment after one ends the block it closed, on a line of its own
    closing = {}
    uses_end = file.graphs[0].line if file.graphs else len(rows) + 1
    for c in comments:
        text = c.text.rstrip()
        if c.line in moved:
            continue
        if c.line not in alone:
            # After code: at the end of the printed line that code went to
            # (its own line first: sorted uses are printed out of order)
            on = [k for k, (o, t, _s) in enumerate(printed) if o == c.line and t]
            within = [u.line for u in file.uses if u.line <= c.line < uses_end]
            ended = [k for k, (o, t, _s) in enumerate(printed) if o == c.line and t is None]
            if ended and not on:
                closing.setdefault(max(ended), []).append(text)
                continue
            if on:
                at = max(on)
            elif within:
                # On a later line of a use split over several: at the end of that use
                at = last_printed[max(within)]
            else:
                at = max(k for k, (o, t, _s) in enumerate(printed) if o <= c.line and t)
            trailing.setdefault(at, []).append(text)
        else:
            own.append((c.line, text))

    out = []

    opener = ":" if printer.bny else "{"

    def emit(origin, text, starts, after_blank=None):
        if after_blank is None:
            after_blank = blank(rows, origin - 1)
        if starts and out and out[-1] and not out[-1].endswith(opener) and after_blank:
            out.append("")
        out.append(text)

    j = 0
    for k, (origin, text, starts) in enumerate(printed):
        # A comment on its own line goes before the first line whose code came after it
        while j < len(own) and own[j][0] < origin:
            line, comment = own[j]
            emit(line, (ends[k] if text is None else indent(text, printer.indent)) + comment, True)
            j += 1
        for comment in closing.get(k, []):
            emit(origin, ends[k] + comment, False)
        if text is not None:
            emit(origin, "  ".join([text] + trailing.get(k, [])), starts, gap.get(k))
    for line, comment in own[j:]:
        emit(line, comment, True)
    return "\n".join(out) + "\n"


def indent(text, step):
    pad = text[:len(text) - len(text.lstrip())]
    # Before a closing brace, the comment belongs to the block it closes
    return pad + step if text.strip() == "}" else pad


def respell(comment, syntax, to):
    """A comment token of a text in `syntax` as the text in `to` writes it: `// x` is `# x`."""
    if syntax == to:
        return comment
    text = COMMENT[to] + comment.text[len(COMMENT[syntax]):]
    return type(comment)(comment.kind, text, comment.line, comment.col, comment.width)


def blank(rows, line):
    return 1 <= line <= len(rows) and not rows[line - 1].strip()
