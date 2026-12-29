use std::collections::BTreeSet;

use nexshell_vfs::Mode;

use crate::commands::CommandOutput;
use crate::git_sim::{
    scan_worktree_files, sync_worktree_exact, three_way_merge, write_worktree_files, GitCommit,
    GitRemoteRepo, GitRepo,
};
use crate::ShellSession;

pub fn cmd_git(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err(
            "usage: git <init|config|status|add|reset|commit|log|diff|branch|checkout|switch|merge|rebase|remote|clone|fetch|push|pull> [args...]\nNote: Simulated Git engine operating directly on NexShell's VFS (no host git).\n",
            1,
        );
    }
    let sub = args[0].as_str();
    let rest = &args[1..];
    match sub {
        "init" => git_init(session, rest),
        "config" => git_config(session, rest),
        "status" => git_status(session),
        "add" => git_add(session, rest),
        "reset" => git_reset(session, rest),
        "commit" => git_commit(session, rest),
        "log" => git_log(session, rest),
        "diff" => git_diff(session, rest),
        "branch" => git_branch(session, rest),
        "checkout" => git_checkout(session, rest),
        "switch" => git_switch(session, rest),
        "merge" => git_merge(session, rest),
        "rebase" => git_rebase(session, rest),
        "remote" => git_remote(session, rest),
        "clone" => git_clone(session, rest),
        "fetch" => git_fetch(session, rest),
        "push" => git_push(session, rest),
        "pull" => git_pull(session, rest),
        "--version" | "version" => CommandOutput::ok("git version 2.45.0 (NexShell simulated)\n"),
        other => CommandOutput::err(
            format!(
                "git: '{}' is not a supported simulated git command.\n",
                other
            ),
            1,
        ),
    }
}

fn require_repo_root(session: &ShellSession) -> Result<String, CommandOutput> {
    session
        .git
        .find_enclosing_repo(&session.cwd)
        .ok_or_else(|| {
            CommandOutput::err(
                "fatal: not a git repository (or any of the parent directories): .git\n",
                128,
            )
        })
}

fn git_init(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let target = if let Some(dir) = args.iter().find(|a| !a.starts_with('-')) {
        let abs = crate::commands::resolve_arg_path(session, dir);
        let _ = session
            .vfs
            .mkdir_all("/", &abs, Mode::new(0o755), &session.user);
        abs
    } else {
        session.cwd.clone()
    };
    let root = target.trim_end_matches('/').to_string();
    let root = if root.is_empty() { "/".into() } else { root };
    let git_dir = format!("{}/.git", root.trim_end_matches('/'));
    let _ = session
        .vfs
        .mkdir_all("/", &git_dir, Mode::new(0o755), &session.user);
    let _ = session.vfs.write_file(
        "/",
        &format!("{}/HEAD", git_dir),
        b"ref: refs/heads/main\n",
        &session.user,
    );

    if !session.git.repos.contains_key(&root) {
        let repo = GitRepo::new(
            root.clone(),
            session.git.global_name.clone(),
            session.git.global_email.clone(),
        );
        session.git.repos.insert(root.clone(), repo);
        CommandOutput::ok(format!(
            "Initialized empty simulated Git repository in {}/.git/\n",
            root
        ))
    } else {
        CommandOutput::ok(format!(
            "Reinitialized existing simulated Git repository in {}/.git/\n",
            root
        ))
    }
}

fn git_config(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let global = args.iter().any(|a| a == "--global");
    let pos: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    if pos.len() < 2 {
        return CommandOutput::err("usage: git config [--global] <key> <value>\n", 1);
    }
    let (key, val) = (pos[0], pos[1]);
    if global {
        match key {
            "user.name" => session.git.global_name = val.to_string(),
            "user.email" => session.git.global_email = val.to_string(),
            _ => {}
        }
        return CommandOutput::ok_empty();
    }
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if let Some(repo) = session.git.repos.get_mut(&root) {
        match key {
            "user.name" => repo.user_name = val.to_string(),
            "user.email" => repo.user_email = val.to_string(),
            _ => {}
        }
    }
    CommandOutput::ok_empty()
}

