use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crypto::{sha256_bytes, sha256_file};
use crate::diff::UpdatePlan;
use crate::github::GitHubUpdateClient;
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
    pub restart_required: bool,
}

/// Applies an incremental update atomically:
/// 1. Downloads ONLY added/modified files into `.nexshell-update-staging/<version>/`.
/// 2. Verifies EVERY staged file's SHA-256 BEFORE touching any live file.
/// 3. Backs up replaced/deleted files into `.nexshell-backup/<from_version>/`.
/// 4. Installs staged files (handling Windows running executable rename-swap), removes deleted files,
///    and verifies final SHA-256 on disk.
/// 5. Writes `installed-manifest.json` atomically.
/// 6. Automatically rolls back ALL changes if any step fails.
pub async fn apply_incremental_update(
    client: &GitHubUpdateClient,
    install_dir: &Path,
    plan: &UpdatePlan,
    remote_manifest: &UpdateManifest,
) -> UpdateResult<ApplyReport> {
    let UpdatePlan::Incremental {
        from_version,
        to_version,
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

    remote_manifest.validate()?;

    let to_download: Vec<&FileEntry> = added.iter().chain(modified.iter()).collect();
    let staging_dir = install_dir
        .join(".nexshell-update-staging")
        .join(to_version);
    let backup_dir = install_dir.join(".nexshell-backup").join(from_version);

    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)?;

    // Phase 1 & 2: Download and cryptographically verify every staged file
    let mut bytes_downloaded = 0u64;
    for entry in &to_download {
        validate_relative_path(&entry.path)?;
        let bytes = client.download_bytes(&entry.download_url).await?;
        let actual_hash = sha256_bytes(&bytes);
        if !actual_hash.eq_ignore_ascii_case(&entry.sha256) {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(UpdateError::HashMismatch {
                path: entry.path.clone(),
                expected: entry.sha256.clone(),
                actual: actual_hash,
            });
        }
        let staged_path = staging_dir.join(&entry.path);
        if let Some(parent) = staged_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&staged_path, &bytes)?;
        bytes_downloaded += bytes.len() as u64;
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
        Ok(restart_required) => Ok(ApplyReport {
            updated_to: to_version.clone(),
            files_downloaded: to_download.len(),
            files_removed: deleted.len(),
            bytes_downloaded,
            backup_dir: backup_dir.to_string_lossy().to_string(),
            restart_required,
        }),
        Err(e) => Err(e),
    }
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
    let mut restart_required = false;

    let apply_res: UpdateResult<()> = (|| {
        // Backup modified and deleted files before mutating live install directory
        for entry in modified {
            backup_one(install_dir, backup_dir, &entry.path)?;
            backed_up.push(entry.path.clone());
        }
        for rel in deleted {
            validate_relative_path(rel)?;
            if install_dir.join(rel).exists() {
                backup_one(install_dir, backup_dir, rel)?;
                backed_up.push(rel.clone());
            }
        }

        // Install modified and added files
        for entry in modified.iter().chain(added.iter()) {
            let src = staging_dir.join(&entry.path);
            let dst = install_dir.join(&entry.path);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }

            let is_new = !dst.exists();
            if !is_new && is_executable_path(&entry.path) {
                restart_required = true;
                // Windows running-exe swap: move live binary aside before placing replacement
                let old_aside = aside_path(&dst);
                if old_aside.exists() {
                    let _ = fs::remove_file(&old_aside);
                }
                fs::rename(&dst, &old_aside)?;
            }

            fs::copy(&src, &dst)?;
            if is_new {
                created_new.push(entry.path.clone());
            }

            #[cfg(unix)]
            if entry.executable {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&dst)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&dst, perms)?;
            }

            // Post-install integrity check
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
        // Automatic rollback: restore backed-up files and delete newly added files
        rollback(install_dir, backup_dir, &backed_up, &created_new);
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

fn rollback(install_dir: &Path, backup_dir: &Path, backed_up: &[String], created_new: &[String]) {
    for rel in created_new {
        let p = install_dir.join(rel);
        let _ = fs::remove_file(p);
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
