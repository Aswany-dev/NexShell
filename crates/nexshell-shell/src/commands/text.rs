use std::collections::{HashMap, HashSet};

use regex::RegexBuilder;

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::ShellSession;

fn read_inputs(
    session: &ShellSession,
    files: &[String],
    stdin: &str,
) -> (Vec<(Option<String>, String)>, String, i32) {
    if files.is_empty() {
        return (vec![(None, stdin.to_string())], String::new(), 0);
    }
    let mut parts = Vec::new();
    let mut err = String::new();
    let mut code = 0;
    for f in files {
        if f == "-" {
            parts.push((None, stdin.to_string()));
            continue;
        }
        let abs = resolve_arg_path(session, f);
        match session.vfs.read_to_string("/", &abs, &session.user) {
            Ok(c) => parts.push((Some(f.clone()), c)),
            Err(e) => {
                err.push_str(&format!("{}\n", e));
                code = 1;
            }
        }
    }
    (parts, err, code)
}

pub fn cmd_echo(args: &[String]) -> CommandOutput {
    let mut newline = true;
    let mut interp = false;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-n" => newline = false,
            "-e" => interp = true,
            "-ne" | "-en" => {
                newline = false;
                interp = true;
            }
            _ => break,
        }
        idx += 1;
    }
    let mut s = args[idx..].join(" ");
    if interp {
        s = s
            .replace("\\n", "\n")
            .replace("\\t", "\t")
            .replace("\\r", "\r")
            .replace("\\\\", "\\");
    }
    if newline {
        s.push('\n');
    }
    CommandOutput::ok(s)
}

pub fn cmd_printf(args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::ok_empty();
    }
    let mut out = args[0]
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\\", "\\");
    for arg in &args[1..] {
        if let Some(pos) = out.find("%s") {
            out.replace_range(pos..pos + 2, arg);
        } else if let Some(pos) = out.find("%d") {
            let n = arg.parse::<i64>().unwrap_or(0);
            out.replace_range(pos..pos + 2, &n.to_string());
        } else {
            out.push_str(arg);
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_cat(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut number = false;
    let mut number_nonblank = false;
    let mut show_ends = false;
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'n' => number = true,
                    'b' => number_nonblank = true,
                    'E' | 'A' => show_ends = true,
                    'T' | 'v' => {}
                    _ => return CommandOutput::err(format!("cat: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    let mut line_no = 1usize;
    for (_, content) in inputs {
        if !number && !number_nonblank && !show_ends {
            out.push_str(&content);
        } else {
            for line in content.lines() {
                let suffix = if show_ends { "$" } else { "" };
                if number_nonblank {
                    if line.is_empty() {
                        out.push_str(&format!("{}\n", suffix));
                    } else {
                        out.push_str(&format!("{:>6}\t{}{}\n", line_no, line, suffix));
                        line_no += 1;
                    }
                } else if number {
                    out.push_str(&format!("{:>6}\t{}{}\n", line_no, line, suffix));
                    line_no += 1;
                } else {
                    out.push_str(&format!("{}{}\n", line, suffix));
                }
            }
        }
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("cat: {}", err)
        },
        code,
    )
}

pub fn cmd_head(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut lines = 10usize;
    let mut bytes: Option<usize> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                if let Some(n) = args.get(i + 1) {
                    lines = n.parse().unwrap_or(10);
                    i += 1;
                }
            }
            "-c" => {
                if let Some(n) = args.get(i + 1) {
                    bytes = n.parse().ok();
                    i += 1;
                }
            }
            a if a.starts_with("-n") && a.len() > 2 => lines = a[2..].parse().unwrap_or(10),
            a if a.starts_with('-') && a[1..].chars().all(|c| c.is_ascii_digit()) => {
                lines = a[1..].parse().unwrap_or(10);
            }
            other => files.push(other.to_string()),
        }
        i += 1;
    }

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    let multi = inputs.len() > 1;
    for (idx, (label, content)) in inputs.into_iter().enumerate() {
        if multi {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!("==> {} <==\n", label.unwrap_or_default()));
        }
        if let Some(b) = bytes {
            let take = b.min(content.len());
            out.push_str(&content[..take]);
        } else {
            for l in content.lines().take(lines) {
                out.push_str(l);
                out.push('\n');
            }
        }
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("head: {}", err)
        },
        code,
    )
}