fn git_status(session: &ShellSession) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let repo = &session.git.repos[&root];
    let wt = scan_worktree_files(&session.vfs, &root, &session.user);
    let head = repo.head_files();

    let mut out = if let Some(ref br) = repo.head_branch {
        format!("On branch {}\n", br)
    } else if let Some(ref det) = repo.detached_head {
        format!("HEAD detached at {}\n", det)
    } else {
        "On detached HEAD\n".into()
    };

    if repo.commits.is_empty() {
        out.push_str("\nNo commits yet\n");
    }

    if !repo.conflicts.is_empty() {
        out.push_str("\nUnmerged paths:\n");
        for p in &repo.conflicts {
            out.push_str(&format!("  both modified:   {}\n", p));
        }
    }

    let mut staged = Vec::new();
    for (p, content) in &repo.index {
        match head.get(p) {
            None => staged.push(format!("  new file:   {}", p)),
            Some(old) if old != content => staged.push(format!("  modified:   {}", p)),
            _ => {}
        }
    }
    for p in &repo.staged_deletes {
        staged.push(format!("  deleted:    {}", p));
    }
    if !staged.is_empty() {
        out.push_str("\nChanges to be committed:\n");
        for line in staged {
            out.push_str(&format!("{}\n", line));
        }
    }

    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    for (p, content) in &wt {
        if repo.conflicts.contains(p) {
            continue;
        }
        if let Some(idx_content) = repo.index.get(p) {
            if idx_content != content {
                unstaged.push(format!("  modified:   {}", p));
            }
        } else if !repo.staged_deletes.contains(p) {
            untracked.push(format!("  {}", p));
        }
    }
    for p in repo.index.keys() {
        if !wt.contains_key(p) && !repo.conflicts.contains(p) {
            unstaged.push(format!("  deleted:    {}", p));
        }
    }

    if !unstaged.is_empty() {
        out.push_str("\nChanges not staged for commit:\n");
        for line in &unstaged {
            out.push_str(&format!("{}\n", line));
        }
    }
    if !untracked.is_empty() {
        out.push_str("\nUntracked files:\n");
        for line in &untracked {
            out.push_str(&format!("{}\n", line));
        }
    }
    if repo.conflicts.is_empty()
        && repo.index.iter().all(|(k, v)| head.get(k) == Some(v))
        && repo.staged_deletes.is_empty()
        && unstaged.is_empty()
        && untracked.is_empty()
    {
        out.push_str("nothing to commit, working tree clean\n");
    }
    CommandOutput::ok(out)
}

fn git_add(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if args.is_empty() {
        return CommandOutput::err("Nothing specified, nothing added.\n", 1);
    }
    let wt = scan_worktree_files(&session.vfs, &root, &session.user);
    let repo = session.git.repos.get_mut(&root).unwrap();
    let stage_all = args.iter().any(|a| a == "." || a == "-A" || a == "--all");

    if stage_all {
        for (p, c) in &wt {
            repo.index.insert(p.clone(), c.clone());
            repo.staged_deletes.remove(p);
            repo.conflicts.remove(p);
        }
        let missing: Vec<String> = repo
            .index
            .keys()
            .filter(|k| !wt.contains_key(*k))
            .cloned()
            .collect();
        for p in missing {
            repo.index.remove(&p);
            repo.staged_deletes.insert(p);
        }
    } else {
        for target in args {
            if target.starts_with('-') {
                continue;
            }
            let rel = target.trim_start_matches("./").to_string();
            if let Some(content) = wt.get(&rel) {
                repo.index.insert(rel.clone(), content.clone());
                repo.staged_deletes.remove(&rel);
                repo.conflicts.remove(&rel);
            } else if repo.index.remove(&rel).is_some() {
                repo.staged_deletes.insert(rel);
            } else {
                return CommandOutput::err(
                    format!("fatal: pathspec '{}' did not match any files\n", target),
                    128,
                );
            }
        }
    }
    CommandOutput::ok_empty()
}

