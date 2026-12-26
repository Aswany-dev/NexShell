use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::crypto::SignatureStatus;
use crate::manifest::UpdateResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateOutcome {
    Applied,
    RolledBack,
    Rejected,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateLogEntry {
    pub timestamp: String,
    pub from_version: String,
    pub to_version: String,
    pub signature_status: SignatureStatus,
    pub outcome: UpdateOutcome,
    pub files_downloaded: usize,
    pub files_removed: usize,
    pub bytes_downloaded: u64,
    pub detail: String,
}

impl UpdateLogEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn now(
        from_version: impl Into<String>,
        to_version: impl Into<String>,
        signature_status: SignatureStatus,
        outcome: UpdateOutcome,
        files_downloaded: usize,
        files_removed: usize,
        bytes_downloaded: u64,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            timestamp: Utc::now().to_rfc3339(),
            from_version: from_version.into(),
            to_version: to_version.into(),
            signature_status,
            outcome,
            files_downloaded,
            files_removed,
            bytes_downloaded,
            detail: detail.into(),
        }
    }
}

/// Appends one JSON-lines record describing an update attempt to `log_path`.
pub fn append_update_log(log_path: &Path, entry: &UpdateLogEntry) -> UpdateResult<()> {
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut line = serde_json::to_string(entry)
        .map_err(|e| crate::manifest::UpdateError::General(e.to_string()))?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    file.write_all(line.as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Reads all valid JSON-lines entries from `log_path` (returns empty vec if missing).
pub fn read_update_log(log_path: &Path) -> Vec<UpdateLogEntry> {
    let Ok(raw) = fs::read_to_string(log_path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| serde_json::from_str::<UpdateLogEntry>(line).ok())
        .collect()
}
