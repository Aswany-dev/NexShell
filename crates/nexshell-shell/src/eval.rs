use std::collections::BTreeMap;

use nexshell_vfs::{
    expand_tilde, glob_match, has_glob_chars, normalize_path, split_parent_name, VfsAccessEvent,
};

use crate::ast::{Command, List, ListOp, Pipeline, RedirectKind, SimpleCommand};
use crate::commands::{dispatch_command, CommandOutput};
use crate::lexer::{tokenize, Word, WordPart};
use crate::parser::parse;
use crate::runtime::SimProcess;
use crate::trace::{
    clip_preview, count_lines, explain_command_stage, PipelineStageTrace, PipelineTrace,
    ProcessTraceEvent, RedirectTrace, MAX_EXEC_TRACE_PIPELINES, MAX_EXEC_TRACE_STAGES,
};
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

fn word_part_preview(part: &WordPart) -> String {
    match part {
        WordPart::Literal(s) => s.clone(),
        WordPart::SingleQuoted(s) => format!("'{}'", s),
        WordPart::DoubleQuoted(inner) => {
            let body: String = inner.iter().map(word_part_preview).collect();
            format!("\"{}\"", body)
        }
        WordPart::Variable(name) => format!("${}", name),
        WordPart::CmdSubst(body) => format!("$({})", body),
        WordPart::Arith(expr) => format!("$(({}))", expr),
    }
}

fn word_preview(word: &Word) -> String {
    word.0.iter().map(word_part_preview).collect()
}

fn preview_ast_command(cmd: &Command) -> (String, Vec<String>) {
    match cmd {
        Command::Simple(sc) => {
            let mut parts: Vec<String> = sc.args.iter().map(word_preview).collect();
            if parts.is_empty() {
                let assigns: Vec<String> = sc
                    .assignments
                    .iter()
                    .map(|(k, v)| format!("{}={}", k, word_preview(v)))
                    .collect();
                if !assigns.is_empty() {
                    return ("assign".to_string(), assigns);
                }
                return ("(empty)".to_string(), Vec::new());
            }
            let name = parts.remove(0);
            (name, parts)
        }
        Command::FunctionDef { name, .. } => ("function".to_string(), vec![name.clone()]),
        Command::If { .. } => ("if".to_string(), vec!["...".to_string()]),
        Command::For { var, .. } => ("for".to_string(), vec![var.clone()]),
        Command::While { .. } => ("while".to_string(), vec!["...".to_string()]),
    }
}

fn snapshot_procs(session: &ShellSession) -> BTreeMap<u32, (u32, String)> {
    session
        .processes
        .processes
        .iter()
        .map(|p| (p.pid, (p.ppid, p.command.clone())))
        .collect()
}

fn diff_process_events(
    before: &BTreeMap<u32, (u32, String)>,
    after: &[SimProcess],
) -> Vec<ProcessTraceEvent> {
    let mut events = Vec::new();
    let mut after_pids = BTreeMap::new();
    for p in after {
        after_pids.insert(p.pid, (p.ppid, p.command.as_str()));
        if !before.contains_key(&p.pid) {
            events.push(ProcessTraceEvent {
                action: "spawn".to_string(),
                pid: p.pid,
                ppid: p.ppid,
                command: p.command.clone(),
            });
        }
    }
    for (pid, (ppid, cmd)) in before {
        if !after_pids.contains_key(pid) {
            events.push(ProcessTraceEvent {
                action: "kill".to_string(),
                pid: *pid,
                ppid: *ppid,
                command: cmd.clone(),
            });
        }
    }
    events
}

