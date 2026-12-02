use std::path::PathBuf;

/// A Sword lookup, syntax, or rendering failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid view name: {0}")]
    InvalidName(String),
    #[error("view not found: {0}")]
    NotFound(String),
    #[error("failed reading {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{template}:{line}:{column}: {message}")]
    Syntax {
        template: String,
        line: usize,
        column: usize,
        message: String,
    },
    #[error("{template}:{line}: {message}")]
    Render {
        template: String,
        line: usize,
        message: String,
    },
    /// A backend error whose original line is unavailable.
    #[error("{template}: {message}")]
    RenderUnlocated { template: String, message: String },
    /// The render succeeded but never reached an `@fragment` with the requested name.
    #[error("{template}: fragment `{fragment}` was not rendered")]
    FragmentNotFound { template: String, fragment: String },
    #[error("template dependency cycle: {0}")]
    Cycle(String),
    #[error("template dependency depth exceeds 64 at {0}")]
    DependencyDepth(String),
    #[error("view data contains a number outside the supported range: {0}")]
    Number(String),
    #[error("could not serialize view data: {0}")]
    Data(#[from] serde_json::Error),
}

impl Error {
    /// A short, data-free label for logs and metrics. It never contains template text,
    /// paths, or request data.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Error::InvalidName(_) => "invalid_name",
            Error::NotFound(_) => "not_found",
            Error::Io { .. } => "io",
            Error::Syntax { .. } => "syntax",
            Error::Render { .. } | Error::RenderUnlocated { .. } => "render",
            Error::FragmentNotFound { .. } => "fragment_not_found",
            Error::Cycle(_) => "cycle",
            Error::DependencyDepth(_) => "dependency_depth",
            Error::Number(_) | Error::Data(_) => "data",
        }
    }
}
