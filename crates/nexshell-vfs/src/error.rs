use thiserror::Error;

/// Errors returned by virtual filesystem operations, formatted to match standard POSIX messages.
#[derive(Debug, Error)]
pub enum VfsError {
    #[error("{path}: No such file or directory")]
    NotFound { path: String },

    #[error("{path}: File exists")]
    AlreadyExists { path: String },

    #[error("{path}: Not a directory")]
    NotADirectory { path: String },

    #[error("{path}: Is a directory")]
    IsADirectory { path: String },

    #[error("{path}: Directory not empty")]
    DirectoryNotEmpty { path: String },

    #[error("{path}: Permission denied")]
    PermissionDenied { path: String },

    #[error("{path}: Too many levels of symbolic links")]
    SymlinkLoop { path: String },

    #[error("{path}: Invalid path")]
    InvalidPath { path: String },

    #[error("{path}: Read-only file system")]
    ReadOnlyFilesystem { path: String },

    #[error("{path}: No space left on device")]
    NoSpace { path: String },

    #[error("invalid mode: '{spec}'")]
    InvalidMode { spec: String },

    #[error("cannot remove '{path}': Refusing to operate recursively on '/'")]
    CannotRemoveRoot { path: String },

    #[error("{path}: Invalid cross-device or recursive target")]
    InvalidOperation { path: String, detail: String },

    #[error("persistence I/O error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for VfsError {
    fn from(err: std::io::Error) -> Self {
        VfsError::IoError(err.to_string())
    }
}

impl From<serde_json::Error> for VfsError {
    fn from(err: serde_json::Error) -> Self {
        VfsError::IoError(err.to_string())
    }
}

pub type VfsResult<T> = Result<T, VfsError>;
