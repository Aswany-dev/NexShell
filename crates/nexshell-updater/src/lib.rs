pub mod apply;
pub mod crypto;
pub mod diff;
pub mod github;
pub mod manifest;

pub use apply::{apply_incremental_update, load_local_manifest, ApplyReport};
pub use crypto::{
    sha256_bytes, sha256_file, sign_ed25519_manifest, verify_ed25519_signature, SignatureStatus,
};
pub use diff::{compute_update_plan, UpdatePlan};
pub use github::{FetchedManifest, GitHubUpdateClient};
pub use manifest::{
    validate_relative_path, ChangelogNotes, FallbackInstaller, FileEntry, LocalFileRecord,
    LocalManifest, UpdateError, UpdateManifest, UpdateResult, MANIFEST_SCHEMA_VERSION,
};

use serde::{Deserialize, Serialize};

pub const DEFAULT_GITHUB_REPO: &str = "Aswany-dev/NexShell";
pub const DEFAULT_GITHUB_API: &str = "https://api.github.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterConfig {
    pub repo: String,
    pub api_base: String,
    /// Optional base64-encoded Ed25519 verifying key embedded in signed official builds.
    pub public_key_b64: Option<String>,
    /// Permits unsigned manifests when no pinned signing key is configured (e.g. community forks).
    pub allow_unsigned: bool,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            repo: DEFAULT_GITHUB_REPO.to_string(),
            api_base: DEFAULT_GITHUB_API.to_string(),
            public_key_b64: None,
            allow_unsigned: true,
        }
    }
}
