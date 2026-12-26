use chrono::{DateTime, Utc};
use nexshell_vfs::{base_name, format_mode, is_hidden, parent_dir, NodeKind};

use crate::commands::{human_size, resolve_arg_path, CommandOutput};
use crate::ShellSession;

pub fn cmd_pwd(session: &ShellSession) -> CommandOutput {
    CommandOutput::ok(format!("{}\n", session.cwd))
}

pub fn cmd_cd(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let target = match args.first().map(String::as_str) {
        None | Some("~") => session.home(),
        Some("-") => {
            let prev = session.prev_cwd.clone();
            let old = std::mem::replace(&mut session.cwd, prev.clone());
            session.prev_cwd = old;
            return CommandOutput::ok(format!("{}\n", prev));
        }
        Some(p) => resolve_arg_path(session, p),
    };

    match session.vfs.can_enter_dir("/", &target, &session.user) {
        Ok(resolved) => {
            session.prev_cwd = std::mem::replace(&mut session.cwd, resolved);
            CommandOutput::ok_empty()
        }
        Err(e) => CommandOutput::err(format!("cd: {}\n", e), 1),
    }
}

pub fn cmd_ls(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut long = false;
    let mut all = false;
    let mut almost_all = false;
    let mut human = false;
    let mut recursive = false;
    let mut sort_time = false;
    let mut sort_size = false;
    let mut reverse = false;
    let mut one_per_line = false;
    let mut targets: Vec<String> = Vec::new();

    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with("--") {
            match arg.as_str() {
                "--all" => all = true,
                "--almost-all" => almost_all = true,
                "--human-readable" => human = true,
                "--recursive" => recursive = true,
                "--reverse" => reverse = true,
                _ => {}
            }
        } else if arg.starts_with('-') && arg.len() > 1 {
            for ch in arg.chars().skip(1) {
                match ch {
                    'l' => long = true,
                    'a' => all = true,
                    'A' => almost_all = true,
                    'h' => human = true,
                    'R' => recursive = true,
                    't' => sort_time = true,
                    'S' => sort_size = true,
                    'r' => reverse = true,
                    '1' => one_per_line = true,
                    'd' => {}
                    other => {
                        return CommandOutput::err(
                            format!(
                                "ls: invalid option -- '{}'\nTry 'ls --help' or 'man ls'.\n",
                                other
                            ),
                            2,
                        );
                    }
                }
            }
        } else {
            targets.push(arg.clone());
        }
    }

    if targets.is_empty() {
        targets.push(".".to_string());
    }

    let mut out = String::new();
    let mut err = String::new();
    let mut exit_code = 0;
    let multi = targets.len() > 1;

    for (idx, t) in targets.iter().enumerate() {
        let abs = resolve_arg_path(session, t);
        match session.vfs.lstat("/", &abs) {
            Ok(info) => {
                if info.kind.is_dir()
                    || (matches!(info.kind, NodeKind::Symlink { .. })
                        && session.vfs.is_dir("/", &abs))
                {
                    if multi || recursive {
                        if idx > 0 {
                            out.push('\n');
                        }
                        out.push_str(&format!("{}:\n", t));
                    }
                    let opts = LsOpts {
                        long,
                        all,
                        almost_all,
                        human,
                        recursive,
                        sort_time,
                        sort_size,
                        reverse,
                        one_per_line,
                    };
                    if let Err(e) = format_ls_dir(session, &abs, t, &opts, &mut out) {
                        err.push_str(&format!("ls: {}\n", e));
                        exit_code = 2;
                    }
                } else {
                    if long {
                        out.push_str(&format_long_line(
                            &info.meta,
                            &info.kind,
                            info.nlink,
                            &base_name(&abs),
                            human,
                        ));
                        out.push('\n');
                    } else {
                        out.push_str(&colorize_name(
                            &base_name(&abs),
                            &info.kind,
                            info.meta.mode.bits(),
                        ));
                        out.push('\n');
                    }
                }
            }
            Err(e) => {
                err.push_str(&format!(
                    "ls: cannot access '{}': {}\n",
                    t,
                    e.to_string()
                        .split(": ")
                        .nth(1)
                        .unwrap_or("No such file or directory")
                ));
                exit_code = 2;
            }
        }
    }

    CommandOutput::mixed(out, err, exit_code)
}

