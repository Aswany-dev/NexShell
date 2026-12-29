use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::error::{VfsError, VfsResult};
use crate::node::{DeviceKind, DirEntry, FsNode, Metadata, NodeId, NodeKind, ProcKind, StatInfo};
use crate::path::{normalize_absolute, normalize_path, split_parent_name};
use crate::perms::{can_exec, can_read, can_write, parse_chmod, Mode, UserContext};

const MAX_SYMLINK_DEPTH: usize = 40;

/// Single filesystem operation captured when opt-in execution tracing is enabled.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VfsAccessEvent {
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub detail: Option<String>,
}

/// Persistent, host-isolated virtual Linux filesystem backed by an inode arena.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vfs {
    nodes: BTreeMap<NodeId, FsNode>,
    next_id: NodeId,
    root_id: NodeId,
    pub distro_id: String,
    pub distro_label: String,
    pub hostname: String,
    pub created_at: i64,
    #[serde(default)]
    max_bytes: Option<u64>,
    #[serde(skip)]
    access_log: Option<Vec<VfsAccessEvent>>,
}

impl Vfs {
    /// Creates an empty virtual filesystem containing only `/` (mode `0755`, owned by `root:root`).
    pub fn new(distro_id: &str, distro_label: &str, hostname: &str) -> Self {
        let now = Utc::now().timestamp();
        let root_id = 1;
        let mut nodes = BTreeMap::new();
        nodes.insert(
            root_id,
            FsNode {
                id: root_id,
                kind: NodeKind::Directory {
                    children: BTreeMap::new(),
                },
                meta: Metadata::new(Mode::new(0o755), 0, 0, "root", "root", now),
            },
        );
        Self {
            nodes,
            next_id: 2,
            root_id,
            distro_id: distro_id.to_string(),
            distro_label: distro_label.to_string(),
            hostname: hostname.to_string(),
            created_at: now,
            max_bytes: None,
            access_log: None,
        }
    }

    /// Enables opt-in VFS access recording for command visualization (zero overhead when disabled).
    pub fn start_access_recording(&mut self) {
        self.access_log = Some(Vec::new());
    }

    /// Stops opt-in VFS access recording and returns any captured events.
    pub fn stop_access_recording(&mut self) -> Vec<VfsAccessEvent> {
        self.access_log.take().unwrap_or_default()
    }

    /// Drains captured access events while keeping recording enabled if active.
    pub fn take_access_log(&mut self) -> Vec<VfsAccessEvent> {
        match self.access_log.as_mut() {
            Some(log) => std::mem::take(log),
            None => Vec::new(),
        }
    }

    /// Records a VFS access event if recording is currently active.
    pub fn record_access(&mut self, kind: &str, path: &str, detail: Option<String>) {
        if let Some(log) = self.access_log.as_mut() {
            if log.len() < 128 {
                log.push(VfsAccessEvent {
                    kind: kind.to_string(),
                    path: path.to_string(),
                    detail,
                });
            }
        }
    }

    /// Sets an optional simulated disk capacity limit in bytes (`None` means unlimited).
    pub fn set_max_bytes(&mut self, max_bytes: Option<u64>) {
        self.max_bytes = max_bytes;
    }

    /// Returns the configured simulated disk capacity limit in bytes, if any.
    pub fn max_bytes(&self) -> Option<u64> {
        self.max_bytes
    }

