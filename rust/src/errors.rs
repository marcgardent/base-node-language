use std::fmt;

/// The code of an error of a text that does not read.
pub const SYNTAX: &str = "syntax";
/// The code of an error of a text past a limit of the reader.
pub const LIMIT: &str = "limit";
/// The code of an error of a name the syntax asked for cannot write.
pub const UNWRITABLE: &str = "unwritable";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub filename: String,
    pub line: usize,
    pub col: usize,
    /// What kind of error it is, for a program (spec/reference.md, "Errors"): [`SYNTAX`], [`LIMIT`],
    /// [`UNWRITABLE`], the directive of the head it is on (`@edition`), or a host's own (`host.name`).
    pub code: String,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.filename, self.line, self.col, self.message
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BnError {
    pub diagnostics: Vec<Diagnostic>,
}

impl BnError {
    pub fn new(
        filename: impl Into<String>,
        line: usize,
        col: usize,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            diagnostics: vec![Diagnostic {
                filename: filename.into(),
                line,
                col,
                code: code.into(),
                message: message.into(),
            }],
        }
    }

    pub fn from_diagnostics(diagnostics: Vec<Diagnostic>) -> Self {
        Self { diagnostics }
    }
}

impl fmt::Display for BnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, d) in self.diagnostics.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{}", d)?;
        }
        Ok(())
    }
}

impl std::error::Error for BnError {}