pub fn cmd_tail(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut lines = 10usize;
    let mut bytes: Option<usize> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                if let Some(n) = args.get(i + 1) {
                    lines = n.trim_start_matches('+').parse().unwrap_or(10);
                    i += 1;
                }
            }
            "-c" => {
                if let Some(n) = args.get(i + 1) {
                    bytes = n.parse().ok();
                    i += 1;
                }
            }
            "-f" => {}
            a if a.starts_with("-n") && a.len() > 2 => lines = a[2..].parse().unwrap_or(10),
            a if a.starts_with('-') && a[1..].chars().all(|c| c.is_ascii_digit()) => {
                lines = a[1..].parse().unwrap_or(10);
            }
            other => files.push(other.to_string()),
        }
        i += 1;
    }

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    let multi = inputs.len() > 1;
    for (idx, (label, content)) in inputs.into_iter().enumerate() {
        if multi {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!("==> {} <==\n", label.unwrap_or_default()));
        }
        if let Some(b) = bytes {
            let start = content.len().saturating_sub(b);
            out.push_str(&content[start..]);
        } else {
            let all: Vec<&str> = content.lines().collect();
            let start = all.len().saturating_sub(lines);
            for l in &all[start..] {
                out.push_str(l);
                out.push('\n');
            }
        }
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("tail: {}", err)
        },
        code,
    )
}

pub fn cmd_wc(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut show_l = false;
    let mut show_w = false;
    let mut show_c = false;
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'l' => show_l = true,
                    'w' => show_w = true,
                    'c' | 'm' => show_c = true,
                    _ => return CommandOutput::err(format!("wc: invalid option -- '{}'\n", c), 1),
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    if !show_l && !show_w && !show_c {
        show_l = true;
        show_w = true;
        show_c = true;
    }

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    let (mut tl, mut tw, mut tc) = (0usize, 0usize, 0usize);
    let show_total = inputs.len() > 1;
    for (label, content) in inputs {
        let l = content.matches('\n').count();
        let w = content.split_whitespace().count();
        let c = content.len();
        tl += l;
        tw += w;
        tc += c;
        let mut cols = Vec::new();
        if show_l {
            cols.push(format!("{:>6}", l));
        }
        if show_w {
            cols.push(format!("{:>6}", w));
        }
        if show_c {
            cols.push(format!("{:>6}", c));
        }
        let mut line = cols.join(" ");
        if let Some(name) = label {
            line.push(' ');
            line.push_str(&name);
        }
        out.push_str(&line);
        out.push('\n');
    }
    if show_total {
        let mut cols = Vec::new();
        if show_l {
            cols.push(format!("{:>6}", tl));
        }
        if show_w {
            cols.push(format!("{:>6}", tw));
        }
        if show_c {
            cols.push(format!("{:>6}", tc));
        }
        out.push_str(&format!("{} total\n", cols.join(" ")));
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("wc: {}", err)
        },
        code,
    )
}

pub fn cmd_grep(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut insensitive = false;
    let mut line_num = false;
    let mut invert = false;
    let mut recursive = false;
    let mut count_only = false;
    let mut files_only = false;
    let mut only_matching = false;
    let mut whole_word = false;
    let mut pattern: Option<String> = None;
    let mut targets = Vec::new();

    for a in args {
        if pattern.is_none() && a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'i' => insensitive = true,
                    'n' => line_num = true,
                    'v' => invert = true,
                    'r' | 'R' => recursive = true,
                    'c' => count_only = true,
                    'l' => files_only = true,
                    'o' => only_matching = true,
                    'w' => whole_word = true,
                    'E' | 'P' | 'H' => {}
                    _ => {
                        return CommandOutput::err(format!("grep: invalid option -- '{}'\n", c), 2)
                    }
                }
            }
        } else if pattern.is_none() {
            pattern = Some(a.clone());
        } else {
            targets.push(a.clone());
        }
    }

    let Some(raw_pat) = pattern else {
        return CommandOutput::err(
            "grep: missing search pattern\nUsage: grep [OPTION]... PATTERNS [FILE]...\n",
            2,
        );
    };
    let final_pat = if whole_word {
        format!(r"\b(?:{})\b", raw_pat)
    } else {
        raw_pat
    };
    let regex = match RegexBuilder::new(&final_pat)
        .case_insensitive(insensitive)
        .build()
    {
        Ok(r) => r,
        Err(e) => return CommandOutput::err(format!("grep: invalid regex: {}\n", e), 2),
    };

    let mut items: Vec<(Option<String>, String)> = Vec::new();
    let mut err = String::new();
    if targets.is_empty() {
        if recursive {
            collect_recursive_files(session, &session.cwd, ".", &mut items);
        } else {
            items.push((None, stdin.to_string()));
        }
    } else {
        for t in &targets {
            let abs = resolve_arg_path(session, t);
            if session.vfs.is_dir("/", &abs) {
                if recursive {
                    collect_recursive_files(session, &abs, t, &mut items);
                } else {
                    err.push_str(&format!("grep: {}: Is a directory\n", t));
                }
            } else {
                match session.vfs.read_to_string("/", &abs, &session.user) {
                    Ok(c) => items.push((Some(t.clone()), c)),
                    Err(e) => err.push_str(&format!("grep: {}\n", e)),
                }
            }
        }
    }

    let show_file = items.len() > 1 || recursive;
    let mut out = String::new();
    let mut total_hits = 0usize;

    for (label, content) in items {
        let mut file_hits = 0usize;
        for (idx, line) in content.lines().enumerate() {
            let matched = regex.is_match(line);
            let keep = if invert { !matched } else { matched };
            if !keep {
                continue;
            }
            file_hits += 1;
            total_hits += 1;
            if files_only {
                if let Some(l) = &label {
                    out.push_str(&format!("{}\n", l));
                }
                break;
            }
            if count_only {
                continue;
            }
            let prefix = match (show_file, &label, line_num) {
                (true, Some(l), true) => {
                    format!("\x1b[35m{}\x1b[0m:\x1b[32m{}\x1b[0m:", l, idx + 1)
                }
                (true, Some(l), false) => format!("\x1b[35m{}\x1b[0m:", l),
                (false, _, true) => format!("\x1b[32m{}\x1b[0m:", idx + 1),
                _ => String::new(),
            };
            if only_matching && !invert {
                for m in regex.find_iter(line) {
                    out.push_str(&format!("{}{}\n", prefix, m.as_str()));
                }
            } else {
                let highlighted = if invert {
                    line.to_string()
                } else {
                    regex.replace_all(line, "\x1b[1;31m$0\x1b[0m").into_owned()
                };
                out.push_str(&format!("{}{}\n", prefix, highlighted));
            }
        }
        if count_only {
            if show_file {
                if let Some(l) = &label {
                    out.push_str(&format!("{}:{}\n", l, file_hits));
                }
            } else {
                out.push_str(&format!("{}\n", file_hits));
            }
        }
    }

    let code = if !err.is_empty() && total_hits == 0 {
        2
    } else if total_hits > 0 {
        0
    } else {
        1
    };
    CommandOutput::mixed(out, err, code)
}

