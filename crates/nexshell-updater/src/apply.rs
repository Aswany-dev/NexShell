use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crypto::{sha256_bytes, sha256_file, SignatureStatus};
use crate::diff::UpdatePlan;
use crate::github::GitHubUpdateClient;
use crate::log::{append_update_log, UpdateLogEntry, UpdateOutcome};
use crate::manifest::{
    validate_relative_path, FileEntry, LocalManifest, UpdateError, UpdateManifest, UpdateResult,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyReport {
    pub updated_to: String,
    pub files_downloaded: usize,
    pub files_removed: usize,
    pub bytes_downloaded: u64,
    pub backup_dir: String,
    pub log_path: String,
    pub restart_required: bool,
}

/// Applies an incremental update atomically using `<install_dir>/update-install.log`.
pub async fn apply_incremental_update(
    client: &GitHubUpdateClient,
    install_dir: &Path,
    plan: &UpdatePlan,
    remote_manifest: &UpdateManifest,
) -> UpdateResult<ApplyReport> {
    let log_path = install_dir.join("update-install.log");
    apply_incremental_update_with_log(client, install_dir, &log_path, plan, remote_manifest).await
}

/// Applies an incremental update atomically with an explicit audit log path:
/// 1. Refuses unsigned/invalid plans whenever mandatory signature verification is active.
/// 2. Downloads ONLY added/modified files into `.nexshell-update-staging/<version>/`.
/// 3. Verifies exact file size AND SHA-256 hash on every downloaded and staged file.
/// 4. Rejects any unexpected file found inside staging and prevents symlink escapes.
/// 5. Backs up replaced/deleted files into `.nexshell-backup/<from_version>/`.
/// 6. Installs files (rename-swap for executables), checks post-apply size & hash,
///    and atomically writes `installed-manifest.json`.
/// 7. Automatically rolls back ALL changes (including partial new files & renamed executables) on failure.
///
/// Never executes any downloaded or staged file.
pub async fn apply_incremental_update_with_log(
    client: &GitHubUpdateClient,
    install_dir: &Path,
    log_path: &Path,
    plan: &UpdatePlan,
    remote_manifest: &UpdateManifest,
) -> UpdateResult<ApplyReport> {
    let UpdatePlan::Incremental {
        from_version,
        to_version,
        signature_status,
        added,
        modified,
        deleted,
        ..
    } = plan
    else {
        return Err(UpdateError::General(
            "cannot apply non-incremental update plan".into(),
        ));
    };

    if *signature_status != SignatureStatus::Verified && !client.allows_unsigned() {
        let msg = "refusing to apply update without verified Ed25519 signature";
        let _ = append_update_log(
            log_path,
            &UpdateLogEntry::now(
                from_version,
                to_version,
                signature_status.clone(),
                UpdateOutcome::Rejected,
                0,
                0,
                0,
                msg,
            ),
        );
        return Err(UpdateError::InvalidSignature(msg.into()));
    }

    if let Err(err) = remote_manifest.validate() {
        let _ = append_update_log(
            log_path,
            &UpdateLogEntry::now(
                from_version,
                to_version,
                signature_status.clone(),
                UpdateOutcome::Rejected,
                0,
                0,
                0,
                err.to_string(),
            ),
        );
        return Err(err);
    }

    let to_download: Vec<&FileEntry> = added.iter().chain(modified.iter()).collect();
    let expected_paths: BTreeSet<String> = to_download.iter().map(|e| e.path.clone()).collect();

    let staging_dir = install_dir
        .join(".nexshell-update-staging")
        .join(to_version);
    let backup_dir = install_dir.join(".nexshell-backup").join(from_version);

    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)?;

    // Phase 1 & 2: Download, verify exact byte size AND SHA-256 hash into isolated staging dir.
    let mut bytes_downloaded = 0u64;
    for entry in &to_download {
        if let Err(e) = validate_relative_path(&entry.path) {
            let _ = fs::remove_dir_all(&staging_dir);
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::Rejected,
                    0,
                    0,
                    bytes_downloaded,
                    e.to_string(),
                ),
            );
            return Err(e);
        }

        let bytes = match client.download_bytes(&entry.download_url).await {
            Ok(b) => b,
            Err(e) => {
                let _ = fs::remove_dir_all(&staging_dir);
                let _ = append_update_log(
                    log_path,
                    &UpdateLogEntry::now(
                        from_version,
                        to_version,
                        signature_status.clone(),
                        UpdateOutcome::Failed,
                        0,
                        0,
                        bytes_downloaded,
                        e.to_string(),
                    ),
                );
                return Err(e);
            }
        };

        let actual_size = bytes.len() as u64;
        if actual_size != entry.size {
            let _ = fs::remove_dir_all(&staging_dir);
            let err = UpdateError::SizeMismatch {
                path: entry.path.clone(),
                expected: entry.size,
                actual: actual_size,
            };
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::Rejected,
                    0,
                    0,
                    bytes_downloaded,
                    err.to_string(),
                ),
            );
            return Err(err);
        }

        let actual_hash = sha256_bytes(&bytes);
        if !actual_hash.eq_ignore_ascii_case(&entry.sha256) {
            let _ = fs::remove_dir_all(&staging_dir);
            let err = UpdateError::HashMismatch {
                path: entry.path.clone(),
                expected: entry.sha256.clone(),
                actual: actual_hash,
            };
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::Rejected,
                    0,
                    0,
                    bytes_downloaded,
                    err.to_string(),
                ),
            );
            return Err(err);
        }

        let staged_path = staging_dir.join(&entry.path);
        if let Some(parent) = staged_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&staged_path, &bytes)?;

        // Re-verify staged file size and digest on disk before moving forward.
        let disk_size = fs::metadata(&staged_path)?.len();
        let disk_hash = sha256_file(&staged_path)?;
        if disk_size != entry.size || !disk_hash.eq_ignore_ascii_case(&entry.sha256) {
            let _ = fs::remove_dir_all(&staging_dir);
            let err = UpdateError::HashMismatch {
                path: entry.path.clone(),
                expected: entry.sha256.clone(),
                actual: disk_hash,
            };
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::Failed,
                    0,
                    0,
                    bytes_downloaded,
                    err.to_string(),
                ),
            );
            return Err(err);
        }
        bytes_downloaded += actual_size;
    }

    // Reject any unexpected files present inside staging directory.
    if let Err(err) = reject_unexpected_staged_files(&staging_dir, &expected_paths) {
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = append_update_log(
            log_path,
            &UpdateLogEntry::now(
                from_version,
                to_version,
                signature_status.clone(),
                UpdateOutcome::Rejected,
                to_download.len(),
                0,
                bytes_downloaded,
                err.to_string(),
            ),
        );
        return Err(err);
    }

    // Apply phase with transactional rollback tracking
    let result = commit_staged_files(
        install_dir,
        &staging_dir,
        &backup_dir,
        added,
        modified,
        deleted,
        remote_manifest,
    );

    let _ = fs::remove_dir_all(&staging_dir);

    match result {
        Ok(restart_required) => {
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::Applied,
                    to_download.len(),
                    deleted.len(),
                    bytes_downloaded,
                    "incremental update verified and installed",
                ),
            );
            Ok(ApplyReport {
                updated_to: to_version.clone(),
                files_downloaded: to_download.len(),
                files_removed: deleted.len(),
                bytes_downloaded,
                backup_dir: backup_dir.to_string_lossy().to_string(),
                log_path: log_path.to_string_lossy().to_string(),
                restart_required,
            })
        }
        Err(e) => {
            let _ = append_update_log(
                log_path,
                &UpdateLogEntry::now(
                    from_version,
                    to_version,
                    signature_status.clone(),
                    UpdateOutcome::RolledBack,
                    to_download.len(),
                    deleted.len(),
                    bytes_downloaded,
                    e.to_string(),
                ),
            );
            Err(e)
        }
    }
}

