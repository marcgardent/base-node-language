from dataclasses import dataclass

# The codes of the core's errors (spec/reference.md, "Errors"); an error on a directive of the head has
# the directive's for code: "@edition"
SYNTAX = "syntax"  # the text does not read
LIMIT = "limit"  # the text is past a limit of the reader


@dataclass(frozen=True)
class Diagnostic:
    file: str
    line: int
    col: int
    message: str
    # "error", or "warning": the text is read all the same, and something in it should change
    severity: str = "error"
    # What kind of error it is, for a program: SYNTAX, LIMIT, "@edition", or a host's own "host.name"
    code: str = ""

    def __str__(self):
        mark = "" if self.severity == "error" else f"{self.severity}: "
        return f"{self.file}:{self.line}:{self.col}  {mark}{self.message}"


class BnError(Exception):
    """One or more diagnostics, sorted by position."""

    def __init__(self, diagnostics):
        self.diagnostics = sorted(diagnostics, key=lambda d: (d.line, d.col))
        super().__init__("\n".join(str(d) for d in self.diagnostics))
