use nexshell_vfs::{expand_tilde, glob_match, has_glob_chars, normalize_path, split_parent_name};

use crate::ast::{Command, List, ListOp, Pipeline, RedirectKind, SimpleCommand};
use crate::commands::{dispatch_command, CommandOutput};
use crate::lexer::{tokenize, Word, WordPart};
use crate::parser::parse;
use crate::ShellSession;

const MAX_SUBST_DEPTH: usize = 8;
const MAX_LOOP_ITERATIONS: usize = 10_000;
/// Hard cap on accumulated stdout or stderr per command execution (2 MiB).
pub const MAX_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
const TRUNCATION_NOTICE: &str = "\n[nexshell: output truncated at 2 MiB limit]\n";

fn push_capped(buf: &mut String, chunk: &str) -> bool {
    if buf.len() >= MAX_OUTPUT_BYTES {
        return true;
    }
    let remaining = MAX_OUTPUT_BYTES - buf.len();
    if chunk.len() <= remaining {
        buf.push_str(chunk);
        false
    } else {
        let mut cut = remaining;
        while cut > 0 && !chunk.is_char_boundary(cut) {
            cut -= 1;
        }
        buf.push_str(&chunk[..cut]);
        buf.push_str(TRUNCATION_NOTICE);
        true
    }
}

/// Executes an AST `List` against `session`, returning `(stdout, stderr, exit_code, cleared)`.
pub fn eval_list(
    session: &mut ShellSession,
    list: &List,
    stdin: &str,
    depth: usize,
) -> (String, String, i32, bool) {
    let mut out_all = String::new();
    let mut err_all = String::new();
    let mut last_code = session.last_exit_code;
    let mut cleared = false;

    let mut skip_next = false;
    for item in &list.items {
        if skip_next {
            skip_next = false;
            match item.op {
                ListOp::And => {
                    if last_code != 0 {
                        skip_next = true;
                    }
                }
                ListOp::Or if last_code == 0 => {
                    skip_next = true;
                }
                _ => {}
            }
            continue;
        }

        if item.op == ListOp::Background {
            let cmd_label = "background job".to_string();
            let pid = session.processes.spawn(&session.user.username, &cmd_label);
            let _ = push_capped(&mut out_all, &format!("[1] {}\n", pid));
            last_code = 0;
            session.last_exit_code = 0;
            continue;
        }

        let (o, e, code, clr) = eval_pipeline(session, &item.pipeline, stdin, depth);
        let out_capped = push_capped(&mut out_all, &o);
        let err_capped = push_capped(&mut err_all, &e);
        last_code = code;
        session.last_exit_code = code;
        if clr {
            cleared = true;
        }
        if out_capped || err_capped {
            break;
        }

        match item.op {
            ListOp::And => {
                if last_code != 0 {
                    skip_next = true;
                }
            }
            ListOp::Or => {
                if last_code == 0 {
                    skip_next = true;
                }
            }
            ListOp::Seq | ListOp::Background => {}
        }
    }

    (out_all, err_all, last_code, cleared)
}

fn eval_pipeline(
    session: &mut ShellSession,
    pipeline: &Pipeline,
    initial_stdin: &str,
    depth: usize,
) -> (String, String, i32, bool) {
    let mut current_stdin = initial_stdin.to_string();
    let mut err_all = String::new();
    let mut last_code = 0;
    let mut cleared = false;

    for (idx, cmd) in pipeline.commands.iter().enumerate() {
        let is_last = idx + 1 == pipeline.commands.len();
        let (o, e, code, clr) = eval_command(session, cmd, &current_stdin, depth);
        let _ = push_capped(&mut err_all, &e);
        last_code = code;
        if clr {
            cleared = true;
        }
        if is_last {
            return (o, err_all, last_code, cleared);
        }
        current_stdin = o;
    }

    (String::new(), err_all, last_code, cleared)
}