/// Ensures no unexpected extra files exist inside the staging directory.
pub fn reject_unexpected_staged_files(
    staging_dir: &Path,
    expected_paths: &BTreeSet<String>,
) -> UpdateResult<()> {
    fn walk(root: &Path, dir: &Path, expected: &BTreeSet<String>) -> UpdateResult<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                return Err(UpdateError::UnexpectedFile { path: rel });
            }
            if meta.is_dir() {
                walk(root, &path, expected)?;
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                if !expected.contains(&rel) {
                    return Err(UpdateError::UnexpectedFile { path: rel });
                }
            }
        }
        Ok(())
    }

    if staging_dir.exists() {
        walk(staging_dir, staging_dir, expected_paths)?;
    }
    Ok(())
}

/// Rejects symlink traversal along any segment below `install_dir`.
fn ensure_no_symlink_escape(install_dir: &Path, rel: &str) -> UpdateResult<()> {
    validate_relative_path(rel)?;
    let mut cur = install_dir.to_path_buf();
    for seg in rel.split('/') {
        cur.push(seg);
        if let Ok(meta) = fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                return Err(UpdateError::InvalidPath {
                    path: rel.into(),
                    reason: "target or parent path is a symlink".into(),
                });
            }
        }
    }
    Ok(())
}

fn commit_staged_files(
    install_dir: &Path,
    staging_dir: &Path,
    backup_dir: &Path,
    added: &[FileEntry],
    modified: &[FileEntry],
    deleted: &[String],
    remote_manifest: &UpdateManifest,
) -> UpdateResult<bool> {
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(backup_dir);
    }
    fs::create_dir_all(backup_dir)?;

    let mut backed_up: Vec<String> = Vec::new();
    let mut created_new: Vec<String> = Vec::new();
    let mut renamed_aside: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut restart_required = false;

    let apply_res: UpdateResult<()> = (|| {
        // Backup modified and deleted files before mutating live install directory
        for entry in modified {
            ensure_no_symlink_escape(install_dir, &entry.path)?;
            backup_one(install_dir, backup_dir, &entry.path)?;
            backed_up.push(entry.path.clone());
        }
        for rel in deleted {
            ensure_no_symlink_escape(install_dir, rel)?;
            if install_dir.join(rel).exists() {
                backup_one(install_dir, backup_dir, rel)?;
                backed_up.push(rel.clone());
            }
        }

        // Install modified and added files
        for entry in modified.iter().chain(added.iter()) {
            ensure_no_symlink_escape(install_dir, &entry.path)?;
            let src = staging_dir.join(&entry.path);
            let dst = install_dir.join(&entry.path);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }

            let is_new = !dst.exists();
            if is_new {
                // Record before copy so partial writes are removed cleanly on rollback.
                created_new.push(entry.path.clone());
            } else if is_executable_path(&entry.path) {
                restart_required = true;
                // Windows running-exe swap: move live binary aside before placing replacement
                let old_aside = aside_path(&dst);
                if old_aside.exists() {
                    let _ = fs::remove_file(&old_aside);
                }
                fs::rename(&dst, &old_aside)?;
                renamed_aside.push((old_aside, dst.clone()));
            }

            fs::copy(&src, &dst)?;

            #[cfg(unix)]
            if entry.executable {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&dst)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&dst, perms)?;
            }

            // Post-install size + integrity check
            let final_size = fs::metadata(&dst)?.len();
            if final_size != entry.size {
                return Err(UpdateError::SizeMismatch {
                    path: entry.path.clone(),
                    expected: entry.size,
                    actual: final_size,
                });
            }
            let final_hash = sha256_file(&dst)?;
            if !final_hash.eq_ignore_ascii_case(&entry.sha256) {
                return Err(UpdateError::HashMismatch {
                    path: entry.path.clone(),
                    expected: entry.sha256.clone(),
                    actual: final_hash,
                });
            }
        }

        // Remove deleted files
        for rel in deleted {
            let target = install_dir.join(rel);
            if target.exists() {
                fs::remove_file(&target)?;
            }
        }

        // Atomically persist new installed-manifest.json
        let local = LocalManifest::from_remote(remote_manifest);
        let manifest_path = install_dir.join("installed-manifest.json");
        let tmp = install_dir.join("installed-manifest.json.tmp");
        let data =
            serde_json::to_vec_pretty(&local).map_err(|e| UpdateError::General(e.to_string()))?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &manifest_path)?;

        Ok(())
    })();

    if let Err(err) = apply_res {
        // Automatic rollback: restore renamed binaries, backed-up files, and remove new files.
        rollback(
            install_dir,
            backup_dir,
            &backed_up,
            &created_new,
            &renamed_aside,
        );
        return Err(UpdateError::General(format!(
            "update failed and was rolled back safely: {}",
            err
        )));
    }

    Ok(restart_required)
}