struct LsOpts {
    long: bool,
    all: bool,
    almost_all: bool,
    human: bool,
    recursive: bool,
    sort_time: bool,
    sort_size: bool,
    reverse: bool,
    one_per_line: bool,
}

fn format_ls_dir(
    session: &ShellSession,
    abs: &str,
    display: &str,
    opts: &LsOpts,
    out: &mut String,
) -> Result<(), nexshell_vfs::VfsError> {
    let mut entries = session.vfs.list_dir("/", abs, &session.user)?;
    if !opts.all && !opts.almost_all {
        entries.retain(|e| !is_hidden(&e.name));
    }

    if opts.sort_time {
        entries.sort_by(|a, b| {
            b.meta
                .modified_at
                .cmp(&a.meta.modified_at)
                .then(a.name.cmp(&b.name))
        });
    } else if opts.sort_size {
        entries.sort_by(|a, b| {
            b.kind
                .size_bytes()
                .cmp(&a.kind.size_bytes())
                .then(a.name.cmp(&b.name))
        });
    } else {
        entries.sort_by_key(|a| a.name.to_lowercase());
    }
    if opts.reverse {
        entries.reverse();
    }

    if opts.long {
        let total_blocks: u64 = entries
            .iter()
            .map(|e| (e.kind.size_bytes() as u64).div_ceil(1024))
            .sum();
        out.push_str(&format!("total {}\n", total_blocks));
        if opts.all {
            if let Ok(dot) = session.vfs.stat("/", abs) {
                out.push_str(&format_long_line(
                    &dot.meta, &dot.kind, dot.nlink, ".", opts.human,
                ));
                out.push('\n');
            }
            let par = parent_dir(abs);
            if let Ok(dotdot) = session.vfs.stat("/", &par) {
                out.push_str(&format_long_line(
                    &dotdot.meta,
                    &dotdot.kind,
                    dotdot.nlink,
                    "..",
                    opts.human,
                ));
                out.push('\n');
            }
        }
        for e in &entries {
            let child_path = format!("{}/{}", abs.trim_end_matches('/'), e.name);
            let nlink = session
                .vfs
                .lstat("/", &child_path)
                .map(|s| s.nlink)
                .unwrap_or(1);
            out.push_str(&format_long_line(
                &e.meta, &e.kind, nlink, &e.name, opts.human,
            ));
            out.push('\n');
        }
    } else {
        let mut names = Vec::new();
        if opts.all {
            names.push("\x1b[1;34m.\x1b[0m".to_string());
            names.push("\x1b[1;34m..\x1b[0m".to_string());
        }
        for e in &entries {
            names.push(colorize_name(&e.name, &e.kind, e.meta.mode.bits()));
        }
        if !names.is_empty() {
            let sep = if opts.one_per_line { "\n" } else { "  " };
            out.push_str(&names.join(sep));
            out.push('\n');
        }
    }

    if opts.recursive {
        for e in entries {
            if e.kind.is_dir() {
                let child_abs = format!("{}/{}", abs.trim_end_matches('/'), e.name);
                let child_disp = if display == "." {
                    format!("./{}", e.name)
                } else {
                    format!("{}/{}", display.trim_end_matches('/'), e.name)
                };
                out.push_str(&format!("\n{}:\n", child_disp));
                let _ = format_ls_dir(session, &child_abs, &child_disp, opts, out);
            }
        }
    }
    Ok(())
}

fn format_long_line(
    meta: &nexshell_vfs::Metadata,
    kind: &NodeKind,
    nlink: usize,
    name: &str,
    human: bool,
) -> String {
    let mode_str = format_mode(kind, meta.mode);
    let size_str = if human {
        format!("{:>5}", human_size(kind.size_bytes() as u64))
    } else {
        format!("{:>6}", kind.size_bytes())
    };
    let dt = DateTime::<Utc>::from_timestamp(meta.modified_at, 0).unwrap_or_else(Utc::now);
    let date_str = dt.format("%b %e %H:%M").to_string();
    let colored = colorize_name(name, kind, meta.mode.bits());
    let link_suffix = match kind {
        NodeKind::Symlink { target } => format!(" -> {}", target),
        _ => String::new(),
    };
    format!(
        "{} {:>2} {:<8} {:<8} {} {} {}{}",
        mode_str, nlink, meta.owner, meta.group, size_str, date_str, colored, link_suffix
    )
}

