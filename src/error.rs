//! Errors returned to callers. Each has a stable machine code for JSON.

use std::path::PathBuf;

use crate::state::Rejection;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "no zwanenzang.toml found in {0} or any parent directory: name the tracker \
         with -C TRACKER_DIR or --tracker-url URL instead of changing directory"
    )]
    NotATracker(PathBuf),
    #[error("a tracker already exists at {0}")]
    AlreadyInitialized(PathBuf),
    #[error("{path}: {message}")]
    Config { path: PathBuf, message: String },
    #[error("{0}")]
    Rejected(Rejection),
    #[error("no ticket matches {0:?}")]
    UnknownTicket(String),
    #[error("{0:?} matches several tickets: {1}")]
    AmbiguousTicket(String, String),
    #[error("ticket has no document {0:?}")]
    UnknownDocument(String),
    #[error("blob {0} is missing or unreadable")]
    MissingBlob(String),
    #[error("{0}")]
    InvalidArgument(String),
    #[error("import source: {0}")]
    InvalidSource(String),
    #[error("repository aliases not declared in zwanenzang.toml: {0}")]
    UndeclaredRepo(String),
    #[error("{0} exists with different content")]
    DocConflict(PathBuf),
    #[error("{0}")]
    BranchExists(String),
    #[error("{0} is not the top of a git work tree")]
    NotARepository(PathBuf),
    #[error("{0} is inside the git work tree at {1}; a tracker is its own repository")]
    InsideRepository(PathBuf, PathBuf),
    #[error("{0} is inside the tracker clone; render outside it")]
    InsideTracker(PathBuf),
    #[error("{0} {1}; render replaces only files it generated")]
    RenderConflict(PathBuf, String),
    /// The message names the fix: the flag with the accepted names, or the
    /// clone's default.
    #[error("{0}")]
    ActorRequired(String),
    #[error("{0}")]
    UnknownActor(String),
    #[error("{0}")]
    ActorsNotConfigured(String),
    #[error("{0}")]
    GitIdentityMissing(String),
    #[error("{0}")]
    Git(String),
    #[error("{message}")]
    Sync { code: &'static str, message: String },
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Io { .. } => "io",
            Error::NotATracker(_) => "not-a-tracker",
            Error::AlreadyInitialized(_) => "already-initialized",
            Error::Config { .. } => "config",
            Error::Rejected(r) => r.code.as_str(),
            Error::UnknownTicket(_) => "unknown-ticket",
            Error::AmbiguousTicket(..) => "ambiguous-ticket",
            Error::UnknownDocument(_) => "unknown-document",
            Error::MissingBlob(_) => "missing-blob",
            Error::InvalidArgument(_) => "invalid-argument",
            Error::InvalidSource(_) => "invalid-source",
            Error::UndeclaredRepo(_) => "undeclared-repo",
            Error::DocConflict(_) => "doc-conflict",
            Error::BranchExists(_) => "branch-exists",
            Error::NotARepository(_) => "not-a-repository",
            Error::InsideRepository(..) => "inside-repository",
            Error::InsideTracker(_) => "inside-tracker",
            Error::RenderConflict(..) => "render-conflict",
            Error::ActorRequired(_) => "actor-required",
            Error::UnknownActor(_) => "unknown-actor",
            Error::ActorsNotConfigured(_) => "actors-not-configured",
            Error::GitIdentityMissing(_) => "git-identity-missing",
            Error::Git(_) => "git",
            Error::Sync { code, .. } => code,
        }
    }

    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