    fn check_quota(&self, delta_bytes: u64, path: &str) -> VfsResult<()> {
        if let Some(limit) = self.max_bytes {
            if delta_bytes > 0 {
                let used = self.disk_usage_id(self.root_id);
                if used.saturating_add(delta_bytes) > limit {
                    return Err(VfsError::NoSpace {
                        path: path.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Looks up simulated UID and GID from `/etc/passwd` and `/etc/group` with standard fallbacks.
    pub fn lookup_uid_gid(&self, user: &str, group: Option<&str>) -> (u32, u32) {
        let fallback_uid = |name: &str| match name {
            "root" => 0,
            "www-data" => 33,
            "nobody" | "nogroup" => 65534,
            _ => 1000,
        };
        let root = UserContext::root();
        let passwd_uid = self
            .read_to_string("/", "/etc/passwd", &root)
            .ok()
            .and_then(|text| {
                text.lines().find_map(|line| {
                    let mut parts = line.split(':');
                    let name = parts.next()?;
                    let _pw = parts.next()?;
                    let uid: u32 = parts.next()?.parse().ok()?;
                    let gid: u32 = parts.next()?.parse().ok()?;
                    if name == user {
                        Some((uid, gid))
                    } else {
                        None
                    }
                })
            });
        let (uid, default_gid) = passwd_uid.unwrap_or_else(|| {
            let id = fallback_uid(user);
            (id, id)
        });
        let gid = if let Some(gname) = group {
            self.read_to_string("/", "/etc/group", &root)
                .ok()
                .and_then(|text| {
                    text.lines().find_map(|line| {
                        let mut parts = line.split(':');
                        let name = parts.next()?;
                        let _pw = parts.next()?;
                        let gid: u32 = parts.next()?.parse().ok()?;
                        if name == gname {
                            Some(gid)
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or_else(|| fallback_uid(gname))
        } else {
            default_gid
        };
        (uid, gid)
    }

    fn alloc_id(&mut self) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn now() -> i64 {
        Utc::now().timestamp()
    }

    /// Resolves a path relative to `cwd`, following intermediate symlinks (and optionally the final component).
    pub fn resolve(
        &self,
        cwd: &str,
        path: &str,
        follow_final: bool,
    ) -> VfsResult<(NodeId, String)> {
        let start = normalize_path(cwd, path);
        self.resolve_abs(&start, follow_final, 0)
    }

    fn resolve_abs(
        &self,
        abs_path: &str,
        follow_final: bool,
        depth: usize,
    ) -> VfsResult<(NodeId, String)> {
        if depth > MAX_SYMLINK_DEPTH {
            return Err(VfsError::SymlinkLoop {
                path: abs_path.to_string(),
            });
        }
        let norm = normalize_absolute(abs_path);
        if norm == "/" {
            return Ok((self.root_id, "/".to_string()));
        }

        let parts: Vec<&str> = norm.trim_start_matches('/').split('/').collect();
        let mut current = self.root_id;
        let mut resolved_parts: Vec<String> = Vec::new();

        for (idx, part) in parts.iter().enumerate() {
            let is_last = idx + 1 == parts.len();
            let node = self
                .nodes
                .get(&current)
                .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?;
            let child_id = match &node.kind {
                NodeKind::Directory { children } => *children
                    .get(*part)
                    .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?,
                _ => {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{}", resolved_parts.join("/")),
                    });
                }
            };

            let child_node = self
                .nodes
                .get(&child_id)
                .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?;

            if let NodeKind::Symlink { target } = &child_node.kind {
                if !is_last || follow_final {
                    let base = if resolved_parts.is_empty() {
                        "/".to_string()
                    } else {
                        format!("/{}", resolved_parts.join("/"))
                    };
                    let mut next = if target.starts_with('/') {
                        target.clone()
                    } else {
                        normalize_path(&base, target)
                    };
                    if !is_last {
                        let rest = parts[idx + 1..].join("/");
                        next = format!("{}/{}", next.trim_end_matches('/'), rest);
                    }
                    return self.resolve_abs(&next, follow_final, depth + 1);
                }
            }

            resolved_parts.push((*part).to_string());
            current = child_id;
        }

        Ok((current, format!("/{}", resolved_parts.join("/"))))
    }

    /// Resolves a path relative to `cwd` while enforcing intermediate directory `+x` traverse permission for `user`.
    pub fn resolve_checked(
        &self,
        cwd: &str,
        path: &str,
        follow_final: bool,
        user: &UserContext,
    ) -> VfsResult<(NodeId, String)> {
        let start = normalize_path(cwd, path);
        self.resolve_abs_checked(&start, follow_final, 0, user)
    }

    fn resolve_abs_checked(
        &self,
        abs_path: &str,
        follow_final: bool,
        depth: usize,
        user: &UserContext,
    ) -> VfsResult<(NodeId, String)> {
        if user.is_root() {
            return self.resolve_abs(abs_path, follow_final, depth);
        }
        if depth > MAX_SYMLINK_DEPTH {
            return Err(VfsError::SymlinkLoop {
                path: abs_path.to_string(),
            });
        }
        let norm = normalize_absolute(abs_path);
        if norm == "/" {
            return Ok((self.root_id, "/".to_string()));
        }

        let parts: Vec<&str> = norm.trim_start_matches('/').split('/').collect();
        let mut current = self.root_id;
        let mut resolved_parts: Vec<String> = Vec::new();

        for (idx, part) in parts.iter().enumerate() {
            let is_last = idx + 1 == parts.len();
            let node = self
                .nodes
                .get(&current)
                .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?;
            let child_id = match &node.kind {
                NodeKind::Directory { children } => {
                    if !can_exec(
                        user,
                        node.meta.mode,
                        node.meta.uid,
                        node.meta.gid,
                        &node.meta.group,
                    ) {
                        return Err(VfsError::PermissionDenied { path: norm.clone() });
                    }
                    *children
                        .get(*part)
                        .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?
                }
                _ => {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{}", resolved_parts.join("/")),
                    });
                }
            };

            let child_node = self
                .nodes
                .get(&child_id)
                .ok_or_else(|| VfsError::NotFound { path: norm.clone() })?;

            if let NodeKind::Symlink { target } = &child_node.kind {
                if !is_last || follow_final {
                    let base = if resolved_parts.is_empty() {
                        "/".to_string()
                    } else {
                        format!("/{}", resolved_parts.join("/"))
                    };
                    let mut next = if target.starts_with('/') {
                        target.clone()
                    } else {
                        normalize_path(&base, target)
                    };
                    if !is_last {
                        let rest = parts[idx + 1..].join("/");
                        next = format!("{}/{}", next.trim_end_matches('/'), rest);
                    }
                    return self.resolve_abs_checked(&next, follow_final, depth + 1, user);
                }
            }

            resolved_parts.push((*part).to_string());
            current = child_id;
        }

        Ok((current, format!("/{}", resolved_parts.join("/"))))
    }

    /// Resolves parent directory while ensuring `user` has traverse permission on traversed directories.
    fn resolve_parent_checked(
        &self,
        cwd: &str,
        path: &str,
        user: &UserContext,
    ) -> VfsResult<(NodeId, String, String)> {
        let abs = normalize_path(cwd, path);
        if abs == "/" {
            return Err(VfsError::InvalidPath { path: abs });
        }
        let (parent_path, name) = split_parent_name(&abs);
        let (parent_id, resolved_parent) = self.resolve_abs_checked(&parent_path, true, 0, user)?;
        let parent_node = self
            .nodes
            .get(&parent_id)
            .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?;
        if !parent_node.kind.is_dir() {
            return Err(VfsError::NotADirectory {
                path: resolved_parent,
            });
        }
        if !can_exec(
            user,
            parent_node.meta.mode,
            parent_node.meta.uid,
            parent_node.meta.gid,
            &parent_node.meta.group,
        ) {
            return Err(VfsError::PermissionDenied { path: abs });
        }
        Ok((parent_id, resolved_parent, name))
    }

    fn require_sticky_delete_ok(
        &self,
        parent_id: NodeId,
        child_id: NodeId,
        path: &str,
        user: &UserContext,
    ) -> VfsResult<()> {
        if user.is_root() {
            return Ok(());
        }
        let parent = self
            .nodes
            .get(&parent_id)
            .ok_or_else(|| VfsError::NotFound {
                path: path.to_string(),
            })?;
        if parent.meta.mode.bits() & 0o1000 != 0 {
            let child = self
                .nodes
                .get(&child_id)
                .ok_or_else(|| VfsError::NotFound {
                    path: path.to_string(),
                })?;
            if user.uid != parent.meta.uid && user.uid != child.meta.uid {
                return Err(VfsError::PermissionDenied {
                    path: path.to_string(),
                });
            }
        }
        Ok(())
    }

    fn require_dir_write(&self, dir_id: NodeId, path: &str, user: &UserContext) -> VfsResult<()> {
        let node = self.nodes.get(&dir_id).ok_or_else(|| VfsError::NotFound {
            path: path.to_string(),
        })?;
        if !can_write(
            user,
            node.meta.mode,
            node.meta.uid,
            node.meta.gid,
            &node.meta.group,
        ) || !can_exec(
            user,
            node.meta.mode,
            node.meta.uid,
            node.meta.gid,
            &node.meta.group,
        ) {
            return Err(VfsError::PermissionDenied {
                path: path.to_string(),
            });
        }
        Ok(())
    }

    fn render_proc(&self, kind: ProcKind) -> String {
        match kind {
            ProcKind::CpuInfo => {
                "processor\t: 0\n\
                 vendor_id\t: GenuineNexSim\n\
                 model name\t: NexShell Virtual vCPU @ 3.20GHz\n\
                 cpu MHz\t\t: 3200.000\n\
                 cache size\t: 8192 KB\n\
                 cpu cores\t: 4\n\
                 bogomips\t: 6400.00\n\
                 flags\t\t: fpu sse sse2 sse4_2 avx2 aes (simulated)\n"
                    .to_string()
            }
            ProcKind::MemInfo => {
                "MemTotal:        8192000 kB\n\
                 MemFree:         5312400 kB\n\
                 MemAvailable:    6489120 kB\n\
                 Buffers:          318400 kB\n\
                 Cached:          1248000 kB\n\
                 SwapTotal:       2097152 kB\n\
                 SwapFree:        2097152 kB\n"
                    .to_string()
            }
            ProcKind::Uptime => {
                let elapsed = (Self::now() - self.created_at).max(12) as f64 + 142.37;
                format!("{:.2} {:.2}\n", elapsed, elapsed * 3.4)
            }
            ProcKind::Version => {
                format!(
                    "Linux version 6.8.0-nexsim ({}) (gcc 13.2.0, simulated) #1 SMP PREEMPT_DYNAMIC\n",
                    self.distro_label
                )
            }
            ProcKind::LoadAvg => "0.18 0.24 0.19 1/182 1420\n".to_string(),
            ProcKind::OsType => "Linux\n".to_string(),
            ProcKind::Partitions => {
                "major minor  #blocks  name\n\n   8        0   52428800 sda\n   8        1   50331648 sda1\n   8        2    2097152 sda2\n"
                    .to_string()
            }
        }
    }

    /// Creates a single directory; returns error if parent missing or target exists.
    pub fn mkdir(
        &mut self,
        cwd: &str,
        path: &str,
        mode: Mode,
        user: &UserContext,
    ) -> VfsResult<NodeId> {
        let abs = normalize_path(cwd, path);
        let (parent_id, _parent_path, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;

        if let Some(NodeKind::Directory { children }) = self.nodes.get(&parent_id).map(|n| &n.kind)
        {
            if children.contains_key(&name) {
                return Err(VfsError::AlreadyExists { path: abs });
            }
        }

        let now = Self::now();
        let primary_group = user
            .groups
            .first()
            .map(String::as_str)
            .unwrap_or(&user.username);
        let id = self.alloc_id();
        self.nodes.insert(
            id,
            FsNode {
                id,
                kind: NodeKind::Directory {
                    children: BTreeMap::new(),
                },
                meta: Metadata::new(mode, user.uid, user.gid, &user.username, primary_group, now),
            },
        );
        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.insert(name, id);
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.meta.modified_at = now;
        }
        self.record_access("mkdir", &abs, None);
        Ok(id)
    }

    /// Creates a directory and any missing parent directories (`mkdir -p`).
    pub fn mkdir_all(
        &mut self,
        cwd: &str,
        path: &str,
        mode: Mode,
        user: &UserContext,
    ) -> VfsResult<NodeId> {
        let abs = normalize_path(cwd, path);
        if abs == "/" {
            return Ok(self.root_id);
        }
        let mut current = self.root_id;
        let mut built = String::new();
        for seg in abs.trim_start_matches('/').split('/') {
            built.push('/');
            built.push_str(seg);
            let existing = match self.nodes.get(&current) {
                Some(node) => match &node.kind {
                    NodeKind::Directory { children } => {
                        if !can_exec(
                            user,
                            node.meta.mode,
                            node.meta.uid,
                            node.meta.gid,
                            &node.meta.group,
                        ) {
                            return Err(VfsError::PermissionDenied { path: built });
                        }
                        children.get(seg).copied()
                    }
                    _ => return Err(VfsError::NotADirectory { path: built }),
                },
                None => return Err(VfsError::NotADirectory { path: built }),
            };
            if let Some(child_id) = existing {
                let kind = &self.nodes[&child_id].kind;
                if matches!(kind, NodeKind::Symlink { .. }) {
                    let (target_id, _) = self.resolve_abs_checked(&built, true, 0, user)?;
                    if !self.nodes[&target_id].kind.is_dir() {
                        return Err(VfsError::NotADirectory { path: built });
                    }
                    current = target_id;
                } else if kind.is_dir() {
                    current = child_id;
                } else {
                    return Err(VfsError::NotADirectory { path: built });
                }
            } else {
                self.require_dir_write(current, &built, user)?;
                let now = Self::now();
                let primary_group = user
                    .groups
                    .first()
                    .map(String::as_str)
                    .unwrap_or(&user.username);
                let id = self.alloc_id();
                self.nodes.insert(
                    id,
                    FsNode {
                        id,
                        kind: NodeKind::Directory {
                            children: BTreeMap::new(),
                        },
                        meta: Metadata::new(
                            mode,
                            user.uid,
                            user.gid,
                            &user.username,
                            primary_group,
                            now,
                        ),
                    },
                );
                if let Some(NodeKind::Directory { children }) =
                    self.nodes.get_mut(&current).map(|n| &mut n.kind)
                {
                    children.insert(seg.to_string(), id);
                }
                self.record_access("mkdir", &built, None);
                current = id;
            }
        }
        Ok(current)
    }

    /// Inserts a simulated character device node (used during distro bootstrap).
    pub fn create_device(
        &mut self,
        path: &str,
        device: DeviceKind,
        mode: Mode,
    ) -> VfsResult<NodeId> {
        let root = UserContext::root();
        self.insert_special(path, NodeKind::Device(device), mode, &root)
    }

    /// Inserts a simulated `/proc` virtual node.
    pub fn create_proc_file(&mut self, path: &str, proc_kind: ProcKind) -> VfsResult<NodeId> {
        let root = UserContext::root();
        self.insert_special(
            path,
            NodeKind::ProcVirtual(proc_kind),
            Mode::new(0o444),
            &root,
        )
    }

    /// Inserts a simulated `/sys` virtual node.
    pub fn create_sys_file(&mut self, path: &str, content: &str) -> VfsResult<NodeId> {
        let root = UserContext::root();
        self.insert_special(
            path,
            NodeKind::SysVirtual(content.to_string()),
            Mode::new(0o444),
            &root,
        )
    }

    fn insert_special(
        &mut self,
        abs_path: &str,
        kind: NodeKind,
        mode: Mode,
        user: &UserContext,
    ) -> VfsResult<NodeId> {
        let (parent_id, _parent, name) = self.resolve_parent_checked("/", abs_path, user)?;
        let now = Self::now();
        let id = self.alloc_id();
        self.nodes.insert(
            id,
            FsNode {
                id,
                kind,
                meta: Metadata::new(
                    mode,
                    user.uid,
                    user.gid,
                    &user.username,
                    &user.username,
                    now,
                ),
            },
        );
        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.insert(name, id);
        }
        Ok(id)
    }

    /// Writes bytes to a file (creating or truncating it). Honors `/dev/null` and permission checks.
    pub fn write_file(
        &mut self,
        cwd: &str,
        path: &str,
        data: &[u8],
        user: &UserContext,
    ) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        let existing = match self.resolve_abs_checked(&abs, true, 0, user) {
            Ok(pair) => Some(pair),
            Err(VfsError::NotFound { .. }) => None,
            Err(e) => return Err(e),
        };
        if let Some((existing_id, resolved)) = existing {
            let now = Self::now();
            let node = self
                .nodes
                .get(&existing_id)
                .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?;
            match &node.kind {
                NodeKind::Directory { .. } => {
                    return Err(VfsError::IsADirectory { path: resolved })
                }
                NodeKind::Device(DeviceKind::Null) => {
                    self.record_access(
                        "write",
                        &resolved,
                        Some(format!("{} bytes (device)", data.len())),
                    );
                    return Ok(());
                }
                NodeKind::Device(_) => {
                    self.record_access(
                        "write",
                        &resolved,
                        Some(format!("{} bytes (device)", data.len())),
                    );
                    return Ok(());
                }
                NodeKind::ProcVirtual(_) | NodeKind::SysVirtual(_) => {
                    return Err(VfsError::ReadOnlyFilesystem { path: resolved });
                }
                NodeKind::File { data: existing } => {
                    if !can_write(
                        user,
                        node.meta.mode,
                        node.meta.uid,
                        node.meta.gid,
                        &node.meta.group,
                    ) {
                        return Err(VfsError::PermissionDenied { path: resolved });
                    }
                    let delta = (data.len() as u64).saturating_sub(existing.len() as u64);
                    self.check_quota(delta, &resolved)?;
                }
                NodeKind::Symlink { .. } => {}
            }
            if let Some(target) = self.nodes.get_mut(&existing_id) {
                target.kind = NodeKind::File {
                    data: data.to_vec(),
                };
                target.meta.modified_at = now;
            }
            self.record_access("write", &resolved, Some(format!("{} bytes", data.len())));
            return Ok(());
        }

        let (parent_id, _parent_path, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;
        self.check_quota(data.len() as u64, &abs)?;
        let now = Self::now();
        let primary_group = user
            .groups
            .first()
            .map(String::as_str)
            .unwrap_or(&user.username);
        let id = self.alloc_id();
        self.nodes.insert(
            id,
            FsNode {
                id,
                kind: NodeKind::File {
                    data: data.to_vec(),
                },
                meta: Metadata::new(
                    Mode::new(0o644),
                    user.uid,
                    user.gid,
                    &user.username,
                    primary_group,
                    now,
                ),
            },
        );
        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.insert(name, id);
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.meta.modified_at = now;
        }
        self.record_access("create", &abs, Some(format!("{} bytes", data.len())));
        Ok(())
    }

    /// Appends bytes to a file (creating it if missing).
    pub fn append_file(
        &mut self,
        cwd: &str,
        path: &str,
        data: &[u8],
        user: &UserContext,
    ) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        let existing = match self.resolve_abs_checked(&abs, true, 0, user) {
            Ok(pair) => Some(pair),
            Err(VfsError::NotFound { .. }) => None,
            Err(e) => return Err(e),
        };
        if let Some((existing_id, resolved)) = existing {
            let now = Self::now();
            let node = self
                .nodes
                .get(&existing_id)
                .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?;
            match &node.kind {
                NodeKind::Directory { .. } => {
                    return Err(VfsError::IsADirectory { path: resolved })
                }
                NodeKind::Device(_) => {
                    self.record_access(
                        "append",
                        &resolved,
                        Some(format!("+{} bytes (device)", data.len())),
                    );
                    return Ok(());
                }
                NodeKind::ProcVirtual(_) | NodeKind::SysVirtual(_) => {
                    return Err(VfsError::ReadOnlyFilesystem { path: resolved });
                }
                NodeKind::File { .. } => {
                    if !can_write(
                        user,
                        node.meta.mode,
                        node.meta.uid,
                        node.meta.gid,
                        &node.meta.group,
                    ) {
                        return Err(VfsError::PermissionDenied { path: resolved });
                    }
                    self.check_quota(data.len() as u64, &resolved)?;
                }
                NodeKind::Symlink { .. } => {}
            }
            if let Some(target) = self.nodes.get_mut(&existing_id) {
                if let NodeKind::File { data: existing } = &mut target.kind {
                    existing.extend_from_slice(data);
                }
                target.meta.modified_at = now;
            }
            self.record_access("append", &resolved, Some(format!("+{} bytes", data.len())));
            return Ok(());
        }
        self.write_file(cwd, &abs, data, user)
    }

    /// Writes a UTF-8 file with explicit permissions and owner (convenient for bootstrap & lab setups).
    #[allow(clippy::too_many_arguments)]
    pub fn write_file_as(
        &mut self,
        abs_path: &str,
        data: &[u8],
        mode: Mode,
        owner: &str,
        group: &str,
        uid: u32,
        gid: u32,
    ) -> VfsResult<NodeId> {
        let root = UserContext::root();
        let saved_quota = self.max_bytes.take();
        let (parent_path, _) = split_parent_name(abs_path);
        let res = (|| {
            self.mkdir_all("/", &parent_path, Mode::new(0o755), &root)?;
            self.write_file("/", abs_path, data, &root)?;
            let (id, _) = self.resolve_abs(abs_path, true, 0)?;
            if let Some(node) = self.nodes.get_mut(&id) {
                node.meta.mode = mode;
                node.meta.owner = owner.to_string();
                node.meta.group = group.to_string();
                node.meta.uid = uid;
                node.meta.gid = gid;
            }
            Ok(id)
        })();
        self.max_bytes = saved_quota;
        res
    }

    /// Reads raw bytes from a file or virtual device/proc/sys node.
    pub fn read_file(&self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<Vec<u8>> {
        let (id, resolved) = self.resolve_checked(cwd, path, true, user)?;
        let node = self.nodes.get(&id).ok_or_else(|| VfsError::NotFound {
            path: resolved.clone(),
        })?;
        match &node.kind {
            NodeKind::Directory { .. } => Err(VfsError::IsADirectory { path: resolved }),
            NodeKind::Device(DeviceKind::Null) => Ok(Vec::new()),
            NodeKind::Device(DeviceKind::Zero) => Ok(vec![0u8; 64]),
            NodeKind::Device(DeviceKind::Random | DeviceKind::Urandom) => {
                let seed = Self::now() as u64 ^ id;
                Ok((0..32u64)
                    .map(|i| {
                        ((seed
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(i * 1442695040888963407))
                            >> 24) as u8
                    })
                    .collect())
            }
            NodeKind::Device(DeviceKind::Tty) => Ok(Vec::new()),
            NodeKind::ProcVirtual(kind) => Ok(self.render_proc(*kind).into_bytes()),
            NodeKind::SysVirtual(s) => Ok(s.as_bytes().to_vec()),
            NodeKind::File { data } => {
                if !can_read(
                    user,
                    node.meta.mode,
                    node.meta.uid,
                    node.meta.gid,
                    &node.meta.group,
                ) {
                    return Err(VfsError::PermissionDenied { path: resolved });
                }
                Ok(data.clone())
            }
            NodeKind::Symlink { .. } => Err(VfsError::SymlinkLoop { path: resolved }),
        }
    }

    /// Reads a file as UTF-8 text (lossy conversion if binary bytes are present).
    pub fn read_to_string(&self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<String> {
        let bytes = self.read_file(cwd, path, user)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Updates timestamps of an existing node or creates an empty file if missing.
    pub fn touch(&mut self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        let existing = match self.resolve_abs_checked(&abs, true, 0, user) {
            Ok(pair) => Some(pair),
            Err(VfsError::NotFound { .. }) => None,
            Err(e) => return Err(e),
        };
        if let Some((id, _)) = existing {
            let now = Self::now();
            if let Some(node) = self.nodes.get_mut(&id) {
                node.meta.modified_at = now;
                node.meta.accessed_at = now;
            }
            self.record_access("touch", &abs, None);
            return Ok(());
        }
        self.write_file(cwd, &abs, b"", user)
    }

    /// Removes a regular file or symlink (not a directory).
    pub fn remove_file(&mut self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        let (parent_id, _parent, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;

        let child_id = match self.nodes.get(&parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => *children
                .get(&name)
                .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?,
            _ => return Err(VfsError::NotADirectory { path: abs }),
        };

        self.require_sticky_delete_ok(parent_id, child_id, &abs, user)?;

        if self.nodes[&child_id].kind.is_dir() {
            return Err(VfsError::IsADirectory { path: abs });
        }

        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.remove(&name);
        }
        self.nodes.remove(&child_id);
        self.record_access("delete", &abs, None);
        Ok(())
    }

    /// Removes an empty directory.
    pub fn remove_dir(&mut self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        if abs == "/" {
            return Err(VfsError::CannotRemoveRoot { path: abs });
        }
        let (parent_id, _parent, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;

        let child_id = match self.nodes.get(&parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => *children
                .get(&name)
                .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?,
            _ => return Err(VfsError::NotADirectory { path: abs }),
        };

        self.require_sticky_delete_ok(parent_id, child_id, &abs, user)?;

        match &self.nodes[&child_id].kind {
            NodeKind::Directory { children } if !children.is_empty() => {
                return Err(VfsError::DirectoryNotEmpty { path: abs });
            }
            NodeKind::Directory { .. } => {}
            _ => return Err(VfsError::NotADirectory { path: abs }),
        }

        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.remove(&name);
        }
        self.nodes.remove(&child_id);
        self.record_access("delete", &abs, None);
        Ok(())
    }

    /// Recursively removes a file, symlink, or directory tree (refuses `/`).
    pub fn remove_all(&mut self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<()> {
        let abs = normalize_path(cwd, path);
        if abs == "/" {
            return Err(VfsError::CannotRemoveRoot { path: abs });
        }
        let (parent_id, _parent, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;

        let child_id = match self.nodes.get(&parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => *children
                .get(&name)
                .ok_or_else(|| VfsError::NotFound { path: abs.clone() })?,
            _ => return Err(VfsError::NotADirectory { path: abs }),
        };

        self.require_sticky_delete_ok(parent_id, child_id, &abs, user)?;

        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.remove(&name);
        }
        self.delete_subtree(child_id);
        self.record_access("delete", &abs, None);
        Ok(())
    }

    fn delete_subtree(&mut self, id: NodeId) {
        let child_ids: Vec<NodeId> = match self.nodes.get(&id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => children.values().copied().collect(),
            _ => Vec::new(),
        };
        for cid in child_ids {
            self.delete_subtree(cid);
        }
        self.nodes.remove(&id);
    }

    /// Creates a symbolic link pointing to `target`.
    pub fn create_symlink(
        &mut self,
        cwd: &str,
        target: &str,
        link_path: &str,
        user: &UserContext,
    ) -> VfsResult<NodeId> {
        let abs = normalize_path(cwd, link_path);
        let (parent_id, _parent, name) = self.resolve_parent_checked(cwd, &abs, user)?;
        self.require_dir_write(parent_id, &abs, user)?;

        if let Some(NodeKind::Directory { children }) = self.nodes.get(&parent_id).map(|n| &n.kind)
        {
            if children.contains_key(&name) {
                return Err(VfsError::AlreadyExists { path: abs });
            }
        }

        let now = Self::now();
        let primary_group = user
            .groups
            .first()
            .map(String::as_str)
            .unwrap_or(&user.username);
        let id = self.alloc_id();
        self.nodes.insert(
            id,
            FsNode {
                id,
                kind: NodeKind::Symlink {
                    target: target.to_string(),
                },
                meta: Metadata::new(
                    Mode::new(0o777),
                    user.uid,
                    user.gid,
                    &user.username,
                    primary_group,
                    now,
                ),
            },
        );
        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&parent_id).map(|n| &mut n.kind)
        {
            children.insert(name, id);
        }
        self.record_access("symlink", &abs, Some(format!("-> {}", target)));
        Ok(id)
    }

    /// Returns the raw target of a symbolic link without following it.
    pub fn read_link(&self, cwd: &str, path: &str) -> VfsResult<String> {
        let (id, resolved) = self.resolve(cwd, path, false)?;
        match &self.nodes[&id].kind {
            NodeKind::Symlink { target } => Ok(target.clone()),
            _ => Err(VfsError::InvalidOperation {
                path: resolved,
                detail: "Invalid argument (not a symbolic link)".to_string(),
            }),
        }
    }

    /// Copies a file or (when `recursive`) a directory tree to `dst`.
    pub fn copy_node(
        &mut self,
        cwd: &str,
        src: &str,
        dst: &str,
        recursive: bool,
        user: &UserContext,
    ) -> VfsResult<()> {
        let (src_id, src_abs) = self.resolve(cwd, src, false)?;
        let src_node = self.nodes[&src_id].clone();
        if src_node.kind.is_dir() && !recursive {
            return Err(VfsError::IsADirectory { path: src_abs });
        }

        let dst_abs_raw = normalize_path(cwd, dst);
        let target_abs = if let Ok((dst_id, resolved_dst)) = self.resolve_abs(&dst_abs_raw, true, 0)
        {
            if self.nodes[&dst_id].kind.is_dir() {
                let (_, src_name) = split_parent_name(&src_abs);
                format!("{}/{}", resolved_dst.trim_end_matches('/'), src_name)
            } else {
                dst_abs_raw
            }
        } else {
            dst_abs_raw
        };

        if src_node.kind.is_dir()
            && target_abs.starts_with(&format!("{}/", src_abs.trim_end_matches('/')))
        {
            return Err(VfsError::InvalidOperation {
                path: target_abs,
                detail: format!("cannot copy a directory, '{}', into itself", src_abs),
            });
        }

        let (parent_id, _parent, name) = self.resolve_parent_checked("/", &target_abs, user)?;
        self.require_dir_write(parent_id, &target_abs, user)?;
        let add_bytes = if src_node.kind.is_dir() {
            self.disk_usage_id(src_id)
        } else {
            src_node.kind.size_bytes() as u64
        };
        let old_bytes = match self.nodes.get(&parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => children
                .get(&name)
                .map(|oid| self.disk_usage_id(*oid))
                .unwrap_or(0),
            _ => 0,
        };
        self.check_quota(add_bytes.saturating_sub(old_bytes), &target_abs)?;
        let cloned_id = self.clone_subtree(src_id, user, &src_abs)?;
        // Attach cloned node to destination parent (overwriting non-dir target if exists)
        let old_id = match self.nodes.get_mut(&parent_id).map(|n| &mut n.kind) {
            Some(NodeKind::Directory { children }) => children.insert(name, cloned_id),
            _ => return Err(VfsError::NotADirectory { path: target_abs }),
        };
        if let Some(old) = old_id {
            if old != cloned_id {
                self.delete_subtree(old);
            }
        }
        self.record_access("copy", &target_abs, Some(format!("from {}", src_abs)));
        Ok(())
    }

    fn clone_subtree(
        &mut self,
        src_id: NodeId,
        user: &UserContext,
        src_path: &str,
    ) -> VfsResult<NodeId> {
        let src_node = self
            .nodes
            .get(&src_id)
            .cloned()
            .ok_or_else(|| VfsError::NotFound {
                path: src_path.to_string(),
            })?;
        let now = Self::now();
        let primary_group = user
            .groups
            .first()
            .map(String::as_str)
            .unwrap_or(&user.username);
        let new_meta = Metadata::new(
            src_node.meta.mode,
            user.uid,
            user.gid,
            &user.username,
            primary_group,
            now,
        );

        let new_kind = match src_node.kind {
            NodeKind::File { data } => {
                if !can_read(
                    user,
                    src_node.meta.mode,
                    src_node.meta.uid,
                    src_node.meta.gid,
                    &src_node.meta.group,
                ) {
                    return Err(VfsError::PermissionDenied {
                        path: src_path.to_string(),
                    });
                }
                NodeKind::File { data }
            }
            NodeKind::Symlink { target } => NodeKind::Symlink { target },
            NodeKind::Directory { children } => {
                let mut new_children = BTreeMap::new();
                for (cname, cid) in children {
                    let child_path = format!("{}/{}", src_path.trim_end_matches('/'), cname);
                    let cloned_child = self.clone_subtree(cid, user, &child_path)?;
                    new_children.insert(cname, cloned_child);
                }
                NodeKind::Directory {
                    children: new_children,
                }
            }
            NodeKind::ProcVirtual(pk) => NodeKind::File {
                data: self.render_proc(pk).into_bytes(),
            },
            NodeKind::SysVirtual(s) => NodeKind::File {
                data: s.into_bytes(),
            },
            NodeKind::Device(_) => NodeKind::File { data: Vec::new() },
        };

        let id = self.alloc_id();
        self.nodes.insert(
            id,
            FsNode {
                id,
                kind: new_kind,
                meta: new_meta,
            },
        );
        Ok(id)
    }

    /// Moves or renames a node inside the VFS.
    pub fn move_node(
        &mut self,
        cwd: &str,
        src: &str,
        dst: &str,
        user: &UserContext,
    ) -> VfsResult<()> {
        let src_abs = normalize_path(cwd, src);
        if src_abs == "/" {
            return Err(VfsError::CannotRemoveRoot { path: src_abs });
        }
        let (src_parent_id, _sp, src_name) = self.resolve_parent_checked(cwd, &src_abs, user)?;
        self.require_dir_write(src_parent_id, &src_abs, user)?;

        let src_id = match self.nodes.get(&src_parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => {
                *children.get(&src_name).ok_or_else(|| VfsError::NotFound {
                    path: src_abs.clone(),
                })?
            }
            _ => return Err(VfsError::NotADirectory { path: src_abs }),
        };

        self.require_sticky_delete_ok(src_parent_id, src_id, &src_abs, user)?;

        let dst_abs_raw = normalize_path(cwd, dst);
        let target_abs = match self.resolve_abs_checked(&dst_abs_raw, true, 0, user) {
            Ok((dst_id, resolved_dst)) => {
                if self.nodes[&dst_id].kind.is_dir() {
                    format!("{}/{}", resolved_dst.trim_end_matches('/'), src_name)
                } else {
                    dst_abs_raw
                }
            }
            Err(VfsError::NotFound { .. }) => dst_abs_raw,
            Err(e) => return Err(e),
        };

        if src_abs == target_abs {
            return Ok(());
        }

        if self.nodes[&src_id].kind.is_dir()
            && target_abs.starts_with(&format!("{}/", src_abs.trim_end_matches('/')))
        {
            return Err(VfsError::InvalidOperation {
                path: target_abs,
                detail: format!("cannot move '{}' to a subdirectory of itself", src_abs),
            });
        }

        let (dst_parent_id, _dp, dst_name) = self.resolve_parent_checked("/", &target_abs, user)?;
        self.require_dir_write(dst_parent_id, &target_abs, user)?;

        // Check existing destination entry before detaching source
        let existing_dst_id = match self.nodes.get(&dst_parent_id).map(|n| &n.kind) {
            Some(NodeKind::Directory { children }) => children.get(&dst_name).copied(),
            _ => return Err(VfsError::NotADirectory { path: target_abs }),
        };
        if let Some(old_id) = existing_dst_id {
            if old_id != src_id {
                self.require_sticky_delete_ok(dst_parent_id, old_id, &target_abs, user)?;
                if let Some(NodeKind::Directory { children }) =
                    self.nodes.get(&old_id).map(|n| &n.kind)
                {
                    if !children.is_empty() {
                        return Err(VfsError::DirectoryNotEmpty { path: target_abs });
                    }
                }
            }
        }

        // Detach from source parent
        if let Some(NodeKind::Directory { children }) =
            self.nodes.get_mut(&src_parent_id).map(|n| &mut n.kind)
        {
            children.remove(&src_name);
        }
        // Attach to dest parent, removing replaced empty dir or file
        let old = match self.nodes.get_mut(&dst_parent_id).map(|n| &mut n.kind) {
            Some(NodeKind::Directory { children }) => children.insert(dst_name, src_id),
            _ => return Err(VfsError::NotADirectory { path: target_abs }),
        };
        if let Some(old_id) = old {
            if old_id != src_id {
                self.delete_subtree(old_id);
            }
        }
        if let Some(node) = self.nodes.get_mut(&src_id) {
            node.meta.modified_at = Self::now();
        }
        self.record_access("move", &target_abs, Some(format!("from {}", src_abs)));
        Ok(())
    }

    /// Lists directory entries sorted alphabetically by name.
    pub fn list_dir(&self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<Vec<DirEntry>> {
        let (id, resolved) = self.resolve_checked(cwd, path, true, user)?;
        let node = self.nodes.get(&id).ok_or_else(|| VfsError::NotFound {
            path: resolved.clone(),
        })?;
        match &node.kind {
            NodeKind::Directory { children } => {
                if !can_read(
                    user,
                    node.meta.mode,
                    node.meta.uid,
                    node.meta.gid,
                    &node.meta.group,
                ) {
                    return Err(VfsError::PermissionDenied { path: resolved });
                }
                let mut entries = Vec::with_capacity(children.len());
                for (name, cid) in children {
                    if let Some(child) = self.nodes.get(cid) {
                        entries.push(DirEntry {
                            name: name.clone(),
                            id: child.id,
                            kind: child.kind.clone(),
                            meta: child.meta.clone(),
                        });
                    }
                }
                Ok(entries)
            }
            _ => Err(VfsError::NotADirectory { path: resolved }),
        }
    }

    /// Returns metadata for a node, following symlinks.
    pub fn stat(&self, cwd: &str, path: &str) -> VfsResult<StatInfo> {
        self.stat_inner(cwd, path, true)
    }

    /// Returns metadata for a node without following a final symlink.
    pub fn lstat(&self, cwd: &str, path: &str) -> VfsResult<StatInfo> {
        self.stat_inner(cwd, path, false)
    }

    fn stat_inner(&self, cwd: &str, path: &str, follow: bool) -> VfsResult<StatInfo> {
        let (id, resolved) = self.resolve(cwd, path, follow)?;
        let node = self.nodes.get(&id).ok_or_else(|| VfsError::NotFound {
            path: resolved.clone(),
        })?;
        let nlink = match &node.kind {
            NodeKind::Directory { children } => {
                let subdirs = children
                    .values()
                    .filter(|cid| self.nodes.get(cid).is_some_and(|n| n.kind.is_dir()))
                    .count();
                2 + subdirs
            }
            _ => 1,
        };
        Ok(StatInfo {
            id,
            path: resolved,
            kind: node.kind.clone(),
            meta: node.meta.clone(),
            nlink,
        })
    }

    /// Checks whether a path exists (following symlinks).
    pub fn exists(&self, cwd: &str, path: &str) -> bool {
        self.resolve(cwd, path, true).is_ok()
    }

    /// Returns true iff `path` itself is a symlink whose target cannot be resolved.
    pub fn is_broken_symlink(&self, cwd: &str, path: &str) -> bool {
        matches!(
            self.resolve(cwd, path, false)
                .ok()
                .and_then(|(id, _)| self.nodes.get(&id)),
            Some(node) if matches!(node.kind, NodeKind::Symlink { .. })
        ) && self.resolve(cwd, path, true).is_err()
    }

    /// Checks whether a path resolves to a directory.
    pub fn is_dir(&self, cwd: &str, path: &str) -> bool {
        self.resolve(cwd, path, true)
            .ok()
            .and_then(|(id, _)| self.nodes.get(&id))
            .is_some_and(|n| n.kind.is_dir())
    }

    /// Checks directory execute/traverse permission for `cd`.
    pub fn can_enter_dir(&self, cwd: &str, path: &str, user: &UserContext) -> VfsResult<String> {
        let (id, resolved) = self.resolve_checked(cwd, path, true, user)?;
        let node = self.nodes.get(&id).ok_or_else(|| VfsError::NotFound {
            path: resolved.clone(),
        })?;
        if !node.kind.is_dir() {
            return Err(VfsError::NotADirectory { path: resolved });
        }
        if !can_exec(
            user,
            node.meta.mode,
            node.meta.uid,
            node.meta.gid,
            &node.meta.group,
        ) {
            return Err(VfsError::PermissionDenied { path: resolved });
        }
        Ok(resolved)
    }

    /// Changes permissions of a node (and optionally descendants) using octal or symbolic `spec`.
    pub fn chmod(
        &mut self,
        cwd: &str,
        path: &str,
        spec: &str,
        recursive: bool,
        user: &UserContext,
    ) -> VfsResult<()> {
        let (id, resolved) = self.resolve(cwd, path, true)?;
        self.chmod_id(id, &resolved, spec, recursive, user)?;
        self.record_access("chmod", &resolved, Some(spec.to_string()));
        Ok(())
    }

    fn chmod_id(
        &mut self,
        id: NodeId,
        path: &str,
        spec: &str,
        recursive: bool,
        user: &UserContext,
    ) -> VfsResult<()> {
        let (current_mode, owner_uid, is_dir, children_ids) = {
            let node = self.nodes.get(&id).ok_or_else(|| VfsError::NotFound {
                path: path.to_string(),
            })?;
            let cids = match &node.kind {
                NodeKind::Directory { children } => children
                    .iter()
                    .map(|(k, v)| (k.clone(), *v))
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            (node.meta.mode, node.meta.uid, node.kind.is_dir(), cids)
        };

        if !user.is_root() && user.uid != owner_uid {
            return Err(VfsError::PermissionDenied {
                path: path.to_string(),
            });
        }
        let new_mode = parse_chmod(current_mode, is_dir, spec)?;
        if let Some(node) = self.nodes.get_mut(&id) {
            node.meta.mode = new_mode;
            node.meta.modified_at = Self::now();
        }
        if recursive && is_dir {
            for (name, cid) in children_ids {
                let cpath = format!("{}/{}", path.trim_end_matches('/'), name);
                self.chmod_id(cid, &cpath, spec, true, user)?;
            }
        }
        Ok(())
    }

    /// Changes owner and/or group of a node (and optionally descendants).
    #[allow(clippy::too_many_arguments)]
    pub fn chown(
        &mut self,
        cwd: &str,
        path: &str,
        owner: Option<&str>,
        group: Option<&str>,
        recursive: bool,
        user: &UserContext,
    ) -> VfsResult<()> {
        let (id, resolved) = self.resolve(cwd, path, true)?;
        if !user.is_root() {
            return Err(VfsError::PermissionDenied { path: resolved });
        }
        self.chown_id(id, &resolved, owner, group, recursive)?;
        let detail = match (owner, group) {
            (Some(o), Some(g)) => format!("{}:{}", o, g),
            (Some(o), None) => o.to_string(),
            (None, Some(g)) => format!(":{}", g),
            (None, None) => String::new(),
        };
        self.record_access("chown", &resolved, Some(detail));
        Ok(())
    }

    fn chown_id(
        &mut self,
        id: NodeId,
        path: &str,
        owner: Option<&str>,
        group: Option<&str>,
        recursive: bool,
    ) -> VfsResult<()> {
        let resolved_uid_gid = owner.map(|o| self.lookup_uid_gid(o, group));
        let resolved_gid_only = if owner.is_none() {
            group.map(|g| self.lookup_uid_gid("root", Some(g)).1)
        } else {
            None
        };
        let children_ids: Vec<(String, NodeId)> = {
            let node = self.nodes.get_mut(&id).ok_or_else(|| VfsError::NotFound {
                path: path.to_string(),
            })?;
            if let Some(o) = owner {
                node.meta.owner = o.to_string();
                if let Some((uid, gid)) = resolved_uid_gid {
                    node.meta.uid = uid;
                    if group.is_some() {
                        node.meta.gid = gid;
                    }
                }
            }
            if let Some(g) = group {
                node.meta.group = g.to_string();
                if let Some((_, gid)) = resolved_uid_gid {
                    node.meta.gid = gid;
                } else if let Some(gid) = resolved_gid_only {
                    node.meta.gid = gid;
                }
            }
            node.meta.modified_at = Self::now();
            match &node.kind {
                NodeKind::Directory { children } if recursive => {
                    children.iter().map(|(k, v)| (k.clone(), *v)).collect()
                }
                _ => Vec::new(),
            }
        };
        for (name, cid) in children_ids {
            let cpath = format!("{}/{}", path.trim_end_matches('/'), name);
            self.chown_id(cid, &cpath, owner, group, true)?;
        }
        Ok(())
    }

    /// Computes total simulated byte size recursively under `path`.
    pub fn disk_usage(&self, cwd: &str, path: &str) -> VfsResult<u64> {
        let (id, _) = self.resolve(cwd, path, true)?;
        Ok(self.disk_usage_id(id))
    }

    fn disk_usage_id(&self, id: NodeId) -> u64 {
        let Some(node) = self.nodes.get(&id) else {
            return 0;
        };
        match &node.kind {
            NodeKind::Directory { children } => {
                4096 + children
                    .values()
                    .map(|cid| self.disk_usage_id(*cid))
                    .sum::<u64>()
            }
            other => other.size_bytes() as u64,
        }
    }

    /// Atomically persists the entire virtual filesystem to a host file via temp-file rename.
    pub fn save_to_file(&self, dest: &Path) -> VfsResult<()> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = dest.with_extension("json.tmp");
        let payload = serde_json::to_vec(self)?;
        fs::write(&tmp, payload)?;
        fs::rename(&tmp, dest)?;
        Ok(())
    }

    /// Loads a persisted virtual filesystem snapshot from a host file.
    pub fn load_from_file(src: &Path) -> VfsResult<Self> {
        let bytes = fs::read(src)?;
        let vfs: Self = serde_json::from_slice(&bytes)?;
        Ok(vfs)
    }

    /// Returns total node count (useful for telemetry/performance stats).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns `(files, directories, symlinks, devices_and_virtual)` counts in the VFS.
    pub fn node_kind_counts(&self) -> (usize, usize, usize, usize) {
        let (mut files, mut dirs, mut symlinks, mut special) = (0usize, 0usize, 0usize, 0usize);
        for node in self.nodes.values() {
            match node.kind {
                NodeKind::File { .. } => files += 1,
                NodeKind::Directory { .. } => dirs += 1,
                NodeKind::Symlink { .. } => symlinks += 1,
                _ => special += 1,
            }
        }
        (files, dirs, symlinks, special)
    }
}