fn colorize_name(name: &str, kind: &NodeKind, mode_bits: u16) -> String {
    match kind {
        NodeKind::Directory { .. } => format!("\x1b[1;34m{}\x1b[0m", name),
        NodeKind::Symlink { .. } => format!("\x1b[1;36m{}\x1b[0m", name),
        NodeKind::Device(_) => format!("\x1b[1;33m{}\x1b[0m", name),
        NodeKind::File { .. } if mode_bits & 0o111 != 0 => format!("\x1b[1;32m{}\x1b[0m", name),
        _ if name.ends_with(".tar.gz") || name.ends_with(".gz") || name.ends_with(".tar") => {
            format!("\x1b[1;31m{}\x1b[0m", name)
        }
        _ => name.to_string(),
    }
}

pub fn cmd_tree(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut show_all = false;
    let mut max_depth = 4usize;
    let mut target = ".".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-a" => show_all = true,
            "-L" => {
                if let Some(d) = args.get(i + 1) {
                    max_depth = d.parse().unwrap_or(4);
                    i += 1;
                }
            }
            other if !other.starts_with('-') => target = other.to_string(),
            _ => {}
        }
        i += 1;
    }

    let abs = resolve_arg_path(session, &target);
    let mut out = format!("\x1b[1;34m{}\x1b[0m\n", target);
    let mut dirs = 0usize;
    let mut files = 0usize;
    if let Err(e) = tree_walk(
        session, &abs, "", 0, max_depth, show_all, &mut out, &mut dirs, &mut files,
    ) {
        return CommandOutput::err(format!("tree: {}\n", e), 1);
    }
    out.push_str(&format!("\n{} directories, {} files\n", dirs, files));
    CommandOutput::ok(out)
}

#[allow(clippy::too_many_arguments)]
fn tree_walk(
    session: &ShellSession,
    abs: &str,
    prefix: &str,
    depth: usize,
    max_depth: usize,
    show_all: bool,
    out: &mut String,
    dirs: &mut usize,
    files: &mut usize,
) -> Result<(), nexshell_vfs::VfsError> {
    if depth >= max_depth {
        return Ok(());
    }
    let mut entries = session.vfs.list_dir("/", abs, &session.user)?;
    if !show_all {
        entries.retain(|e| !is_hidden(&e.name));
    }
    let len = entries.len();
    for (idx, e) in entries.into_iter().enumerate() {
        let is_last = idx + 1 == len;
        let conn = if is_last { "└── " } else { "├── " };
        let colored = colorize_name(&e.name, &e.kind, e.meta.mode.bits());
        out.push_str(&format!("{}{}{}\n", prefix, conn, colored));
        if e.kind.is_dir() {
            *dirs += 1;
            let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
            let child = format!("{}/{}", abs.trim_end_matches('/'), e.name);
            let _ = tree_walk(
                session,
                &child,
                &next_prefix,
                depth + 1,
                max_depth,
                show_all,
                out,
                dirs,
                files,
            );
        } else {
            *files += 1;
        }
    }
    Ok(())
}

pub fn cmd_realpath(session: &ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err("realpath: missing operand\n", 1);
    }
    let out: Vec<String> = args
        .iter()
        .map(|a| {
            let p = resolve_arg_path(session, a);
            session
                .vfs
                .resolve("/", &p, true)
                .map(|(_, r)| r)
                .unwrap_or(p)
        })
        .collect();
    CommandOutput::ok(format!("{}\n", out.join("\n")))
}

pub fn cmd_basename(args: &[String]) -> CommandOutput {
    let Some(path) = args.first() else {
        return CommandOutput::err("basename: missing operand\n", 1);
    };
    let mut b = base_name(path);
    if let Some(suffix) = args.get(1) {
        if let Some(stripped) = b.strip_suffix(suffix) {
            b = stripped.to_string();
        }
    }
    CommandOutput::ok(format!("{}\n", b))
}

pub fn cmd_dirname(args: &[String]) -> CommandOutput {
    let Some(path) = args.first() else {
        return CommandOutput::err("dirname: missing operand\n", 1);
    };
    if !path.contains('/') {
        return CommandOutput::ok(".\n");
    }
    CommandOutput::ok(format!("{}\n", parent_dir(path)))
}