fn eval_command(
    session: &mut ShellSession,
    cmd: &Command,
    stdin: &str,
    depth: usize,
) -> (String, String, i32, bool) {
    match cmd {
        Command::Simple(sc) => eval_simple(session, sc, stdin, depth),
        Command::If {
            branches,
            else_body,
        } => {
            for (cond, body) in branches {
                let (mut o, mut e, code, mut clr) = eval_list(session, cond, stdin, depth);
                if code == 0 {
                    let (bo, be, bcode, bclr) = eval_list(session, body, stdin, depth);
                    let _ = push_capped(&mut o, &bo);
                    let _ = push_capped(&mut e, &be);
                    clr |= bclr;
                    return (o, e, bcode, clr);
                }
            }
            if let Some(eb) = else_body {
                eval_list(session, eb, stdin, depth)
            } else {
                (String::new(), String::new(), 0, false)
            }
        }
        Command::For { var, words, body } => {
            let mut items = Vec::new();
            for w in words {
                items.extend(expand_word(session, w, depth));
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut last = 0;
            let mut clr = false;
            for (idx, val) in items.into_iter().enumerate() {
                if idx >= MAX_LOOP_ITERATIONS {
                    let _ = push_capped(
                        &mut err,
                        "nexshell: loop iteration limit exceeded (safety guard)\n",
                    );
                    return (out, err, 1, clr);
                }
                session.env.insert(var.clone(), val);
                let (o, e, c, cl) = eval_list(session, body, stdin, depth);
                let out_capped = push_capped(&mut out, &o);
                let err_capped = push_capped(&mut err, &e);
                last = c;
                clr |= cl;
                if out_capped || err_capped {
                    break;
                }
            }
            (out, err, last, clr)
        }
        Command::While { cond, body } => {
            let mut out = String::new();
            let mut err = String::new();
            let mut last = 0;
            let mut clr = false;
            let mut iters = 0usize;
            loop {
                iters += 1;
                if iters > MAX_LOOP_ITERATIONS {
                    let _ = push_capped(
                        &mut err,
                        "nexshell: while loop iteration limit exceeded (safety guard)\n",
                    );
                    return (out, err, 1, clr);
                }
                let (co, ce, ccode, cclr) = eval_list(session, cond, stdin, depth);
                let c_out_cap = push_capped(&mut out, &co);
                let c_err_cap = push_capped(&mut err, &ce);
                clr |= cclr;
                if c_out_cap || c_err_cap || ccode != 0 {
                    break;
                }
                let (bo, be, bcode, bclr) = eval_list(session, body, stdin, depth);
                let b_out_cap = push_capped(&mut out, &bo);
                let b_err_cap = push_capped(&mut err, &be);
                last = bcode;
                clr |= bclr;
                if b_out_cap || b_err_cap {
                    break;
                }
            }
            (out, err, last, clr)
        }
    }
}

fn eval_simple(
    session: &mut ShellSession,
    sc: &SimpleCommand,
    pipeline_stdin: &str,
    depth: usize,
) -> (String, String, i32, bool) {
    // Expand assignments
    let mut temp_env = Vec::new();
    for (k, w) in &sc.assignments {
        let val = expand_word_no_glob(session, w, depth);
        temp_env.push((k.clone(), val));
    }

    // Bare variable assignments persist into session env
    if sc.args.is_empty() && sc.redirects.is_empty() {
        for (k, v) in temp_env {
            session.env.insert(k, v);
        }
        return (String::new(), String::new(), 0, false);
    }

    // Expand command args (with alias expansion on first token if unquoted)
    let mut expanded_args: Vec<String> = Vec::new();
    for w in &sc.args {
        expanded_args.extend(expand_word(session, w, depth));
    }

    if expanded_args.is_empty() {
        return (String::new(), String::new(), 0, false);
    }

    // Apply single-level alias expansion when first word matches an alias
    if depth == 0 {
        if let Some(alias_val) = session.aliases.get(&expanded_args[0]).cloned() {
            let mut replacement = alias_val;
            for rest in &expanded_args[1..] {
                replacement.push(' ');
                if rest.contains(' ') {
                    replacement.push('\'');
                    replacement.push_str(&rest.replace('\'', "'\\''"));
                    replacement.push('\'');
                } else {
                    replacement.push_str(rest);
                }
            }
            if let Ok(toks) = tokenize(&replacement) {
                if let Ok(ast) = parse(toks) {
                    return eval_list(session, &ast, pipeline_stdin, depth + 1);
                }
            }
        }
    }

    // Prepare input redirection
    let mut effective_stdin = pipeline_stdin.to_string();
    for r in &sc.redirects {
        if matches!(r.kind, RedirectKind::Stdin) {
            if let Some(w) = &r.target {
                let target = expand_word_no_glob(session, w, depth);
                let resolved = expand_tilde(&target, &session.home());
                match session
                    .vfs
                    .read_to_string(&session.cwd, &resolved, &session.user)
                {
                    Ok(content) => effective_stdin = content,
                    Err(e) => {
                        return (String::new(), format!("bash: {}\n", e), 1, false);
                    }
                }
            }
        }
    }

    // Temporarily apply per-command env overrides
    let mut saved_env = Vec::new();
    for (k, v) in &temp_env {
        saved_env.push((k.clone(), session.env.insert(k.clone(), v.clone())));
    }

    let cmd_name = expanded_args[0].clone();
    session.parsed_commands_acc.push(cmd_name.clone());
    let args: Vec<String> = expanded_args[1..].to_vec();

    let mut result: CommandOutput =
        dispatch_command(session, &cmd_name, &args, &effective_stdin, depth);

    // Restore per-command env overrides
    for (k, prev) in saved_env {
        if let Some(old) = prev {
            session.env.insert(k, old);
        } else {
            session.env.remove(&k);
        }
    }

    // Apply output redirections
    let mut stdout = std::mem::take(&mut result.stdout);
    let mut stderr = std::mem::take(&mut result.stderr);
    for r in &sc.redirects {
        match r.kind {
            RedirectKind::Stdin => {}
            RedirectKind::StderrToStdout => {
                stdout.push_str(&stderr);
                stderr.clear();
            }
            RedirectKind::StdoutTrunc | RedirectKind::StdoutAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let res = if matches!(r.kind, RedirectKind::StdoutAppend) {
                        session.vfs.append_file(
                            &session.cwd,
                            &target,
                            stdout.as_bytes(),
                            &session.user,
                        )
                    } else {
                        session.vfs.write_file(
                            &session.cwd,
                            &target,
                            stdout.as_bytes(),
                            &session.user,
                        )
                    };
                    if let Err(e) = res {
                        stderr.push_str(&format!("bash: {}\n", e));
                        result.exit_code = 1;
                    }
                    stdout.clear();
                }
            }
            RedirectKind::StderrTrunc | RedirectKind::StderrAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let res = if matches!(r.kind, RedirectKind::StderrAppend) {
                        session.vfs.append_file(
                            &session.cwd,
                            &target,
                            stderr.as_bytes(),
                            &session.user,
                        )
                    } else {
                        session.vfs.write_file(
                            &session.cwd,
                            &target,
                            stderr.as_bytes(),
                            &session.user,
                        )
                    };
                    if let Err(e) = res {
                        stderr = format!("bash: {}\n", e);
                        result.exit_code = 1;
                    } else {
                        stderr.clear();
                    }
                }
            }
            RedirectKind::BothTrunc | RedirectKind::BothAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let mut combined = stdout;
                    combined.push_str(&stderr);
                    stdout = String::new();
                    stderr = String::new();
                    let res = if matches!(r.kind, RedirectKind::BothAppend) {
                        session.vfs.append_file(
                            &session.cwd,
                            &target,
                            combined.as_bytes(),
                            &session.user,
                        )
                    } else {
                        session.vfs.write_file(
                            &session.cwd,
                            &target,
                            combined.as_bytes(),
                            &session.user,
                        )
                    };
                    if let Err(e) = res {
                        stderr = format!("bash: {}\n", e);
                        result.exit_code = 1;
                    }
                }
            }
        }
    }

    (stdout, stderr, result.exit_code, result.cleared)
}

