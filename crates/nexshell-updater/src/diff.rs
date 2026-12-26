use std::collections::BTreeSet;
use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::crypto::{sha256_file, SignatureStatus};
use crate::manifest::{
    ChangelogNotes, FallbackInstaller, FileEntry, LocalManifest, UpdateError, UpdateManifest,
    UpdateResult,
};

/// Result of diffing the installed app against a remote GitHub Release manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UpdatePlan {
    UpToDate {
        current_version: String,
    },
    Incremental {
        from_version: String,
        to_version: String,
        release_url: String,
        release_notes: String,
        changelog: ChangelogNotes,
        signature_status: SignatureStatus,
        added: Vec<FileEntry>,
        modified: Vec<FileEntry>,
        deleted: Vec<String>,
        unchanged_count: usize,
        download_bytes: u64,
        total_release_bytes: u64,
        bytes_saved: u64,
    },
    FullFallbackRequired {
        from_version: String,
        to_version: String,
        reason: String,
        release_url: String,
        release_notes: String,
        installer: Option<FallbackInstaller>,
    },
}

/// Computes the minimal file-level incremental update plan by inspecting SHA-256 digests on disk.
pub fn compute_update_plan(
    current_version: &str,
    install_dir: &Path,
    local_manifest: Option<&LocalManifest>,
    remote: &UpdateManifest,
    signature_status: SignatureStatus,
) -> UpdateResult<UpdatePlan> {
    remote.validate()?;

    let cur = Version::parse(current_version.trim_start_matches('v'))
        .map_err(|e| UpdateError::General(format!("invalid current version: {}", e)))?;
    let target = Version::parse(remote.version.trim_start_matches('v'))
        .map_err(|e| UpdateError::General(format!("invalid remote version: {}", e)))?;

    if target <= cur {
        return Ok(UpdatePlan::UpToDate {
            current_version: cur.to_string(),
        });
    }

    if let Some(min_inc_str) = &remote.min_incremental_version {
        let min_inc = Version::parse(min_inc_str.trim_start_matches('v'))
            .map_err(|e| UpdateError::General(format!("invalid min_incremental_version: {}", e)))?;
        if cur < min_inc {
            let reason = remote
                .fallback_installer
                .as_ref()
                .map(|i| i.reason.clone())
                .unwrap_or_else(|| {
                    format!(
                        "Major architecture update requires a full installer (minimum incremental version: v{}).",
                        min_inc
                    )
                });
            return Ok(UpdatePlan::FullFallbackRequired {
                from_version: cur.to_string(),
                to_version: target.to_string(),
                reason,
                release_url: remote.release_url.clone(),
                release_notes: remote.release_notes.clone(),
                installer: remote.fallback_installer.clone(),
            });
        }
    }

    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut unchanged_count = 0usize;
    let mut remote_paths = BTreeSet::new();
    let mut total_release_bytes = 0u64;
    let mut download_bytes = 0u64;

    for entry in &remote.files {
        remote_paths.insert(entry.path.clone());
        total_release_bytes += entry.size;
        let full_path = install_dir.join(&entry.path);
        if !full_path.exists() {
            download_bytes += entry.size;
            added.push(entry.clone());
        } else {
            // Always re-hash the local file on disk to guard against local drift or tampering.
            let actual_hash = sha256_file(&full_path)?;
            if actual_hash.eq_ignore_ascii_case(&entry.sha256) {
                unchanged_count += 1;
            } else {
                download_bytes += entry.size;
                modified.push(entry.clone());
            }
        }
    }

    let mut deleted = Vec::new();
    if let Some(local) = local_manifest {
        for old_path in local.files.keys() {
            if !remote_paths.contains(old_path) {
                deleted.push(old_path.clone());
            }
        }
    }

    let bytes_saved = total_release_bytes.saturating_sub(download_bytes);

    Ok(UpdatePlan::Incremental {
        from_version: cur.to_string(),
        to_version: target.to_string(),
        release_url: remote.release_url.clone(),
        release_notes: remote.release_notes.clone(),
        changelog: remote.changelog.clone(),
        signature_status,
        added,
        modified,
        deleted,
        unchanged_count,
        download_bytes,
        total_release_bytes,
        bytes_saved,
    })
}
