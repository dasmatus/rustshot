use miette::Diagnostic;
use std::fmt::{Display, Formatter};
use std::process::ExitStatus;

#[derive(Debug, Diagnostic)]
pub enum Error {
    #[diagnostic(code(cargo_shot::cli))]
    Cli(String),

    #[diagnostic(code(cargo_shot::io))]
    Io(String),

    #[diagnostic(code(cargo_shot::meta))]
    Meta(String),

    #[diagnostic(
        code(cargo_shot::ambiguous_film),
        help("pass `-p <pkg>` to choose one, or run `cargo shot` from that crate's directory")
    )]
    AmbiguousFilm(String),

    #[diagnostic(code(cargo_shot::process))]
    Process {
        program: String,
        status: String,
        stderr: String,
    },
}

impl Error {
    pub fn cli(msg: impl Into<String>) -> Self {
        Self::Cli(msg.into())
    }

    pub fn io(msg: impl Into<String>) -> Self {
        Self::Io(msg.into())
    }

    pub fn meta(msg: impl Into<String>) -> Self {
        Self::Meta(msg.into())
    }

    pub fn ambiguous_film(msg: impl Into<String>) -> Self {
        Self::AmbiguousFilm(msg.into())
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
            Self::Cli(msg) => write!(f, "CLI error: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::Meta(msg) => write!(f, "package metadata error: {msg}"),
            Self::AmbiguousFilm(msg) => write!(f, "{msg}"),
            Self::Process {
                program,
                status,
                stderr,
            } => write!(f, "{program} exited with {status}: {stderr}"),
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
