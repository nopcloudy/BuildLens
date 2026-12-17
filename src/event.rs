//! Events reference observations. No stage is inferred from elapsed time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Note,
    Warning,
    Error,
    Fatal,
}
impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Action {
        label: String,
        inputs: Vec<String>,
        progress: Option<String>,
    },
    Diagnostic {
        level: Level,
        message: String,
    },
    Directory,
    Internal,
    /// The command was echoed. It need not have succeeded or printed yet.
    Launch(String),
    Raw,
}

impl Event {
    pub fn action(label: &str, path: impl Into<String>) -> Self {
        Self::Action {
            label: label.to_owned(),
            inputs: vec![path.into()],
            progress: None,
        }
    }
    pub fn inputs(label: &str, inputs: Vec<String>) -> Self {
        if inputs.is_empty() {
            return Self::Raw;
        }
        Self::Action {
            label: label.to_owned(),
            inputs,
            progress: None,
        }
    }
}