fn collect_recursive_files(
    session: &ShellSession,
    abs: &str,
    disp: &str,
    out: &mut Vec<(Option<String>, String)>,
) {
    let Ok(entries) = session.vfs.list_dir("/", abs, &session.user) else {
        return;
    };
    for e in entries {
        let child_abs = format!("{}/{}", abs.trim_end_matches('/'), e.name);
        let child_disp = format!("{}/{}", disp.trim_end_matches('/'), e.name);
        if e.kind.is_dir() {
            collect_recursive_files(session, &child_abs, &child_disp, out);
        } else if e.kind.is_file() {
            if let Ok(content) = session.vfs.read_to_string("/", &child_abs, &session.user) {
                out.push((Some(child_disp), content));
            }
        }
    }
}

pub fn cmd_sort(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut reverse = false;
    let mut numeric = false;
    let mut unique = false;
    let mut ignore_case = false;
    let mut key_col: Option<usize> = None;
    let mut delim: Option<String> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-k" => {
                if let Some(v) = args.get(i + 1) {
                    key_col = v.split(',').next().and_then(|s| s.parse().ok());
                    i += 1;
                }
            }
            "-t" => {
                if let Some(v) = args.get(i + 1) {
                    delim = Some(v.clone());
                    i += 1;
                }
            }
            a if a.starts_with('-') && a.len() > 1 => {
                for c in a.chars().skip(1) {
                    match c {
                        'r' => reverse = true,
                        'n' => numeric = true,
                        'u' => unique = true,
                        'f' => ignore_case = true,
                        _ => {}
                    }
                }
            }
            other => files.push(other.to_string()),
        }
        i += 1;
    }

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut lines: Vec<String> = inputs
        .into_iter()
        .flat_map(|(_, c)| c.lines().map(String::from).collect::<Vec<_>>())
        .collect();

    let extract = |s: &str| -> String {
        if let Some(k) = key_col {
            if let Some(d) = &delim {
                s.split(d.as_str())
                    .nth(k.saturating_sub(1))
                    .unwrap_or("")
                    .to_string()
            } else {
                s.split_whitespace()
                    .nth(k.saturating_sub(1))
                    .unwrap_or("")
                    .to_string()
            }
        } else {
            s.to_string()
        }
    };

    lines.sort_by(|a, b| {
        let ka = extract(a);
        let kb = extract(b);
        let ord = if numeric {
            let na: f64 = ka
                .split_whitespace()
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0.0);
            let nb: f64 = kb
                .split_whitespace()
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0.0);
            na.partial_cmp(&nb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.cmp(b))
        } else if ignore_case {
            ka.to_lowercase().cmp(&kb.to_lowercase())
        } else {
            ka.cmp(&kb)
        };
        if reverse {
            ord.reverse()
        } else {
            ord
        }
    });

    if unique {
        lines.dedup_by(|a, b| {
            if ignore_case {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        });
    }

    let out = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("sort: {}", err)
        },
        code,
    )
}