fn collect_read_file_events(
    session: &ShellSession,
    cmd: &str,
    args: &[String],
    existing: &[VfsAccessEvent],
) -> Vec<VfsAccessEvent> {
    const READ_COMMANDS: &[&str] = &[
        "cat",
        "head",
        "tail",
        "grep",
        "egrep",
        "fgrep",
        "wc",
        "sort",
        "uniq",
        "cut",
        "diff",
        "sed",
        "awk",
        "stat",
        "file",
        "ls",
        "less",
        "more",
        "nl",
        "rev",
        "find",
        "du",
        "md5sum",
        "sha256sum",
        "xxd",
        "strings",
        "tar",
        "gzip",
        "gunzip",
    ];
    if !READ_COMMANDS.contains(&cmd) {
        return Vec::new();
    }
    let expects_pattern = matches!(cmd, "grep" | "egrep" | "fgrep" | "sed" | "awk");
    let mut has_explicit_expr = false;
    let mut skipped_pattern = false;
    let mut skip_next_val = false;
    let mut expect_file_arg = false;
    let mut out = Vec::new();
    let home = session.home();

    for arg in args {
        if skip_next_val {
            skip_next_val = false;
            continue;
        }
        if expect_file_arg {
            expect_file_arg = false;
            let resolved = expand_tilde(arg, &home);
            if let Ok((_id, abs)) = session.vfs.resolve(&session.cwd, &resolved, true) {
                if !existing.iter().any(|e| e.kind == "read" && e.path == abs)
                    && !out.iter().any(|e: &VfsAccessEvent| e.path == abs)
                {
                    out.push(VfsAccessEvent {
                        kind: "read".to_string(),
                        path: abs,
                        detail: None,
                    });
                }
            }
            continue;
        }
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg != "-" {
            if expects_pattern && (arg == "-e" || arg == "--regexp") {
                has_explicit_expr = true;
                skip_next_val = true;
            } else if expects_pattern && (arg == "-f" || arg == "--file") {
                has_explicit_expr = true;
                expect_file_arg = true;
            } else if matches!(arg.as_str(), "-n" | "-c" | "-d" | "-m" | "-A" | "-B" | "-C")
                && matches!(cmd, "head" | "tail" | "cut" | "grep" | "egrep" | "fgrep")
            {
                skip_next_val = true;
            }
            continue;
        }
        if expects_pattern && !has_explicit_expr && !skipped_pattern {
            skipped_pattern = true;
            continue;
        }
        if arg == "-" {
            continue;
        }
        let resolved = expand_tilde(arg, &home);
        if let Ok((_id, abs)) = session.vfs.resolve(&session.cwd, &resolved, true) {
            if !existing.iter().any(|e| e.kind == "read" && e.path == abs)
                && !out.iter().any(|e: &VfsAccessEvent| e.path == abs)
            {
                out.push(VfsAccessEvent {
                    kind: "read".to_string(),
                    path: abs,
                    detail: None,
                });
            }
        }
    }
    out
}