fn git_reset(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let hard = args.iter().any(|a| a == "--hard");
    let (head_files, head_id) = {
        let repo = &session.git.repos[&root];
        (repo.head_files(), repo.head_commit_id())
    };
    if hard {
        let wt = scan_worktree_files(&session.vfs, &root, &session.user);
        sync_worktree_exact(&mut session.vfs, &root, &wt, &head_files, &session.user);
        let repo = session.git.repos.get_mut(&root).unwrap();
        repo.index = head_files;
        repo.staged_deletes.clear();
        repo.conflicts.clear();
        repo.merge_head = None;
        return CommandOutput::ok(format!(
            "HEAD is now at {}\n",
            head_id.unwrap_or_else(|| "root".into())
        ));
    }
    let repo = session.git.repos.get_mut(&root).unwrap();
    repo.index = head_files;
    repo.staged_deletes.clear();
    CommandOutput::ok("Unstaged changes after reset\n")
}

fn git_commit(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let mut msg = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-m" {
            if let Some(v) = args.get(i + 1) {
                msg = Some(v.clone());
                i += 1;
            }
        }
        i += 1;
    }
    let Some(message) = msg else {
        return CommandOutput::err("error: switch 'm' requires a commit message value\n", 1);
    };

    let repo = session.git.repos.get_mut(&root).unwrap();
    if !repo.conflicts.is_empty() {
        return CommandOutput::err(
            "error: Committing is not possible because you have unmerged files. Resolve conflicts and run `git add`.\n",
            128,
        );
    }
    let head_files = repo.head_files();
    if repo.merge_head.is_none() && repo.index == head_files && repo.staged_deletes.is_empty() {
        return CommandOutput::ok("nothing to commit, working tree clean\n");
    }

    let mut parents = Vec::new();
    if let Some(h) = repo.head_commit_id() {
        parents.push(h);
    }
    if let Some(mh) = repo.merge_head.take() {
        parents.push(mh);
    }
    let id = repo.alloc_commit_id(&message);
    let author = repo.author_label();
    let files = repo.index.clone();
    let ts = 1_735_400_000 + repo.next_seq * 60;
    let commit = GitCommit {
        id: id.clone(),
        parents,
        message: message.clone(),
        author,
        files,
        timestamp: ts,
    };
    repo.commits.insert(id.clone(), commit);
    repo.set_head_commit(id.clone());
    repo.staged_deletes.clear();
    let branch_label = repo.head_branch.clone().unwrap_or_else(|| "HEAD".into());
    CommandOutput::ok(format!("[{} {}] {}\n", branch_label, id, message))
}

fn git_log(session: &ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let oneline = args.iter().any(|a| a == "--oneline");
    let graph = args.iter().any(|a| a == "--graph");
    let repo = &session.git.repos[&root];
    let Some(head_id) = repo.head_commit_id() else {
        return CommandOutput::err(
            "fatal: your current branch does not have any commits yet\n",
            128,
        );
    };
    let mut limit = 20usize;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-n" {
            if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
                limit = v;
                i += 1;
            }
        }
        i += 1;
    }

    let order = repo.ancestors(&head_id);
    let mut out = String::new();
    for id in order.into_iter().take(limit) {
        let Some(c) = repo.commits.get(&id) else {
            continue;
        };
        let prefix = if graph { "* " } else { "" };
        if oneline {
            out.push_str(&format!("{}{} {}\n", prefix, c.id, c.message));
        } else {
            out.push_str(&format!(
                "{}commit {}\nAuthor: {}\n\n    {}\n\n",
                prefix, c.id, c.author, c.message
            ));
        }
    }
    CommandOutput::ok(out)
}

fn git_diff(session: &ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let staged = args.iter().any(|a| a == "--staged" || a == "--cached");
    let repo = &session.git.repos[&root];
    let (left, right) = if staged {
        (repo.head_files(), repo.index.clone())
    } else {
        (
            repo.index.clone(),
            scan_worktree_files(&session.vfs, &root, &session.user),
        )
    };
    let mut keys = BTreeSet::new();
    keys.extend(left.keys().cloned());
    keys.extend(right.keys().cloned());
    let mut out = String::new();
    for k in keys {
        let l = left.get(&k).map(String::as_str).unwrap_or("");
        let r = right.get(&k).map(String::as_str).unwrap_or("");
        if l == r {
            continue;
        }
        out.push_str(&format!("diff --git a/{} b/{}\n", k, k));
        for line in l.lines() {
            if !r.lines().any(|rl| rl == line) {
                out.push_str(&format!("-{}\n", line));
            }
        }
        for line in r.lines() {
            if !l.lines().any(|ll| ll == line) {
                out.push_str(&format!("+{}\n", line));
            }
        }
    }
    CommandOutput::ok(out)
}