pub fn cmd_uniq(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut count = false;
    let mut only_dup = false;
    let mut only_uniq = false;
    let mut ignore_case = false;
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'c' => count = true,
                    'd' => only_dup = true,
                    'u' => only_uniq = true,
                    'i' => ignore_case = true,
                    _ => {}
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    let lines: Vec<String> = inputs
        .into_iter()
        .flat_map(|(_, c)| c.lines().map(String::from).collect::<Vec<_>>())
        .collect();
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() {
            let eq = if ignore_case {
                lines[j].eq_ignore_ascii_case(&lines[i])
            } else {
                lines[j] == lines[i]
            };
            if eq {
                j += 1;
            } else {
                break;
            }
        }
        let n = j - i;
        let show = if only_dup {
            n > 1
        } else if only_uniq {
            n == 1
        } else {
            true
        };
        if show {
            if count {
                out.push_str(&format!("{:>7} {}\n", n, lines[i]));
            } else {
                out.push_str(&format!("{}\n", lines[i]));
            }
        }
        i = j;
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("uniq: {}", err)
        },
        code,
    )
}

pub fn cmd_cut(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut delim = "\t".to_string();
    let mut fields: Vec<usize> = Vec::new();
    let mut chars_spec: Vec<usize> = Vec::new();
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-d" {
            if let Some(d) = args.get(i + 1) {
                delim = d.clone();
                i += 1;
            }
        } else if let Some(d) = a.strip_prefix("-d") {
            delim = d.to_string();
        } else if a == "-f" {
            if let Some(spec) = args.get(i + 1) {
                fields = parse_index_spec(spec);
                i += 1;
            }
        } else if let Some(spec) = a.strip_prefix("-f") {
            fields = parse_index_spec(spec);
        } else if a == "-c" {
            if let Some(spec) = args.get(i + 1) {
                chars_spec = parse_index_spec(spec);
                i += 1;
            }
        } else if !a.starts_with('-') {
            files.push(a.clone());
        }
        i += 1;
    }

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();
    for (_, content) in inputs {
        for line in content.lines() {
            if !chars_spec.is_empty() {
                let cv: Vec<char> = line.chars().collect();
                let picked: String = chars_spec
                    .iter()
                    .filter_map(|idx| cv.get(idx.saturating_sub(1)))
                    .collect();
                out.push_str(&format!("{}\n", picked));
            } else if !fields.is_empty() {
                let cols: Vec<&str> = line.split(delim.as_str()).collect();
                let picked: Vec<&str> = fields
                    .iter()
                    .filter_map(|idx| cols.get(idx.saturating_sub(1)).copied())
                    .collect();
                out.push_str(&format!("{}\n", picked.join(&delim)));
            } else {
                out.push_str(&format!("{}\n", line));
            }
        }
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("cut: {}", err)
        },
        code,
    )
}

fn parse_index_spec(spec: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(s), Ok(e)) = (a.parse::<usize>(), b.parse::<usize>()) {
                for n in s..=e.min(256) {
                    out.push(n);
                }
            }
        } else if let Ok(n) = part.parse::<usize>() {
            out.push(n);
        }
    }
    out
}

pub fn cmd_tr(args: &[String], stdin: &str) -> CommandOutput {
    let mut delete = false;
    let mut squeeze = false;
    let mut sets = Vec::new();
    for a in args {
        if a == "-d" {
            delete = true;
        } else if a == "-s" {
            squeeze = true;
        } else {
            sets.push(expand_tr_set(a));
        }
    }
    if sets.is_empty() {
        return CommandOutput::err("tr: missing operand\n", 1);
    }
    let set1: Vec<char> = sets[0].chars().collect();
    let set2: Vec<char> = sets.get(1).map(|s| s.chars().collect()).unwrap_or_default();

    let mut out = String::new();
    let mut prev: Option<char> = None;
    for ch in stdin.chars() {
        if delete && set1.contains(&ch) {
            continue;
        }
        let mapped = if !delete && !set2.is_empty() {
            if let Some(pos) = set1.iter().position(|&c| c == ch) {
                set2[pos.min(set2.len() - 1)]
            } else {
                ch
            }
        } else {
            ch
        };
        if squeeze && prev == Some(mapped) && set1.contains(&ch) {
            continue;
        }
        prev = Some(mapped);
        out.push(mapped);
    }
    CommandOutput::ok(out)
}

