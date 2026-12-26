use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::perms::Mode;

/// Unique inode identifier within the virtual filesystem arena.
pub type NodeId = u64;

/// Serde module encoding arbitrary byte slices as base64 strings for lossless JSON persistence.
mod base64_bytes {
    use super::*;

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let encoded = String::deserialize(d)?;
        BASE64.decode(encoded).map_err(serde::de::Error::custom)
    }
}

/// Simulated special character devices under `/dev`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Null,
    Zero,
    Random,
    Urandom,
    Tty,
}

/// Simulated read-only virtual files under `/proc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcKind {
    CpuInfo,
    MemInfo,
    Uptime,
    Version,
    LoadAvg,
    OsType,
    Partitions,
}

/// Node payload stored in the VFS arena.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeKind {
    Directory {
        children: BTreeMap<String, NodeId>,
    },
    File {
        #[serde(with = "base64_bytes")]
        data: Vec<u8>,
    },
    Symlink {
        target: String,
    },
    Device(DeviceKind),
    ProcVirtual(ProcKind),
    SysVirtual(String),
}

impl NodeKind {
    pub fn is_dir(&self) -> bool {
        matches!(self, NodeKind::Directory { .. })
    }

    pub fn is_file(&self) -> bool {
        matches!(self, NodeKind::File { .. })
    }

    pub fn is_symlink(&self) -> bool {
        matches!(self, NodeKind::Symlink { .. })
    }

    pub fn size_bytes(&self) -> usize {
        match self {
            NodeKind::Directory { .. } => 4096,
            NodeKind::File { data } => data.len(),
            NodeKind::Symlink { target } => target.len(),
            NodeKind::Device(_) | NodeKind::ProcVirtual(_) => 0,
            NodeKind::SysVirtual(s) => s.len(),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            NodeKind::Directory { .. } => "directory",
            NodeKind::File { .. } => "regular file",
            NodeKind::Symlink { .. } => "symbolic link",
            NodeKind::Device(_) => "character special file",
            NodeKind::ProcVirtual(_) | NodeKind::SysVirtual(_) => "regular file",
        }
    }
}

/// POSIX metadata for a virtual filesystem node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metadata {
    pub mode: Mode,
    pub uid: u32,
    pub gid: u32,
    pub owner: String,
    pub group: String,
    pub created_at: i64,
    pub modified_at: i64,
    pub accessed_at: i64,
}

impl Metadata {
    pub fn new(mode: Mode, uid: u32, gid: u32, owner: &str, group: &str, now: i64) -> Self {
        Self {
            mode,
            uid,
            gid,
            owner: owner.to_string(),
            group: group.to_string(),
            created_at: now,
            modified_at: now,
            accessed_at: now,
        }
    }
}

/// A single inode entry stored in the VFS arena.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsNode {
    pub id: NodeId,
    pub kind: NodeKind,
    pub meta: Metadata,
}

/// Read-only directory listing entry returned by `Vfs::list_dir`.
#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub id: NodeId,
    pub kind: NodeKind,
    pub meta: Metadata,
}

/// Read-only file stat summary returned by `Vfs::stat` / `Vfs::lstat`.
#[derive(Debug, Clone)]
pub struct StatInfo {
    pub id: NodeId,
    pub path: String,
    pub kind: NodeKind,
    pub meta: Metadata,
    pub nlink: usize,
}
