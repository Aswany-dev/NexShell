use nexshell_vfs::{expand_tilde, glob_match, has_glob_chars, normalize_path, split_parent_name};

use crate::ast::{Command, List, ListOp, Pipeline, RedirectKind, SimpleCommand};
use crate::commands::{dispatch_command, CommandOutput};
use crate::lexer::{tokenize, Word, WordPart};
use crate::parser::parse;
use crate::ShellSession;

const MAX_SUBST_DEPTH: usize = 8;
const MAX_FUNC_DEPTH: usize = 32;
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
        if session.return_signal.is_some() {
            break;
        }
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
            let msg = format!("[1] {}\n", pid);
            let _ = push_capped(&mut out_all, &msg);
            last_code = 0;
            session.last_exit_code = 0;
            session.push_trace(depth, "command", format!("{} &", cmd_label), &msg, "", 0);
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
        if out_capped || err_capped || session.return_signal.is_some() {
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
        if is_last || session.return_signal.is_some() {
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
        Command::FunctionDef { name, body } => {
            session.functions.insert(name.clone(), body.clone());
            session.push_trace(
                depth,
                "function_def",
                format!("function {}() {{ ... }}", name),
                "",
                "",
                0,
            );
            (String::new(), String::new(), 0, false)
        }
        Command::If {
            branches,
            else_body,
        } => {
            for (idx, (cond, body)) in branches.iter().enumerate() {
                let (mut o, mut e, code, mut clr) = eval_list(session, cond, stdin, depth);
                let label = if idx == 0 { "if" } else { "elif" };
                session.push_trace(
                    depth,
                    "if",
                    format!(
                        "{} condition -> {}",
                        label,
                        if code == 0 { "true" } else { "false" }
                    ),
                    &o,
                    &e,
                    code,
                );
                if session.return_signal.is_some() {
                    return (o, e, code, clr);
                }
                if code == 0 {
                    let (bo, be, bcode, bclr) = eval_list(session, body, stdin, depth);
                    let _ = push_capped(&mut o, &bo);
                    let _ = push_capped(&mut e, &be);
                    clr |= bclr;
                    return (o, e, bcode, clr);
                }
            }
            if let Some(eb) = else_body {
                session.push_trace(depth, "if", "else branch".into(), "", "", 0);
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
                session.env.insert(var.clone(), val.clone());
                session.push_trace(depth, "for", format!("for {} = {}", var, val), "", "", 0);
                let (o, e, c, cl) = eval_list(session, body, stdin, depth);
                let out_capped = push_capped(&mut out, &o);
                let err_capped = push_capped(&mut err, &e);
                last = c;
                clr |= cl;
                if out_capped || err_capped || session.return_signal.is_some() {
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
                session.push_trace(
                    depth,
                    "while",
                    format!(
                        "while iter {} -> {}",
                        iters,
                        if ccode == 0 { "true" } else { "false" }
                    ),
                    &co,
                    &ce,
                    ccode,
                );
                if c_out_cap || c_err_cap || ccode != 0 || session.return_signal.is_some() {
                    break;
                }
                let (bo, be, bcode, bclr) = eval_list(session, body, stdin, depth);
                let b_out_cap = push_capped(&mut out, &bo);
                let b_err_cap = push_capped(&mut err, &be);
                last = bcode;
                clr |= bclr;
                if b_out_cap || b_err_cap || session.return_signal.is_some() {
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
        let mut summary_parts = Vec::new();
        for (k, v) in temp_env {
            summary_parts.push(format!("{}={}", k, v));
            session.env.insert(k, v);
        }
        session.last_exit_code = 0;
        if !summary_parts.is_empty() {
            session.push_trace(depth, "assignment", summary_parts.join(" "), "", "", 0);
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

    // Built-in shell keywords handled directly in evaluator (`return`, `local`) so command registry stays exact.
    if expanded_args[0] == "return" {
        let code = expanded_args
            .get(1)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(session.last_exit_code);
        session.last_exit_code = code;
        session.return_signal = Some(code);
        session.push_trace(depth, "return", format!("return {}", code), "", "", code);
        return (String::new(), String::new(), code, false);
    }

    if expanded_args[0] == "local" {
        for item in &expanded_args[1..] {
            let (name, val) = if let Some((k, v)) = item.split_once('=') {
                (k, Some(v.to_string()))
            } else {
                (item.as_str(), None)
            };
            if let Some(frame) = session.local_scopes.last_mut() {
                frame
                    .entry(name.to_string())
                    .or_insert_with(|| session.env.get(name).cloned());
            }
            if let Some(v) = val {
                session.env.insert(name.to_string(), v);
            } else {
                session.env.entry(name.to_string()).or_default();
            }
        }
        session.last_exit_code = 0;
        session.push_trace(
            depth,
            "assignment",
            format!("local {}", expanded_args[1..].join(" ")),
            "",
            "",
            0,
        );
        return (String::new(), String::new(), 0, false);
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

    // Check user-defined Bash function before built-in command dispatch
    let (mut result, is_func_call) = if let Some(func_body) =
        session.functions.get(&cmd_name).cloned()
    {
        if depth >= MAX_FUNC_DEPTH {
            (
                CommandOutput {
                    stdout: String::new(),
                    stderr: format!(
                        "bash: {}: function recursion limit exceeded (safety guard)\n",
                        cmd_name
                    ),
                    exit_code: 1,
                    cleared: false,
                },
                true,
            )
        } else {
            session.push_trace(depth, "function_call", expanded_args.join(" "), "", "", 0);
            session.local_scopes.push(std::collections::BTreeMap::new());
            let prev_args = std::mem::replace(&mut session.positional_args, args.clone());
            let prev_ret = session.return_signal.take();
            let (fo, fe, fcode, fclr) = eval_list(session, &func_body, &effective_stdin, depth + 1);
            let ret_override = session.return_signal.take();
            session.return_signal = prev_ret;
            session.positional_args = prev_args;
            if let Some(frame) = session.local_scopes.pop() {
                for (k, prev_val) in frame {
                    if let Some(v) = prev_val {
                        session.env.insert(k, v);
                    } else {
                        session.env.remove(&k);
                    }
                }
            }
            let final_code = ret_override.unwrap_or(fcode);
            session.last_exit_code = final_code;
            (
                CommandOutput {
                    stdout: fo,
                    stderr: fe,
                    exit_code: final_code,
                    cleared: fclr,
                },
                true,
            )
        }
    } else if !crate::registry::is_known_command(&cmd_name) && !cmd_name.contains('/') {
        if let Some(pcmd) = session.plugin_commands.get(&cmd_name).cloned() {
            (
                crate::plugins::execute_plugin_command(session, &pcmd, &args, &effective_stdin),
                false,
            )
        } else {
            (
                dispatch_command(session, &cmd_name, &args, &effective_stdin, depth),
                false,
            )
        }
    } else {
        (
            dispatch_command(session, &cmd_name, &args, &effective_stdin, depth),
            false,
        )
    };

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

    session.last_exit_code = result.exit_code;
    if !is_func_call {
        session.push_trace(
            depth,
            "command",
            expanded_args.join(" "),
            &stdout,
            &stderr,
            result.exit_code,
        );
    }

    (stdout, stderr, result.exit_code, result.cleared)
}

/// Expands a word with variables, command substitution, arithmetic, tilde, and VFS globs (only on unquoted segments).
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
            WordPart::Variable(_) | WordPart::CmdSubst(_) | WordPart::Arith(_) => {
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
        WordPart::Arith(expr) => eval_arith(session, expr).to_string(),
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

/// Pure-Rust integer arithmetic evaluator supporting `+`, `-`, `*`, `/`, `%`, unary `+/-`, `(...)`, and variables.
pub fn eval_arith(session: &ShellSession, expr: &str) -> i64 {
    struct ArithParser<'a> {
        bytes: &'a [u8],
        pos: usize,
        session: &'a ShellSession,
    }
    impl<'a> ArithParser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }
        fn parse_expr(&mut self) -> i64 {
            let mut val = self.parse_term();
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos).copied() {
                    Some(b'+') => {
                        self.pos += 1;
                        val = val.wrapping_add(self.parse_term());
                    }
                    Some(b'-') => {
                        self.pos += 1;
                        val = val.wrapping_sub(self.parse_term());
                    }
                    _ => break,
                }
            }
            val
        }
        fn parse_term(&mut self) -> i64 {
            let mut val = self.parse_unary();
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos).copied() {
                    Some(b'*') => {
                        self.pos += 1;
                        val = val.wrapping_mul(self.parse_unary());
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        let rhs = self.parse_unary();
                        val = if rhs == 0 { 0 } else { val.wrapping_div(rhs) };
                    }
                    Some(b'%') => {
                        self.pos += 1;
                        let rhs = self.parse_unary();
                        val = if rhs == 0 { 0 } else { val.wrapping_rem(rhs) };
                    }
                    _ => break,
                }
            }
            val
        }
        fn parse_unary(&mut self) -> i64 {
            self.skip_ws();
            match self.bytes.get(self.pos).copied() {
                Some(b'+') => {
                    self.pos += 1;
                    self.parse_unary()
                }
                Some(b'-') => {
                    self.pos += 1;
                    self.parse_unary().wrapping_neg()
                }
                _ => self.parse_primary(),
            }
        }
        fn parse_primary(&mut self) -> i64 {
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b'(') {
                self.pos += 1;
                let v = self.parse_expr();
                self.skip_ws();
                if self.bytes.get(self.pos) == Some(&b')') {
                    self.pos += 1;
                }
                return v;
            }
            if self.bytes.get(self.pos) == Some(&b'$') {
                self.pos += 1;
                if self.bytes.get(self.pos) == Some(&b'?') {
                    self.pos += 1;
                    return lookup_var(self.session, "?")
                        .trim()
                        .parse::<i64>()
                        .unwrap_or(0);
                }
                let start = self.pos;
                while self.pos < self.bytes.len()
                    && (self.bytes[self.pos].is_ascii_alphanumeric()
                        || self.bytes[self.pos] == b'_')
                {
                    self.pos += 1;
                }
                if start == self.pos {
                    return 0;
                }
                let name = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
                return lookup_var(self.session, name)
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0);
            }
            self.parse_var_or_num()
        }
        fn parse_var_or_num(&mut self) -> i64 {
            let start = self.pos;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
            {
                self.pos += 1;
            }
            if start == self.pos {
                return 0;
            }
            let tok = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
            if let Ok(n) = tok.parse::<i64>() {
                n
            } else {
                lookup_var(self.session, tok)
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0)
            }
        }
    }

    let mut p = ArithParser {
        bytes: expr.as_bytes(),
        pos: 0,
        session,
    };
    p.parse_expr()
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