fn expand_tr_set(s: &str) -> String {
    let s = s
        .replace("[:lower:]", "abcdefghijklmnopqrstuvwxyz")
        .replace("[:upper:]", "ABCDEFGHIJKLMNOPQRSTUVWXYZ")
        .replace("[:digit:]", "0123456789")
        .replace("\\n", "\n")
        .replace("\\t", "\t");
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if i + 2 < chars.len() && chars[i + 1] == '-' {
            let start = chars[i] as u32;
            let end = chars[i + 2] as u32;
            if start <= end {
                for code in start..=end {
                    if let Some(c) = char::from_u32(code) {
                        out.push(c);
                    }
                }
                i += 3;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn cmd_diff(session: &ShellSession, args: &[String]) -> CommandOutput {
    let mut unified = false;
    let mut ignore_case = false;
    let mut brief = false;
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'u' => unified = true,
                    'i' => ignore_case = true,
                    'q' => brief = true,
                    _ => {}
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    if files.len() != 2 {
        return CommandOutput::err("diff: usage: diff [-u|-i|-q] FILE1 FILE2\n", 2);
    }
    let a_path = resolve_arg_path(session, &files[0]);
    let b_path = resolve_arg_path(session, &files[1]);
    let a = match session.vfs.read_to_string("/", &a_path, &session.user) {
        Ok(s) => s,
        Err(e) => return CommandOutput::err(format!("diff: {}\n", e), 2),
    };
    let b = match session.vfs.read_to_string("/", &b_path, &session.user) {
        Ok(s) => s,
        Err(e) => return CommandOutput::err(format!("diff: {}\n", e), 2),
    };
    let eq_line = |x: &str, y: &str| {
        if ignore_case {
            x.eq_ignore_ascii_case(y)
        } else {
            x == y
        }
    };
    let la: Vec<&str> = a.lines().collect();
    let lb: Vec<&str> = b.lines().collect();
    let same = la.len() == lb.len() && la.iter().zip(&lb).all(|(x, y)| eq_line(x, y));
    if same {
        return CommandOutput::ok_empty();
    }
    if brief {
        return CommandOutput::mixed(
            format!("Files {} and {} differ\n", files[0], files[1]),
            "",
            1,
        );
    }

    let mut out = String::new();
    if unified {
        out.push_str(&format!(
            "--- {}\n+++ {}\n@@ -1,{} +1,{} @@\n",
            files[0],
            files[1],
            la.len(),
            lb.len()
        ));
    }
    let max_len = la.len().max(lb.len());
    for i in 0..max_len {
        match (la.get(i), lb.get(i)) {
            (Some(x), Some(y)) if eq_line(x, y) => {
                if unified {
                    out.push_str(&format!(" {}\n", x));
                }
            }
            (Some(x), Some(y)) => {
                if unified {
                    out.push_str(&format!("\x1b[31m-{}\x1b[0m\n\x1b[32m+{}\x1b[0m\n", x, y));
                } else {
                    out.push_str(&format!("{}c{}\n< {}\n---\n> {}\n", i + 1, i + 1, x, y));
                }
            }
            (Some(x), None) => {
                out.push_str(&format!("\x1b[31m-{}\x1b[0m\n", x));
            }
            (None, Some(y)) => {
                out.push_str(&format!("\x1b[32m+{}\x1b[0m\n", y));
            }
            (None, None) => {}
        }
    }
    CommandOutput::mixed(out, "", 1)
}

pub fn cmd_tee(session: &mut ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut append = false;
    let mut files = Vec::new();
    for a in args {
        if a == "-a" {
            append = true;
        } else if !a.starts_with('-') {
            files.push(a.clone());
        }
    }
    let mut err = String::new();
    let mut code = 0;
    for f in files {
        let abs = resolve_arg_path(session, &f);
        let res = if append {
            session
                .vfs
                .append_file("/", &abs, stdin.as_bytes(), &session.user)
        } else {
            session
                .vfs
                .write_file("/", &abs, stdin.as_bytes(), &session.user)
        };
        if let Err(e) = res {
            err.push_str(&format!("tee: {}\n", e));
            code = 1;
        }
    }
    CommandOutput::mixed(stdin.to_string(), err, code)
}

pub fn cmd_xargs(
    session: &mut ShellSession,
    args: &[String],
    stdin: &str,
    depth: usize,
) -> CommandOutput {
    let mut max_args: Option<usize> = None;
    let mut replace_str: Option<String> = None;
    let mut cmd_parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if cmd_parts.is_empty() && args[i] == "-n" {
            if let Some(n) = args.get(i + 1) {
                max_args = n.parse().ok();
                i += 1;
            }
        } else if cmd_parts.is_empty() && args[i] == "-I" {
            if let Some(r) = args.get(i + 1) {
                replace_str = Some(r.clone());
                i += 1;
            }
        } else {
            cmd_parts.push(args[i].clone());
        }
        i += 1;
    }
    if cmd_parts.is_empty() {
        cmd_parts.push("echo".to_string());
    }
    let cmd_name = cmd_parts[0].clone();
    let base_args = cmd_parts[1..].to_vec();

    let mut out = String::new();
    let mut err = String::new();
    let mut last_code = 0;

    if let Some(rep) = replace_str {
        for line in stdin.lines().filter(|l| !l.trim().is_empty()) {
            let call_args: Vec<String> = base_args
                .iter()
                .map(|a| a.replace(&rep, line.trim()))
                .collect();
            let res =
                crate::commands::dispatch_command(session, &cmd_name, &call_args, "", depth + 1);
            out.push_str(&res.stdout);
            err.push_str(&res.stderr);
            last_code = res.exit_code;
        }
    } else {
        let items: Vec<String> = stdin.split_whitespace().map(String::from).collect();
        if items.is_empty() {
            return CommandOutput::ok_empty();
        }
        let chunk_size = max_args.unwrap_or(items.len()).max(1);
        for chunk in items.chunks(chunk_size) {
            let mut call_args = base_args.clone();
            call_args.extend(chunk.iter().cloned());
            let res =
                crate::commands::dispatch_command(session, &cmd_name, &call_args, "", depth + 1);
            out.push_str(&res.stdout);
            err.push_str(&res.stderr);
            last_code = res.exit_code;
        }
    }

    CommandOutput::mixed(out, err, last_code)
}

pub fn cmd_sed(session: &mut ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut quiet = false;
    let mut in_place = false;
    let mut scripts = Vec::new();
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-n" => quiet = true,
            "-i" => in_place = true,
            "-e" => {
                if let Some(sc) = args.get(i + 1) {
                    scripts.push(sc.clone());
                    i += 1;
                }
            }
            a if a.starts_with('-') && a.len() > 1 => {
                for c in a.chars().skip(1) {
                    match c {
                        'n' => quiet = true,
                        'i' => in_place = true,
                        'E' | 'r' => {}
                        _ => {}
                    }
                }
            }
            other => {
                if scripts.is_empty() {
                    scripts.push(other.to_string());
                } else {
                    files.push(other.to_string());
                }
            }
        }
        i += 1;
    }

    let Some(script) = scripts.first() else {
        return CommandOutput::err("sed: missing script\n", 1);
    };

    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut out = String::new();

    for (label, content) in inputs {
        let transformed = match apply_sed_script(&content, script, quiet) {
            Ok(s) => s,
            Err(e) => return CommandOutput::err(format!("sed: {}\n", e), 1),
        };
        if in_place {
            if let Some(f) = label {
                let abs = resolve_arg_path(session, &f);
                if let Err(e) =
                    session
                        .vfs
                        .write_file("/", &abs, transformed.as_bytes(), &session.user)
                {
                    return CommandOutput::err(format!("sed: {}\n", e), 1);
                }
            }
        } else {
            out.push_str(&transformed);
        }
    }
    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("sed: {}", err)
        },
        code,
    )
}

