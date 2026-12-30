"""A source with its ternaries turned to the order of the other syntax: `c ? a : b` reads
`a if c else b`.

The formatter puts a comment back by the source line of the code after it, which wants the lines of
the source in the order they are printed in. The other syntax writes the first two parts of a ternary
the other way round: the tokens are put in that order first, each part with its comments and its line
breaks, on lines numbered anew, and the comments are then put back as in any text.

A comment in a part goes with it, and so does one after its code, at the end of its line. One on a line
of its own between two parts stays between them: `x = a if c else b` starts with `a`, and has no line
above it that is not above the whole statement."""

from dataclasses import replace

from .lexer import Token


class Turned:
    """A source turned: its `tokens`, comments left out, its `comments`, `alone`, the lines of those with
    a line of their own, and its `rows`, each that of the source it comes from.

    `source` are the tokens the parser read, `ternaries` those it met: the index of the first token of
    each -> those of its two operators and of the token after it. `bny`, whether the source is one."""

    def __init__(self, source, ternaries, comments, alone, rows, bny):
        self.source = source
        self.ternaries = ternaries
        self.source_alone = alone
        self.source_rows = [*rows, ""]  # a .bny block that ends the text ends under its last line
        self.words = (("?", "?"), (":", ":")) if bny else (("KEYWORD", "if"), ("KEYWORD", "else"))
        self.before = [[] for _ in source]  # index of a token -> the comments between the one before and it
        k = 0
        for i, t in enumerate(source):
            while k < len(comments) and (comments[k].line, comments[k].col) < (t.line, t.col):
                self.before[i].append(comments[k])
                k += 1
        self.tokens, self.comments, self.alone, self.rows = [], [], set(), []
        self.at = 0  # the line of the source of the last token written: the next one is as far from it
        self.commented = False  # whether that was a comment, which ends its line
        self.lay(self.before[0])
        self.write(0, len(source))

    def write(self, start, end):
        """The tokens from `start` to before `end`, with the comments between them."""
        i = start
        while i < end:
            if i > start:
                self.lay(self.before[i])
            if i in self.ternaries and self.ternaries[i][2] <= end:
                i = self.ternary(i, *self.ternaries[i])
            else:
                self.put(self.source[i])
                i += 1

    def ternary(self, start, op, other, end):
        """The ternary of the tokens from `start` to before `end`, its second part first; `end`."""
        first, second, third = self.source[start], self.source[op + 1], self.source[other + 1]
        # The second part starts where the first one did
        self.at = second.line - (first.line - self.at)
        # The second part of a .bn is a whole expression, that of a .bny a pipe
        nested = op + 1 in self.ternaries
        if nested:
            self.put(Token("(", "(", second.line, 0, 1))
        self.write(op + 1, other)
        if nested:
            self.put(Token(")", ")", self.at, 0, 1))
        self.lay(self.before[other] + self.before[other + 1], alone=False)
        self.operator(op, self.words[0], first)
        self.write(start, op)
        self.lay(self.before[op] + self.before[op + 1], alone=False)
        self.operator(other, self.words[1], third)
        self.write(other + 1, end)
        return end

    def operator(self, i, word, part):
        """The comments on lines of their own around the operator `i` of a ternary, then `word` in its
        place, on a line of its own where the source has a line break there, `part` after it."""
        before, op, after = self.source[i - 1], self.source[i], self.source[i + 1]
        above = before
        for t in (*self.before[i], op, *self.before[i + 1]):
            if t is not op and t.line in self.source_alone:
                self.at = above.line
                self.put(t)
            above = t
        self.at = part.line - (self.commented or after.line > before.line)
        self.put(Token(*word, part.line, 0, len(word[1])))

    def lay(self, comments, alone=True):
        """Writes `comments`; those after code only, unless `alone`."""
        for c in comments:
            if alone or c.line not in self.source_alone:
                self.put(c)

    def put(self, t):
        """Writes a token or a comment, as far under the one before as in the source."""
        # Of the lines between two, blank or in a docstring, the rows are those above `t`
        self.rows += self.source_rows[self.at:t.line]
        self.at = t.line
        self.commented = t.kind == "COMMENT"
        if self.commented and t.line in self.source_alone:
            self.alone.add(len(self.rows))
        # No two tokens have the same column: the formatter finds a token by its line and its column
        t = replace(t, line=len(self.rows), col=len(self.tokens) + len(self.comments) + 1)
        (self.comments if self.commented else self.tokens).append(t)