fn git_branch(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let repo = session.git.repos.get_mut(&root).unwrap();
    if args.is_empty() || args[0] == "-a" || args[0] == "--list" {
        let mut out = String::new();
        for b in repo.branches.keys() {
            let mark = if repo.head_branch.as_deref() == Some(b.as_str()) {
                "* "
            } else {
                "  "
            };
            out.push_str(&format!("{}{}\n", mark, b));
        }
        if out.is_empty() {
            if let Some(ref br) = repo.head_branch {
                out.push_str(&format!("* {}\n", br));
            }
        }
        return CommandOutput::ok(out);
    }
    if (args[0] == "-d" || args[0] == "-D") && args.len() >= 2 {
        let target = &args[1];
        if repo.head_branch.as_deref() == Some(target.as_str()) {
            return CommandOutput::err(
                format!(
                    "error: Cannot delete branch '{}' checked out at '{}'\n",
                    target, root
                ),
                1,
            );
        }
        if repo.branches.remove(target).is_none() {
            return CommandOutput::err(format!("error: branch '{}' not found.\n", target), 1);
        }
        return CommandOutput::ok(format!("Deleted branch {}.\n", target));
    }
    let new_name = args[0].clone();
    let Some(tip) = repo.head_commit_id() else {
        return CommandOutput::err("fatal: Not a valid object name: 'HEAD'.\n", 128);
    };
    if repo.branches.contains_key(&new_name) {
        return CommandOutput::err(
            format!("fatal: A branch named '{}' already exists.\n", new_name),
            128,
        );
    }
    repo.branches.insert(new_name, tip);
    CommandOutput::ok_empty()
}

fn switch_to_ref(
    session: &mut ShellSession,
    root: &str,
    name: &str,
    create: bool,
) -> CommandOutput {
    let wt_before = scan_worktree_files(&session.vfs, root, &session.user);
    let (new_files, msg) = {
        let repo = session.git.repos.get_mut(root).unwrap();
        if create {
            if repo.branches.contains_key(name) {
                return CommandOutput::err(
                    format!("fatal: A branch named '{}' already exists.\n", name),
                    128,
                );
            }
            if let Some(tip) = repo.head_commit_id() {
                repo.branches.insert(name.to_string(), tip);
            }
            repo.head_branch = Some(name.to_string());
            repo.detached_head = None;
            return CommandOutput::ok(format!("Switched to a new branch '{}'\n", name));
        }
        if let Some(cid) = repo.branches.get(name).cloned() {
            repo.head_branch = Some(name.to_string());
            repo.detached_head = None;
            let files = repo
                .commits
                .get(&cid)
                .map(|c| c.files.clone())
                .unwrap_or_default();
            repo.index = files.clone();
            repo.staged_deletes.clear();
            (files, format!("Switched to branch '{}'\n", name))
        } else if let Some(c) = repo.commits.get(name).cloned() {
            repo.head_branch = None;
            repo.detached_head = Some(c.id.clone());
            repo.index = c.files.clone();
            repo.staged_deletes.clear();
            (c.files, format!("HEAD is now at {} {}\n", c.id, c.message))
        } else {
            return CommandOutput::err(
                format!(
                    "error: pathspec '{}' did not match any branch or commit\n",
                    name
                ),
                1,
            );
        }
    };
    sync_worktree_exact(
        &mut session.vfs,
        root,
        &wt_before,
        &new_files,
        &session.user,
    );
    CommandOutput::ok(msg)
}

fn git_checkout(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if args.is_empty() {
        return CommandOutput::err("usage: git checkout [-b] <branch|commit>\n", 1);
    }
    if args[0] == "-b" && args.len() >= 2 {
        return switch_to_ref(session, &root, &args[1], true);
    }
    switch_to_ref(session, &root, &args[0], false)
}

fn git_switch(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if args.is_empty() {
        return CommandOutput::err("usage: git switch [-c] <branch>\n", 1);
    }
    if args[0] == "-c" && args.len() >= 2 {
        return switch_to_ref(session, &root, &args[1], true);
    }
    switch_to_ref(session, &root, &args[0], false)
}

