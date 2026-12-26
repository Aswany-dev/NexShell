use std::collections::{BTreeMap, HashSet};

use nexshell_distro::{get_profile, DistroId, PackageDatabase};
use nexshell_shell::runtime::{ProcessTable, ServiceManager};
use nexshell_shell::ExecResult;
use nexshell_vfs::{format_mode, UserContext, Vfs};
use serde::{Deserialize, Serialize};

use crate::command_db::{all_commands_ref, find_command_ref, ArgDoc, CommandDoc, FlagDoc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssistantMode {
    #[default]
    Guided,
    Subtle,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalMode {
    #[default]
    Learn,
    Pro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorMode {
    #[default]
    Educational,
    Standard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightedToken {
    pub text: String,
    /// One of: "command", "flag", "operator", "variable", "string", "path", "argument", "comment", "unknown", "whitespace"
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBreakdown {
    pub token: String,
    pub role: String,
    pub title: String,
    pub explanation: String,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningResource {
    pub lesson_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextualHint {
    pub command: String,
    pub invoked_as: String,
    pub category: String,
    pub status: String,
    pub syntax: String,
    pub summary: String,
    pub args: Vec<ArgDoc>,
    pub active_flags: Vec<FlagDoc>,
    pub suggested_flags: Vec<FlagDoc>,
    pub active_arg_index: Option<usize>,
    pub breakdown: Vec<TokenBreakdown>,
    pub examples: Vec<String>,
    pub next_step: Option<String>,
    pub related: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub kind: String,
    pub detail: String,
    pub replaces_full_line: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputAnalysis {
    pub tokens: Vec<HighlightedToken>,
    pub hint: Option<ContextualHint>,
    pub ghost_completion: Option<String>,
    pub completions: Vec<CompletionItem>,
    pub replace_start: usize,
    pub replace_end: usize,
    pub active_token_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorDiagnosis {
    pub headline: String,
    pub root_cause: String,
    pub explanation: String,
    pub suggestion: String,
    pub suggested_command: Option<String>,
    pub related_commands: Vec<String>,
    pub learning_resources: Vec<LearningResource>,
}

/// Borrowed runtime context for cursor-, alias-, package-, service-, and process-aware analysis.
pub struct AnalysisContext<'a> {
    pub cwd: &'a str,
    pub distro: DistroId,
    pub vfs: &'a Vfs,
    pub env: &'a BTreeMap<String, String>,
    pub aliases: &'a BTreeMap<String, String>,
    pub history: &'a [String],
    pub packages: Option<&'a PackageDatabase>,
    pub services: Option<&'a ServiceManager>,
    pub processes: Option<&'a ProcessTable>,
    pub user: &'a UserContext,
}

#[derive(Debug, Clone)]
struct SpanToken {
    raw: String,
    unquoted: String,
    byte_start: usize,
    byte_end: usize,
    utf16_start: usize,
    utf16_end: usize,
    is_operator: bool,
}

const VALUE_FLAGS: &[&str] = &[
    "-n",
    "-d",
    "-f",
    "-C",
    "-m",
    "-o",
    "-u",
    "-p",
    "-t",
    "-name",
    "-type",
    "-maxdepth",
    "-size",
    "-mtime",
    "-c",
    "-F",
    "-A",
    "-B",
    "-E",
];

fn byte_to_utf16(s: &str, byte_idx: usize) -> usize {
    let clamped = clamp_to_char_boundary(s, byte_idx);
    s[..clamped].encode_utf16().count()
}

fn clamp_to_char_boundary(s: &str, mut byte_idx: usize) -> usize {
    if byte_idx >= s.len() {
        return s.len();
    }
    while byte_idx > 0 && !s.is_char_boundary(byte_idx) {
        byte_idx -= 1;
    }
    byte_idx
}

/// Converts a UTF-16 code-unit cursor offset from JS/TS back into a valid UTF-8 byte offset.
fn utf16_to_byte(s: &str, utf16_idx: usize) -> usize {
    let mut u16_count = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if u16_count >= utf16_idx {
            return byte_idx;
        }
        u16_count += ch.len_utf16();
    }
    s.len()
}

/// Quote- and escape-aware scanner that preserves exact byte and UTF-16 spans.
fn scan_tokens(line: &str) -> Vec<SpanToken> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let ch = line[i..].chars().next().unwrap();
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }
        if ch == '#' {
            // Comment extends to end of line
            let start = i;
            let raw = line[start..].to_string();
            out.push(SpanToken {
                unquoted: raw.clone(),
                raw,
                byte_start: start,
                byte_end: line.len(),
                utf16_start: byte_to_utf16(line, start),
                utf16_end: byte_to_utf16(line, line.len()),
                is_operator: true,
            });
            break;
        }
        if matches!(ch, '|' | ';' | '&' | '>' | '<') {
            let start = i;
            let mut op = String::new();
            while i < bytes.len() {
                let oc = line[i..].chars().next().unwrap();
                if matches!(oc, '|' | ';' | '&' | '>' | '<') {
                    op.push(oc);
                    i += oc.len_utf8();
                    if op.len() == 2
                        || op == ";"
                        || (op == ">" && !line[i..].starts_with(['>', '&']))
                    {
                        break;
                    }
                } else {
                    break;
                }
            }
            // Capture fd redirect prefix like 2>&1 when followed by >&1
            out.push(SpanToken {
                unquoted: op.clone(),
                raw: op,
                byte_start: start,
                byte_end: i,
                utf16_start: byte_to_utf16(line, start),
                utf16_end: byte_to_utf16(line, i),
                is_operator: true,
            });
            continue;
        }

        // Capture fd redirect forms like `2>`, `2>>`, `2>&1` as an operator token
        if (ch == '1' || ch == '2') && line[i + 1..].starts_with('>') {
            let start = i;
            i += 1; // digit
            while i < bytes.len() {
                let oc = line[i..].chars().next().unwrap();
                if matches!(oc, '>' | '&' | '1' | '2') {
                    i += oc.len_utf8();
                    if op_complete(&line[start..i]) {
                        break;
                    }
                } else {
                    break;
                }
            }
            let raw = line[start..i].to_string();
            out.push(SpanToken {
                unquoted: raw.clone(),
                raw,
                byte_start: start,
                byte_end: i,
                utf16_start: byte_to_utf16(line, start),
                utf16_end: byte_to_utf16(line, i),
                is_operator: true,
            });
            continue;
        }

        let start = i;
        let mut unquoted = String::new();
        let mut quote: Option<char> = None;
        while i < bytes.len() {
            let wc = line[i..].chars().next().unwrap();
            if let Some(q) = quote {
                if q == '"' && wc == '\\' && i + 1 < bytes.len() {
                    let next = line[i + 1..].chars().next().unwrap();
                    unquoted.push(next);
                    i += 1 + next.len_utf8();
                    continue;
                }
                if wc == q {
                    quote = None;
                    i += wc.len_utf8();
                    continue;
                }
                unquoted.push(wc);
                i += wc.len_utf8();
                continue;
            }
            if wc.is_whitespace() || matches!(wc, '|' | ';' | '&' | '>' | '<') {
                break;
            }
            if wc == '\\' && i + 1 < bytes.len() {
                let next = line[i + 1..].chars().next().unwrap();
                unquoted.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
            if wc == '\'' || wc == '"' {
                quote = Some(wc);
                i += wc.len_utf8();
                continue;
            }
            unquoted.push(wc);
            i += wc.len_utf8();
        }
        let raw = line[start..i].to_string();
        out.push(SpanToken {
            raw,
            unquoted,
            byte_start: start,
            byte_end: i,
            utf16_start: byte_to_utf16(line, start),
            utf16_end: byte_to_utf16(line, i),
            is_operator: false,
        });
    }

    out
}

fn op_complete(s: &str) -> bool {
    matches!(s, "2>&1" | "1>&2")
}

fn is_segment_sep(tok: &SpanToken) -> bool {
    tok.is_operator && matches!(tok.raw.as_str(), "|" | "||" | "&&" | ";")
}

fn is_env_assignment(tok: &SpanToken) -> bool {
    if tok.is_operator || tok.raw.starts_with('-') {
        return false;
    }
    if let Some((k, _)) = tok.unquoted.split_once('=') {
        !k.is_empty()
            && k.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    } else {
        false
    }
}

/// Returns `(segment_slice, index_within_line_tokens)` containing `cursor_byte`.
fn select_active_segment(tokens: &[SpanToken], cursor_byte: usize) -> &[SpanToken] {
    if tokens.is_empty() {
        return tokens;
    }
    let mut seg_start = 0usize;
    let mut i = 0usize;
    while i < tokens.len() {
        if is_segment_sep(&tokens[i]) {
            if cursor_byte <= tokens[i].byte_start {
                return &tokens[seg_start..i];
            }
            seg_start = i + 1;
        }
        i += 1;
    }
    &tokens[seg_start..]
}

/// Backward-compatible analyzer entry point delegating to `analyze_with_context`.
pub fn analyze_input(
    line: &str,
    cursor: usize,
    cwd: &str,
    distro: DistroId,
    vfs: &Vfs,
    env: &BTreeMap<String, String>,
    mode: AssistantMode,
) -> InputAnalysis {
    let empty_aliases = BTreeMap::new();
    let root = UserContext::root();
    let ctx = AnalysisContext {
        cwd,
        distro,
        vfs,
        env,
        aliases: &empty_aliases,
        history: &[],
        packages: None,
        services: None,
        processes: None,
        user: &root,
    };
    analyze_with_context(line, cursor, &ctx, mode)
}

/// Real-time cursor-, quote-, alias-, and VFS-aware analyzer powering hints, syntax highlighting, and autocomplete.
pub fn analyze_with_context(
    line: &str,
    cursor: usize,
    ctx: &AnalysisContext<'_>,
    mode: AssistantMode,
) -> InputAnalysis {
    let tokens = highlight_line(line, ctx.distro, ctx.aliases);
    let cursor_u16 = cursor.min(line.encode_utf16().count());
    let cursor_byte = utf16_to_byte(line, cursor_u16);

    if line.trim().is_empty() {
        return InputAnalysis {
            tokens,
            hint: None,
            ghost_completion: None,
            completions: Vec::new(),
            replace_start: cursor_u16,
            replace_end: cursor_u16,
            active_token_index: None,
        };
    }

    let all_span_tokens = scan_tokens(line);
    let seg_tokens = select_active_segment(&all_span_tokens, cursor_byte);

    // Filter out trailing redirect pairs when analyzing command args, while keeping full tokens for operator breakdown.
    let mut cmd_tokens: Vec<&SpanToken> = Vec::new();
    let mut skip_redirect_target = false;
    for tok in seg_tokens {
        if tok.is_operator {
            if tok.raw.starts_with('#') {
                break;
            }
            if matches!(
                tok.raw.as_str(),
                ">" | ">>" | "<" | "2>" | "2>>" | "&>" | "&>>"
            ) {
                skip_redirect_target = true;
            }
            continue;
        }
        if skip_redirect_target {
            skip_redirect_target = false;
            continue;
        }
        cmd_tokens.push(tok);
    }

    // Identify leading ENV=val assignments and optional `sudo` prefix.
    let mut cmd_start = 0usize;
    while cmd_start < cmd_tokens.len() && is_env_assignment(cmd_tokens[cmd_start]) {
        cmd_start += 1;
    }
    let has_sudo = cmd_tokens
        .get(cmd_start)
        .is_some_and(|t| t.unquoted == "sudo");
    let effective_cmd_idx = if has_sudo && cmd_start + 1 < cmd_tokens.len() {
        cmd_start + 1
    } else {
        cmd_start
    };

    // Determine which token cursor is inside (or inserting after).
    let (active_tok, replace_start, replace_end, active_token_index, active_word) =
        find_active_token(&all_span_tokens, cursor_byte, cursor_u16);

    // Compute positional word index within `cmd_tokens` (skipping leading ENV=val / sudo).
    let active_cmd_pos = active_tok.and_then(|at| {
        cmd_tokens
            .iter()
            .position(|ct| ct.byte_start == at.byte_start && ct.byte_end == at.byte_end)
    });
    let at_new_word_after_space = active_tok.is_none();
    let word_idx_in_cmd = if let Some(pos) = active_cmd_pos {
        pos.saturating_sub(cmd_start)
    } else if at_new_word_after_space {
        cmd_tokens.len().saturating_sub(cmd_start)
    } else {
        0
    };

    // Resolve command name through session aliases then registry aliases.
    let invoked_cmd_raw = cmd_tokens
        .get(effective_cmd_idx)
        .map(|t| t.unquoted.as_str());
    let mut session_alias_expansion: Option<String> = None;
    let resolved_cmd_name = invoked_cmd_raw.map(|name| {
        if let Some(exp) = ctx.aliases.get(name) {
            session_alias_expansion = Some(exp.clone());
            exp.split_whitespace().next().unwrap_or(name).to_string()
        } else {
            name.to_string()
        }
    });
    let active_doc = resolved_cmd_name
        .as_deref()
        .and_then(find_command_ref)
        .or_else(|| {
            if has_sudo {
                find_command_ref("sudo")
            } else {
                None
            }
        });

    // Determine whether cursor is on a command name position (word 0, word 1 after sudo, or arg to man/help/which/type).
    let is_doc_lookup_arg = cmd_tokens.get(effective_cmd_idx).is_some_and(|t| {
        matches!(t.unquoted.as_str(), "man" | "help" | "which" | "type")
            && ((active_cmd_pos.is_some_and(|p| p > effective_cmd_idx))
                || (at_new_word_after_space && cmd_tokens.len() > effective_cmd_idx))
    });
    let in_command_position = is_doc_lookup_arg
        || (word_idx_in_cmd == 0
            && !active_word.contains('/')
            && !active_word.starts_with('$')
            && !active_word.contains('='))
        || (has_sudo
            && word_idx_in_cmd == 1
            && !active_word.starts_with('-')
            && !active_word.contains('/')
            && !active_word.starts_with('$'));

    // Build contextual hint (Guided = full, Subtle = compact, Off = None).
    let hint = if mode == AssistantMode::Off {
        None
    } else if let Some(doc) = active_doc {
        let invoked_as = invoked_cmd_raw.unwrap_or(doc.name.as_str()).to_string();
        let arg_tokens: Vec<&SpanToken> = if effective_cmd_idx < cmd_tokens.len() {
            cmd_tokens[effective_cmd_idx + 1..].to_vec()
        } else {
            Vec::new()
        };
        Some(build_contextual_hint(
            doc,
            &invoked_as,
            session_alias_expansion.as_deref(),
            has_sudo,
            &arg_tokens,
            seg_tokens,
            &all_span_tokens,
            ctx,
            mode,
        ))
    } else {
        None
    };

    // Context-aware autocomplete ALWAYS runs (including in AssistantMode::Off / Pro Mode).
    let effective_arg_tokens: Vec<&SpanToken> = if effective_cmd_idx < cmd_tokens.len() {
        cmd_tokens[effective_cmd_idx + 1..].to_vec()
    } else {
        Vec::new()
    };
    let completions = build_completions(
        line,
        active_word,
        in_command_position,
        active_doc,
        invoked_cmd_raw,
        &effective_arg_tokens,
        active_tok,
        ctx,
    );

    let ghost_completion = if cursor_byte == line.len() && !line.is_empty() {
        compute_ghost_completion(line, active_word, &completions, at_new_word_after_space)
    } else {
        None
    };

    InputAnalysis {
        tokens,
        hint,
        ghost_completion,
        completions,
        replace_start,
        replace_end,
        active_token_index,
    }
}

fn find_active_token(
    tokens: &[SpanToken],
    cursor_byte: usize,
    cursor_u16: usize,
) -> (Option<&SpanToken>, usize, usize, Option<usize>, &str) {
    for (idx, tok) in tokens.iter().enumerate() {
        if cursor_byte >= tok.byte_start && cursor_byte <= tok.byte_end && !tok.is_operator {
            return (
                Some(tok),
                tok.utf16_start,
                tok.utf16_end,
                Some(idx),
                tok.raw.as_str(),
            );
        }
    }
    (None, cursor_u16, cursor_u16, None, "")
}

fn compute_ghost_completion(
    line: &str,
    active_word: &str,
    completions: &[CompletionItem],
    at_new_word_after_space: bool,
) -> Option<String> {
    let has_spaces = line.trim_start().contains(char::is_whitespace);
    // For single-word input, prefer token suffix (keeps `"chm"` -> `Some("od")`).
    if !has_spaces && !at_new_word_after_space {
        if let Some(first) = completions.iter().find(|c| {
            !c.replaces_full_line
                && !active_word.is_empty()
                && c.insert_text.starts_with(active_word)
                && c.insert_text != active_word
        }) {
            return Some(first.insert_text[active_word.len()..].to_string());
        }
    }
    // For multi-token inputs, prefer matching history suffix first if present.
    if let Some(hist) = completions
        .iter()
        .find(|c| c.replaces_full_line && c.insert_text.starts_with(line) && c.insert_text != line)
    {
        return Some(hist.insert_text[line.len()..].to_string());
    }
    // Fall back to active token suffix.
    completions.iter().find_map(|c| {
        if !c.replaces_full_line
            && !active_word.is_empty()
            && c.insert_text.starts_with(active_word)
            && c.insert_text != active_word
        {
            Some(c.insert_text[active_word.len()..].to_string())
        } else {
            None
        }
    })
}

fn flag_key(flag_spec: &str) -> &str {
    flag_spec.split([' ', ',']).next().unwrap_or(flag_spec)
}

fn matches_flag_token(flag_spec: &str, token: &str) -> bool {
    let key = flag_key(flag_spec);
    if key == token {
        return true;
    }
    // Support combined spec like "-r, -R" or "-a --all"
    flag_spec
        .split([',', ' '])
        .map(str::trim)
        .filter(|p| p.starts_with('-'))
        .any(|p| p == token)
}

/// Decomposes combined short flags (e.g. `-xzvf`, `-la`, `-rn`) using registry metadata.
fn decompose_flag_token(doc: &CommandDoc, tok: &str) -> Vec<(String, Option<FlagDoc>)> {
    if tok.starts_with("--") || tok == "-" {
        let matched = doc
            .flags
            .iter()
            .find(|f| matches_flag_token(&f.flag, tok) || tok.starts_with(flag_key(&f.flag)))
            .cloned();
        return vec![(tok.to_string(), matched)];
    }
    // First check exact match (handles multi-char single-dash flags like `-name`, `-type`, `-maxdepth`, `-9`).
    if let Some(exact) = doc.flags.iter().find(|f| matches_flag_token(&f.flag, tok)) {
        return vec![(tok.to_string(), Some(exact.clone()))];
    }
    if tok.starts_with('-') && tok.len() > 2 && tok[1..].chars().all(|c| c.is_ascii_alphanumeric())
    {
        // Special case: kill numeric signal like `-15`
        if (doc.name == "kill" || doc.name == "pkill")
            && tok[1..].chars().all(|c| c.is_ascii_digit())
        {
            return vec![(tok.to_string(), None)];
        }
        let mut parts = Vec::new();
        for ch in tok[1..].chars() {
            let short = format!("-{}", ch);
            let found = doc
                .flags
                .iter()
                .find(|f| matches_flag_token(&f.flag, &short))
                .cloned();
            parts.push((short, found));
        }
        return parts;
    }
    vec![(tok.to_string(), None)]
}

fn flag_takes_value(flag_tok: &str) -> bool {
    if VALUE_FLAGS.contains(&flag_tok) {
        return true;
    }
    // Combined short flag ending in a value flag such as `-rn`? Only treat single-dash flag ending with n/d/f/C/o/u/p/t
    if flag_tok.starts_with('-') && !flag_tok.starts_with("--") && flag_tok.len() == 2 {
        return VALUE_FLAGS.contains(&flag_tok);
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn build_contextual_hint(
    doc: &CommandDoc,
    invoked_as: &str,
    session_alias_expansion: Option<&str>,
    has_sudo: bool,
    arg_tokens: &[&SpanToken],
    seg_tokens: &[SpanToken],
    all_tokens: &[SpanToken],
    ctx: &AnalysisContext<'_>,
    mode: AssistantMode,
) -> ContextualHint {
    let mut active_flags: Vec<FlagDoc> = Vec::new();
    let mut seen_flags: HashSet<String> = HashSet::new();
    let mut positional_args: Vec<&SpanToken> = Vec::new();
    let mut expecting_flag_value = false;
    let mut prev_flag: Option<&str> = None;

    for tok in arg_tokens {
        if expecting_flag_value {
            expecting_flag_value = false;
            prev_flag = Some(tok.unquoted.as_str());
            continue;
        }
        if tok.unquoted.starts_with('-') && tok.unquoted.len() > 1 && tok.unquoted != "--" {
            for (piece, matched) in decompose_flag_token(doc, &tok.unquoted) {
                if let Some(fd) = matched {
                    if seen_flags.insert(fd.flag.clone()) {
                        active_flags.push(fd);
                    }
                } else if (doc.name == "kill" || doc.name == "pkill")
                    && signal_explanation(&piece).is_some()
                    && seen_flags.insert(piece.clone())
                {
                    active_flags.push(FlagDoc {
                        flag: piece.clone(),
                        description: signal_explanation(&piece).unwrap_or_default().to_string(),
                    });
                }
            }
            if flag_takes_value(&tok.unquoted) && !tok.unquoted.contains('=') {
                expecting_flag_value = true;
            }
            prev_flag = Some(tok.unquoted.as_str());
        } else {
            positional_args.push(tok);
            prev_flag = None;
        }
    }
    let _ = prev_flag;

    let active_arg_index = if doc.args.is_empty() {
        None
    } else if positional_args.is_empty() {
        Some(0)
    } else {
        Some(
            positional_args
                .len()
                .saturating_sub(1)
                .min(doc.args.len() - 1),
        )
    };

    // Safety and distro compatibility notes
    let mut notes: Vec<String> = Vec::new();
    if !doc.distros.contains(&"all".to_string())
        && !doc.distros.contains(&ctx.distro.as_str().to_string())
    {
        let profile = get_profile(ctx.distro);
        notes.push(format!(
            "Note: `{}` is not installed on {}; use `{}` instead.",
            doc.name, profile.name, profile.package_manager
        ));
    }
    if doc.name == "rm"
        && positional_args.iter().any(|p| p.unquoted == "/")
        && active_flags
            .iter()
            .any(|f| f.flag.contains("-r") || f.flag.contains("-R"))
    {
        notes.push(
            "Safety warning: `rm -rf /` deletes an entire filesystem tree (NexShell blocks removing `/` inside the simulator).".into(),
        );
    } else if doc.name == "chmod" && positional_args.iter().any(|p| p.unquoted == "777") {
        notes.push(
            "Security tip: `777` grants read/write/execute to everyone. Prefer `755` for scripts/dirs or `644` for regular files.".into(),
        );
    } else if (doc.name == "kill" || doc.name == "pkill")
        && arg_tokens.iter().any(|t| t.unquoted == "-9")
        && positional_args.iter().any(|p| p.unquoted == "1")
    {
        notes.push(
            "Safety note: PID 1 is `init`/`systemd`; killing it is blocked in Linux and NexShell."
                .into(),
        );
    }

    let note = if notes.is_empty() {
        None
    } else {
        Some(notes.join(" "))
    };

    let next_step = compute_next_step(doc, positional_args.len());

    if mode == AssistantMode::Subtle {
        return ContextualHint {
            command: doc.name.clone(),
            invoked_as: invoked_as.to_string(),
            category: doc.category.clone(),
            status: doc.status.as_str().to_string(),
            syntax: doc.syntax.clone(),
            summary: doc.summary.clone(),
            args: Vec::new(),
            active_flags: Vec::new(),
            suggested_flags: Vec::new(),
            active_arg_index,
            breakdown: Vec::new(),
            examples: Vec::new(),
            next_step,
            related: Vec::new(),
            note,
        };
    }

    let suggested_flags: Vec<FlagDoc> = doc
        .flags
        .iter()
        .filter(|f| !seen_flags.contains(&f.flag))
        .take(6)
        .cloned()
        .collect();

    let breakdown = build_token_breakdown(
        doc,
        invoked_as,
        session_alias_expansion,
        has_sudo,
        arg_tokens,
        &positional_args,
        seg_tokens,
        all_tokens,
        ctx,
    );

    ContextualHint {
        command: doc.name.clone(),
        invoked_as: invoked_as.to_string(),
        category: doc.category.clone(),
        status: doc.status.as_str().to_string(),
        syntax: doc.syntax.clone(),
        summary: doc.summary.clone(),
        args: doc.args.clone(),
        active_flags,
        suggested_flags,
        active_arg_index,
        breakdown,
        examples: doc.examples.iter().take(3).cloned().collect(),
        next_step,
        related: doc.related.clone(),
        note,
    }
}

fn compute_next_step(doc: &CommandDoc, positional_count: usize) -> Option<String> {
    if doc.args.is_empty() {
        return None;
    }
    if positional_count == 0 {
        let first = &doc.args[0];
        let rest = if doc.args.len() > 1 {
            format!(", then {}", doc.args[1].name)
        } else {
            String::new()
        };
        let extra = if doc.name == "chmod" {
            " (e.g. 755 or +x)"
        } else {
            ""
        };
        return Some(format!("Next: specify {}{}{}", first.name, extra, rest));
    }
    if positional_count < doc.args.len() {
        let next = &doc.args[positional_count];
        return Some(format!(
            "Next: specify {} — {}",
            next.name, next.description
        ));
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn build_token_breakdown(
    doc: &CommandDoc,
    invoked_as: &str,
    session_alias_expansion: Option<&str>,
    has_sudo: bool,
    arg_tokens: &[&SpanToken],
    positional_args: &[&SpanToken],
    seg_tokens: &[SpanToken],
    all_tokens: &[SpanToken],
    ctx: &AnalysisContext<'_>,
) -> Vec<TokenBreakdown> {
    let mut items = Vec::new();

    if has_sudo {
        items.push(TokenBreakdown {
            token: "sudo".into(),
            role: "privilege".into(),
            title: "Run with elevated privileges".into(),
            explanation: "Executes the following command as the simulated `root` superuser.".into(),
            details: vec![
                "Grants access to `/root`, protected config files, and package/service management."
                    .into(),
            ],
        });
    }

    // Command token breakdown
    let mut cmd_details = Vec::new();
    if let Some(exp) = session_alias_expansion {
        cmd_details.push(format!(
            "Session alias `{}` expands to `{}`.",
            invoked_as, exp
        ));
    } else if invoked_as != doc.name {
        cmd_details.push(format!(
            "`{}` is an alias for canonical command `{}`.",
            invoked_as, doc.name
        ));
    }
    if doc.status.as_str() != "implemented" {
        cmd_details.push(format!(
            "Simulator status: {} — {}",
            doc.status.display_name(),
            doc.status_note
        ));
    }
    items.push(TokenBreakdown {
        token: invoked_as.to_string(),
        role: "command".into(),
        title: format!("Command: {}", doc.name),
        explanation: doc.summary.clone(),
        details: cmd_details,
    });

    // Flag and command-specific semantic breakdowns
    let mut i = 0usize;
    while i < arg_tokens.len() {
        let tok = arg_tokens[i];
        let val = tok.unquoted.as_str();

        if val.starts_with('-') && val.len() > 1 && val != "--" {
            let parts = decompose_flag_token(doc, val);
            let mut details = Vec::new();
            for (flag_piece, matched) in &parts {
                if let Some(fd) = matched {
                    details.push(format!("{} — {}", fd.flag, fd.description));
                } else if (doc.name == "kill" || doc.name == "pkill")
                    && signal_explanation(flag_piece).is_some()
                {
                    details.push(format!(
                        "{} — {}",
                        flag_piece,
                        signal_explanation(flag_piece).unwrap_or_default()
                    ));
                }
            }
            if doc.name == "find" && i + 1 < arg_tokens.len() {
                if let Some(find_detail) = explain_find_predicate(val, &arg_tokens[i + 1].unquoted)
                {
                    details.push(find_detail);
                }
            }
            let title = if parts.len() > 1 {
                format!("Combined flags ({})", val)
            } else {
                format!("Flag {}", val)
            };
            let explanation = if let Some(first_detail) = details.first() {
                first_detail.clone()
            } else {
                "Command option modifying behavior.".into()
            };
            items.push(TokenBreakdown {
                token: val.to_string(),
                role: "flag".into(),
                title,
                explanation,
                details,
            });
            if flag_takes_value(val) && !val.contains('=') && i + 1 < arg_tokens.len() {
                i += 1;
            }
        }
        i += 1;
    }

    // Positional semantic breakdowns
    for (pos_idx, tok) in positional_args.iter().enumerate() {
        let val = tok.unquoted.as_str();
        if let Some(tb) = explain_positional(doc, pos_idx, positional_args.len(), val, ctx) {
            items.push(tb);
        }
    }

    // Redirection & pipeline operators
    let mut seen_ops: HashSet<String> = HashSet::new();
    for tok in all_tokens {
        if tok.is_operator && !tok.raw.starts_with('#') && seen_ops.insert(tok.raw.clone()) {
            if let Some(op_tb) = explain_operator(&tok.raw) {
                items.push(op_tb);
            }
        }
    }
    let _ = seg_tokens;

    items
}

fn explain_positional(
    doc: &CommandDoc,
    pos_idx: usize,
    total_pos: usize,
    val: &str,
    ctx: &AnalysisContext<'_>,
) -> Option<TokenBreakdown> {
    // chmod MODE breakdown
    if doc.name == "chmod" && pos_idx == 0 {
        if let Some(oct) = explain_chmod_octal(val) {
            return Some(oct);
        }
        if let Some(sym) = explain_chmod_symbolic(val) {
            return Some(sym);
        }
    }

    // chown OWNER[:GROUP] breakdown
    if doc.name == "chown" && pos_idx == 0 {
        return Some(explain_chown_spec(val));
    }

    // systemctl subcommand & unit
    if doc.name == "systemctl" {
        if pos_idx == 0 {
            if let Some(desc) = explain_systemctl_subcmd(val) {
                return Some(TokenBreakdown {
                    token: val.into(),
                    role: "subcommand".into(),
                    title: format!("Service action: {}", val),
                    explanation: desc.into(),
                    details: Vec::new(),
                });
            }
        } else if let Some(svc) = ctx.services {
            let unit_key = if val.ends_with(".service") {
                val.to_string()
            } else {
                format!("{}.service", val)
            };
            if let Some(u) = svc.units.get(&unit_key) {
                return Some(TokenBreakdown {
                    token: val.into(),
                    role: "service".into(),
                    title: format!("Service unit: {}", u.name),
                    explanation: u.description.clone(),
                    details: vec![format!(
                        "State: {} ({})",
                        if u.active { "active" } else { "inactive" },
                        if u.enabled { "enabled" } else { "disabled" }
                    )],
                });
            }
        }
    }

    // Package manager subcommands
    if matches!(doc.name.as_str(), "apt" | "apt-get" | "dnf") && pos_idx == 0 {
        let desc = match val {
            "update" | "check-update" => "Refreshes simulated repository package metadata.",
            "install" => "Installs a package and its dependencies from the simulated catalog.",
            "remove" | "purge" => "Removes an installed package from the simulated catalog.",
            "search" => "Searches available packages by name or description.",
            "show" | "info" => "Displays metadata for a simulated package.",
            "list" => "Lists packages in the simulated catalog.",
            "upgrade" => "Simulates upgrading installed packages.",
            _ => "Package manager action.",
        };
        return Some(TokenBreakdown {
            token: val.into(),
            role: "subcommand".into(),
            title: format!("Package action: {}", val),
            explanation: desc.into(),
            details: Vec::new(),
        });
    }

    if doc.name == "kill" {
        if let Ok(pid) = val.parse::<u32>() {
            if let Some(pt) = ctx.processes {
                if let Some(proc_info) = pt.processes.iter().find(|p| p.pid == pid) {
                    return Some(TokenBreakdown {
                        token: val.into(),
                        role: "pid".into(),
                        title: format!("Process PID {}", pid),
                        explanation: format!(
                            "Targets `{}` owned by `{}`.",
                            proc_info.command, proc_info.user
                        ),
                        details: vec![format!(
                            "Status: {} | Memory: {} KB",
                            proc_info.stat, proc_info.rss_kb
                        )],
                    });
                }
            }
        }
    }

    if matches!(doc.name.as_str(), "ip" | "ss") && pos_idx == 0 {
        let desc = match val {
            "addr" | "a" => "Displays simulated network interfaces and IP addresses.",
            "route" | "r" => "Displays the simulated routing table.",
            "link" | "l" => "Displays simulated link-layer interface status.",
            _ => "Networking subcommand.",
        };
        return Some(TokenBreakdown {
            token: val.into(),
            role: "subcommand".into(),
            title: format!("Subcommand: {}", val),
            explanation: desc.into(),
            details: Vec::new(),
        });
    }

    // VFS-aware path inspection
    let arg_is_path = is_path_arg_for(doc.name.as_str(), pos_idx, val);
    if arg_is_path && !val.starts_with('$') {
        let home = get_profile(ctx.distro).home_dir(&ctx.user.username);
        let expanded = nexshell_vfs::expand_tilde(val, &home);
        if let Ok(info) = ctx.vfs.lstat(ctx.cwd, &expanded) {
            let mode_str = format_mode(&info.kind, info.meta.mode);
            let octal = info.meta.mode.format_octal();
            let mut details = vec![
                format!("Permissions: {} ({})", mode_str, octal),
                format!("Owner: {}:{}", info.meta.owner, info.meta.group),
                format!("Size: {} bytes", info.kind.size_bytes()),
            ];
            if let nexshell_vfs::NodeKind::Symlink { target } = &info.kind {
                details.push(format!("Symlink target: {}", target));
            }
            return Some(TokenBreakdown {
                token: val.into(),
                role: if info.kind.is_dir() { "dir" } else { "file" }.into(),
                title: format!("Existing {}: {}", info.kind.kind_name(), info.path),
                explanation: format!("Found in virtual filesystem at `{}`.", info.path),
                details,
            });
        } else {
            let will_create = is_creation_arg(doc.name.as_str(), pos_idx, total_pos);
            return Some(TokenBreakdown {
                token: val.into(),
                role: if will_create { "path" } else { "warning" }.into(),
                title: if will_create {
                    format!("Target path (will be created): {}", val)
                } else {
                    format!("Path not found: {}", val)
                },
                explanation: if will_create {
                    "Does not exist yet — this command will create it inside the virtual filesystem.".into()
                } else {
                    "Not found in the virtual filesystem relative to your current directory.".into()
                },
                details: Vec::new(),
            });
        }
    }

    // Fallback: map to registry ArgDoc metadata
    doc.args.get(pos_idx).map(|arg| TokenBreakdown {
        token: val.into(),
        role: "argument".into(),
        title: arg.name.clone(),
        explanation: arg.description.clone(),
        details: Vec::new(),
    })
}

fn is_path_arg_for(cmd: &str, pos_idx: usize, val: &str) -> bool {
    if val.contains('/') || val.starts_with('~') || val == "." || val == ".." {
        return true;
    }
    match cmd {
        "cd" | "ls" | "dir" | "tree" | "cat" | "head" | "tail" | "wc" | "rm" | "rmdir"
        | "mkdir" | "touch" | "cp" | "mv" | "ln" | "stat" | "file" | "less" | "more" | "nano"
        | "vim" | "source" | "." | "du" | "diff" | "tar" | "gzip" | "gunzip" | "find" => true,
        "chmod" | "chown" | "chgrp" => pos_idx >= 1,
        "grep" | "egrep" | "sed" | "awk" | "gawk" => pos_idx >= 1,
        "cut" | "sort" | "uniq" | "tee" => true,
        _ => false,
    }
}

fn is_creation_arg(cmd: &str, pos_idx: usize, total_pos: usize) -> bool {
    match cmd {
        "mkdir" | "touch" | "tee" => true,
        "cp" | "mv" | "ln" => pos_idx + 1 == total_pos && total_pos >= 2,
        "tar" => pos_idx == 0,
        _ => false,
    }
}

fn explain_octal_digit(d: char) -> Option<(&'static str, &'static str)> {
    match d {
        '0' => Some(("None (no permissions)", "---")),
        '1' => Some(("Execute", "--x")),
        '2' => Some(("Write", "-w-")),
        '3' => Some(("Write + Execute", "-wx")),
        '4' => Some(("Read", "r--")),
        '5' => Some(("Read + Execute", "r-x")),
        '6' => Some(("Read + Write", "rw-")),
        '7' => Some(("Read + Write + Execute", "rwx")),
        _ => None,
    }
}

fn explain_chmod_octal(mode: &str) -> Option<TokenBreakdown> {
    if !((mode.len() == 3 || mode.len() == 4) && mode.chars().all(|c| matches!(c, '0'..='7'))) {
        return None;
    }
    let chars: Vec<char> = mode.chars().collect();
    let (special, u, g, o) = if chars.len() == 4 {
        (Some(chars[0]), chars[1], chars[2], chars[3])
    } else {
        (None, chars[0], chars[1], chars[2])
    };
    let (ud, us) = explain_octal_digit(u)?;
    let (gd, gs) = explain_octal_digit(g)?;
    let (od, os) = explain_octal_digit(o)?;
    let symbolic = format!("{}{}{}", us, gs, os);

    let mut details = Vec::new();
    if let Some(sp) = special {
        let sp_val = sp.to_digit(8).unwrap_or(0);
        let mut bits = Vec::new();
        if sp_val & 4 != 0 {
            bits.push("Setuid (runs as file owner)");
        }
        if sp_val & 2 != 0 {
            bits.push("Setgid (inherits group)");
        }
        if sp_val & 1 != 0 {
            bits.push("Sticky bit (restricts deletion)");
        }
        let sp_desc = if bits.is_empty() {
            "No special bits".into()
        } else {
            bits.join(" + ")
        };
        details.push(format!("Special ({}) = {}", sp, sp_desc));
    }
    details.push(format!("Owner ({}) = {} ({})", u, ud, us));
    details.push(format!("Group ({}) = {} ({})", g, gd, gs));
    details.push(format!("Other ({}) = {} ({})", o, od, os));

    Some(TokenBreakdown {
        token: mode.to_string(),
        role: "mode".into(),
        title: format!("Octal permissions: {} ({})", mode, symbolic),
        explanation: format!(
            "Sets owner `{}`, group `{}`, and others `{}` (symbolic `{}`).",
            u, g, o, symbolic
        ),
        details,
    })
}

fn explain_chmod_symbolic(mode: &str) -> Option<TokenBreakdown> {
    if !mode.contains(['+', '-', '=']) {
        return None;
    }
    let mut details = Vec::new();
    for clause in mode.split(',') {
        let op_idx = clause.find(['+', '-', '='])?;
        let who = &clause[..op_idx];
        let op = &clause[op_idx..=op_idx];
        let perms = &clause[op_idx + 1..];
        if !who.chars().all(|c| matches!(c, 'u' | 'g' | 'o' | 'a'))
            || perms.is_empty()
            || !perms
                .chars()
                .all(|c| matches!(c, 'r' | 'w' | 'x' | 'X' | 's' | 't'))
        {
            return None;
        }
        let who_label = if who.is_empty() || who == "a" {
            "All users (u, g, o)".to_string()
        } else {
            who.chars()
                .map(|c| match c {
                    'u' => "Owner (u)",
                    'g' => "Group (g)",
                    'o' => "Other (o)",
                    _ => "All (a)",
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let op_label = match op {
            "+" => "Add",
            "-" => "Remove",
            _ => "Set exactly to",
        };
        let perm_label = perms
            .chars()
            .map(|c| match c {
                'r' => "Read",
                'w' => "Write",
                'x' => "Execute",
                'X' => "Execute (if dir/exec)",
                's' => "Setuid/Setgid",
                't' => "Sticky",
                _ => "?",
            })
            .collect::<Vec<_>>()
            .join(" + ");
        details.push(format!("{}: {} {}", who_label, op_label, perm_label));
    }
    Some(TokenBreakdown {
        token: mode.to_string(),
        role: "mode".into(),
        title: format!("Symbolic permissions: {}", mode),
        explanation: details.join("; "),
        details,
    })
}

fn explain_chown_spec(spec: &str) -> TokenBreakdown {
    let (title, explanation, details) = if let Some((owner, group)) = spec.split_once(':') {
        match (owner.is_empty(), group.is_empty()) {
            (false, false) => (
                format!("Owner & group: {}:{}", owner, group),
                format!("Changes owner to `{}` and group to `{}`.", owner, group),
                vec![
                    format!("Owner -> `{}`", owner),
                    format!("Group -> `{}`", group),
                ],
            ),
            (false, true) => (
                format!("Owner & login group: {}:", owner),
                format!(
                    "Changes owner to `{}` and group to `{}`'s login group.",
                    owner, owner
                ),
                vec![format!("Owner -> `{}`", owner)],
            ),
            (true, false) => (
                format!("Group only: :{}", group),
                format!("Leaves owner unchanged and sets group to `{}`.", group),
                vec![format!("Group -> `{}`", group)],
            ),
            (true, true) => (
                "Ownership specification".into(),
                "Specify `user`, `user:group`, or `:group`.".into(),
                Vec::new(),
            ),
        }
    } else {
        (
            format!("Owner: {}", spec),
            format!("Changes the file owner to `{}`.", spec),
            vec![format!("Owner -> `{}` (group unchanged)", spec)],
        )
    };
    TokenBreakdown {
        token: spec.into(),
        role: "owner".into(),
        title,
        explanation,
        details,
    }
}

fn signal_explanation(flag: &str) -> Option<&'static str> {
    match flag {
        "-9" | "-KILL" | "-SIGKILL" => {
            Some("SIGKILL — immediately terminates process (cannot be caught or ignored).")
        }
        "-15" | "-TERM" | "-SIGTERM" => {
            Some("SIGTERM — requests graceful shutdown (default signal).")
        }
        "-1" | "-HUP" | "-SIGHUP" => {
            Some("SIGHUP — hangup / commonly tells daemons to reload config.")
        }
        "-2" | "-INT" | "-SIGINT" => Some("SIGINT — interrupt signal (equivalent to Ctrl+C)."),
        _ => None,
    }
}

fn explain_find_predicate(flag: &str, val: &str) -> Option<String> {
    match flag {
        "-name" => Some(format!("Matches filenames against glob pattern `{}`.", val)),
        "-type" => {
            let kind = match val {
                "f" => "regular files",
                "d" => "directories",
                "l" => "symbolic links",
                _ => "matching node type",
            };
            Some(format!("Restricts results to {} (`{}`).", kind, val))
        }
        "-maxdepth" => Some(format!("Descends at most {} directory level(s).", val)),
        "-size" => Some(format!("Filters files matching size constraint `{}`.", val)),
        "-mtime" => Some(format!(
            "Filters by modification time `{}` day(s) ago.",
            val
        )),
        _ => None,
    }
}

fn explain_systemctl_subcmd(sub: &str) -> Option<&'static str> {
    match sub {
        "status" => Some("Shows active state, PID, memory usage, and recent simulated logs."),
        "start" => Some("Starts the simulated service unit."),
        "stop" => Some("Stops the running simulated service unit."),
        "restart" => Some("Stops and immediately starts the simulated service unit."),
        "enable" => Some("Marks the service unit to start at boot (simulated)."),
        "disable" => Some("Removes the service unit from simulated boot startup."),
        "list-units" => Some("Lists all simulated systemd service units."),
        _ => None,
    }
}

fn explain_operator(op: &str) -> Option<TokenBreakdown> {
    let (title, explanation) = match op {
        "|" => (
            "Pipe (|)",
            "Sends stdout of the left command into stdin of the right command.",
        ),
        ">" => (
            "Redirect stdout (>)",
            "Writes standard output to a file, overwriting existing contents.",
        ),
        ">>" => (
            "Append stdout (>>)",
            "Appends standard output to the end of a file without overwriting.",
        ),
        "<" => (
            "Redirect stdin (<)",
            "Reads standard input from the specified file.",
        ),
        "2>" => (
            "Redirect stderr (2>)",
            "Writes error messages (file descriptor 2) to a file.",
        ),
        "2>&1" => (
            "Merge stderr into stdout (2>&1)",
            "Redirects error output into standard output so both flow together.",
        ),
        "&>" => (
            "Redirect stdout & stderr (&>)",
            "Writes both standard output and errors to a file.",
        ),
        "&&" => (
            "AND chain (&&)",
            "Runs the next command only if the previous command succeeded (exit 0).",
        ),
        "||" => (
            "OR chain (||)",
            "Runs the next command only if the previous command failed (non-zero exit).",
        ),
        ";" => (
            "Sequence (;)",
            "Runs commands sequentially regardless of whether the previous one succeeded.",
        ),
        _ => return None,
    };
    Some(TokenBreakdown {
        token: op.to_string(),
        role: "operator".into(),
        title: title.into(),
        explanation: explanation.into(),
        details: Vec::new(),
    })
}

fn is_command_native_to_distro(doc: &CommandDoc, distro: DistroId) -> bool {
    doc.distros.contains(&"all".to_string()) || doc.distros.contains(&distro.as_str().to_string())
}

#[allow(clippy::too_many_arguments)]
fn build_completions(
    line: &str,
    active_word: &str,
    in_command_position: bool,
    active_doc: Option<&CommandDoc>,
    invoked_cmd_raw: Option<&str>,
    arg_tokens: &[&SpanToken],
    active_tok: Option<&SpanToken>,
    ctx: &AnalysisContext<'_>,
) -> Vec<CompletionItem> {
    let mut completions = Vec::new();
    let mut seen_insert: HashSet<String> = HashSet::new();

    if in_command_position {
        let mut native = Vec::new();
        let mut foreign = Vec::new();
        // Session aliases first
        for (name, target) in ctx.aliases {
            if name.starts_with(active_word) && seen_insert.insert(name.clone()) {
                native.push(CompletionItem {
                    label: name.clone(),
                    insert_text: name.clone(),
                    kind: "command".into(),
                    detail: format!("Alias -> {}", target),
                    replaces_full_line: false,
                });
            }
        }
        for doc in all_commands_ref() {
            let is_native = is_command_native_to_distro(doc, ctx.distro);
            // Omit foreign-only package managers when the user hasn't typed a prefix yet.
            if !is_native && active_word.is_empty() {
                continue;
            }
            if doc.name.starts_with(active_word) && seen_insert.insert(doc.name.clone()) {
                let item = CompletionItem {
                    label: doc.name.clone(),
                    insert_text: doc.name.clone(),
                    kind: "command".into(),
                    detail: if is_native {
                        doc.summary.clone()
                    } else {
                        format!("{} (other distro)", doc.summary)
                    },
                    replaces_full_line: false,
                };
                if is_native {
                    native.push(item);
                } else {
                    foreign.push(item);
                }
            }
            for alias in &doc.aliases {
                if alias.starts_with(active_word)
                    && !active_word.is_empty()
                    && seen_insert.insert(alias.clone())
                {
                    let item = CompletionItem {
                        label: alias.clone(),
                        insert_text: alias.clone(),
                        kind: "command".into(),
                        detail: format!("Alias for {} — {}", doc.name, doc.summary),
                        replaces_full_line: false,
                    };
                    if is_native {
                        native.push(item);
                    } else {
                        foreign.push(item);
                    }
                }
            }
        }
        completions.extend(native);
        completions.extend(foreign);
    } else if let Some(var_prefix) = active_word.strip_prefix("${") {
        for k in ctx.env.keys() {
            if k.starts_with(var_prefix) {
                completions.push(CompletionItem {
                    label: format!("${{{}}}", k),
                    insert_text: format!("${{{}}}", k),
                    kind: "variable".into(),
                    detail: "Environment variable".into(),
                    replaces_full_line: false,
                });
            }
        }
    } else if let Some(var_prefix) = active_word.strip_prefix('$') {
        for k in ctx.env.keys() {
            if k.starts_with(var_prefix) {
                completions.push(CompletionItem {
                    label: format!("${}", k),
                    insert_text: format!("${}", k),
                    kind: "variable".into(),
                    detail: "Environment variable".into(),
                    replaces_full_line: false,
                });
            }
        }
    } else if active_word.starts_with('-') && invoked_cmd_raw.is_some() {
        if let Some(doc) = active_doc {
            for f in &doc.flags {
                let flag_token = flag_key(&f.flag);
                if flag_token.starts_with(active_word) && seen_insert.insert(flag_token.to_string())
                {
                    completions.push(CompletionItem {
                        label: f.flag.clone(),
                        insert_text: flag_token.to_string(),
                        kind: "flag".into(),
                        detail: f.description.clone(),
                        replaces_full_line: false,
                    });
                }
            }
        }
    } else {
        // Compute non-flag positional args before the currently edited token
        let non_flag_before: Vec<&str> = arg_tokens
            .iter()
            .filter(|t| {
                if let Some(at) = active_tok {
                    if t.byte_start == at.byte_start && t.byte_end == at.byte_end {
                        return false;
                    }
                }
                !t.unquoted.starts_with('-')
            })
            .map(|t| t.unquoted.as_str())
            .collect();
        let cmd_name = active_doc.map(|d| d.name.as_str()).unwrap_or("");
        let prev_arg = arg_tokens
            .iter()
            .rev()
            .find(|t| {
                active_tok
                    .is_none_or(|at| t.byte_start != at.byte_start || t.byte_end != at.byte_end)
            })
            .map(|t| t.unquoted.as_str());

        let handled_domain = push_domain_completions(
            cmd_name,
            active_word,
            &non_flag_before,
            prev_arg,
            ctx,
            &mut completions,
        );

        if !handled_domain {
            let dirs_only = matches!(cmd_name, "cd" | "rmdir" | "tree");
            push_vfs_completions(active_word, dirs_only, ctx, &mut completions);
        }
    }

    // Append up to 3 matching history suggestions (newest-first, unique, strictly longer than `line`).
    let mut hist_added = 0usize;
    let mut seen_hist: HashSet<&str> = HashSet::new();
    for entry in ctx.history.iter().rev() {
        if entry.starts_with(line) && entry.len() > line.len() && seen_hist.insert(entry.as_str()) {
            completions.push(CompletionItem {
                label: entry.clone(),
                insert_text: entry.clone(),
                kind: "history".into(),
                detail: "Command history".into(),
                replaces_full_line: true,
            });
            hist_added += 1;
            if hist_added >= 3 {
                break;
            }
        }
    }

    completions.truncate(24);
    completions
}

fn push_domain_completions(
    cmd_name: &str,
    active_word: &str,
    non_flag_before: &[&str],
    prev_arg: Option<&str>,
    ctx: &AnalysisContext<'_>,
    out: &mut Vec<CompletionItem>,
) -> bool {
    match cmd_name {
        "chmod" if non_flag_before.is_empty() && !active_word.contains('/') => {
            let modes = [
                ("+x", "Add execute permission (make script runnable)"),
                ("755", "rwxr-xr-x — scripts & directories"),
                ("644", "rw-r--r-- — standard readable files"),
                ("600", "rw------- — private keys & secrets"),
                ("700", "rwx------ — private directory"),
                ("u+x", "Add execute permission for owner only"),
            ];
            for (m, desc) in modes {
                if m.starts_with(active_word) {
                    out.push(CompletionItem {
                        label: m.into(),
                        insert_text: m.into(),
                        kind: "mode".into(),
                        detail: desc.into(),
                        replaces_full_line: false,
                    });
                }
            }
            return !out.is_empty();
        }
        "systemctl" => {
            if non_flag_before.is_empty() {
                for sub in [
                    ("status", "Show service state and recent logs"),
                    ("start", "Start a service unit"),
                    ("stop", "Stop a service unit"),
                    ("restart", "Restart a service unit"),
                    ("enable", "Enable unit at boot"),
                    ("disable", "Disable unit at boot"),
                    ("list-units", "List simulated systemd units"),
                ] {
                    if sub.0.starts_with(active_word) {
                        out.push(CompletionItem {
                            label: sub.0.into(),
                            insert_text: sub.0.into(),
                            kind: "service".into(),
                            detail: sub.1.into(),
                            replaces_full_line: false,
                        });
                    }
                }
                return true;
            }
            if let Some(svc) = ctx.services {
                for (name, unit) in &svc.units {
                    if name.starts_with(active_word) {
                        let st = if unit.active { "active" } else { "inactive" };
                        out.push(CompletionItem {
                            label: name.clone(),
                            insert_text: name.clone(),
                            kind: "service".into(),
                            detail: format!("{} ({})", unit.description, st),
                            replaces_full_line: false,
                        });
                    }
                }
                return true;
            }
        }
        "apt" | "apt-get" | "dnf" => {
            if non_flag_before.is_empty() {
                for sub in [
                    ("update", "Refresh repository metadata"),
                    ("install", "Install a package"),
                    ("remove", "Remove an installed package"),
                    ("search", "Search available packages"),
                    ("show", "Show package details"),
                    ("list", "List packages"),
                ] {
                    if sub.0.starts_with(active_word) {
                        out.push(CompletionItem {
                            label: sub.0.into(),
                            insert_text: sub.0.into(),
                            kind: "package".into(),
                            detail: sub.1.into(),
                            replaces_full_line: false,
                        });
                    }
                }
                return true;
            }
            if let Some(pkgs) = ctx.packages {
                let is_remove = non_flag_before
                    .first()
                    .is_some_and(|s| matches!(*s, "remove" | "purge"));
                if is_remove {
                    for (name, ver) in &pkgs.installed {
                        if name.starts_with(active_word) {
                            out.push(CompletionItem {
                                label: name.clone(),
                                insert_text: name.clone(),
                                kind: "package".into(),
                                detail: format!("Installed ({})", ver),
                                replaces_full_line: false,
                            });
                        }
                    }
                } else {
                    for (name, spec) in &pkgs.available {
                        if name.starts_with(active_word) {
                            out.push(CompletionItem {
                                label: name.clone(),
                                insert_text: name.clone(),
                                kind: "package".into(),
                                detail: format!("{} — {}", spec.version, spec.description),
                                replaces_full_line: false,
                            });
                        }
                    }
                }
                return true;
            }
        }
        "pacman" | "yay" => {
            let pkg_flag = prev_arg.is_some_and(|p| {
                p.starts_with("-S")
                    || p.starts_with("-R")
                    || p == "-Si"
                    || p == "-Qi"
                    || p == "-Syu"
            });
            if pkg_flag {
                if let Some(pkgs) = ctx.packages {
                    let is_remove = prev_arg.is_some_and(|p| p.starts_with("-R"));
                    if is_remove {
                        for (name, ver) in &pkgs.installed {
                            if name.starts_with(active_word) {
                                out.push(CompletionItem {
                                    label: name.clone(),
                                    insert_text: name.clone(),
                                    kind: "package".into(),
                                    detail: format!("Installed ({})", ver),
                                    replaces_full_line: false,
                                });
                            }
                        }
                    } else {
                        for (name, spec) in &pkgs.available {
                            if name.starts_with(active_word) {
                                let suffix = if spec.aur { " [AUR]" } else { "" };
                                out.push(CompletionItem {
                                    label: name.clone(),
                                    insert_text: name.clone(),
                                    kind: "package".into(),
                                    detail: format!(
                                        "{}{} — {}",
                                        spec.version, suffix, spec.description
                                    ),
                                    replaces_full_line: false,
                                });
                            }
                        }
                    }
                    return true;
                }
            }
        }
        "kill" => {
            if let Some(pt) = ctx.processes {
                for p in &pt.processes {
                    let pid_str = p.pid.to_string();
                    if pid_str.starts_with(active_word) {
                        out.push(CompletionItem {
                            label: pid_str.clone(),
                            insert_text: pid_str,
                            kind: "pid".into(),
                            detail: format!("{} ({})", p.command, p.user),
                            replaces_full_line: false,
                        });
                    }
                }
                return true;
            }
        }
        _ => {}
    }
    false
}

fn push_vfs_completions(
    active_word: &str,
    dirs_only: bool,
    ctx: &AnalysisContext<'_>,
    out: &mut Vec<CompletionItem>,
) {
    let home = get_profile(ctx.distro).home_dir(&ctx.user.username);
    let expanded = nexshell_vfs::expand_tilde(active_word, &home);
    let (dir_to_list, name_prefix, typed_prefix) = if let Some(idx) = expanded.rfind('/') {
        let dir = if idx == 0 { "/" } else { &expanded[..idx] };
        let np = &expanded[idx + 1..];
        let tp = active_word
            .rfind('/')
            .map(|r| &active_word[..=r])
            .unwrap_or("/");
        (dir.to_string(), np.to_string(), tp.to_string())
    } else {
        (ctx.cwd.to_string(), expanded, String::new())
    };
    let user = UserContext::root();
    if let Ok(entries) = ctx.vfs.list_dir(ctx.cwd, &dir_to_list, &user) {
        for e in entries {
            if dirs_only && !e.kind.is_dir() {
                continue;
            }
            if e.name.starts_with(&name_prefix)
                && (!e.name.starts_with('.') || name_prefix.starts_with('.'))
            {
                let suffix = if e.kind.is_dir() { "/" } else { "" };
                out.push(CompletionItem {
                    label: format!("{}{}", e.name, suffix),
                    insert_text: format!("{}{}{}", typed_prefix, e.name, suffix),
                    kind: if e.kind.is_dir() { "dir" } else { "file" }.into(),
                    detail: format!(
                        "{} {}",
                        format_mode(&e.kind, e.meta.mode),
                        e.kind.kind_name()
                    ),
                    replaces_full_line: false,
                });
            }
        }
    }
}

fn lesson_ref(id: &str, title: &str) -> LearningResource {
    LearningResource {
        lesson_id: id.into(),
        title: title.into(),
    }
}

fn related_for(cmd: &str) -> Vec<String> {
    find_command_ref(cmd)
        .map(|d| d.related.iter().take(4).cloned().collect())
        .unwrap_or_default()
}

/// Diagnoses a failed command execution with root cause, fix suggestion, related commands, and Academy links.
pub fn diagnose_error(
    input: &str,
    exec: &ExecResult,
    cwd: &str,
    distro: DistroId,
    vfs: &Vfs,
) -> Option<ErrorDiagnosis> {
    if exec.exit_code == 0 || exec.stderr.trim().is_empty() {
        return None;
    }

    let stderr = exec.stderr.trim();
    let lower = stderr.to_ascii_lowercase();
    let trimmed = input.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    let first = parts.first().copied().unwrap_or("");
    let effective_cmd = if first == "sudo" {
        parts.get(1).copied().unwrap_or("sudo")
    } else {
        first
    };
    let profile = get_profile(distro);

    // Command not found (including cross-distro package manager detection & alias-aware typo detection)
    if lower.contains("command not found") {
        let pkg_alt = match first {
            "apt" | "apt-get" | "dpkg" if distro == DistroId::Arch => Some("pacman"),
            "apt" | "apt-get" | "dpkg" if distro == DistroId::Fedora => Some("dnf"),
            "pacman" | "yay" | "dnf"
                if matches!(distro, DistroId::Ubuntu | DistroId::Kali | DistroId::Debian) =>
            {
                Some("apt")
            }
            "pacman" | "yay" if distro == DistroId::Fedora => Some("dnf"),
            "dnf" if distro == DistroId::Arch => Some("pacman"),
            _ => None,
        };
        if let Some(alt) = pkg_alt {
            let suggestion_cmd = trimmed.replacen(first, alt, 1);
            return Some(ErrorDiagnosis {
                headline: format!("`{}` is not native to {}", first, profile.name),
                root_cause: format!(
                    "Each Linux distribution family ships its own package manager; {} uses `{}` instead of `{}`.",
                    profile.name, alt, first
                ),
                explanation: format!(
                    "{} uses `{}` for package management rather than `{}`.",
                    profile.name, alt, first
                ),
                suggestion: format!(
                    "Try using `{}` or switch distributions in the Distro panel.",
                    alt
                ),
                suggested_command: Some(suggestion_cmd),
                related_commands: vec![alt.into(), "help".into()],
                learning_resources: vec![lesson_ref("l5-packages", "Package Management")],
            });
        }

        // Typo detection across canonical names and aliases (Damerau-Levenshtein <= 2)
        let mut best: Option<(String, usize)> = None;
        for doc in all_commands_ref() {
            let d = damerau_levenshtein(first, &doc.name);
            if d > 0 && d <= 2 && best.as_ref().is_none_or(|(_, bd)| d < *bd) {
                best = Some((doc.name.clone(), d));
            }
            for alias in &doc.aliases {
                let da = damerau_levenshtein(first, alias);
                if da > 0 && da <= 2 && best.as_ref().is_none_or(|(_, bd)| da < *bd) {
                    best = Some((alias.clone(), da));
                }
            }
        }
        if let Some((fix_cmd, _)) = best {
            let suggested = trimmed.replacen(first, &fix_cmd, 1);
            return Some(ErrorDiagnosis {
                headline: format!("Did you mean `{}`?", fix_cmd),
                root_cause: format!(
                    "No executable or built-in named `{}` exists in NexShell's command registry.",
                    first
                ),
                explanation: format!(
                    "`{}` is not a recognized command — it looks like a typo.",
                    first
                ),
                suggestion: format!("Run `{}` instead.", suggested),
                suggested_command: Some(suggested),
                related_commands: related_for(&fix_cmd),
                learning_resources: vec![lesson_ref("l1-intro", "Linux Terminal Foundations")],
            });
        }

        return Some(ErrorDiagnosis {
            headline: format!("Unknown command `{}`", first),
            root_cause: format!(
                "`{}` is not installed or supported inside NexShell's simulated environment.",
                first
            ),
            explanation: "This command is not installed or not included in NexShell's simulator."
                .into(),
            suggestion: "Run `help` or open the Command Library to browse supported commands."
                .into(),
            suggested_command: Some("help".into()),
            related_commands: vec!["help".into(), "which".into(), "man".into()],
            learning_resources: vec![lesson_ref("l1-intro", "Linux Terminal Foundations")],
        });
    }

    // Cannot remove root
    if lower.contains("cannot remove '/'") || lower.contains("refusing to remove") {
        return Some(ErrorDiagnosis {
            headline: "Protected root directory `/` cannot be removed".into(),
            root_cause: "Deleting `/` would wipe the entire virtual filesystem tree.".into(),
            explanation: "Both modern Linux (`--preserve-root`) and NexShell block deleting `/`."
                .into(),
            suggestion:
                "Double-check your path argument and target only a specific directory inside `/`."
                    .into(),
            suggested_command: Some("ls /".into()),
            related_commands: vec!["ls".into(), "rmdir".into()],
            learning_resources: vec![lesson_ref("l2-manip", "File Manipulation & Safety")],
        });
    }

    // Permission denied
    if lower.contains("permission denied") {
        if first.starts_with("./") || (first.contains('/') && first != "sudo") {
            return Some(ErrorDiagnosis {
                headline: "Missing execute or read permission".into(),
                root_cause: format!(
                    "The file `{}` does not grant execute (`x`) permission to your current user.",
                    first
                ),
                explanation: "Linux blocks execution of scripts without the `+x` bit, or access to protected files owned by `root`.".into(),
                suggestion: format!("If this is a script, grant execute permission with `chmod +x {}`.", first),
                suggested_command: Some(format!("chmod +x {}", first)),
                related_commands: vec!["chmod".into(), "ls".into(), "stat".into()],
                learning_resources: vec![lesson_ref("l2-perms", "Permissions & chmod")],
            });
        }
        return Some(ErrorDiagnosis {
            headline: "Permission denied".into(),
            root_cause: "POSIX owner/group/other bits block your current user from accessing this file or directory.".into(),
            explanation: "Your current user lacks permission to read, write, traverse, or modify this resource.".into(),
            suggestion: "Inspect permissions with `ls -l`, or retry with `sudo` if administrative access is intentional.".into(),
            suggested_command: Some(format!("sudo {}", trimmed)),
            related_commands: vec!["ls".into(), "chmod".into(), "chown".into(), "sudo".into()],
            learning_resources: vec![
                lesson_ref("l2-perms", "Permissions & chmod"),
                lesson_ref("l2-find-own", "Ownership & find"),
            ],
        });
    }

    // Missing file or directory — parent-directory aware!
    if lower.contains("no such file or directory") {
        let user = UserContext::root();
        let home = profile.home_dir(&profile.default_user);
        if let Some(raw_arg) = parts
            .iter()
            .rev()
            .copied()
            .find(|a| !a.starts_with('-') && *a != first && *a != effective_cmd)
        {
            let expanded = nexshell_vfs::expand_tilde(raw_arg, &home);
            let abs = nexshell_vfs::normalize_path(cwd, &expanded);
            let (parent_path, missing_name) = nexshell_vfs::split_parent_name(&abs);
            let parent_exists = vfs.is_dir("/", &parent_path);

            if parent_exists {
                // Check sibling typo inside parent directory (works for both relative and absolute paths!)
                if let Ok(entries) = vfs.list_dir("/", &parent_path, &user) {
                    let mut best_file: Option<(String, usize)> = None;
                    for e in entries {
                        let d = damerau_levenshtein(&missing_name, &e.name);
                        if d > 0 && d <= 2 && best_file.as_ref().is_none_or(|(_, bd)| d < *bd) {
                            best_file = Some((e.name, d));
                        }
                    }
                    if let Some((match_name, _)) = best_file {
                        let fixed_path = if let Some(slash_idx) = raw_arg.rfind('/') {
                            format!("{}{}", &raw_arg[..=slash_idx], match_name)
                        } else {
                            match_name.clone()
                        };
                        let suggested = trimmed.replacen(raw_arg, &fixed_path, 1);
                        return Some(ErrorDiagnosis {
                            headline: format!(
                                "Path `{}` not found — did you mean `{}`?",
                                raw_arg, fixed_path
                            ),
                            root_cause: format!(
                                "`{}` exists, but no entry named `{}` was found inside it.",
                                parent_path, missing_name
                            ),
                            explanation:
                                "Linux paths are case-sensitive and resolved inside the requested parent directory."
                                    .into(),
                            suggestion: format!("Check spelling or run `{}`.", suggested),
                            suggested_command: Some(suggested),
                            related_commands: vec!["ls".into(), "pwd".into(), "find".into()],
                            learning_resources: vec![lesson_ref(
                                "l1-nav",
                                "Filesystem Navigation",
                            )],
                        });
                    }
                }

                let is_dir_cmd = matches!(effective_cmd, "cd" | "rmdir" | "tree");
                let inspect_cmd = if parent_path == "/" {
                    "ls /".to_string()
                } else {
                    format!("ls {}", parent_path)
                };
                return Some(ErrorDiagnosis {
                    headline: if is_dir_cmd {
                        "Directory does not exist.".into()
                    } else {
                        "File or directory does not exist.".into()
                    },
                    root_cause: format!(
                        "The requested path `{}` cannot be found in the virtual filesystem (parent `{}` exists).",
                        abs, parent_path
                    ),
                    explanation: format!(
                        "The requested {} cannot be found inside `{}`.",
                        if is_dir_cmd { "directory" } else { "file or directory" },
                        parent_path
                    ),
                    suggestion: format!(
                        "Run `{}` to inspect available entries.",
                        inspect_cmd
                    ),
                    suggested_command: Some(inspect_cmd),
                    related_commands: vec!["ls".into(), "pwd".into(), "find".into()],
                    learning_resources: vec![
                        lesson_ref("l1-nav", "Filesystem Navigation"),
                        lesson_ref("l1-files", "Creating & Inspecting Files"),
                    ],
                });
            }
        }
        return Some(ErrorDiagnosis {
            headline: "File or directory does not exist.".into(),
            root_cause: "The requested path or one of its parent directories cannot be found in the virtual filesystem.".into(),
            explanation: "The path you referenced could not be found in the virtual filesystem."
                .into(),
            suggestion: "Run `ls -la` to inspect available files in your current directory.".into(),
            suggested_command: Some("ls -la".into()),
            related_commands: vec!["ls".into(), "pwd".into(), "find".into()],
            learning_resources: vec![lesson_ref("l1-nav", "Filesystem Navigation")],
        });
    }

    if lower.contains("not a directory") {
        return Some(ErrorDiagnosis {
            headline: "Path is a regular file, not a directory".into(),
            root_cause: "You tried to enter or traverse a file as if it were a folder.".into(),
            explanation: format!(
                "`{}` requires a directory path, but the target is not a folder.",
                effective_cmd
            ),
            suggestion: "Use `cat` or `ls -l` to inspect the file, or choose its parent folder."
                .into(),
            suggested_command: Some("ls -l".into()),
            related_commands: vec!["ls".into(), "file".into(), "cat".into()],
            learning_resources: vec![lesson_ref("l1-files", "Creating & Inspecting Files")],
        });
    }

    if lower.contains("directory not empty") {
        let target = parts.last().copied().unwrap_or("<dir>");
        let suggested = if effective_cmd == "rmdir" {
            Some(format!("rm -r {}", target))
        } else {
            None
        };
        return Some(ErrorDiagnosis {
            headline: "Directory is not empty".into(),
            root_cause: "`rmdir` only removes empty directories to prevent accidental data loss."
                .into(),
            explanation: "The folder still contains files or subdirectories.".into(),
            suggestion: format!(
                "Inspect contents with `ls -la {}`, or remove recursively with `rm -r {}`.",
                target, target
            ),
            suggested_command: suggested,
            related_commands: vec!["rm".into(), "ls".into(), "rmdir".into()],
            learning_resources: vec![lesson_ref("l2-manip", "File Manipulation & Safety")],
        });
    }

    if lower.contains("file exists") || lower.contains("already exists") {
        return Some(ErrorDiagnosis {
            headline: "Target already exists".into(),
            root_cause: "A file or directory with the same name is already present at that path."
                .into(),
            explanation: "Linux refuses to overwrite an existing directory or collide on `mkdir`."
                .into(),
            suggestion: "Pick a different name, inspect it with `ls -la`, or use `mkdir -p` for parent creation.".into(),
            suggested_command: Some("ls -la".into()),
            related_commands: vec!["ls".into(), "mkdir".into(), "mv".into()],
            learning_resources: vec![lesson_ref("l1-files", "Creating & Inspecting Files")],
        });
    }

    if lower.contains("read-only file system") || lower.contains("read-only filesystem") {
        return Some(ErrorDiagnosis {
            headline: "Read-only virtual filesystem path".into(),
            root_cause: "Special kernel-style paths like `/proc` and `/sys` expose read-only simulated state.".into(),
            explanation: "You cannot write directly to read-only virtual files.".into(),
            suggestion: "Write your output to `/tmp` or your home directory `~` instead.".into(),
            suggested_command: None,
            related_commands: vec!["cat".into(), "ls".into()],
            learning_resources: vec![lesson_ref("l3-storage", "Storage & Virtual Filesystems")],
        });
    }

    if lower.contains("no such process") {
        return Some(ErrorDiagnosis {
            headline: "Process ID not found".into(),
            root_cause: "The specified PID does not correspond to a running simulated process."
                .into(),
            explanation: "The process may have already exited or the PID may be mistyped.".into(),
            suggestion: "Run `ps aux` to list active simulated processes and their PIDs.".into(),
            suggested_command: Some("ps aux".into()),
            related_commands: vec!["ps".into(), "top".into(), "pkill".into()],
            learning_resources: vec![lesson_ref("l3-proc", "Process Management")],
        });
    }

    if lower.contains("operation not permitted") {
        return Some(ErrorDiagnosis {
            headline: "Operation not permitted".into(),
            root_cause: "The kernel/simulator protects this resource (such as PID 1 or root-only ownership changes).".into(),
            explanation: "Even with valid syntax, this action requires higher privileges or targets a protected resource.".into(),
            suggestion: "Check ownership with `ls -l`, or review running processes with `ps aux`.".into(),
            suggested_command: None,
            related_commands: vec!["sudo".into(), "chown".into(), "ps".into()],
            learning_resources: vec![
                lesson_ref("l3-users", "Users & Privileges"),
                lesson_ref("l3-proc", "Process Management"),
            ],
        });
    }

    if lower.contains("invalid mode") {
        return Some(ErrorDiagnosis {
            headline: "Invalid `chmod` permission mode".into(),
            root_cause: "Permissions must be a valid octal value (000–7777) or symbolic clause like `+x` or `u+rw,go-w`.".into(),
            explanation: "The permission string passed to `chmod` could not be parsed.".into(),
            suggestion: "Examples: `chmod 755 script.sh` (rwxr-xr-x), `chmod 644 file.txt`, or `chmod +x script.sh`.".into(),
            suggested_command: None,
            related_commands: vec!["chmod".into(), "ls".into(), "stat".into()],
            learning_resources: vec![lesson_ref("l2-perms", "Permissions & chmod")],
        });
    }

    if lower.contains("invalid option") || lower.contains("unrecognized option") {
        let valid_flags = find_command_ref(effective_cmd)
            .map(|d| {
                d.flags
                    .iter()
                    .take(6)
                    .map(|f| flag_key(&f.flag))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        return Some(ErrorDiagnosis {
            headline: format!("Unsupported option for `{}`", effective_cmd),
            root_cause: format!(
                "The flag you passed is not recognized by NexShell's `{}` implementation.",
                effective_cmd
            ),
            explanation: stderr.to_string(),
            suggestion: if valid_flags.is_empty() {
                format!("Run `man {}` to inspect supported options.", effective_cmd)
            } else {
                format!(
                    "Supported options include: {}. Run `man {}` for full details.",
                    valid_flags, effective_cmd
                )
            },
            suggested_command: Some(format!("man {}", effective_cmd)),
            related_commands: related_for(effective_cmd),
            learning_resources: vec![lesson_ref("l1-intro", "Linux Terminal Foundations")],
        });
    }

    if lower.contains("unable to locate package")
        || lower.contains("target not found")
        || lower.contains("no match for argument")
        || (lower.contains("package") && lower.contains("not found"))
    {
        return Some(ErrorDiagnosis {
            headline: "Package not found in simulated repository".into(),
            root_cause: "The package name is either misspelled or unavailable in this distro's simulated catalog.".into(),
            explanation: stderr.to_string(),
            suggestion: format!(
                "Search available packages using `{}`.",
                profile.package_manager
            ),
            suggested_command: match profile.id {
                DistroId::Arch => Some("pacman -Ss".into()),
                DistroId::Fedora => Some("dnf search".into()),
                _ => Some("apt search".into()),
            },
            related_commands: vec![profile.package_manager.clone()],
            learning_resources: vec![lesson_ref("l5-packages", "Package Management")],
        });
    }

    if lower.contains("could not be found") && lower.contains("unit") {
        return Some(ErrorDiagnosis {
            headline: "Service unit not found".into(),
            root_cause: "No simulated systemd unit matches the requested name.".into(),
            explanation: stderr.to_string(),
            suggestion: "Run `systemctl list-units` to see available simulated services.".into(),
            suggested_command: Some("systemctl list-units".into()),
            related_commands: vec!["systemctl".into(), "journalctl".into()],
            learning_resources: vec![
                lesson_ref("l3-services", "systemd Services"),
                lesson_ref("l6-nginx-triage", "Nginx Service Triage"),
            ],
        });
    }

    if lower.contains("is a directory") {
        if effective_cmd == "cp" || effective_cmd == "rm" {
            let fixed = trimmed.replacen(effective_cmd, &format!("{} -r", effective_cmd), 1);
            return Some(ErrorDiagnosis {
                headline: format!("`{}` needs `-r` for directories", effective_cmd),
                root_cause: "By default, `cp` and `rm` only act on regular files so directories are not accidentally modified.".into(),
                explanation: "Operating on a folder requires recursive mode (`-r`) so contents are handled too.".into(),
                suggestion: format!("Use `{}`.", fixed),
                suggested_command: Some(fixed),
                related_commands: vec!["cp".into(), "rm".into(), "rmdir".into()],
                learning_resources: vec![lesson_ref("l2-manip", "File Manipulation & Safety")],
            });
        }
        return Some(ErrorDiagnosis {
            headline: "Target is a directory".into(),
            root_cause: format!(
                "`{}` expects a regular file operand rather than a folder.",
                effective_cmd
            ),
            explanation: format!(
                "`{}` expects a regular file rather than a folder.",
                effective_cmd
            ),
            suggestion: "Use `ls` to inspect the directory's contents.".into(),
            suggested_command: Some("ls -la".into()),
            related_commands: vec!["ls".into(), "tree".into()],
            learning_resources: vec![lesson_ref("l1-nav", "Filesystem Navigation")],
        });
    }

    if lower.contains("missing operand") || lower.contains("usage:") {
        if let Some(doc) = find_command_ref(effective_cmd) {
            return Some(ErrorDiagnosis {
                headline: format!("Incomplete `{}` command", effective_cmd),
                root_cause: format!(
                    "`{}` expects one or more required arguments that were omitted.",
                    effective_cmd
                ),
                explanation: format!("`{}` requires additional arguments to run.", effective_cmd),
                suggestion: format!("Syntax: `{}`", doc.syntax),
                suggested_command: Some(format!("man {}", effective_cmd)),
                related_commands: related_for(effective_cmd),
                learning_resources: vec![lesson_ref("l1-intro", "Linux Terminal Foundations")],
            });
        }
    }

    if lower.contains("syntax error") {
        return Some(ErrorDiagnosis {
            headline: "Shell syntax error".into(),
            root_cause: "The command line could not be parsed due to unmatched quotes, brackets, or operators.".into(),
            explanation: stderr.to_string(),
            suggestion:
                "Check matching quotes (' or \"), brackets `[ ... ]`, or incomplete pipes `|`."
                    .into(),
            suggested_command: None,
            related_commands: vec!["echo".into(), "help".into()],
            learning_resources: vec![
                lesson_ref("l4-redir", "Redirection & I/O"),
                lesson_ref("l5-scripting", "Bash Scripting"),
            ],
        });
    }

    None
}

fn highlight_line(
    line: &str,
    distro: DistroId,
    aliases: &BTreeMap<String, String>,
) -> Vec<HighlightedToken> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    let mut expect_cmd = true;

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            let mut ws = String::new();
            while let Some(&w) = chars.peek() {
                if w.is_whitespace() {
                    ws.push(w);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(HighlightedToken {
                text: ws,
                kind: "whitespace".into(),
            });
            continue;
        }
        if c == '#' {
            let rest: String = chars.collect();
            out.push(HighlightedToken {
                text: rest,
                kind: "comment".into(),
            });
            break;
        }
        if matches!(c, '|' | ';' | '&' | '>' | '<') {
            let mut op = String::new();
            while let Some(&o) = chars.peek() {
                if matches!(o, '|' | ';' | '&' | '>' | '<') {
                    op.push(o);
                    chars.next();
                } else {
                    break;
                }
            }
            if op == "|" || op == "||" || op == "&&" || op == ";" {
                expect_cmd = true;
            }
            out.push(HighlightedToken {
                text: op,
                kind: "operator".into(),
            });
            continue;
        }
        if c == '\'' || c == '"' {
            let quote = chars.next().unwrap();
            let mut s = String::from(quote);
            while let Some(sc) = chars.next() {
                s.push(sc);
                if quote == '"' && sc == '\\' {
                    if let Some(esc) = chars.next() {
                        s.push(esc);
                    }
                    continue;
                }
                if sc == quote {
                    break;
                }
            }
            out.push(HighlightedToken {
                text: s,
                kind: "string".into(),
            });
            expect_cmd = false;
            continue;
        }
        let mut word = String::new();
        while let Some(&wc) = chars.peek() {
            if wc.is_whitespace() || matches!(wc, '|' | ';' | '&' | '>' | '<') {
                break;
            }
            word.push(wc);
            chars.next();
        }
        let kind = if expect_cmd {
            if word.contains('=') && !word.starts_with('=') {
                "variable"
            } else {
                expect_cmd = word == "sudo";
                if let Some(doc) = find_command_ref(&word) {
                    if is_command_native_to_distro(doc, distro) {
                        "command"
                    } else {
                        "unknown"
                    }
                } else if aliases.contains_key(&word) {
                    "command"
                } else if word.contains('/') {
                    "path"
                } else {
                    "unknown"
                }
            }
        } else if word.starts_with('$') {
            "variable"
        } else if word.starts_with('-') {
            "flag"
        } else if word.starts_with('/') || word.starts_with('~') || word.contains('/') {
            "path"
        } else {
            "argument"
        };
        out.push(HighlightedToken {
            text: word,
            kind: kind.into(),
        });
    }

    out
}

/// Damerau-Levenshtein distance for accurate typo detection (transpositions like `sl` -> `ls` = 1).
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let m = a.len();
    let n = b.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate().take(m + 1) {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut val = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                val = val.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = val;
        }
    }
    dp[m][n]
}
