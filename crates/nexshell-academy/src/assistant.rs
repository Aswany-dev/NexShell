use std::collections::BTreeMap;

use nexshell_distro::{get_profile, DistroId};
use nexshell_shell::ExecResult;
use nexshell_vfs::{UserContext, Vfs};
use serde::{Deserialize, Serialize};

use crate::command_db::{all_commands_ref, find_command_ref, ArgDoc, FlagDoc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssistantMode {
    Guided,
    Subtle,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightedToken {
    pub text: String,
    /// One of: "command", "flag", "operator", "variable", "string", "path", "argument", "comment", "unknown", "whitespace"
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextualHint {
    pub command: String,
    pub syntax: String,
    pub summary: String,
    pub args: Vec<ArgDoc>,
    pub active_flags: Vec<FlagDoc>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputAnalysis {
    pub tokens: Vec<HighlightedToken>,
    pub hint: Option<ContextualHint>,
    pub ghost_completion: Option<String>,
    pub completions: Vec<CompletionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorDiagnosis {
    pub headline: String,
    pub explanation: String,
    pub suggestion: String,
    pub suggested_command: Option<String>,
}

/// Real-time input analyzer powering syntax highlighting, contextual hints, and autocomplete.
pub fn analyze_input(
    line: &str,
    _cursor: usize,
    cwd: &str,
    distro: DistroId,
    vfs: &Vfs,
    env: &BTreeMap<String, String>,
    mode: AssistantMode,
) -> InputAnalysis {
    let tokens = highlight_line(line, distro);

    if mode == AssistantMode::Off || line.trim().is_empty() {
        return InputAnalysis {
            tokens,
            hint: None,
            ghost_completion: None,
            completions: Vec::new(),
        };
    }

    // Active command segment (after last |, &&, ||, ;)
    let active_seg = last_segment(line);
    let seg_parts: Vec<&str> = active_seg.split_whitespace().collect();
    let ends_with_space = line.ends_with(' ');

    let hint = if let Some(raw_cmd) = seg_parts.first() {
        let lookup_name = if *raw_cmd == "sudo" {
            seg_parts.get(1).copied().unwrap_or("sudo")
        } else {
            *raw_cmd
        };
        find_command_ref(lookup_name).map(|doc| {
            let typed_flags: Vec<&str> = seg_parts
                .iter()
                .skip(1)
                .copied()
                .filter(|p| p.starts_with('-') && p.len() > 1)
                .collect();
            let active_flags: Vec<FlagDoc> = if mode == AssistantMode::Guided {
                doc.flags
                    .iter()
                    .filter(|f| {
                        typed_flags.iter().any(|tf| {
                            f.flag.starts_with(tf)
                                || tf.starts_with(f.flag.split(' ').next().unwrap_or(""))
                        })
                    })
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };
            let note = if !doc.distros.contains(&"all".to_string())
                && !doc.distros.contains(&distro.as_str().to_string())
            {
                let profile = get_profile(distro);
                Some(format!(
                    "Note: `{}` is not installed on {}; use `{}` instead.",
                    doc.name, profile.name, profile.package_manager
                ))
            } else {
                None
            };
            ContextualHint {
                command: doc.name.clone(),
                syntax: doc.syntax.clone(),
                summary: doc.summary.clone(),
                args: if mode == AssistantMode::Guided {
                    doc.args.clone()
                } else {
                    Vec::new()
                },
                active_flags,
                note,
            }
        })
    } else {
        None
    };

    // Build autocomplete candidates for the token currently being typed
    let (current_word, word_idx) = if ends_with_space {
        ("", seg_parts.len())
    } else {
        (
            seg_parts.last().copied().unwrap_or(""),
            seg_parts.len().saturating_sub(1),
        )
    };

    let mut completions = Vec::new();
    let user = UserContext::root(); // path suggestions inspect public tree safely

    if word_idx == 0 && !current_word.contains('/') && !current_word.starts_with('$') {
        for doc in all_commands_ref() {
            if doc.name.starts_with(current_word) {
                completions.push(CompletionItem {
                    label: doc.name.clone(),
                    insert_text: doc.name.clone(),
                    kind: "command".into(),
                    detail: doc.summary.clone(),
                });
            }
        }
    } else if let Some(var_prefix) = current_word.strip_prefix('$') {
        for k in env.keys() {
            if k.starts_with(var_prefix) {
                completions.push(CompletionItem {
                    label: format!("${}", k),
                    insert_text: format!("${}", k),
                    kind: "variable".into(),
                    detail: "Environment variable".into(),
                });
            }
        }
    } else if current_word.starts_with('-') && word_idx >= 1 {
        if let Some(cmd_name) = seg_parts.first() {
            if let Some(doc) = find_command_ref(cmd_name) {
                for f in &doc.flags {
                    let flag_token = f.flag.split(' ').next().unwrap_or(&f.flag);
                    if flag_token.starts_with(current_word) {
                        completions.push(CompletionItem {
                            label: f.flag.clone(),
                            insert_text: flag_token.to_string(),
                            kind: "flag".into(),
                            detail: f.description.clone(),
                        });
                    }
                }
            }
        }
    } else {
        // VFS path completions
        let home = get_profile(distro).home_dir(&get_profile(distro).default_user);
        let expanded = nexshell_vfs::expand_tilde(current_word, &home);
        let (dir_to_list, name_prefix, typed_prefix) = if let Some(idx) = expanded.rfind('/') {
            let dir = if idx == 0 { "/" } else { &expanded[..idx] };
            let np = &expanded[idx + 1..];
            let tp = current_word
                .rfind('/')
                .map(|r| &current_word[..=r])
                .unwrap_or("/");
            (dir.to_string(), np.to_string(), tp.to_string())
        } else {
            (cwd.to_string(), expanded, String::new())
        };
        if let Ok(entries) = vfs.list_dir(cwd, &dir_to_list, &user) {
            for e in entries {
                if e.name.starts_with(&name_prefix)
                    && (!e.name.starts_with('.') || name_prefix.starts_with('.'))
                {
                    let suffix = if e.kind.is_dir() { "/" } else { "" };
                    completions.push(CompletionItem {
                        label: format!("{}{}", e.name, suffix),
                        insert_text: format!("{}{}{}", typed_prefix, e.name, suffix),
                        kind: if e.kind.is_dir() { "dir" } else { "file" }.into(),
                        detail: e.kind.kind_name().into(),
                    });
                }
            }
        }
    }

    completions.truncate(24);
    let ghost_completion = completions.first().and_then(|c| {
        if !current_word.is_empty()
            && c.insert_text.starts_with(current_word)
            && c.insert_text != current_word
        {
            Some(c.insert_text[current_word.len()..].to_string())
        } else {
            None
        }
    });

    InputAnalysis {
        tokens,
        hint,
        ghost_completion,
        completions,
    }
}

/// Diagnoses a failed command execution with typo detection, cross-distro advice, and fix suggestions.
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
    let trimmed = input.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    let first = parts.first().copied().unwrap_or("");
    let profile = get_profile(distro);

    // Command not found (including cross-distro package manager detection)
    if stderr.contains("command not found") {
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
                explanation: format!(
                    "{} uses `{}` for package management rather than `{}`.",
                    profile.name, alt, first
                ),
                suggestion: format!(
                    "Try using `{}` or switch distributions in the Distro panel.",
                    alt
                ),
                suggested_command: Some(suggestion_cmd),
            });
        }

        // Typo detection using Damerau-Levenshtein distance <= 2
        let mut best: Option<(String, usize)> = None;
        for doc in all_commands_ref() {
            let d = damerau_levenshtein(first, &doc.name);
            if d > 0 && d <= 2 && best.as_ref().is_none_or(|(_, bd)| d < *bd) {
                best = Some((doc.name.clone(), d));
            }
        }
        if let Some((fix_cmd, _)) = best {
            let suggested = trimmed.replacen(first, &fix_cmd, 1);
            return Some(ErrorDiagnosis {
                headline: format!("Did you mean `{}`?", fix_cmd),
                explanation: format!(
                    "`{}` is not a recognized command — it looks like a typo.",
                    first
                ),
                suggestion: format!("Run `{}` instead.", suggested),
                suggested_command: Some(suggested),
            });
        }

        return Some(ErrorDiagnosis {
            headline: format!("Unknown command `{}`", first),
            explanation: "This command is not installed or not included in NexShell's simulator."
                .into(),
            suggestion: "Run `help` or open the Command Library to browse supported commands."
                .into(),
            suggested_command: Some("help".into()),
        });
    }

    // Permission denied
    if stderr.contains("Permission denied") {
        if first.starts_with("./") || first.contains('/') {
            return Some(ErrorDiagnosis {
                headline: "Missing execute or read permission".into(),
                explanation: "Linux blocks execution of scripts without the `+x` bit, or access to protected files owned by `root`.".into(),
                suggestion: format!("If this is a script, grant execute permission with `chmod +x {}`.", first),
                suggested_command: Some(format!("chmod +x {}", first)),
            });
        }
        return Some(ErrorDiagnosis {
            headline: "Permission denied".into(),
            explanation: "Your current user lacks permission to read, write, or modify this resource.".into(),
            suggestion: "Retry with `sudo` if this administrative action is intentional, or inspect permissions with `ls -l`.".into(),
            suggested_command: Some(format!("sudo {}", trimmed)),
        });
    }

    // Missing file or directory with sibling typo detection
    if stderr.contains("No such file or directory") {
        if let Some(arg) = parts.last().filter(|a| !a.starts_with('-') && **a != first) {
            let user = UserContext::root();
            if let Ok(entries) = vfs.list_dir(cwd, cwd, &user) {
                let mut best_file: Option<(String, usize)> = None;
                for e in entries {
                    let d = damerau_levenshtein(arg, &e.name);
                    if d > 0 && d <= 2 && best_file.as_ref().is_none_or(|(_, bd)| d < *bd) {
                        best_file = Some((e.name, d));
                    }
                }
                if let Some((match_name, _)) = best_file {
                    let suggested = trimmed.replacen(arg, &match_name, 1);
                    return Some(ErrorDiagnosis {
                        headline: format!("Path `{}` not found — did you mean `{}`?", arg, match_name),
                        explanation: "Linux paths are case-sensitive and resolved relative to your current directory.".into(),
                        suggestion: format!("Check spelling or run `{}`.", suggested),
                        suggested_command: Some(suggested),
                    });
                }
            }
        }
        return Some(ErrorDiagnosis {
            headline: "File or directory does not exist".into(),
            explanation: "The path you referenced could not be found in the virtual filesystem."
                .into(),
            suggestion: "Run `ls -la` to inspect available files in your current directory.".into(),
            suggested_command: Some("ls -la".into()),
        });
    }

    if stderr.contains("Is a directory") {
        if first == "cp" || first == "rm" {
            let fixed = trimmed.replacen(first, &format!("{} -r", first), 1);
            return Some(ErrorDiagnosis {
                headline: format!("`{}` needs `-r` for directories", first),
                explanation: "Operating on a folder requires recursive mode (`-r`) so contents are handled too.".into(),
                suggestion: format!("Use `{}`.", fixed),
                suggested_command: Some(fixed),
            });
        }
        return Some(ErrorDiagnosis {
            headline: "Target is a directory".into(),
            explanation: format!("`{}` expects a regular file rather than a folder.", first),
            suggestion: "Use `ls` to inspect the directory's contents.".into(),
            suggested_command: None,
        });
    }

    if stderr.contains("missing operand") || stderr.contains("usage:") {
        if let Some(doc) = find_command_ref(first) {
            return Some(ErrorDiagnosis {
                headline: format!("Incomplete `{}` command", first),
                explanation: format!("`{}` requires additional arguments to run.", first),
                suggestion: format!("Syntax: `{}`", doc.syntax),
                suggested_command: None,
            });
        }
    }

    if stderr.contains("syntax error") {
        return Some(ErrorDiagnosis {
            headline: "Shell syntax error".into(),
            explanation: stderr.to_string(),
            suggestion:
                "Check matching quotes (' or \"), brackets `[ ... ]`, or incomplete pipes `|`."
                    .into(),
            suggested_command: None,
        });
    }

    None
}

fn last_segment(line: &str) -> &str {
    let mut start = 0;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'|' || bytes[i] == b';' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                i += 2;
            } else {
                i += 1;
            }
            start = i;
            continue;
        }
        if bytes[i] == b'&' && i + 1 < bytes.len() && bytes[i + 1] == b'&' {
            i += 2;
            start = i;
            continue;
        }
        i += 1;
    }
    line[start..].trim_start()
}

fn highlight_line(line: &str, distro: DistroId) -> Vec<HighlightedToken> {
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
            for sc in chars.by_ref() {
                s.push(sc);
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
            expect_cmd = word == "sudo";
            if let Some(doc) = find_command_ref(&word) {
                if doc.distros.contains(&"all".to_string())
                    || doc.distros.contains(&distro.as_str().to_string())
                {
                    "command"
                } else {
                    "unknown"
                }
            } else if word.contains('/') {
                "path"
            } else {
                "unknown"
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
