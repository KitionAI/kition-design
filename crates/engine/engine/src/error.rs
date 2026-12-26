use super::*;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no open document")]
    NoDocument,
    #[error("no such node {0}")]
    NoNode(NodeId),
    #[error("{0}")]
    Other(String),
    /// The file is of a newer version than this build reads.
    #[error("{0}")]
    NewerFile(String),
    /// A command run in the background sent a request to a server and runs again with the answer
    /// ([`background`]); never returned to other callers.
    #[error("waiting for the server")]
    Waiting,
    /// A bug: the command panicked. The document was rolled back.
    #[error("internal error in `{cmd}`: {msg} (the document was left as it was before; please report this bug)")]
    Internal { cmd: String, msg: String },
}

impl From<kition_design_doc::DocError> for EngineError {
    fn from(e: kition_design_doc::DocError) -> Self {
        match e {
            kition_design_doc::DocError::NoNode(id) => EngineError::NoNode(id),
            other => EngineError::Other(other.to_string()),
        }
    }
}

impl From<kition_design_format::FormatError> for EngineError {
    fn from(e: kition_design_format::FormatError) -> Self {
        use kition_design_format::FormatError::{Newer, NewerContent};
        match e {
            Newer(_) | NewerContent(_) => EngineError::NewerFile(e.to_string()),
            other => EngineError::Other(other.to_string()),
        }
    }
}

impl EngineError {
    /// This error as command `cmd`'s: a parameter refused by a helper that does not know the
    /// command ([`crate::params::misread`]) is named by the command that read it.
    pub(crate) fn named(self, cmd: &str) -> Self {
        match self {
            EngineError::BadParams { cmd: unnamed, msg } if unnamed.is_empty() => EngineError::BadParams { cmd: cmd.to_string(), msg },
            e => e,
        }
    }

    /// This error from step `step` of a batch, saying so in its message; the kind stays (errors
    /// without a message stay as they are).
    pub(crate) fn at_step(self, step: usize) -> Self {
        match self {
            EngineError::BadParams { cmd, msg } => EngineError::BadParams { cmd, msg: format!("step {step}: {msg}") },
            EngineError::Other(msg) => EngineError::Other(format!("step {step}: {msg}")),
            e => e,
        }
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

pub fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.to_string(), msg: msg.into() }
}