fn git_merge(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let Some(target_branch) = args.first() else {
        return CommandOutput::err("usage: git merge <branch>\n", 1);
    };

    let wt_before = scan_worktree_files(&session.vfs, &root, &session.user);
    let outcome = {
        let repo = session.git.repos.get_mut(&root).unwrap();
        let Some(their_id) = repo.branches.get(target_branch).cloned() else {
            return CommandOutput::err(
                format!("merge: {} - not something we can merge\n", target_branch),
                1,
            );
        };
        let Some(our_id) = repo.head_commit_id() else {
            return CommandOutput::err("fatal: HEAD has no commits\n", 128);
        };
        if our_id == their_id || repo.is_ancestor(&their_id, &our_id) {
            return CommandOutput::ok("Already up to date.\n");
        }
        if repo.is_ancestor(&our_id, &their_id) {
            let files = repo.commits[&their_id].files.clone();
            repo.set_head_commit(their_id.clone());
            repo.index = files.clone();
            (
                files,
                BTreeSet::new(),
                format!("Fast-forward to {}\n", their_id),
            )
        } else {
            let base_id = repo.find_lca(&our_id, &their_id);
            let base_files = base_id
                .and_then(|id| repo.commits.get(&id))
                .map(|c| c.files.clone())
                .unwrap_or_default();
            let our_files = repo.commits[&our_id].files.clone();
            let their_files = repo.commits[&their_id].files.clone();
            let (merged, conflicts) =
                three_way_merge(&base_files, &our_files, &their_files, target_branch);
            if conflicts.is_empty() {
                let msg = format!("Merge branch '{}'", target_branch);
                let id = repo.alloc_commit_id(&msg);
                let author = repo.author_label();
                let ts = 1_735_400_000 + repo.next_seq * 60;
                repo.commits.insert(
                    id.clone(),
                    GitCommit {
                        id: id.clone(),
                        parents: vec![our_id, their_id],
                        message: msg,
                        author,
                        files: merged.clone(),
                        timestamp: ts,
                    },
                );
                repo.set_head_commit(id.clone());
                repo.index = merged.clone();
                (
                    merged,
                    conflicts,
                    format!("Merge made by the 'ort' strategy ({}).\n", id),
                )
            } else {
                repo.conflicts = conflicts.clone();
                repo.merge_head = Some(their_id);
                repo.index = merged.clone();
                let list: Vec<String> = conflicts.iter().cloned().collect();
                (
                    merged,
                    conflicts,
                    format!(
                        "CONFLICT (content): Merge conflict in {}\nAutomatic merge failed; fix conflicts and then commit the result.\n",
                        list.join(", ")
                    ),
                )
            }
        }
    };

    let (new_files, conflicts, msg) = outcome;
    sync_worktree_exact(
        &mut session.vfs,
        &root,
        &wt_before,
        &new_files,
        &session.user,
    );
    if conflicts.is_empty() {
        CommandOutput::ok(msg)
    } else {
        CommandOutput::err(msg, 1)
    }
}

