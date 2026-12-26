use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
/// Hard ceiling on any single update payload (256 MiB) to prevent disk/memory exhaustion.
pub const MAX_UPDATE_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("invalid manifest path '{path}': {reason}")]
    InvalidPath { path: String, reason: String },

    #[error("duplicate manifest path '{path}'")]
    DuplicatePath { path: String },

    #[error("file size mismatch for '{path}': expected {expected} bytes, got {actual} bytes")]
    SizeMismatch {
        path: String,
        expected: u64,
        actual: u64,
    },

    #[error("SHA-256 mismatch for '{path}': expected {expected}, got {actual}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("unexpected file detected in update staging: '{path}'")]
    UnexpectedFile { path: String },

    #[error("unsafe update URL '{url}': {reason}")]
    UnsafeUrl { url: String, reason: String },

    #[error("manifest signature verification failed: {0}")]
    InvalidSignature(String),

    #[error("manifest schema version {0} is unsupported (expected {MANIFEST_SCHEMA_VERSION})")]
    UnsupportedSchema(u32),

    #[error("network error: {0}")]
    Network(String),

    #[error("update error: {0}")]
    General(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type UpdateResult<T> = Result<T, UpdateError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    /// Relative POSIX path under the application install directory (e.g. `resources/content/level1_foundations.json`).
    pub path: String,
    /// Lowercase hex-encoded SHA-256 digest.
    pub sha256: String,
    /// Uncompressed file size in bytes.
    pub size: u64,
    /// Direct HTTPS download URL (usually a GitHub Release asset URL).
    pub download_url: String,
    /// Whether the executable bit should be set on Unix platforms.
    #[serde(default)]
    pub executable: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChangelogNotes {
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub improved: Vec<String>,
    #[serde(default)]
    pub fixed: Vec<String>,
    #[serde(default)]
    pub breaking: Vec<String>,
    #[serde(default)]
    pub security: Vec<String>,
    #[serde(default)]
    pub migration: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackInstaller {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub reason: String,
}

/// Versioned remote update manifest published alongside each GitHub Release.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub version: String,
    pub platform: String,
    pub release_url: String,
    pub published_at: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub changelog: ChangelogNotes,
    /// If the installed version is strictly older than this, require a full installer replacement.
    #[serde(default)]
    pub min_incremental_version: Option<String>,
    #[serde(default)]
    pub fallback_installer: Option<FallbackInstaller>,
    pub files: Vec<FileEntry>,
}

impl UpdateManifest {
    /// Validates schema version, semver string, unique safe paths, file sizes, digests, and URLs.
    pub fn validate(&self) -> UpdateResult<()> {
        if self.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(UpdateError::UnsupportedSchema(self.schema_version));
        }
        semver::Version::parse(self.version.trim_start_matches('v')).map_err(|e| {
            UpdateError::General(format!("invalid release version '{}': {}", self.version, e))
        })?;
        if let Some(min_v) = &self.min_incremental_version {
            semver::Version::parse(min_v.trim_start_matches('v')).map_err(|e| {
                UpdateError::General(format!(
                    "invalid min_incremental_version '{}': {}",
                    min_v, e
                ))
            })?;
        }
        let mut seen = BTreeSet::new();
        for entry in &self.files {
            validate_relative_path(&entry.path)?;
            if !seen.insert(entry.path.clone()) {
                return Err(UpdateError::DuplicatePath {
                    path: entry.path.clone(),
                });
            }
            if entry.size > MAX_UPDATE_FILE_BYTES {
                return Err(UpdateError::General(format!(
                    "file '{}' exceeds maximum allowed size ({} > {} bytes)",
                    entry.path, entry.size, MAX_UPDATE_FILE_BYTES
                )));
            }
            if entry.sha256.len() != 64 || !entry.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(UpdateError::General(format!(
                    "invalid SHA-256 digest for '{}'",
                    entry.path
                )));
            }
            validate_url_syntax(&entry.download_url)?;
        }
        Ok(())
    }
}