/// Expands a word with variables, command substitution, tilde, and VFS globs (only on unquoted segments).
fn expand_word(session: &mut ShellSession, word: &Word, depth: usize) -> Vec<String> {
    let mut expanded = String::new();
    let mut allow_glob = false;

    for part in &word.0 {
        match part {
            WordPart::Literal(s) => {
                if has_glob_chars(s) {
                    allow_glob = true;
                }
                expanded.push_str(s);
            }
            WordPart::SingleQuoted(s) => expanded.push_str(s),
            WordPart::DoubleQuoted(inner) => {
                for ip in inner {
                    expanded.push_str(&expand_part(session, ip, depth));
                }
            }
            WordPart::Variable(_) | WordPart::CmdSubst(_) => {
                expanded.push_str(&expand_part(session, part, depth));
            }
        }
    }

    let expanded = if matches!(word.0.first(), Some(WordPart::Literal(s)) if s.starts_with('~')) {
        expand_tilde(&expanded, &session.home())
    } else {
        expanded
    };

    if allow_glob && has_glob_chars(&expanded) {
        let matches = expand_glob(session, &expanded);
        if !matches.is_empty() {
            return matches;
        }
    }

    vec![expanded]
}

pub fn expand_word_no_glob(session: &mut ShellSession, word: &Word, depth: usize) -> String {
    let mut out = String::new();
    for part in &word.0 {
        out.push_str(&expand_part(session, part, depth));
    }
    if matches!(word.0.first(), Some(WordPart::Literal(s)) if s.starts_with('~')) {
        expand_tilde(&out, &session.home())
    } else {
        out
    }
}