fn list_op_label(op: &ListOp, is_last: bool) -> &'static str {
    match op {
        ListOp::And => "&&",
        ListOp::Or => "||",
        ListOp::Background => "&",
        ListOp::Seq => {
            if is_last {
                "end"
            } else {
                ";"
            }
        }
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
    let mut last_skip_reason: Option<String> = None;
    let mut pipeline_index: usize = 0;
    let total_items = list.items.len();

    for (idx, item) in list.items.iter().enumerate() {
        if session.return_signal.is_some() {
            break;
        }
        let is_last = idx + 1 == total_items;
        let op_lbl = list_op_label(&item.op, is_last);
        if skip_next {
            let reason = last_skip_reason
                .clone()
                .unwrap_or_else(|| format!("Skipped because previous exit code was {}", last_code));
            if depth == 0
                && session.exec_trace_enabled
                && session.exec_trace_pipelines.len() < MAX_EXEC_TRACE_PIPELINES
            {
                let mut stages = Vec::new();
                for (sidx, scmd) in item
                    .pipeline
                    .commands
                    .iter()
                    .take(MAX_EXEC_TRACE_STAGES)
                    .enumerate()
                {
                    let (cmd_name, args) = preview_ast_command(scmd);
                    stages.push(PipelineStageTrace {
                        stage_index: sidx,
                        command: cmd_name,
                        args,
                        summary: "Skipped by short-circuit operator".to_string(),
                        explanation: reason.clone(),
                        stdin_preview: String::new(),
                        stdin_bytes: 0,
                        stdin_lines: 0,
                        stdout_preview: String::new(),
                        stdout_bytes: 0,
                        stdout_lines: 0,
                        stderr_preview: String::new(),
                        stderr_bytes: 0,
                        exit_code: -1,
                        redirections: Vec::new(),
                        file_events: Vec::new(),
                        process_events: Vec::new(),
                    });
                }
                session.exec_trace_pipelines.push(PipelineTrace {
                    index: pipeline_index,
                    list_op: op_lbl.to_string(),
                    skipped: true,
                    skip_reason: Some(reason.clone()),
                    stages,
                });
            }
            pipeline_index += 1;
            skip_next = false;
            match item.op {
                ListOp::And => {
                    if last_code != 0 {
                        skip_next = true;
                        last_skip_reason = Some(format!(
                            "Skipped because previous command exited with code {} (&& requires 0)",
                            last_code
                        ));
                    }
                }
                ListOp::Or if last_code == 0 => {
                    skip_next = true;
                    last_skip_reason = Some(
                        "Skipped because previous command succeeded (exit 0; || runs only on failure)"
                            .to_string(),
                    );
                }
                _ => {}
            }
            continue;
        }

        if item.op == ListOp::Background {
            let (bg_cmd, bg_args) = item
                .pipeline
                .commands
                .first()
                .map(preview_ast_command)
                .unwrap_or_else(|| ("background job".to_string(), Vec::new()));
            let cmd_label = if bg_args.is_empty() {
                bg_cmd.clone()
            } else {
                format!("{} {}", bg_cmd, bg_args.join(" "))
            };
            let (cpu, mem, rss_kb, stat) = match bg_cmd.as_str() {
                "yes" | "stress" | "dd" | "sha256sum" | "gzip" => (38.5, 1.4, 112_000, "R"),
                "python3" | "node" | "bash" | "sh" => (14.2, 1.2, 96_000, "R"),
                "sleep" => (0.1, 0.1, 4_200, "S"),
                _ => (1.5, 0.4, 18_000, "S"),
            };
            let pid = session.processes.spawn_detailed(
                &session.user.username,
                &cmd_label,
                1102,
                cpu,
                mem,
                rss_kb,
                0,
                "pts/0",
                stat,
                None,
            );
            let msg = format!("[1] {}\n", pid);
            let _ = push_capped(&mut out_all, &msg);
            last_code = 0;
            session.last_exit_code = 0;
            session.push_trace(depth, "command", format!("{} &", cmd_label), &msg, "", 0);
            if depth == 0
                && session.exec_trace_enabled
                && session.exec_trace_pipelines.len() < MAX_EXEC_TRACE_PIPELINES
            {
                let ppid = session
                    .processes
                    .processes
                    .iter()
                    .find(|p| p.pid == pid)
                    .map(|p| p.ppid)
                    .unwrap_or(100);
                let proc_cmd = session
                    .processes
                    .processes
                    .iter()
                    .find(|p| p.pid == pid)
                    .map(|p| p.command.clone())
                    .unwrap_or(cmd_label);
                session.exec_trace_pipelines.push(PipelineTrace {
                    index: pipeline_index,
                    list_op: "&".to_string(),
                    skipped: false,
                    skip_reason: None,
                    stages: vec![PipelineStageTrace {
                        stage_index: 0,
                        command: bg_cmd,
                        args: bg_args,
                        summary: "Launched as simulated background job".to_string(),
                        explanation: format!(
                            "Started background job with PID {} and printed job notice to stdout.",
                            pid
                        ),
                        stdin_preview: String::new(),
                        stdin_bytes: 0,
                        stdin_lines: 0,
                        stdout_preview: clip_preview(&msg),
                        stdout_bytes: msg.len(),
                        stdout_lines: count_lines(&msg),
                        stderr_preview: String::new(),
                        stderr_bytes: 0,
                        exit_code: 0,
                        redirections: Vec::new(),
                        file_events: Vec::new(),
                        process_events: vec![ProcessTraceEvent {
                            action: "spawn".to_string(),
                            pid,
                            ppid,
                            command: proc_cmd,
                        }],
                    }],
                });
            }
            pipeline_index += 1;
            continue;
        }

        let (o, e, code, clr, maybe_trace) = eval_pipeline(session, &item.pipeline, stdin, depth);
        if let Some(mut pt) = maybe_trace {
            if session.exec_trace_pipelines.len() < MAX_EXEC_TRACE_PIPELINES {
                pt.index = pipeline_index;
                pt.list_op = op_lbl.to_string();
                session.exec_trace_pipelines.push(pt);
            }
        }
        pipeline_index += 1;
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
                    last_skip_reason = Some(format!(
                        "Skipped because previous command exited with code {} (&& requires 0)",
                        last_code
                    ));
                }
            }
            ListOp::Or => {
                if last_code == 0 {
                    skip_next = true;
                    last_skip_reason = Some(
                        "Skipped because previous command succeeded (exit 0; || runs only on failure)"
                            .to_string(),
                    );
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
) -> (String, String, i32, bool, Option<PipelineTrace>) {
    let mut current_stdin = initial_stdin.to_string();
    let mut err_all = String::new();
    let mut last_code = 0;
    let mut cleared = false;
    let capture = depth == 0 && session.exec_trace_enabled;
    let mut stages = Vec::new();

    for (idx, cmd) in pipeline.commands.iter().enumerate() {
        let is_last = idx + 1 == pipeline.commands.len();
        let (o, e, code, clr, stage_trace) =
            eval_command(session, cmd, &current_stdin, depth, capture);
        if capture && stages.len() < MAX_EXEC_TRACE_STAGES {
            if let Some(mut st) = stage_trace {
                st.stage_index = idx;
                stages.push(st);
            }
        }
        let _ = push_capped(&mut err_all, &e);
        last_code = code;
        if clr {
            cleared = true;
        }
        if is_last || session.return_signal.is_some() {
            let ptrace = if capture {
                Some(PipelineTrace {
                    index: 0,
                    list_op: "end".to_string(),
                    skipped: false,
                    skip_reason: None,
                    stages,
                })
            } else {
                None
            };
            return (o, err_all, last_code, cleared, ptrace);
        }
        current_stdin = o;
    }

    let ptrace = if capture {
        Some(PipelineTrace {
            index: 0,
            list_op: "end".to_string(),
            skipped: false,
            skip_reason: None,
            stages,
        })
    } else {
        None
    };
    (String::new(), err_all, last_code, cleared, ptrace)
}

fn eval_command(
    session: &mut ShellSession,
    cmd: &Command,
    stdin: &str,
    depth: usize,
    capture_stage: bool,
) -> (String, String, i32, bool, Option<PipelineStageTrace>) {
    if let Command::Simple(sc) = cmd {
        return eval_simple(session, sc, stdin, depth, capture_stage);
    }

    let before_procs = if capture_stage {
        let _ = session.vfs.take_access_log();
        Some(snapshot_procs(session))
    } else {
        None
    };

    let (out, err, code, clr) = 'compound: {
        match cmd {
            Command::Simple(_) => unreachable!(),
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
                        break 'compound (o, e, code, clr);
                    }
                    if code == 0 {
                        let (bo, be, bcode, bclr) = eval_list(session, body, stdin, depth);
                        let _ = push_capped(&mut o, &bo);
                        let _ = push_capped(&mut e, &be);
                        clr |= bclr;
                        break 'compound (o, e, bcode, clr);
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
                        break 'compound (out, err, 1, clr);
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
                        break 'compound (out, err, 1, clr);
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
    };

    let stage = if let Some(before) = before_procs {
        let (cmd_name, args) = preview_ast_command(cmd);
        let file_events = session.vfs.take_access_log();
        let process_events = diff_process_events(&before, &session.processes.processes);
        let (summary, explanation) =
            explain_command_stage(&cmd_name, &args, stdin.len(), out.len(), err.len(), code);
        Some(PipelineStageTrace {
            stage_index: 0,
            command: cmd_name,
            args,
            summary,
            explanation,
            stdin_preview: clip_preview(stdin),
            stdin_bytes: stdin.len(),
            stdin_lines: count_lines(stdin),
            stdout_preview: clip_preview(&out),
            stdout_bytes: out.len(),
            stdout_lines: count_lines(&out),
            stderr_preview: clip_preview(&err),
            stderr_bytes: err.len(),
            exit_code: code,
            redirections: Vec::new(),
            file_events,
            process_events,
        })
    } else {
        None
    };

    (out, err, code, clr, stage)
}

fn eval_simple(
    session: &mut ShellSession,
    sc: &SimpleCommand,
    pipeline_stdin: &str,
    depth: usize,
    capture_stage: bool,
) -> (String, String, i32, bool, Option<PipelineStageTrace>) {
    let before_procs = if capture_stage {
        let _ = session.vfs.take_access_log();
        Some(snapshot_procs(session))
    } else {
        None
    };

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
        let summary_text = summary_parts.join(" ");
        if !summary_text.is_empty() {
            session.push_trace(depth, "assignment", summary_text.clone(), "", "", 0);
        }
        let stage = if capture_stage && !summary_text.is_empty() {
            Some(PipelineStageTrace {
                stage_index: 0,
                command: "assign".to_string(),
                args: summary_parts,
                summary: "Set shell variable(s)".to_string(),
                explanation: format!(
                    "Assigned {} in the current shell environment (exit 0).",
                    summary_text
                ),
                stdin_preview: clip_preview(pipeline_stdin),
                stdin_bytes: pipeline_stdin.len(),
                stdin_lines: count_lines(pipeline_stdin),
                stdout_preview: String::new(),
                stdout_bytes: 0,
                stdout_lines: 0,
                stderr_preview: String::new(),
                stderr_bytes: 0,
                exit_code: 0,
                redirections: Vec::new(),
                file_events: session.vfs.take_access_log(),
                process_events: Vec::new(),
            })
        } else {
            None
        };
        return (String::new(), String::new(), 0, false, stage);
    }

    // Expand command args (with alias expansion on first token if unquoted)
    let mut expanded_args: Vec<String> = Vec::new();
    for w in &sc.args {
        expanded_args.extend(expand_word(session, w, depth));
    }

    if expanded_args.is_empty() {
        return (String::new(), String::new(), 0, false, None);
    }

    // Apply single-level alias expansion when first word matches an alias
    if depth == 0 {
        if let Some(alias_val) = session.aliases.get(&expanded_args[0]).cloned() {
            let mut replacement = alias_val.clone();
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
                    let (ao, ae, acode, aclr) = eval_list(session, &ast, pipeline_stdin, depth + 1);
                    let stage = if let Some(before) = before_procs {
                        let cmd_name = expanded_args[0].clone();
                        let args = expanded_args[1..].to_vec();
                        let mut file_events = session.vfs.take_access_log();
                        let extra_reads =
                            collect_read_file_events(session, &cmd_name, &args, &file_events);
                        file_events.extend(extra_reads);
                        let process_events =
                            diff_process_events(&before, &session.processes.processes);
                        let (_, mut explanation) = explain_command_stage(
                            &cmd_name,
                            &args,
                            pipeline_stdin.len(),
                            ao.len(),
                            ae.len(),
                            acode,
                        );
                        explanation =
                            format!("Alias `{}` → `{}`. {}", cmd_name, replacement, explanation);
                        Some(PipelineStageTrace {
                            stage_index: 0,
                            command: cmd_name,
                            args,
                            summary: format!("Alias for `{}`", alias_val),
                            explanation,
                            stdin_preview: clip_preview(pipeline_stdin),
                            stdin_bytes: pipeline_stdin.len(),
                            stdin_lines: count_lines(pipeline_stdin),
                            stdout_preview: clip_preview(&ao),
                            stdout_bytes: ao.len(),
                            stdout_lines: count_lines(&ao),
                            stderr_preview: clip_preview(&ae),
                            stderr_bytes: ae.len(),
                            exit_code: acode,
                            redirections: Vec::new(),
                            file_events,
                            process_events,
                        })
                    } else {
                        None
                    };
                    return (ao, ae, acode, aclr, stage);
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
        let stage = if capture_stage {
            Some(PipelineStageTrace {
                stage_index: 0,
                command: "return".to_string(),
                args: expanded_args[1..].to_vec(),
                summary: "Return from shell function".to_string(),
                explanation: format!("Returned exit code {}.", code),
                stdin_preview: clip_preview(pipeline_stdin),
                stdin_bytes: pipeline_stdin.len(),
                stdin_lines: count_lines(pipeline_stdin),
                stdout_preview: String::new(),
                stdout_bytes: 0,
                stdout_lines: 0,
                stderr_preview: String::new(),
                stderr_bytes: 0,
                exit_code: code,
                redirections: Vec::new(),
                file_events: Vec::new(),
                process_events: Vec::new(),
            })
        } else {
            None
        };
        return (String::new(), String::new(), code, false, stage);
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
        let stage = if capture_stage {
            Some(PipelineStageTrace {
                stage_index: 0,
                command: "local".to_string(),
                args: expanded_args[1..].to_vec(),
                summary: "Declare function-local variable".to_string(),
                explanation: format!(
                    "Declared local variable(s): {}.",
                    expanded_args[1..].join(" ")
                ),
                stdin_preview: clip_preview(pipeline_stdin),
                stdin_bytes: pipeline_stdin.len(),
                stdin_lines: count_lines(pipeline_stdin),
                stdout_preview: String::new(),
                stdout_bytes: 0,
                stdout_lines: 0,
                stderr_preview: String::new(),
                stderr_bytes: 0,
                exit_code: 0,
                redirections: Vec::new(),
                file_events: Vec::new(),
                process_events: Vec::new(),
            })
        } else {
            None
        };
        return (String::new(), String::new(), 0, false, stage);
    }

    // Prepare input redirection
    let mut effective_stdin = pipeline_stdin.to_string();
    let mut trace_redirections: Vec<RedirectTrace> = Vec::new();
    let mut trace_input_reads: Vec<VfsAccessEvent> = Vec::new();
    for r in &sc.redirects {
        if matches!(r.kind, RedirectKind::Stdin) {
            if let Some(w) = &r.target {
                let target = expand_word_no_glob(session, w, depth);
                let resolved = expand_tilde(&target, &session.home());
                let abs_target = normalize_path(&session.cwd, &resolved);
                match session
                    .vfs
                    .read_to_string(&session.cwd, &resolved, &session.user)
                {
                    Ok(content) => {
                        if capture_stage {
                            trace_redirections.push(RedirectTrace {
                                kind: "<".to_string(),
                                target: abs_target.clone(),
                                bytes: content.len(),
                                error: None,
                            });
                            trace_input_reads.push(VfsAccessEvent {
                                kind: "read".to_string(),
                                path: abs_target,
                                detail: Some(format!("{} bytes (stdin)", content.len())),
                            });
                        }
                        effective_stdin = content;
                    }
                    Err(e) => {
                        let err_msg = format!("bash: {}\n", e);
                        let stage = if capture_stage {
                            trace_redirections.push(RedirectTrace {
                                kind: "<".to_string(),
                                target: abs_target,
                                bytes: 0,
                                error: Some(e.to_string()),
                            });
                            let cmd_name = expanded_args[0].clone();
                            let args = expanded_args[1..].to_vec();
                            let (summary, _) = explain_command_stage(
                                &cmd_name,
                                &args,
                                pipeline_stdin.len(),
                                0,
                                err_msg.len(),
                                1,
                            );
                            Some(PipelineStageTrace {
                                stage_index: 0,
                                command: cmd_name,
                                args,
                                summary,
                                explanation: format!(
                                    "Input redirection `<` failed before command ran: {}",
                                    e
                                ),
                                stdin_preview: String::new(),
                                stdin_bytes: 0,
                                stdin_lines: 0,
                                stdout_preview: String::new(),
                                stdout_bytes: 0,
                                stdout_lines: 0,
                                stderr_preview: clip_preview(&err_msg),
                                stderr_bytes: err_msg.len(),
                                exit_code: 1,
                                redirections: trace_redirections,
                                file_events: trace_input_reads,
                                process_events: Vec::new(),
                            })
                        } else {
                            None
                        };
                        return (String::new(), err_msg, 1, false, stage);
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

    // Apply output redirections (snapshot produced stdout/stderr BEFORE redirection clears them!)
    let mut stdout = std::mem::take(&mut result.stdout);
    let mut stderr = std::mem::take(&mut result.stderr);
    let (produced_stdout, mut produced_stderr) = if capture_stage {
        (stdout.clone(), stderr.clone())
    } else {
        (String::new(), String::new())
    };
    for r in &sc.redirects {
        match r.kind {
            RedirectKind::Stdin => {}
            RedirectKind::StderrToStdout => {
                if capture_stage {
                    trace_redirections.push(RedirectTrace {
                        kind: "2>&1".to_string(),
                        target: "stdout (fd 1)".to_string(),
                        bytes: stderr.len(),
                        error: None,
                    });
                }
                stdout.push_str(&stderr);
                stderr.clear();
            }
            RedirectKind::StdoutTrunc | RedirectKind::StdoutAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let abs_target = normalize_path(&session.cwd, &target);
                    let written = stdout.len();
                    let is_append = matches!(r.kind, RedirectKind::StdoutAppend);
                    let res = if is_append {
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
                    let redir_err = match res {
                        Ok(()) => None,
                        Err(e) => {
                            let msg = format!("bash: {}\n", e);
                            stderr.push_str(&msg);
                            if capture_stage {
                                produced_stderr.push_str(&msg);
                            }
                            result.exit_code = 1;
                            Some(e.to_string())
                        }
                    };
                    if capture_stage {
                        trace_redirections.push(RedirectTrace {
                            kind: if is_append { ">>" } else { ">" }.to_string(),
                            target: abs_target,
                            bytes: if redir_err.is_none() { written } else { 0 },
                            error: redir_err,
                        });
                    }
                    stdout.clear();
                }
            }
            RedirectKind::StderrTrunc | RedirectKind::StderrAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let abs_target = normalize_path(&session.cwd, &target);
                    let written = stderr.len();
                    let is_append = matches!(r.kind, RedirectKind::StderrAppend);
                    let res = if is_append {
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
                    let redir_err = match res {
                        Ok(()) => {
                            stderr.clear();
                            None
                        }
                        Err(e) => {
                            let msg = format!("bash: {}\n", e);
                            stderr = msg.clone();
                            if capture_stage {
                                produced_stderr.push_str(&msg);
                            }
                            result.exit_code = 1;
                            Some(e.to_string())
                        }
                    };
                    if capture_stage {
                        trace_redirections.push(RedirectTrace {
                            kind: if is_append { "2>>" } else { "2>" }.to_string(),
                            target: abs_target,
                            bytes: if redir_err.is_none() { written } else { 0 },
                            error: redir_err,
                        });
                    }
                }
            }
            RedirectKind::BothTrunc | RedirectKind::BothAppend => {
                if let Some(w) = &r.target {
                    let target =
                        expand_tilde(&expand_word_no_glob(session, w, depth), &session.home());
                    let abs_target = normalize_path(&session.cwd, &target);
                    let mut combined = stdout;
                    combined.push_str(&stderr);
                    let written = combined.len();
                    stdout = String::new();
                    stderr = String::new();
                    let is_append = matches!(r.kind, RedirectKind::BothAppend);
                    let res = if is_append {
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
                    let redir_err = match res {
                        Ok(()) => None,
                        Err(e) => {
                            let msg = format!("bash: {}\n", e);
                            stderr = msg.clone();
                            if capture_stage {
                                produced_stderr.push_str(&msg);
                            }
                            result.exit_code = 1;
                            Some(e.to_string())
                        }
                    };
                    if capture_stage {
                        trace_redirections.push(RedirectTrace {
                            kind: if is_append { "&>>" } else { "&>" }.to_string(),
                            target: abs_target,
                            bytes: if redir_err.is_none() { written } else { 0 },
                            error: redir_err,
                        });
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

    let stage = if let Some(before) = before_procs {
        let mut file_events = trace_input_reads;
        let vfs_muts = session.vfs.take_access_log();
        let read_events = collect_read_file_events(session, &cmd_name, &args, &file_events);
        file_events.extend(read_events);
        file_events.extend(vfs_muts);
        let process_events = diff_process_events(&before, &session.processes.processes);
        let (summary, explanation) = explain_command_stage(
            &cmd_name,
            &args,
            effective_stdin.len(),
            produced_stdout.len(),
            produced_stderr.len(),
            result.exit_code,
        );
        Some(PipelineStageTrace {
            stage_index: 0,
            command: cmd_name,
            args,
            summary,
            explanation,
            stdin_preview: clip_preview(&effective_stdin),
            stdin_bytes: effective_stdin.len(),
            stdin_lines: count_lines(&effective_stdin),
            stdout_preview: clip_preview(&produced_stdout),
            stdout_bytes: produced_stdout.len(),
            stdout_lines: count_lines(&produced_stdout),
            stderr_preview: clip_preview(&produced_stderr),
            stderr_bytes: produced_stderr.len(),
            exit_code: result.exit_code,
            redirections: trace_redirections,
            file_events,
            process_events,
        })
    } else {
        None
    };

    (stdout, stderr, result.exit_code, result.cleared, stage)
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