fn git_rebase(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let Some(onto_branch) = args.first() else {
        return CommandOutput::err("usage: git rebase <branch>\n", 1);
    };
    let wt_before = scan_worktree_files(&session.vfs, &root, &session.user);
    let (new_files, msg) = {
        let repo = session.git.repos.get_mut(&root).unwrap();
        let Some(onto_id) = repo.branches.get(onto_branch).cloned() else {
            return CommandOutput::err(format!("fatal: invalid upstream '{}'\n", onto_branch), 128);
        };
        let Some(our_id) = repo.head_commit_id() else {
            return CommandOutput::err("fatal: HEAD has no commits\n", 128);
        };
        if repo.is_ancestor(&onto_id, &our_id) {
            return CommandOutput::ok("Current branch is up to date.\n");
        }
        let Some(lca) = repo.find_lca(&our_id, &onto_id) else {
            return CommandOutput::err("fatal: no common ancestor found for rebase\n", 128);
        };
        let to_replay = repo.commits_between(&our_id, &lca);
        let mut tip_id = onto_id.clone();
        let mut tip_files = repo.commits[&onto_id].files.clone();
        for orig in to_replay {
            let parent_files = orig
                .parents
                .first()
                .and_then(|pid| repo.commits.get(pid))
                .map(|c| c.files.clone())
                .unwrap_or_default();
            let (merged, conflicts) =
                three_way_merge(&parent_files, &tip_files, &orig.files, &orig.id);
            if !conflicts.is_empty() {
                repo.conflicts = conflicts;
                repo.index = merged.clone();
                return CommandOutput::err(
                    format!(
                        "CONFLICT while replaying commit {} onto {}\n",
                        orig.id, onto_branch
                    ),
                    1,
                );
            }
            let new_id = repo.alloc_commit_id(&format!("rebase:{}", orig.message));
            let author = orig.author.clone();
            let ts = 1_735_400_000 + repo.next_seq * 60;
            repo.commits.insert(
                new_id.clone(),
                GitCommit {
                    id: new_id.clone(),
                    parents: vec![tip_id],
                    message: orig.message,
                    author,
                    files: merged.clone(),
                    timestamp: ts,
                },
            );
            tip_id = new_id;
            tip_files = merged;
        }
        repo.set_head_commit(tip_id);
        repo.index = tip_files.clone();
        (
            tip_files,
            format!(
                "Successfully rebased and updated current branch onto {}.\n",
                onto_branch
            ),
        )
    };
    sync_worktree_exact(
        &mut session.vfs,
        &root,
        &wt_before,
        &new_files,
        &session.user,
    );
    CommandOutput::ok(msg)
}

fn git_remote(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if args.is_empty() || args[0] == "-v" {
        let verbose = args.first().map(String::as_str) == Some("-v");
        let repo = &session.git.repos[&root];
        let mut out = String::new();
        for (name, url) in &repo.remotes {
            if verbose {
                out.push_str(&format!(
                    "{}\t{} (fetch)\n{}\t{} (push)\n",
                    name, url, name, url
                ));
            } else {
                out.push_str(&format!("{}\n", name));
            }
        }
        return CommandOutput::ok(out);
    }
    if args[0] == "add" && args.len() >= 3 {
        let (name, url) = (args[1].clone(), args[2].clone());
        let repo = session.git.repos.get_mut(&root).unwrap();
        repo.remotes.insert(name, url.clone());
        session
            .git
            .remotes
            .entry(url.clone())
            .or_insert_with(|| GitRemoteRepo {
                url,
                ..Default::default()
            });
        return CommandOutput::ok_empty();
    }
    CommandOutput::err("usage: git remote [-v | add <name> <url>]\n", 1)
}

fn git_clone(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(url) = args.first().cloned() else {
        return CommandOutput::err("usage: git clone <url> [dir]\n", 1);
    };
    let dir_name = args.get(1).cloned().unwrap_or_else(|| {
        url.rsplit('/')
            .next()
            .unwrap_or("repo")
            .trim_end_matches(".git")
            .to_string()
    });
    let dest = crate::commands::resolve_arg_path(session, &dir_name);
    let _ = session
        .vfs
        .mkdir_all("/", &dest, Mode::new(0o755), &session.user);
    let _ = session.vfs.mkdir_all(
        "/",
        &format!("{}/.git", dest.trim_end_matches('/')),
        Mode::new(0o755),
        &session.user,
    );

    let remote = session
        .git
        .remotes
        .entry(url.clone())
        .or_insert_with(|| GitRemoteRepo {
            url: url.clone(),
            ..Default::default()
        })
        .clone();

    let mut repo = GitRepo::new(
        dest.clone(),
        session.git.global_name.clone(),
        session.git.global_email.clone(),
    );
    repo.remotes.insert("origin".into(), url.clone());
    repo.branches = remote.branches.clone();
    repo.commits = remote.commits.clone();
    let files = repo.head_files();
    repo.index = files.clone();
    session.git.repos.insert(dest.clone(), repo);
    write_worktree_files(&mut session.vfs, &dest, &files, &session.user);
    session
        .processes
        .record_net_activity("git", &url, 4096, 512);
    CommandOutput::ok(format!(
        "Cloning into '{}'...\ndone (simulated).\n",
        dir_name
    ))
}

