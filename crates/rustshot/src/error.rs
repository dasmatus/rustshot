use miette::Diagnostic;
use std::fmt::{Display, Formatter};
use std::process::ExitStatus;

/// Recoverable failures from film evaluation, encoding, and the CLI harness.
#[derive(Debug, Diagnostic)]
pub enum Error {
    #[diagnostic(code(rustshot::spec))]
    Spec(String),

    #[diagnostic(code(rustshot::params))]
    Params(String),

    #[diagnostic(code(rustshot::timeline))]
    Timeline(String),

    #[diagnostic(code(rustshot::render))]
    Render(String),

    #[diagnostic(code(rustshot::audio))]
    Audio(String),

    #[diagnostic(code(rustshot::io))]
    Io(String),

    #[diagnostic(code(rustshot::font))]
    Font(String),

    #[diagnostic(code(rustshot::process))]
    Process {
        program: String,
        status: String,
        stderr: String,
    },

    #[diagnostic(code(rustshot::cli))]
    Cli(String),
}

impl Error {
    pub fn spec(msg: impl Into<String>) -> Self {
        Self::Spec(msg.into())
    }

    pub fn params(msg: impl Into<String>) -> Self {
        Self::Params(msg.into())
    }

    pub fn timeline(msg: impl Into<String>) -> Self {
        Self::Timeline(msg.into())
    }

    pub fn render(msg: impl Into<String>) -> Self {
        Self::Render(msg.into())
    }

    pub fn audio(msg: impl Into<String>) -> Self {
        Self::Audio(msg.into())
    }

    pub fn io(msg: impl Into<String>) -> Self {
        Self::Io(msg.into())
    }

    pub fn font(msg: impl Into<String>) -> Self {
        Self::Font(msg.into())
    }

    pub fn cli(msg: impl Into<String>) -> Self {
        Self::Cli(msg.into())
    }

    pub fn process(
        program: impl Into<String>,
        status: ExitStatus,
        stderr: impl Into<String>,
    ) -> Self {
        Self::Process {
            program: program.into(),
            status: format_status(status),
            stderr: stderr.into(),
        }
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spec(msg) => write!(f, "invalid film specification: {msg}"),
            Self::Params(msg) => write!(f, "parameter error: {msg}"),
            Self::Timeline(msg) => write!(f, "timeline error: {msg}"),
            Self::Render(msg) => write!(f, "render error: {msg}"),
            Self::Audio(msg) => write!(f, "audio error: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::Font(msg) => write!(f, "font error: {msg}"),
            Self::Process {
                program,
                status,
                stderr,
            } => write!(f, "{program} exited with {status}: {stderr}"),
            Self::Cli(msg) => write!(f, "CLI error: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}

fn format_status(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("status {code}"),
        None => "signal".to_string(),
    }
}

pub type Result<T> = std::result::Result<T, Error>;
