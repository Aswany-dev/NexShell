use std::collections::{BTreeMap, BTreeSet, VecDeque};

use nexshell_vfs::{Mode, NodeKind, UserContext, Vfs};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitCommit {
    pub id: String,
    pub parents: Vec<String>,
    pub message: String,
    pub author: String,
    pub files: BTreeMap<String, String>,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitPullRequest {
    pub id: u32,
    pub title: String,
    pub source_branch: String,
    pub target_branch: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitRemoteRepo {
    pub url: String,
    pub branches: BTreeMap<String, String>,
    pub commits: BTreeMap<String, GitCommit>,
    pub pull_requests: Vec<GitPullRequest>,
    #[serde(default = "default_next_pr")]
    pub next_pr_id: u32,
}

fn default_next_pr() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitRepo {
    pub root: String,
    pub head_branch: Option<String>,
    pub detached_head: Option<String>,
    pub branches: BTreeMap<String, String>,
    pub commits: BTreeMap<String, GitCommit>,
    pub index: BTreeMap<String, String>,
    pub staged_deletes: BTreeSet<String>,
    pub remotes: BTreeMap<String, String>,
    pub conflicts: BTreeSet<String>,
    pub merge_head: Option<String>,
    pub user_name: String,
    pub user_email: String,
    pub next_seq: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitState {
    pub repos: BTreeMap<String, GitRepo>,
    pub remotes: BTreeMap<String, GitRemoteRepo>,
    #[serde(default)]
    pub global_name: String,
    #[serde(default)]
    pub global_email: String,
}

impl GitRepo {
    pub fn new(root: String, author_name: String, author_email: String) -> Self {
        Self {
            root,
            head_branch: Some("main".into()),
            detached_head: None,
            branches: BTreeMap::new(),
            commits: BTreeMap::new(),
            index: BTreeMap::new(),
            staged_deletes: BTreeSet::new(),
            remotes: BTreeMap::new(),
            conflicts: BTreeSet::new(),
            merge_head: None,
            user_name: author_name,
            user_email: author_email,
            next_seq: 1,
        }
    }

    pub fn alloc_commit_id(&mut self, msg: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ self.next_seq.wrapping_mul(0x9e37_79b9);
        for b in msg.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        self.next_seq += 1;
        format!("{:07x}", h & 0x0fff_ffff)
    }

    pub fn head_commit_id(&self) -> Option<String> {
        if let Some(ref det) = self.detached_head {
            return Some(det.clone());
        }
        let br = self.head_branch.as_deref()?;
        self.branches.get(br).cloned()
    }

    pub fn head_files(&self) -> BTreeMap<String, String> {
        self.head_commit_id()
            .and_then(|id| self.commits.get(&id))
            .map(|c| c.files.clone())
            .unwrap_or_default()
    }

    pub fn set_head_commit(&mut self, id: String) {
        if let Some(ref br) = self.head_branch {
            self.branches.insert(br.clone(), id);
        } else {
            self.detached_head = Some(id);
        }
    }

    pub fn author_label(&self) -> String {
        let name = if self.user_name.is_empty() {
            "NexShell Learner"
        } else {
            &self.user_name
        };
        let email = if self.user_email.is_empty() {
            "learner@nexshell.local"
        } else {
            &self.user_email
        };
        format!("{} <{}>", name, email)
    }

    /// Collects all ancestors (including `start`) in BFS order.
    pub fn ancestors(&self, start: &str) -> Vec<String> {
        let mut visited = BTreeSet::new();
        let mut order = Vec::new();
        let mut q = VecDeque::new();
        q.push_back(start.to_string());
        while let Some(id) = q.pop_front() {
            if !visited.insert(id.clone()) {
                continue;
            }
            order.push(id.clone());
            if let Some(c) = self.commits.get(&id) {
                for p in &c.parents {
                    q.push_back(p.clone());
                }
            }
        }
        order
    }

    pub fn is_ancestor(&self, possible_ancestor: &str, descendant: &str) -> bool {
        self.ancestors(descendant)
            .iter()
            .any(|id| id == possible_ancestor)
    }

    pub fn find_lca(&self, a: &str, b: &str) -> Option<String> {
        let a_set: BTreeSet<String> = self.ancestors(a).into_iter().collect();
        self.ancestors(b).into_iter().find(|id| a_set.contains(id))
    }

    /// Returns first-parent linear commits from `from` down to (excluding) `stop_at`.
    pub fn commits_between(&self, from: &str, stop_at: &str) -> Vec<GitCommit> {
        let mut out = Vec::new();
        let mut cur = Some(from.to_string());
        let mut guard = 0usize;
        while let Some(id) = cur {
            if id == stop_at || guard > 200 {
                break;
            }
            guard += 1;
            let Some(c) = self.commits.get(&id).cloned() else {
                break;
            };
            cur = c.parents.first().cloned();
            out.push(c);
        }
        out.reverse();
        out
    }
}

impl GitState {
    pub fn find_enclosing_repo(&self, cwd: &str) -> Option<String> {
        let mut cur = cwd.trim_end_matches('/').to_string();
        if cur.is_empty() {
            cur = "/".into();
        }
        loop {
            if self.repos.contains_key(&cur) {
                return Some(cur);
            }
            if cur == "/" {
                return None;
            }
            match cur.rsplit_once('/') {
                Some(("", _)) => cur = "/".into(),
                Some((parent, _)) => cur = parent.to_string(),
                None => return None,
            }
        }
    }
}

/// Scans working-tree files inside `repo_root`, skipping `.git/`.
pub fn scan_worktree_files(
    vfs: &Vfs,
    repo_root: &str,
    user: &UserContext,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![repo_root.to_string()];
    let prefix = if repo_root == "/" {
        "/".to_string()
    } else {
        format!("{}/", repo_root.trim_end_matches('/'))
    };

    while let Some(dir) = stack.pop() {
        let Ok(entries) = vfs.list_dir("/", &dir, user) else {
            continue;
        };
        for entry in entries {
            if entry.name == ".git" {
                continue;
            }
            let abs = if dir == "/" {
                format!("/{}", entry.name)
            } else {
                format!("{}/{}", dir.trim_end_matches('/'), entry.name)
            };
            match entry.kind {
                NodeKind::Directory { .. } => stack.push(abs),
                NodeKind::File { .. } => {
                    if let Ok(text) = vfs.read_to_string("/", &abs, user) {
                        let rel = abs.strip_prefix(&prefix).unwrap_or(&abs).to_string();
                        out.insert(rel, text);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Writes `files` into VFS under `repo_root` (creating parent dirs as needed).
pub fn write_worktree_files(
    vfs: &mut Vfs,
    repo_root: &str,
    files: &BTreeMap<String, String>,
    user: &UserContext,
) {
    let base = repo_root.trim_end_matches('/');
    for (rel, content) in files {
        let abs = format!("{}/{}", base, rel);
        if let Some((parent, _)) = abs.rsplit_once('/') {
            let p = if parent.is_empty() { "/" } else { parent };
            let _ = vfs.mkdir_all("/", p, Mode::new(0o755), user);
        }
        let _ = vfs.write_file("/", &abs, content.as_bytes(), user);
    }
}

/// Removes tracked files present in `old_files` that are absent in `new_files`.
pub fn sync_worktree_exact(
    vfs: &mut Vfs,
    repo_root: &str,
    old_files: &BTreeMap<String, String>,
    new_files: &BTreeMap<String, String>,
    user: &UserContext,
) {
    let base = repo_root.trim_end_matches('/');
    for rel in old_files.keys() {
        if !new_files.contains_key(rel) {
            let abs = format!("{}/{}", base, rel);
            let _ = vfs.remove_file("/", &abs, user);
        }
    }
    write_worktree_files(vfs, repo_root, new_files, user);
}

/// Performs a 3-way merge of `ours` and `theirs` relative to `base`.
/// Returns `(merged_files, conflicted_paths)`.
pub fn three_way_merge(
    base: &BTreeMap<String, String>,
    ours: &BTreeMap<String, String>,
    theirs: &BTreeMap<String, String>,
    their_label: &str,
) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let mut keys = BTreeSet::new();
    keys.extend(base.keys().cloned());
    keys.extend(ours.keys().cloned());
    keys.extend(theirs.keys().cloned());

    let mut merged = BTreeMap::new();
    let mut conflicts = BTreeSet::new();

    for k in keys {
        let b = base.get(&k);
        let o = ours.get(&k);
        let t = theirs.get(&k);
        match (b, o, t) {
            (_, Some(ov), Some(tv)) if ov == tv => {
                merged.insert(k, ov.clone());
            }
            (Some(bv), Some(ov), Some(tv)) if ov == bv => {
                merged.insert(k, tv.clone());
            }
            (Some(bv), Some(ov), Some(tv)) if tv == bv => {
                merged.insert(k, ov.clone());
            }
            (None, Some(ov), None) => {
                merged.insert(k, ov.clone());
            }
            (None, None, Some(tv)) => {
                merged.insert(k, tv.clone());
            }
            (Some(bv), Some(ov), None) if ov == bv => {
                // Deleted on their side
            }
            (Some(bv), None, Some(tv)) if tv == bv => {
                // Deleted on our side
            }
            (Some(_), None, None) => {}
            _ => {
                let o_txt = o.map(String::as_str).unwrap_or("");
                let t_txt = t.map(String::as_str).unwrap_or("");
                let marker = format!(
                    "<<<<<<< HEAD\n{}\n=======\n{}\n>>>>>>> {}\n",
                    o_txt.trim_end_matches('\n'),
                    t_txt.trim_end_matches('\n'),
                    their_label
                );
                conflicts.insert(k.clone());
                merged.insert(k, marker);
            }
        }
    }

    (merged, conflicts)
}
