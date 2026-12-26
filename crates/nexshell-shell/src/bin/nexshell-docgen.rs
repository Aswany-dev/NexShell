use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use nexshell_shell::registry::{all_command_specs, command_counts, CommandCategory, CommandStatus};

const BEGIN_COUNT: &str = "<!-- BEGIN:COMMAND_COUNT -->";
const END_COUNT: &str = "<!-- END:COMMAND_COUNT -->";
const BEGIN_BREAKDOWN: &str = "<!-- BEGIN:COMMAND_BREAKDOWN -->";
const END_BREAKDOWN: &str = "<!-- END:COMMAND_BREAKDOWN -->";

/// Generates `docs/COMMANDS.md` and syncs command counts in `README.md` and `docs/ARCHITECTURE.md`
/// directly from `nexshell_shell::registry`. Pass `--check` to verify files are up to date (CI mode).
fn main() -> ExitCode {
    let check_only = env::args().any(|a| a == "--check");
    let root = find_repo_root();

    let counts = command_counts();
    let commands_md = render_commands_md();

    let mut targets: Vec<(PathBuf, String)> = vec![(root.join("docs/COMMANDS.md"), commands_md)];

    let readme_path = root.join("README.md");
    if let Ok(readme) = fs::read_to_string(&readme_path) {
        let count_text = format!("{}", counts.canonical);
        let breakdown_text = format!(
            "{} canonical commands ({} aliases, {} total invocable: {} implemented, {} partial, {} simulated)",
            counts.canonical,
            counts.aliases,
            counts.total_invocable,
            counts.implemented,
            counts.partial,
            counts.simulated
        );
        let updated = replace_marker_block(&readme, BEGIN_COUNT, END_COUNT, &count_text);
        let updated =
            replace_marker_block(&updated, BEGIN_BREAKDOWN, END_BREAKDOWN, &breakdown_text);
        targets.push((readme_path, updated));
    }

    let arch_path = root.join("docs/ARCHITECTURE.md");
    if let Ok(arch) = fs::read_to_string(&arch_path) {
        let count_text = format!("{}", counts.canonical);
        let breakdown_text = format!(
            "{} canonical commands ({} aliases, {} total invocable: {} implemented, {} partial, {} simulated)",
            counts.canonical,
            counts.aliases,
            counts.total_invocable,
            counts.implemented,
            counts.partial,
            counts.simulated
        );
        let updated = replace_marker_block(&arch, BEGIN_COUNT, END_COUNT, &count_text);
        let updated =
            replace_marker_block(&updated, BEGIN_BREAKDOWN, END_BREAKDOWN, &breakdown_text);
        targets.push((arch_path, updated));
    }

    let mut stale = Vec::new();
    for (path, expected) in targets {
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current != expected {
            if check_only {
                stale.push(path);
            } else {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).expect("create docs directory");
                }
                fs::write(&path, expected).expect("write generated doc");
                println!("Updated {}", path.display());
            }
        }
    }

    if check_only && !stale.is_empty() {
        eprintln!("ERROR: generated command documentation is out of date:");
        for p in stale {
            eprintln!("  - {}", p.display());
        }
        eprintln!("Run: cargo run -p nexshell-shell --bin nexshell-docgen");
        return ExitCode::FAILURE;
    }

    if check_only {
        println!(
            "Command docs verified against registry: {} canonical commands, {} aliases ({} total invocable).",
            counts.canonical, counts.aliases, counts.total_invocable
        );
    }
    ExitCode::SUCCESS
}