/// Validates basic URL scheme and rejects control characters or embedded userinfo credentials.
pub fn validate_url_syntax(url: &str) -> UpdateResult<()> {
    if url.chars().any(|c| c.is_control()) {
        return Err(UpdateError::UnsafeUrl {
            url: url.into(),
            reason: "contains control characters".into(),
        });
    }
    let rest = if let Some(r) = url.strip_prefix("https://") {
        r
    } else if let Some(r) = url.strip_prefix("http://") {
        r
    } else {
        return Err(UpdateError::UnsafeUrl {
            url: url.into(),
            reason: "only https:// or http:// URLs are supported".into(),
        });
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(UpdateError::UnsafeUrl {
            url: url.into(),
            reason: "invalid host or embedded credentials".into(),
        });
    }
    Ok(())
}

/// Persisted manifest of currently installed managed files (stored in the install directory).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalManifest {
    pub version: String,
    pub files: BTreeMap<String, LocalFileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFileRecord {
    pub sha256: String,
    pub size: u64,
}

impl LocalManifest {
    pub fn from_remote(remote: &UpdateManifest) -> Self {
        let mut files = BTreeMap::new();
        for f in &remote.files {
            files.insert(
                f.path.clone(),
                LocalFileRecord {
                    sha256: f.sha256.to_lowercase(),
                    size: f.size,
                },
            );
        }
        Self {
            version: remote.version.trim_start_matches('v').to_string(),
            files,
        }
    }
}

const RESERVED_TOP_LEVEL: &[&str] = &[
    ".nexshell-update-staging",
    ".nexshell-backup",
    "installed-manifest.json",
    "installed-manifest.json.tmp",
    "update-install.log",
];

const PROTECTED_TOP_LEVEL_DIRS: &[&str] = &["snapshots", "plugins"];

fn is_protected_user_data(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower == "progress.json"
        || lower == "settings.json"
        || lower == "custom_challenges.json"
        || (lower.starts_with("vfs_") && lower.ends_with(".json"))
        || (lower.starts_with("pkgs_") && lower.ends_with(".json"))
        || (lower.starts_with("session_") && lower.ends_with(".json"))
}

/// Strictly validates a manifest relative path, blocking traversal, absolutes, backslashes,
/// drive letters, null/control chars, reserved updater state paths, and user-data files.
pub fn validate_relative_path(path: &str) -> UpdateResult<()> {
    if path.is_empty() {
        return Err(UpdateError::InvalidPath {
            path: path.into(),
            reason: "path must not be empty".into(),
        });
    }
    if path.contains('\0') || path.chars().any(|c| c.is_control()) {
        return Err(UpdateError::InvalidPath {
            path: path.into(),
            reason: "contains null or control character".into(),
        });
    }
    if path.contains('\\') {
        return Err(UpdateError::InvalidPath {
            path: path.into(),
            reason: "must use POSIX forward slashes only".into(),
        });
    }
    if path.starts_with('/') {
        return Err(UpdateError::InvalidPath {
            path: path.into(),
            reason: "absolute paths are forbidden".into(),
        });
    }
    // Block Windows drive prefixes like C:
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(UpdateError::InvalidPath {
            path: path.into(),
            reason: "Windows drive prefixes are forbidden".into(),
        });
    }
    let segments: Vec<&str> = path.split('/').collect();
    for seg in &segments {
        if seg.is_empty() || *seg == "." || *seg == ".." {
            return Err(UpdateError::InvalidPath {
                path: path.into(),
                reason: "contains invalid traversal or empty segment".into(),
            });
        }
    }
    if let Some(first) = segments.first() {
        if RESERVED_TOP_LEVEL.contains(first) {
            return Err(UpdateError::InvalidPath {
                path: path.into(),
                reason: "targets reserved updater metadata or staging path".into(),
            });
        }
        let first_lower = first.to_ascii_lowercase();
        if PROTECTED_TOP_LEVEL_DIRS.contains(&first_lower.as_str()) {
            return Err(UpdateError::InvalidPath {
                path: path.into(),
                reason: "cannot overwrite protected user data directory".into(),
            });
        }
    }
    if let Some(file_name) = segments.last() {
        if is_protected_user_data(file_name) {
            return Err(UpdateError::InvalidPath {
                path: path.into(),
                reason: "cannot overwrite protected user data file".into(),
            });
        }
    }
    Ok(())
}
