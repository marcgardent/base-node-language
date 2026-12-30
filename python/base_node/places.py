"""Where a source writes what its tree keeps no line of: the bracket that closes a list, the names
of a `use`, the entries of `@look` and `@frame`.

The formatter puts a comment back before the printed line whose code came after it: it needs the
source line of every line it prints, those of a closing bracket included. The host builds trees with
no source, so these lines are read from the tokens, not kept in the tree. A place asked for that the
source does not hold (a node made by `format_source`'s `edit`) is None, or missing."""

OPEN = {"(": ")", "[": "]", "{": "}"}


class Places:
    """The places of a source, from its `tokens`, comments left out; `alone`, the lines of the
    comments with a line of their own. With no tokens, the places of a tree printed alone: none."""

    def __init__(self, tokens=(), alone=()):
        self.tokens = tokens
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

    def list_end(self, item):
        """The line of the bracket closing the list `item` is written in: `)` for a param, `}` for
        one of a panel."""
        i = self.at.get((item.line, item.col))
        close = None if i is None else self.closing.get(self.around[i])
        return None if close is None else self.tokens[close].line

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
        i = self.at.get((u.line, u.col))
        if i is None:
            return None
        i += 4 if u.alias else 2
        if self.kind(i) != "(":
            return None
        return [self.tokens[k].line for k in self.items(i)], self.tokens[self.closing[i]].line

    def entries(self, at):
        """Name -> line of the entries of the `@name(…)` whose `@` is the token `at`; none for one
        with no parentheses, all on the line of its `@`."""
        if at is None or not self.parenthesized(at):
            return {}
        return {self.tokens[k].text: self.tokens[k].line for k in self.items(at + 2)}

    def parenthesized(self, at):
        """Whether the annotation whose `@` is the token `at` has its entries in parentheses."""
        return self.kind(at + 2) == "(" and self.tokens[at + 2].line == self.tokens[at].line

    def look_entries(self, look):
        return self.entries(self.at.get((look.line, look.col)))

    def frame_entries(self, f):
        """The entries of the `@frame` that makes the frame `f`: after its `}`, or after the one
        statement it is around. None of them for a frame whose title and color come before its `{`."""
        i = self.at.get((f.line, f.col))
        if i is None:
            return {}
        block = self.kind(i) in ("STRING", "COLOR", "..", "{")
        if block:
            while self.kind(i) in ("STRING", "COLOR", ".."):
                i += 1
            if i not in self.closing:
                return {}  # a frame of a .bny, closed by its indentation: no annotation after it
            i = self.closing[i] + 1
        # After a block, annotations alone; else up to the end of the statement
        while self.kind(i) != "EOF" and (self.kind(i) == "@" if block else self.tokens[i].line <= f.end):
            if self.kind(i) == "@":
                if self.tokens[i + 1].text == "frame" and self.kind(i + 1) == "IDENT":
                    return self.entries(i)
                if block:
                    i = self.after(i)
                    continue
            i = self.closing.get(i, i) + 1
        return {}

    def after(self, at):
        """The index after the annotation whose `@` is the token `at`: its `)`, or its line."""
        if self.parenthesized(at):
            return self.closing[at + 2] + 1
        i = at + 1
        while self.kind(i) not in ("@", "EOF") and self.tokens[i].line == self.tokens[at].line:
            i = self.closing.get(i, i) + 1
        return i

    def commented(self, panel):
        """Whether the braces of a panel hold a comment on a line of its own."""
        i = self.at.get((panel.line, panel.col))
        if i is None:
            return False
        i += 1
        if self.kind(i) == "(":
            i = self.closing[i] + 1
        if i not in self.closing:
            return False
        return any(n in self.alone for n in range(self.tokens[i].line + 1, self.tokens[self.closing[i]].line))