fn apply_sed_script(content: &str, script: &str, quiet: bool) -> Result<String, String> {
    let lines: Vec<&str> = content.lines().collect();
    let s = script.trim();

    // Substitution s/pat/rep/[g][i]
    if let Some(rest) = s.strip_prefix('s') {
        let Some(delim) = rest.chars().next() else {
            return Err("invalid substitution command".to_string());
        };
        let parts: Vec<&str> = rest[delim.len_utf8()..].split(delim).collect();
        if parts.len() < 2 {
            return Err("unterminated 's' command".to_string());
        }
        let pat = parts[0];
        let rep = parts[1];
        let flags = parts.get(2).copied().unwrap_or("");
        let global = flags.contains('g');
        let icase = flags.contains('i');
        let re = RegexBuilder::new(pat)
            .case_insensitive(icase)
            .build()
            .map_err(|e| format!("invalid regex: {}", e))?;
        let mut out = String::new();
        for line in lines {
            let replaced = if global {
                re.replace_all(line, rep).into_owned()
            } else {
                re.replace(line, rep).into_owned()
            };
            if !quiet || re.is_match(line) {
                out.push_str(&replaced);
                out.push('\n');
            }
        }
        return Ok(out);
    }

    // Delete or Print by line / range / regex: e.g. `2d`, `2,4p`, `/foo/d`, `/foo/p`
    if let Some(op) = s.chars().last().filter(|c| *c == 'p' || *c == 'd') {
        let addr = &s[..s.len() - 1];
        let mut out = String::new();
        let match_line = |idx1: usize, line: &str| -> Result<bool, String> {
            if addr.is_empty() {
                return Ok(true);
            }
            if addr.starts_with('/') && addr.ends_with('/') && addr.len() >= 2 {
                let re = RegexBuilder::new(&addr[1..addr.len() - 1])
                    .build()
                    .map_err(|e| e.to_string())?;
                return Ok(re.is_match(line));
            }
            if let Some((a, b)) = addr.split_once(',') {
                let start = a.parse::<usize>().unwrap_or(1);
                let end = if b == "$" {
                    lines.len()
                } else {
                    b.parse::<usize>().unwrap_or(lines.len())
                };
                return Ok(idx1 >= start && idx1 <= end);
            }
            let target = addr
                .parse::<usize>()
                .map_err(|_| format!("invalid address: {}", addr))?;
            Ok(idx1 == target)
        };
        for (i, line) in lines.iter().enumerate() {
            let hit = match_line(i + 1, line)?;
            if op == 'd' {
                if !hit {
                    out.push_str(&format!("{}\n", line));
                }
            } else if op == 'p' {
                if !quiet {
                    out.push_str(&format!("{}\n", line));
                }
                if hit {
                    out.push_str(&format!("{}\n", line));
                }
            }
        }
        return Ok(out);
    }

    Err(format!("unsupported sed expression: '{}'", script))
}

