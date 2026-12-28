use chrono::{DateTime, Utc};
use nexshell_vfs::{format_mode, glob_match, parse_chmod, Mode, NodeKind};

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::ShellSession;

pub fn cmd_mkdir(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut parents = false;
    let mut mode = Mode::new(0o755 & !session.umask);
    let mut dirs = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-p" || a == "--parents" {
            parents = true;
        } else if a == "-m" || a == "--mode" {
            if let Some(spec) = args.get(i + 1) {
                match parse_chmod(mode, true, spec) {
                    Ok(m) => mode = m,
                    Err(e) => return CommandOutput::err(format!("mkdir: {}\n", e), 1),
                }
                i += 1;
            }
        } else if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'p' => parents = true,
                    'v' => {}
                    _ => {
                        return CommandOutput::err(
                            format!("mkdir: invalid option -- '{}'\n", c),
                            1,
                        );
                    }
                }
            }
        } else {
            dirs.push(a.clone());
        }
        i += 1;
    }

    if dirs.is_empty() {
        return CommandOutput::err(
            "mkdir: missing operand\nTry 'man mkdir' for more information.\n",
            1,
        );
    }

    let mut err = String::new();
    let mut code = 0;
    for d in dirs {
        let abs = resolve_arg_path(session, &d);
        let res = if parents {
            session.vfs.mkdir_all("/", &abs, mode, &session.user)
        } else {
            session.vfs.mkdir("/", &abs, mode, &session.user)
        };
        if let Err(e) = res {
            err.push_str(&format!("mkdir: cannot create directory '{}': {}\n", d, e));
            code = 1;
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_touch(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let files: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if files.is_empty() {
        return CommandOutput::err("touch: missing file operand\n", 1);
    }
    let mut err = String::new();
    let mut code = 0;
    for f in files {
        let abs = resolve_arg_path(session, f);
        if let Err(e) = session.vfs.touch("/", &abs, &session.user) {
            err.push_str(&format!("touch: cannot touch '{}': {}\n", f, e));
            code = 1;
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_cp(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut recursive = false;
    let mut verbose = false;
    let mut paths = Vec::new();

    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'r' | 'R' => recursive = true,
                    'v' => verbose = true,
                    'f' | 'p' | 'a' => {
                        if c == 'a' {
                            recursive = true;
                        }
                    }
                    _ => return CommandOutput::err(format!("cp: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            paths.push(a.clone());
        }
    }

    if paths.len() < 2 {
        return CommandOutput::err("cp: missing destination file operand\n", 1);
    }
    let dst = paths.pop().unwrap();
    let dst_abs = resolve_arg_path(session, &dst);
    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;

    for src in paths {
        let src_abs = resolve_arg_path(session, &src);
        match session
            .vfs
            .copy_node("/", &src_abs, &dst_abs, recursive, &session.user)
        {
            Ok(()) => {
                if verbose {
                    out.push_str(&format!("'{}' -> '{}'\n", src, dst));
                }
            }
            Err(e) => {
                err.push_str(&format!("cp: {}\n", e));
                code = 1;
            }
        }
    }
    CommandOutput::mixed(out, err, code)
}

pub fn cmd_mv(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut verbose = false;
    let mut no_clobber = false;
    let mut paths = Vec::new();

    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'v' => verbose = true,
                    'n' => no_clobber = true,
                    'f' => {}
                    _ => return CommandOutput::err(format!("mv: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            paths.push(a.clone());
        }
    }

    if paths.len() < 2 {
        return CommandOutput::err("mv: missing destination file operand\n", 1);
    }
    let dst = paths.pop().unwrap();
    let dst_abs = resolve_arg_path(session, &dst);
    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;

    for src in paths {
        if no_clobber && session.vfs.exists("/", &dst_abs) && !session.vfs.is_dir("/", &dst_abs) {
            continue;
        }
        let src_abs = resolve_arg_path(session, &src);
        match session
            .vfs
            .move_node("/", &src_abs, &dst_abs, &session.user)
        {
            Ok(()) => {
                if verbose {
                    out.push_str(&format!("renamed '{}' -> '{}'\n", src, dst));
                }
            }
            Err(e) => {
                err.push_str(&format!("mv: {}\n", e));
                code = 1;
            }
        }
    }
    CommandOutput::mixed(out, err, code)
}

pub fn cmd_rm(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut recursive = false;
    let mut force = false;
    let mut verbose = false;
    let mut empty_dir = false;
    let mut paths = Vec::new();

    for a in args {
        if a == "--" {
            continue;
        }
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'r' | 'R' => recursive = true,
                    'f' => force = true,
                    'v' => verbose = true,
                    'd' => empty_dir = true,
                    _ => return CommandOutput::err(format!("rm: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            paths.push(a.clone());
        }
    }

    if paths.is_empty() {
        if force {
            return CommandOutput::ok_empty();
        }
        return CommandOutput::err(
            "rm: missing operand\nTry 'man rm' for more information.\n",
            1,
        );
    }

    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;

    for p in paths {
        let abs = resolve_arg_path(session, &p);
        if abs == "/" {
            err.push_str("rm: it is dangerous to operate recursively on '/'\n");
            code = 1;
            continue;
        }
        let res = if recursive {
            session.vfs.remove_all("/", &abs, &session.user)
        } else if empty_dir && session.vfs.is_dir("/", &abs) {
            session.vfs.remove_dir("/", &abs, &session.user)
        } else {
            session.vfs.remove_file("/", &abs, &session.user)
        };
        match res {
            Ok(()) => {
                if verbose {
                    out.push_str(&format!("removed '{}'\n", p));
                }
            }
            Err(e) => {
                if force && matches!(e, nexshell_vfs::VfsError::NotFound { .. }) {
                    continue;
                }
                err.push_str(&format!("rm: cannot remove '{}': {}\n", p, e));
                code = 1;
            }
        }
    }
    CommandOutput::mixed(out, err, code)
}

pub fn cmd_rmdir(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let dirs: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if dirs.is_empty() {
        return CommandOutput::err("rmdir: missing operand\n", 1);
    }
    let mut err = String::new();
    let mut code = 0;
    for d in dirs {
        let abs = resolve_arg_path(session, d);
        if let Err(e) = session.vfs.remove_dir("/", &abs, &session.user) {
            err.push_str(&format!("rmdir: failed to remove '{}': {}\n", d, e));
            code = 1;
        }
    }
    CommandOutput::mixed("", err, code)
}

pub fn cmd_ln(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut symbolic = false;
    let mut force = false;
    let mut paths = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    's' => symbolic = true,
                    'f' => force = true,
                    'n' => {}
                    _ => return CommandOutput::err(format!("ln: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            paths.push(a.clone());
        }
    }
    if paths.len() != 2 {
        return CommandOutput::err("ln: usage: ln -s TARGET LINK_NAME\n", 1);
    }
    let (target, link_name) = (&paths[0], &paths[1]);
    let link_abs = resolve_arg_path(session, link_name);
    if force && session.vfs.lstat("/", &link_abs).is_ok() {
        let _ = session.vfs.remove_file("/", &link_abs, &session.user);
    }
    if symbolic {
        match session
            .vfs
            .create_symlink("/", target, &link_abs, &session.user)
        {
            Ok(_) => CommandOutput::ok_empty(),
            Err(e) => CommandOutput::err(
                format!(
                    "ln: failed to create symbolic link '{}': {}\n",
                    link_name, e
                ),
                1,
            ),
        }
    } else {
        // Hard link fallback simulated as copy
        let src_abs = resolve_arg_path(session, target);
        match session
            .vfs
            .copy_node("/", &src_abs, &link_abs, false, &session.user)
        {
            Ok(()) => CommandOutput::ok_empty(),
            Err(e) => CommandOutput::err(format!("ln: {}\n", e), 1),
        }
    }
}

pub fn cmd_stat(session: &ShellSession, args: &[String]) -> CommandOutput {
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if paths.is_empty() {
        return CommandOutput::err("stat: missing operand\n", 1);
    }
    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;
    for p in paths {
        let abs = resolve_arg_path(session, p);
        match session.vfs.lstat("/", &abs) {
            Ok(info) => {
                let dt = DateTime::<Utc>::from_timestamp(info.meta.modified_at, 0)
                    .unwrap_or_else(Utc::now);
                let link = match &info.kind {
                    NodeKind::Symlink { target } => format!(" -> {}", target),
                    _ => String::new(),
                };
                out.push_str(&format!(
                    "  File: {}{}\n  Size: {:<10} Inode: {:<8} Links: {}\nAccess: ({}/{})  Uid: ({:>4}/{})   Gid: ({:>4}/{})\nModify: {}\nType: {}\n",
                    p, link, info.kind.size_bytes(), info.id, info.nlink,
                    info.meta.mode.format_octal(), format_mode(&info.kind, info.meta.mode),
                    info.meta.uid, info.meta.owner, info.meta.gid, info.meta.group,
                    dt.format("%Y-%m-%d %H:%M:%S UTC"), info.kind.kind_name()
                ));
            }
            Err(e) => {
                err.push_str(&format!("stat: cannot stat '{}': {}\n", p, e));
                code = 1;
            }
        }
    }
    CommandOutput::mixed(out, err, code)
}

pub fn cmd_file(session: &ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err("file: missing operand\n", 1);
    }
    let mut out = String::new();
    for p in args {
        let abs = resolve_arg_path(session, p);
        match session.vfs.lstat("/", &abs) {
            Ok(info) => {
                let desc = match &info.kind {
                    NodeKind::Directory { .. } => "directory",
                    NodeKind::Symlink { .. } => "symbolic link",
                    NodeKind::Device(_) => "character special device",
                    NodeKind::ProcVirtual(_) | NodeKind::SysVirtual(_) => "virtual ASCII text",
                    NodeKind::File { data } => {
                        if data.starts_with(&[0x1f, 0x8b]) {
                            "gzip compressed data"
                        } else if data.len() > 262 && &data[257..262] == b"ustar" {
                            "POSIX tar archive"
                        } else if data.starts_with(b"#!/bin/bash") || data.starts_with(b"#!/bin/sh")
                        {
                            "Bourne-Again shell script, ASCII text executable"
                        } else if data.is_empty() {
                            "empty"
                        } else if data.iter().all(|b| b.is_ascii()) {
                            "ASCII text"
                        } else {
                            "data (binary)"
                        }
                    }
                };
                out.push_str(&format!("{}: {}\n", p, desc));
            }
            Err(e) => out.push_str(&format!("{}: cannot open ({})\n", p, e)),
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_readlink(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut canonical = false;
    let mut path = None;
    for a in args {
        if a == "-f" {
            canonical = true;
        } else {
            path = Some(a.as_str());
        }
    }
    let Some(p) = path else {
        return CommandOutput::err("readlink: missing operand\n", 1);
    };
    let abs = resolve_arg_path(session, p);
    if canonical {
        match session.vfs.resolve("/", &abs, true) {
            Ok((_, r)) => CommandOutput::ok(format!("{}\n", r)),
            Err(_) => CommandOutput::err("", 1),
        }
    } else {
        match session.vfs.read_link("/", &abs) {
            Ok(t) => CommandOutput::ok(format!("{}\n", t)),
            Err(_) => CommandOutput::err("", 1),
        }
    }
}

pub fn cmd_find(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut start = ".".to_string();
    let mut i = 0;
    if let Some(first) = args.first() {
        if !first.starts_with('-') {
            start = first.clone();
            i = 1;
        }
    }

    let mut name_pat: Option<String> = None;
    let mut iname_pat: Option<String> = None;
    let mut kind_filter: Option<char> = None;
    let mut max_depth: usize = 32;
    let mut perm_filter: Option<u16> = None;
    let mut empty_only = false;
    let mut min_size: Option<usize> = None;
    let mut max_size: Option<usize> = None;

    while i < args.len() {
        match args[i].as_str() {
            "-name" => {
                name_pat = args.get(i + 1).cloned();
                i += 1;
            }
            "-iname" => {
                iname_pat = args.get(i + 1).map(|s| s.to_lowercase());
                i += 1;
            }
            "-type" => {
                kind_filter = args.get(i + 1).and_then(|s| s.chars().next());
                i += 1;
            }
            "-maxdepth" => {
                if let Some(v) = args.get(i + 1) {
                    max_depth = v.parse().unwrap_or(32);
                }
                i += 1;
            }
            "-perm" => {
                if let Some(v) = args.get(i + 1) {
                    perm_filter = u16::from_str_radix(v.trim_start_matches('-'), 8).ok();
                }
                i += 1;
            }
            "-empty" => empty_only = true,
            "-size" => {
                if let Some(v) = args.get(i + 1) {
                    let (cmp, rest) = if let Some(r) = v.strip_prefix('+') {
                        ('+', r)
                    } else if let Some(r) = v.strip_prefix('-') {
                        ('-', r)
                    } else {
                        ('=', v.as_str())
                    };
                    let mult = if rest.ends_with('k') || rest.ends_with('K') {
                        1024usize
                    } else if rest.ends_with('M') || rest.ends_with('m') {
                        1024 * 1024
                    } else {
                        1
                    };
                    let num = rest
                        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                        .parse::<usize>()
                        .unwrap_or(0)
                        * mult;
                    if cmp == '+' {
                        min_size = Some(num);
                    } else if cmp == '-' {
                        max_size = Some(num);
                    }
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let root_abs = resolve_arg_path(session, &start);
    if !session.vfs.exists("/", &root_abs) {
        return CommandOutput::err(format!("find: '{}': No such file or directory\n", start), 1);
    }

    let mut matches = Vec::new();
    let opts = FindOpts {
        name_pat,
        iname_pat,
        kind_filter,
        max_depth,
        perm_filter,
        empty_only,
        min_size,
        max_size,
    };
    find_walk(session, &root_abs, &start, 0, &opts, &mut matches);
    let out = if matches.is_empty() {
        String::new()
    } else {
        format!("{}\n", matches.join("\n"))
    };
    CommandOutput::ok(out)
}

struct FindOpts {
    name_pat: Option<String>,
    iname_pat: Option<String>,
    kind_filter: Option<char>,
    max_depth: usize,
    perm_filter: Option<u16>,
    empty_only: bool,
    min_size: Option<usize>,
    max_size: Option<usize>,
}

fn find_walk(
    session: &ShellSession,
    abs: &str,
    disp: &str,
    depth: usize,
    opts: &FindOpts,
    out: &mut Vec<String>,
) {
    let Ok(info) = session.vfs.lstat("/", abs) else {
        return;
    };
    let name = nexshell_vfs::base_name(abs);
    let mut ok = true;
    if let Some(pat) = &opts.name_pat {
        ok &= glob_match(pat, &name);
    }
    if let Some(ipat) = &opts.iname_pat {
        ok &= glob_match(ipat, &name.to_lowercase());
    }
    if let Some(kf) = opts.kind_filter {
        ok &= match kf {
            'f' => info.kind.is_file(),
            'd' => info.kind.is_dir(),
            'l' => info.kind.is_symlink(),
            _ => true,
        };
    }
    if let Some(pm) = opts.perm_filter {
        ok &= info.meta.mode.bits() == pm;
    }
    if opts.empty_only {
        ok &= match &info.kind {
            NodeKind::File { data } => data.is_empty(),
            NodeKind::Directory { children } => children.is_empty(),
            _ => false,
        };
    }
    if let Some(min) = opts.min_size {
        ok &= info.kind.size_bytes() > min;
    }
    if let Some(max) = opts.max_size {
        ok &= info.kind.size_bytes() < max;
    }
    if ok {
        out.push(disp.to_string());
    }

    if info.kind.is_dir() && depth < opts.max_depth {
        if let Ok(entries) = session.vfs.list_dir("/", abs, &session.user) {
            for e in entries {
                let child_abs = format!("{}/{}", abs.trim_end_matches('/'), e.name);
                let child_disp = if disp == "/" {
                    format!("/{}", e.name)
                } else {
                    format!("{}/{}", disp.trim_end_matches('/'), e.name)
                };
                find_walk(session, &child_abs, &child_disp, depth + 1, opts, out);
            }
        }
    }
}