fn git_fetch(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let rname = args.first().map(String::as_str).unwrap_or("origin");
    let Some(url) = session.git.repos[&root].remotes.get(rname).cloned() else {
        return CommandOutput::err(
            format!(
                "fatal: '{}' does not appear to be a git repository\n",
                rname
            ),
            128,
        );
    };
    let Some(remote) = session.git.remotes.get(&url).cloned() else {
        return CommandOutput::ok("From simulated remote: already up to date.\n");
    };
    let repo = session.git.repos.get_mut(&root).unwrap();
    for (k, v) in remote.commits {
        repo.commits.entry(k).or_insert(v);
    }
    session
        .processes
        .record_net_activity("git", &url, 2048, 256);
    CommandOutput::ok(format!("From {}\n * fetched simulated objects\n", url))
}

fn git_push(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let pos: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    let rname = pos.first().copied().unwrap_or("origin");
    let repo_snap = session.git.repos[&root].clone();
    let branch = pos
        .get(1)
        .map(|s| (*s).to_string())
        .or(repo_snap.head_branch.clone())
        .unwrap_or_else(|| "main".into());
    let Some(url) = repo_snap.remotes.get(rname).cloned() else {
        return CommandOutput::err(
            format!("fatal: No configured push destination '{}'\n", rname),
            128,
        );
    };
    let Some(local_tip) = repo_snap.branches.get(&branch).cloned() else {
        return CommandOutput::err(
            format!("error: src refspec {} does not match any\n", branch),
            1,
        );
    };

    let remote = session
        .git
        .remotes
        .entry(url.clone())
        .or_insert_with(|| GitRemoteRepo {
            url: url.clone(),
            ..Default::default()
        });

    if let Some(remote_tip) = remote.branches.get(&branch).cloned() {
        if remote_tip != local_tip && !repo_snap.is_ancestor(&remote_tip, &local_tip) {
            return CommandOutput::err(
                format!(
                    "! [rejected]        {} -> {} (non-fast-forward)\nhint: Updates were rejected because the remote contains work that you do not have locally. Run `git pull` first.\n",
                    branch, branch
                ),
                1,
            );
        }
    }

    for (k, v) in repo_snap.commits {
        remote.commits.entry(k).or_insert(v);
    }
    remote.branches.insert(branch.clone(), local_tip);
    session
        .processes
        .record_net_activity("git", &url, 256, 3072);
    CommandOutput::ok(format!("To {}\n   -> {} (simulated)\n", url, branch))
}