fn expand_part(session: &mut ShellSession, part: &WordPart, depth: usize) -> String {
    match part {
        WordPart::Literal(s) | WordPart::SingleQuoted(s) => s.clone(),
        WordPart::DoubleQuoted(inner) => {
            let mut s = String::new();
            for p in inner {
                s.push_str(&expand_part(session, p, depth));
            }
            s
        }
        WordPart::Variable(name) => lookup_var(session, name),
        WordPart::CmdSubst(body) => {
            if depth >= MAX_SUBST_DEPTH {
                return String::new();
            }
            let Ok(toks) = tokenize(body) else {
                return String::new();
            };
            let Ok(ast) = parse(toks) else {
                return String::new();
            };
            let (out, _err, _code, _clr) = eval_list(session, &ast, "", depth + 1);
            out.trim_end_matches('\n').to_string()
        }
    }
}

fn lookup_var(session: &ShellSession, name: &str) -> String {
    match name {
        "?" => session.last_exit_code.to_string(),
        "#" => session.positional_args.len().to_string(),
        "@" | "*" => session.positional_args.join(" "),
        "0" => session.profile.shell_name.clone(),
        "$" => "1102".to_string(),
        "PWD" => session.cwd.clone(),
        "OLDPWD" => session.prev_cwd.clone(),
        "USER" => session.user.username.clone(),
        "HOME" => session.home(),
        "HOSTNAME" => session.profile.hostname.clone(),
        d if d.chars().all(|c| c.is_ascii_digit()) => {
            let idx = d.parse::<usize>().unwrap_or(0);
            if idx >= 1 {
                session
                    .positional_args
                    .get(idx - 1)
                    .cloned()
                    .unwrap_or_default()
            } else {
                session.profile.shell_name.clone()
            }
        }
        other => session.env.get(other).cloned().unwrap_or_default(),
    }
}

fn expand_glob(session: &ShellSession, pattern: &str) -> Vec<String> {
    let is_abs = pattern.starts_with('/');
    let (dir_prefix, file_pat, raw_prefix) = if let Some(idx) = pattern.rfind('/') {
        let dir = if idx == 0 { "/" } else { &pattern[..idx] };
        let pat = &pattern[idx + 1..];
        let rp = if idx == 0 {
            "/".to_string()
        } else {
            format!("{}/", dir)
        };
        (dir.to_string(), pat.to_string(), rp)
    } else {
        (session.cwd.clone(), pattern.to_string(), String::new())
    };

    let Ok(entries) = session
        .vfs
        .list_dir(&session.cwd, &dir_prefix, &session.user)
    else {
        return Vec::new();
    };
    let show_hidden = file_pat.starts_with('.');
    let mut matches: Vec<String> = entries
        .into_iter()
        .filter(|e| {
            if e.name.starts_with('.') && !show_hidden {
                return false;
            }
            glob_match(&file_pat, &e.name)
        })
        .map(|e| {
            if is_abs {
                normalize_path(&dir_prefix, &e.name)
            } else {
                format!("{}{}", raw_prefix, e.name)
            }
        })
        .collect();
    matches.sort();
    let _ = split_parent_name; // keep import ready if needed
    matches
}
