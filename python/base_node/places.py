"""Where a source writes what its tree keeps no line of: the bracket that closes a list, the names
of a `use`, the entries of `@look` and `@frame`.

The formatter puts a comment back before the printed line whose code came after it: it needs the
source line of every line it prints, those of a closing bracket included. The host builds trees with
no source, so these lines are read from the tokens, not kept in the tree. A place asked for that the
source does not hold (a node made by `format_source`'s `edit`) is None, or missing.

It also needs the lists that hold a comment, which are not printed on one line. A list is known by the
index of its opening bracket among the tokens."""

from bisect import bisect_left

OPEN = {"(": ")", "[": "]", "{": "}"}


class Places:
    """The places of a source, from its `tokens`, comments left out, and its `comments`; `alone`, the
    lines of those with a line of their own. With no tokens, the places of a tree printed alone: none."""

    def __init__(self, tokens=(), comments=(), alone=()):
        self.tokens = tokens
        self.comments = [(c.line, c.col) for c in comments]
        self.alone = alone
        self.at = {}  # (line, col) of a token -> its index
        self.around = []  # index of a token -> that of the bracket it is in, or None
        self.closing = {}  # index of an opening bracket -> that of its closing one
        opened = []
        for i, t in enumerate(tokens):
            self.at[t.line, t.col] = i
            if opened and t.kind == OPEN[tokens[opened[-1]].kind]:
                self.closing[opened.pop()] = i
            self.around.append(opened[-1] if opened else None)
            if t.kind in OPEN:
                opened.append(i)

    def kind(self, i):
        return self.tokens[i].kind if i < len(self.tokens) else "EOF"

    def index(self, node):
        return self.at.get((node.line, node.col))

    def opened(self, i):
        """The list the token `i` opens, or None."""
        return i if i in self.closing else None

    def end(self, opening):
        """The line of the bracket closing a list, or None."""
        return self.tokens[self.closing[opening]].line if opening in self.closing else None

    def list_of(self, items):
        """The list `items` are written in, that of the last one."""
        i = self.index(items[-1]) if items else None
        return None if i is None else self.around[i]

    def list_after(self, node):
        """The list opened after the first word of `node`: `return (`, `with (`."""
        i = self.index(node)
        return None if i is None else self.opened(i + 1)

    def arguments(self, call):
        """The list of a call's arguments: after its name, its types and its settings."""
        i = self.index(call)
        if i is None:
            return None
        i += 1
        while self.kind(i) == "::":
            i += 2
        i = self.after_types(i)
        return self.opened(self.closing[i] + 1 if self.kind(i) == "[" else i)

    def parameters(self, g):
        """The list of the parameters of a graph, named or not: after `graph`, its name and its types."""
        i = self.index(g)
        if i is None:
            return None
        if self.kind(i) != "KEYWORD":  # its kind, and the settings of its kind
            i = self.closing.get(i + 1, i) + 1
        i += 1
        return self.opened(self.after_types(i + 1) if self.kind(i) != "(" else i)

    def after_types(self, i):
        """The index after the types `<…>` at `i`, `i` when there is none."""
        if self.kind(i) != "<":
            return i
        while self.kind(i) not in (">", "EOF"):
            i += 1
        return i + 1

    def outputs(self, opening):
        """The list of the outputs written after another list: `) -> (`."""
        close = self.closing.get(opening)
        return self.opened(close + 2) if close is not None and self.kind(close + 1) == "->" else None

    def panel_items(self, panel):
        """The list of a panel: `{` after its title and its options."""
        i = self.index(panel)
        return None if i is None else self.opened(self.closing.get(i + 1, i) + 1 if self.kind(i + 1) == "(" else i + 1)

    def inside(self, opening):
        """The lines of the comments in a list, those in its items included."""
        if not self.comments or opening not in self.closing:
            return []
        first, last = (bisect_left(self.comments, (self.tokens[i].line, self.tokens[i].col))
                       for i in (opening, self.closing[opening]))
        return [line for line, _col in self.comments[first:last]]

    def commented(self, opening):
        """Whether a list holds a comment."""
        return bool(self.inside(opening))

    def leaves(self, opening, origins):
        """Whether a comment of a list goes after the last of the lines printed for it, of these
        `origins`, or at its end: out of the list, if that line closed it."""
        lines = self.inside(opening)
        if not lines:
            return False
        last, highest, known = origins[-1], max(origins), set(origins)
        return any(n >= highest if n in self.alone else n == last or n > last and n not in known for n in lines)

    def items(self, opening):
        """The indices of the first token of each item of the list opened at `opening`."""
        end, i = self.closing[opening], opening + 1
        starts = [i] if i < end else []
        while i < end:
            if self.kind(i) == "," and i + 1 < end:
                starts.append(i + 1)
            i = self.closing.get(i, i) + 1
        return starts

    def use_names(self, u):
        """The lines of the names of a `use` and that of its `)`: `use m as a (b, c)`."""
        i = self.use_list(u)
        return None if i is None else ([self.tokens[k].line for k in self.items(i)], self.end(i))

    def use_list(self, u):
        """The list of the names of a `use`."""
        i = self.index(u)
        return None if i is None else self.opened(i + (4 if u.alias else 2))

    def entry_list(self, at):
        """The list of the entries of the `@name(…)` whose `@` is the token `at`; None for one with no
        parentheses."""
        return at + 2 if at is not None and self.parenthesized(at) else None

    def annotation_list(self, a):
        """The same for a look or an annotation of a host, which start at their `@`."""
        return self.entry_list(self.index(a))

    def entries(self, opening):
        """Name -> line of the entries of an annotation; none for one with no parentheses, all on the
        line of its `@`."""
        return {} if opening is None else {self.tokens[k].text: self.tokens[k].line for k in self.items(opening)}

    def parenthesized(self, at):
        """Whether the annotation whose `@` is the token `at` has its entries in parentheses."""
        return self.kind(at + 2) == "(" and self.tokens[at + 2].line == self.tokens[at].line

    def frame_list(self, f):
        """The list of the entries of the `@frame` that makes the frame `f`: after its `}`, or after the
        one statement it is around. None for a frame whose title and color come before its `{`."""
        i = self.index(f)
        if i is None:
            return None
        block = self.kind(i) in ("STRING", "COLOR", "..", "{")
        if block:
            while self.kind(i) in ("STRING", "COLOR", ".."):
                i += 1
            if i not in self.closing:
                return None  # a frame of a .bny, closed by its indentation: no annotation after it
            i = self.closing[i] + 1
        # After a block, annotations alone; else up to the end of the statement
        while self.kind(i) != "EOF" and (self.kind(i) == "@" if block else self.tokens[i].line <= f.end):
            if self.kind(i) == "@":
                if self.tokens[i + 1].text == "frame" and self.kind(i + 1) == "IDENT":
                    return self.entry_list(i)
                if block:
                    i = self.after(i)
                    continue
            i = self.closing.get(i, i) + 1
        return None

    def after(self, at):
        """The index after the annotation whose `@` is the token `at`: its `)`, or its line."""
        if self.parenthesized(at):
            return self.closing[at + 2] + 1
        i = at + 1
        while self.kind(i) not in ("@", "EOF") and self.tokens[i].line == self.tokens[at].line:
            i = self.closing.get(i, i) + 1
        return i