fn git_pull(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let root = match require_repo_root(session) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let pos: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    let rname = pos.first().copied().unwrap_or("origin");
    let wt_before = scan_worktree_files(&session.vfs, &root, &session.user);
    let (url, branch) = {
        let repo = &session.git.repos[&root];
        let Some(url) = repo.remotes.get(rname).cloned() else {
            return CommandOutput::err(format!("fatal: No remote '{}'\n", rname), 128);
        };
        let br = pos
            .get(1)
            .map(|s| (*s).to_string())
            .or_else(|| repo.head_branch.clone())
            .unwrap_or_else(|| "main".into());
        (url, br)
    };
    let Some(remote) = session.git.remotes.get(&url).cloned() else {
        return CommandOutput::ok("Already up to date.\n");
    };
    let Some(remote_tip) = remote.branches.get(&branch).cloned() else {
        return CommandOutput::ok("Already up to date.\n");
    };

    let files_out = {
        let repo = session.git.repos.get_mut(&root).unwrap();
        for (k, v) in &remote.commits {
            repo.commits.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let our_tip = repo.head_commit_id();
        if our_tip.as_deref() == Some(remote_tip.as_str()) {
            return CommandOutput::ok("Already up to date.\n");
        }
        let files = repo
            .commits
            .get(&remote_tip)
            .map(|c| c.files.clone())
            .unwrap_or_default();
        match our_tip {
            None => {
                repo.set_head_commit(remote_tip.clone());
                repo.index = files.clone();
                Ok((files, format!("Fast-forward to {}\n", remote_tip)))
            }
            Some(ref tip) if repo.is_ancestor(tip, &remote_tip) => {
                repo.set_head_commit(remote_tip.clone());
                repo.index = files.clone();
                Ok((files, format!("Fast-forward to {}\n", remote_tip)))
            }
            Some(our_id) => {
                let base_id = repo.find_lca(&our_id, &remote_tip);
                let base = base_id
                    .and_then(|id| repo.commits.get(&id))
                    .map(|c| c.files.clone())
                    .unwrap_or_default();
                let ours = repo.head_files();
                let (merged, conflicts) =
                    three_way_merge(&base, &ours, &files, &format!("{}/{}", rname, branch));
                if conflicts.is_empty() {
                    let msg = format!("Merge branch '{}' of {}", branch, url);
                    let id = repo.alloc_commit_id(&msg);
                    let author = repo.author_label();
                    let ts = 1_735_400_000 + repo.next_seq * 60;
                    repo.commits.insert(
                        id.clone(),
                        GitCommit {
                            id: id.clone(),
                            parents: vec![our_id, remote_tip],
                            message: msg,
                            author,
                            files: merged.clone(),
                            timestamp: ts,
                        },
                    );
                    repo.set_head_commit(id.clone());
                    repo.index = merged.clone();
                    Ok((merged, format!("Pulled and merged ({}).\n", id)))
                } else {
                    repo.conflicts = conflicts;
                    repo.merge_head = Some(remote_tip);
                    repo.index = merged.clone();
                    Err(merged)
                }
            }
        }
    };

    session
        .processes
        .record_net_activity("git", &url, 3072, 256);
    match files_out {
        Ok((files, msg)) => {
            sync_worktree_exact(&mut session.vfs, &root, &wt_before, &files, &session.user);
            CommandOutput::ok(msg)
        }
        Err(merged) => {
            sync_worktree_exact(&mut session.vfs, &root, &wt_before, &merged, &session.user);
            CommandOutput::err(
                "CONFLICT (content): Resolve conflicts after pull and commit.\n",
                1,
            )
        }
    }
}

pub fn create_pull_request_in_remote(
    git: &mut crate::git_sim::GitState,
    repo_path: &str,
    title: &str,
    source_branch: &str,
    target_branch: &str,
) -> Result<crate::git_sim::GitPullRequest, String> {
    let repo = git
        .repos
        .get(repo_path)
        .ok_or_else(|| format!("Repository '{}' not found", repo_path))?;
    let url = repo
        .remotes
        .get("origin")
        .cloned()
        .unwrap_or_else(|| format!("sim://local{}", repo_path));
    let remote = git
        .remotes
        .entry(url.clone())
        .or_insert_with(|| GitRemoteRepo {
            url,
            ..Default::default()
        });
    let id = remote.next_pr_id;
    remote.next_pr_id += 1;
    let pr = crate::git_sim::GitPullRequest {
        id,
        title: title.to_string(),
        source_branch: source_branch.to_string(),
        target_branch: target_branch.to_string(),
        status: "open".into(),
    };
    remote.pull_requests.push(pr.clone());
    Ok(pr)
}

pub fn merge_pull_request_in_repo(
    session: &mut ShellSession,
    repo_path: &str,
    pr_id: u32,
) -> Result<String, String> {
    let (url, src, tgt) = {
        let repo = session
            .git
            .repos
            .get(repo_path)
            .ok_or_else(|| format!("Repository '{}' not found", repo_path))?;
        let url = repo
            .remotes
            .get("origin")
            .cloned()
            .unwrap_or_else(|| format!("sim://local{}", repo_path));
        let remote = session
            .git
            .remotes
            .get(&url)
            .ok_or_else(|| "Remote not found".to_string())?;
        let pr = remote
            .pull_requests
            .iter()
            .find(|p| p.id == pr_id)
            .ok_or_else(|| format!("PR #{} not found", pr_id))?;
        (url, pr.source_branch.clone(), pr.target_branch.clone())
    };
    let saved_cwd = session.cwd.clone();
    session.cwd = repo_path.to_string();
    let _ = git_checkout(session, &[tgt]);
    let merge_res = git_merge(session, &[src]);
    session.cwd = saved_cwd;
    if merge_res.exit_code != 0 {
        return Err(merge_res.stderr);
    }
    if let Some(remote) = session.git.remotes.get_mut(&url) {
        if let Some(pr) = remote.pull_requests.iter_mut().find(|p| p.id == pr_id) {
            pr.status = "merged".into();
        }
    }
    Ok(merge_res.stdout)
}