pub fn cmd_awk(session: &ShellSession, args: &[String], stdin: &str) -> CommandOutput {
    let mut sep: Option<String> = None;
    let mut program: Option<String> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-F" {
            if let Some(d) = args.get(i + 1) {
                sep = Some(d.clone());
                i += 1;
            }
        } else if let Some(d) = args[i].strip_prefix("-F") {
            sep = Some(d.to_string());
        } else if program.is_none() {
            program = Some(args[i].clone());
        } else {
            files.push(args[i].clone());
        }
        i += 1;
    }
    let Some(prog) = program else {
        return CommandOutput::err("awk: missing program\n", 1);
    };
    let (inputs, err, code) = read_inputs(session, &files, stdin);
    let mut content = String::new();
    for (_, c) in inputs {
        content.push_str(&c);
    }

    let AwkProgram {
        begin_action,
        main_pat,
        nr_cond,
        main_action,
        end_action,
    } = parse_awk_program(&prog);
    let mut vars: HashMap<String, f64> = HashMap::new();
    let mut counts: HashSet<String> = HashSet::new();
    let mut out = String::new();

    if let Some(ba) = begin_action {
        eval_awk_action(&ba, "", &[], 0, &mut vars, &mut counts, &mut out);
    }

    let pat_re = main_pat.and_then(|p| RegexBuilder::new(&p).build().ok());
    let mut nr = 0usize;
    for line in content.lines() {
        nr += 1;
        let fields: Vec<String> = if let Some(s) = &sep {
            line.split(s.as_str()).map(String::from).collect()
        } else {
            line.split_whitespace().map(String::from).collect()
        };
        if let Some(ref cond) = nr_cond {
            if !eval_nr_cond(cond, nr) {
                continue;
            }
        }
        if let Some(re) = &pat_re {
            if !re.is_match(line) {
                continue;
            }
        }
        if let Some(act) = &main_action {
            eval_awk_action(act, line, &fields, nr, &mut vars, &mut counts, &mut out);
        }
    }

    if let Some(ea) = end_action {
        eval_awk_action(&ea, "", &[], nr, &mut vars, &mut counts, &mut out);
    }

    CommandOutput::mixed(
        out,
        if err.is_empty() {
            String::new()
        } else {
            format!("awk: {}", err)
        },
        code,
    )
}

fn eval_nr_cond(cond: &str, nr: usize) -> bool {
    let c = cond.replace(' ', "");
    let Some(rest) = c.strip_prefix("NR") else {
        return true;
    };
    if let Some(v) = rest.strip_prefix(">=") {
        nr >= v.parse::<usize>().unwrap_or(0)
    } else if let Some(v) = rest.strip_prefix("<=") {
        nr <= v.parse::<usize>().unwrap_or(usize::MAX)
    } else if let Some(v) = rest.strip_prefix("==") {
        nr == v.parse::<usize>().unwrap_or(0)
    } else if let Some(v) = rest.strip_prefix("!=") {
        nr != v.parse::<usize>().unwrap_or(0)
    } else if let Some(v) = rest.strip_prefix('>') {
        nr > v.parse::<usize>().unwrap_or(0)
    } else if let Some(v) = rest.strip_prefix('<') {
        nr < v.parse::<usize>().unwrap_or(usize::MAX)
    } else {
        true
    }
}

struct AwkProgram {
    begin_action: Option<String>,
    main_pat: Option<String>,
    nr_cond: Option<String>,
    main_action: Option<String>,
    end_action: Option<String>,
}