fn backup_one(install_dir: &Path, backup_dir: &Path, rel: &str) -> UpdateResult<()> {
    let src = install_dir.join(rel);
    if !src.exists() {
        return Ok(());
    }
    let dst = backup_dir.join(rel);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&src, &dst)?;
    Ok(())
}

fn rollback(
    install_dir: &Path,
    backup_dir: &Path,
    backed_up: &[String],
    created_new: &[String],
    renamed_aside: &[(PathBuf, PathBuf)],
) {
    for rel in created_new {
        let p = install_dir.join(rel);
        if p.is_file() {
            let _ = fs::remove_file(p);
        }
    }
    for (aside, orig) in renamed_aside {
        if aside.exists() {
            let _ = fs::remove_file(orig);
            if fs::rename(aside, orig).is_err() {
                let _ = fs::copy(aside, orig);
                let _ = fs::remove_file(aside);
            }
        }
    }
    for rel in backed_up {
        let bkp = backup_dir.join(rel);
        let dst = install_dir.join(rel);
        if bkp.exists() {
            if let Some(parent) = dst.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::copy(&bkp, &dst);
        }
    }
}

fn is_executable_path(rel: &str) -> bool {
    rel.ends_with(".exe") || rel == "nexshell"
}

fn aside_path(dst: &Path) -> PathBuf {
    let name = dst
        .file_name()
        .map(|n| format!("{}.nexshell-old", n.to_string_lossy()))
        .unwrap_or_else(|| "nexshell.nexshell-old".into());
    dst.with_file_name(name)
}

/// Loads `installed-manifest.json` from `install_dir` if present.
pub fn load_local_manifest(install_dir: &Path) -> Option<LocalManifest> {
    let bytes = fs::read(install_dir.join("installed-manifest.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}
