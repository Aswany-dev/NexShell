use nexshell_vfs::VfsAccessEvent;
use serde::{Deserialize, Serialize};

use crate::runtime::SimProcess;

pub const MAX_TRACE_PREVIEW_BYTES: usize = 320;
pub const MAX_EXEC_TRACE_PIPELINES: usize = 32;
pub const MAX_EXEC_TRACE_STAGES: usize = 16;

/// Redirection performed on a pipeline stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedirectTrace {
    pub kind: String,
    pub target: String,
    pub bytes: usize,
    #[serde(default)]
    pub error: Option<String>,
}

/// Process lifecycle event detected during a stage execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessTraceEvent {
    pub action: String,
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

/// Captured runtime trace for a single stage inside a pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStageTrace {
    pub stage_index: usize,
    pub command: String,
    pub args: Vec<String>,
    pub summary: String,
    pub explanation: String,
    pub stdin_preview: String,
    pub stdin_bytes: usize,
    pub stdin_lines: usize,
    pub stdout_preview: String,
    pub stdout_bytes: usize,
    pub stdout_lines: usize,
    pub stderr_preview: String,
    pub stderr_bytes: usize,
    pub exit_code: i32,
    #[serde(default)]
    pub redirections: Vec<RedirectTrace>,
    #[serde(default)]
    pub file_events: Vec<VfsAccessEvent>,
    #[serde(default)]
    pub process_events: Vec<ProcessTraceEvent>,
}

/// Captured runtime trace for one pipeline in a command list (`;`, `&&`, `||`, `&`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineTrace {
    pub index: usize,
    pub list_op: String,
    #[serde(default)]
    pub skipped: bool,
    #[serde(default)]
    pub skip_reason: Option<String>,
    pub stages: Vec<PipelineStageTrace>,
}

/// Full execution trace returned by `ShellSession::execute_with_trace`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandExecutionTrace {
    pub raw_input: String,
    pub pipelines: Vec<PipelineTrace>,
    pub total_exit_code: i32,
    pub duration_ms: u64,
    #[serde(default)]
    pub process_snapshot: Vec<SimProcess>,
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn clip_preview(s: &str) -> String {
    let cleaned = strip_ansi(s);
    let trimmed = cleaned.trim_end_matches('\n');
    if trimmed.len() <= MAX_TRACE_PREVIEW_BYTES {
        return trimmed.to_string();
    }
    let mut cut = MAX_TRACE_PREVIEW_BYTES;
    while cut > 0 && !trimmed.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &trimmed[..cut])
}

pub fn count_lines(s: &str) -> usize {
    if s.is_empty() {
        0
    } else {
        s.lines().count()
    }
}

/// Produces concise beginner-friendly stage summary and explanation grounded in real runtime counts.
pub fn explain_command_stage(
    cmd: &str,
    args: &[String],
    stdin_bytes: usize,
    stdout_bytes: usize,
    stderr_bytes: usize,
    exit_code: i32,
) -> (String, String) {
    let raw_cmd = if args.is_empty() {
        cmd.to_string()
    } else {
        format!("{} {}", cmd, args.join(" "))
    };
    let status_note = if exit_code == 0 {
        "succeeded (exit 0)".to_string()
    } else if stderr_bytes > 0 {
        format!(
            "failed (exit {}, wrote {} B to stderr)",
            exit_code, stderr_bytes
        )
    } else {
        format!("exited with code {}", exit_code)
    };
    let summary = crate::registry::find_command_spec(cmd)
        .map(|s| s.summary.to_string())
        .unwrap_or_else(|| format!("Executed `{}`", cmd));
    let flow = if stdin_bytes > 0 {
        format!(
            "Read {} B from stdin and produced {} B on stdout.",
            stdin_bytes, stdout_bytes
        )
    } else {
        format!("Produced {} B on stdout.", stdout_bytes)
    };
    let explanation = format!("`{}` — {} {} {}", raw_cmd, summary, flow, status_note);
    (summary, explanation)
}
