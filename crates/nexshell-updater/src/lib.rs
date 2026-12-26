pub mod apply;
pub mod crypto;
pub mod diff;
pub mod github;
pub mod log;
pub mod manifest;

pub use apply::{
    apply_incremental_update, apply_incremental_update_with_log, load_local_manifest, ApplyReport,
};
pub use crypto::{
    derive_public_key_b64, embedded_public_key_b64, generate_ed25519_keypair, sha256_bytes,
    sha256_file, sign_ed25519_manifest, verify_ed25519_signature, SignatureStatus,
    DEFAULT_EMBEDDED_PUBLIC_KEY_B64,
};
pub use diff::{compute_update_plan, UpdatePlan};
pub use github::{FetchedManifest, GitHubUpdateClient};
pub use log::{append_update_log, read_update_log, UpdateLogEntry, UpdateOutcome};
pub use manifest::{
    validate_relative_path, validate_url_syntax, ChangelogNotes, FallbackInstaller, FileEntry,
    LocalFileRecord, LocalManifest, UpdateError, UpdateManifest, UpdateResult,
    MANIFEST_SCHEMA_VERSION, MAX_UPDATE_FILE_BYTES,
};

use serde::{Deserialize, Serialize};

pub const DEFAULT_GITHUB_REPO: &str = "Aswany-dev/NexShell";
pub const DEFAULT_GITHUB_API: &str = "https://api.github.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterConfig {
    pub repo: String,
    pub api_base: String,
    /// Base64-encoded 32-byte Ed25519 verifying key embedded in production builds.
    pub public_key_b64: Option<String>,
    /// Strictly `false` in production; only tests or explicit local dev overrides may enable it.
    pub allow_unsigned: bool,
    /// Strictly `true` in production so plain HTTP endpoints are rejected.
    pub require_https: bool,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            repo: DEFAULT_GITHUB_REPO.to_string(),
            api_base: DEFAULT_GITHUB_API.to_string(),
            public_key_b64: Some(embedded_public_key_b64().to_string()),
            allow_unsigned: false,
            require_https: true,
        }
    }
}

impl UpdaterConfig {
    /// Creates a loopback-friendly configuration for automated tests against local mock servers.
    pub fn for_testing(
        api_base: impl Into<String>,
        repo: impl Into<String>,
        public_key_b64: Option<String>,
        allow_unsigned: bool,
    ) -> Self {
        Self {
            repo: repo.into(),
            api_base: api_base.into(),
            public_key_b64,
            allow_unsigned,
            require_https: false,
        }
    }
}