fn find_repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn replace_marker_block(input: &str, begin: &str, end: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len() + 128);
    let mut rest = input;
    while let Some(b_idx) = rest.find(begin) {
        let after_begin = b_idx + begin.len();
        out.push_str(&rest[..after_begin]);
        if let Some(e_rel) = rest[after_begin..].find(end) {
            out.push_str(replacement);
            out.push_str(end);
            rest = &rest[after_begin + e_rel + end.len()..];
        } else {
            out.push_str(&rest[after_begin..]);
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn status_badge(status: CommandStatus) -> &'static str {
    match status {
        CommandStatus::Implemented => "Implemented",
        CommandStatus::Partial => "Partial",
        CommandStatus::Simulated => "Simulated",
    }
}

fn escape_md(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn render_commands_md() -> String {
    let counts = command_counts();
    let specs = all_command_specs();
    let mut md = String::new();

    md.push_str("<!-- Auto-generated from nexshell-shell::registry via nexshell-docgen. Do not hand-edit. -->\n\n");
    md.push_str("# Supported Commands Reference\n\n");
    md.push_str("All commands execute strictly inside NexShell's pure-Rust simulation engine and host-isolated virtual filesystem (host process spawning is never imported or called in simulation crates).\n\n");

    md.push_str("## Summary (Generated from Registry)\n\n");
    md.push_str("| Metric | Count |\n");
    md.push_str("| ------ | -----:|\n");
    md.push_str(&format!("| Canonical Commands | {} |\n", counts.canonical));
    md.push_str(&format!("| Aliases | {} |\n", counts.aliases));
    md.push_str(&format!(
        "| Total Invocable Names | {} |\n",
        counts.total_invocable
    ));
    md.push_str(&format!("| Fully Implemented | {} |\n", counts.implemented));
    md.push_str(&format!("| Partially Implemented | {} |\n", counts.partial));
    md.push_str(&format!("| Simulated | {} |\n\n", counts.simulated));

    md.push_str("### Status Legend\n\n");
    md.push_str("- **Implemented**: Works end-to-end against NexShell's virtual filesystem and shell runtime.\n");
    md.push_str("- **Partial**: Implements a practical subset of real GNU/POSIX behavior; gaps are documented in Notes.\n");
    md.push_str("- **Simulated**: Returns deterministic educational fixtures without touching host OS services, packages, or network sockets.\n\n");

    for category in CommandCategory::ALL {
        let items: Vec<_> = specs.iter().filter(|s| s.category == category).collect();
        if items.is_empty() {
            continue;
        }
        md.push_str(&format!(
            "## {} ({})\n\n",
            category.display_name(),
            items.len()
        ));
        md.push_str("| Command | Aliases | Status | Distros | Syntax | Flags | Notes |\n");
        md.push_str("| ------- | ------- | ------ | ------- | ------ | ----- | ----- |\n");
        for spec in items {
            let aliases = if spec.aliases.is_empty() {
                "—".to_string()
            } else {
                spec.aliases
                    .iter()
                    .map(|a| format!("`{}`", a))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let distros = if spec.distros == ["all"] {
                "All".to_string()
            } else {
                spec.distros.join(", ")
            };
            let flags = if spec.flags.is_empty() {
                "—".to_string()
            } else {
                spec.flags
                    .iter()
                    .map(|f| format!("`{}`", escape_md(f.flag)))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            md.push_str(&format!(
                "| `{}` | {} | {} | {} | `{}` | {} | {} |\n",
                spec.name,
                aliases,
                status_badge(spec.status),
                distros,
                escape_md(spec.syntax),
                flags,
                escape_md(spec.status_note),
            ));
        }
        md.push('\n');
    }

    md.push_str("## Shell Language Features\n\n");
    md.push_str("- Single quotes (`'...'`), double quotes (`\"...\"`), backslash escapes (`\\`)\n");
    md.push_str("- Environment variables (`$VAR`, `${VAR}`, `$?`, `$1..$9`, `$#`, `$@`, `$0`)\n");
    md.push_str("- Command substitution (`$(...)`, guarded recursion depth 8)\n");
    md.push_str("- Glob expansion (`*`, `?`, `[a-z]`, `[!a-z]`) disabled cleanly inside quotes\n");
    md.push_str("- Pipelines (`|`), logical chaining (`&&`, `||`, `;`)\n");
    md.push_str(
        "- Redirections (`>`, `>>`, `<`, `2>`, `2>>`, `2>&1`, `&>`, `&>>`) honoring `/dev/null`\n",
    );
    md.push_str("- Control flow: `if`/`elif`/`else`/`fi`, `for ... in ...; do ...; done`, `while ...; do ...; done`\n");
    md.push_str("- Executable VFS scripts (`chmod +x script.sh && ./script.sh`)\n");
    md.push_str("- Output safety cap (2 MiB) and loop iteration guard (10,000 iterations)\n\n");
    md.push_str("---\n\n");
    md.push_str("Regenerate with `cargo run -p nexshell-shell --bin nexshell-docgen` and verify in CI with `--check`.\n");

    md
}