fn parse_awk_program(prog: &str) -> AwkProgram {
    let p = prog.trim();
    let mut begin_a = None;
    let mut end_a = None;
    let mut pat = None;
    let mut nr_cond = None;
    let mut main_a = None;

    let mut rem = p;
    while !rem.trim().is_empty() {
        rem = rem.trim();
        if let Some(after) = rem.strip_prefix("BEGIN") {
            let after = after.trim();
            if let Some((body, rest)) = extract_braces(after) {
                begin_a = Some(body);
                rem = rest;
                continue;
            }
        }
        if let Some(after) = rem.strip_prefix("END") {
            let after = after.trim();
            if let Some((body, rest)) = extract_braces(after) {
                end_a = Some(body);
                rem = rest;
                continue;
            }
        }
        if rem.starts_with("NR") {
            if let Some(brace_pos) = rem.find('{') {
                nr_cond = Some(rem[..brace_pos].trim().to_string());
                if let Some((body, rest)) = extract_braces(&rem[brace_pos..]) {
                    main_a = Some(body);
                    rem = rest;
                    continue;
                }
            } else {
                nr_cond = Some(rem.trim().to_string());
                main_a = Some("print $0".to_string());
                break;
            }
        }
        if rem.starts_with('/') {
            if let Some(end_slash) = rem[1..].find('/') {
                pat = Some(rem[1..1 + end_slash].to_string());
                rem = rem[2 + end_slash..].trim();
                if let Some((body, rest)) = extract_braces(rem) {
                    main_a = Some(body);
                    rem = rest;
                } else {
                    main_a = Some("print $0".to_string());
                }
                continue;
            }
        }
        if let Some((body, rest)) = extract_braces(rem) {
            main_a = Some(body);
            rem = rest;
            continue;
        }
        break;
    }

    AwkProgram {
        begin_action: begin_a,
        main_pat: pat,
        nr_cond,
        main_action: main_a,
        end_action: end_a,
    }
}

fn extract_braces(s: &str) -> Option<(String, &str)> {
    let s = s.strip_prefix('{')?;
    let mut depth = 1usize;
    for (idx, c) in s.char_indices() {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((s[..idx].trim().to_string(), &s[idx + 1..]));
            }
        }
    }
    None
}

fn eval_awk_action(
    action: &str,
    line: &str,
    fields: &[String],
    nr: usize,
    vars: &mut HashMap<String, f64>,
    _counts: &mut HashSet<String>,
    out: &mut String,
) {
    for stmt in action.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(rest) = stmt.strip_prefix("print") {
            let rest = rest.trim();
            if rest.is_empty() {
                out.push_str(&format!("{}\n", line));
            } else {
                let parts: Vec<String> = split_awk_args(rest)
                    .into_iter()
                    .map(|expr| eval_awk_expr(&expr, line, fields, nr, vars))
                    .collect();
                out.push_str(&format!("{}\n", parts.join(" ")));
            }
        } else if let Some((var, rhs)) = stmt.split_once("+=") {
            let val = eval_awk_expr(rhs.trim(), line, fields, nr, vars)
                .parse::<f64>()
                .unwrap_or(0.0);
            *vars.entry(var.trim().to_string()).or_insert(0.0) += val;
        } else if let Some(var) = stmt.strip_suffix("++") {
            *vars.entry(var.trim().to_string()).or_insert(0.0) += 1.0;
        } else if let Some((var, rhs)) = stmt.split_once('=') {
            let val = eval_awk_expr(rhs.trim(), line, fields, nr, vars)
                .parse::<f64>()
                .unwrap_or(0.0);
            vars.insert(var.trim().to_string(), val);
        }
    }
}

fn split_awk_args(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    for c in s.chars() {
        if c == '"' {
            in_q = !in_q;
            cur.push(c);
        } else if c == ',' && !in_q {
            parts.push(std::mem::take(&mut cur).trim().to_string());
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts
}

fn eval_awk_expr(
    expr: &str,
    line: &str,
    fields: &[String],
    nr: usize,
    vars: &HashMap<String, f64>,
) -> String {
    let e = expr.trim();
    if e.starts_with('"') && e.ends_with('"') && e.len() >= 2 {
        return e[1..e.len() - 1].to_string();
    }
    if e == "$0" {
        return line.to_string();
    }
    if e == "NR" {
        return nr.to_string();
    }
    if e == "NF" {
        return fields.len().to_string();
    }
    if e == "$NF" {
        return fields.last().cloned().unwrap_or_default();
    }
    if let Some(num_str) = e.strip_prefix('$') {
        if let Ok(idx) = num_str.parse::<usize>() {
            return if idx == 0 {
                line.to_string()
            } else {
                fields.get(idx - 1).cloned().unwrap_or_default()
            };
        }
    }
    if let Some(val) = vars.get(e) {
        return if val.fract() == 0.0 {
            format!("{}", *val as i64)
        } else {
            format!("{:.2}", val)
        };
    }
    e.to_string()
}
