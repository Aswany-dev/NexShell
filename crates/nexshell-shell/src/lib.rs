pub mod ast;
pub mod commands;
pub mod docker_sim;
pub mod eval;
pub mod git_sim;
pub mod lexer;
pub mod network_sim;
pub mod parser;
pub mod plugins;
pub mod registry;
pub mod runtime;
pub mod ssh_sim;
pub mod trace;

pub use docker_sim::{DockerContainer, DockerImage, DockerNetwork, DockerState, DockerVolume};
pub use git_sim::{GitCommit, GitPullRequest, GitRemoteRepo, GitRepo, GitState};
pub use network_sim::{FirewallRule, FirewallState, NetInterface, NetworkState, RouteEntry};
pub use plugins::{
    bundled_sample_plugins, check_plugin_compatibility, execute_plugin_command,
    validate_plugin_manifest, InstalledPlugin, PluginArgDoc, PluginCommandAction,
    PluginCommandSpec, PluginEducationalModule, PluginFlagDoc, PluginManifest, PluginPermission,
    RegisteredPluginCommand, PLUGIN_API_VERSION,
};
pub use registry::{
    all_command_specs, all_invocable_names, command_counts, find_command_spec, is_known_command,
    ArgSpec, CommandCategory, CommandCounts, CommandSpec, CommandStatus, FlagSpec,
};
pub use ssh_sim::{RemoteHost, SshState};
pub use trace::{
    CommandExecutionTrace, PipelineStageTrace, PipelineTrace, ProcessTraceEvent, RedirectTrace,
};

use std::collections::BTreeMap;
use std::time::Instant;

use nexshell_distro::{build_initial_vfs, get_profile, DistroId, DistroProfile, PackageDatabase};
use nexshell_vfs::{UserContext, Vfs};
use serde::{Deserialize, Serialize};

use crate::ast::List;
use crate::eval::eval_list;
use crate::lexer::tokenize;
use crate::parser::parse;
use crate::runtime::{ProcessTable, ServiceManager};

const DEFAULT_ENV_KEYS: &[&str] = &[
    "PATH", "TERM", "LANG", "SHELL", "EDITOR", "PAGER", "USER", "HOME", "HOSTNAME", "DISTRO",
];
pub const MAX_TRACE_STEPS: usize = 500;

/// Single step captured when running a script in Bash Playground debugger trace mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub step: usize,
    pub depth: usize,
    pub kind: String,
    pub summary: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub variables: BTreeMap<String, String>,
}

/// Result returned by `ShellSession::execute_script_traced`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptRunResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub trace: Vec<TraceStep>,
    pub final_variables: BTreeMap<String, String>,
}

/// Result returned by executing a command line inside `ShellSession`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub cwd: String,
    pub prompt: String,
    pub cleared: bool,
    pub duration_ms: u64,
    pub parsed_commands: Vec<String>,
    pub cwd_changed: bool,
    pub user: String,
}

/// Complete isolated simulated Linux terminal session.
#[derive(Debug, Clone)]
pub struct ShellSession {
    pub profile: DistroProfile,
    pub vfs: Vfs,
    pub packages: PackageDatabase,
    pub processes: ProcessTable,
    pub services: ServiceManager,
    pub network: NetworkState,
    pub docker: DockerState,
    pub ssh: SshState,
    pub git: GitState,
    pub user: UserContext,
    pub cwd: String,
    pub prev_cwd: String,
    pub env: BTreeMap<String, String>,
    pub aliases: BTreeMap<String, String>,
    pub functions: BTreeMap<String, List>,
    pub plugin_commands: BTreeMap<String, RegisteredPluginCommand>,
    pub return_signal: Option<i32>,
    pub local_scopes: Vec<BTreeMap<String, Option<String>>>,
    pub history: Vec<String>,
    pub last_exit_code: i32,
    pub umask: u16,
    pub positional_args: Vec<String>,
    pub parsed_commands_acc: Vec<String>,
    pub trace_enabled: bool,
    pub trace_log: Vec<TraceStep>,
    pub exec_trace_enabled: bool,
    pub exec_trace_pipelines: Vec<PipelineTrace>,
}

impl ShellSession {
    pub fn new(distro: DistroId) -> Self {
        let profile = get_profile(distro);
        let vfs = build_initial_vfs(&profile);
        let packages = PackageDatabase::for_distro(distro);
        Self::with_state(profile, vfs, packages)
    }

    pub fn with_state(profile: DistroProfile, vfs: Vfs, packages: PackageDatabase) -> Self {
        let username = profile.default_user.clone();
        let home = profile.home_dir(&username);
        let user = UserContext::regular(&username, 1000, 1000, &["sudo", "dev", "www-data"]);
        let processes = ProcessTable::default_for(&username, &profile.shell_name);
        let services = ServiceManager::default_for(&profile.hostname);
        let network = NetworkState::default();
        let docker = DockerState::default();
        let ssh = SshState::default();
        let git = GitState::default();

        let mut env = BTreeMap::new();
        env.insert(
            "PATH".into(),
            "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".into(),
        );
        env.insert("TERM".into(), "xterm-256color".into());
        env.insert("LANG".into(), "en_US.UTF-8".into());
        env.insert("SHELL".into(), format!("/bin/{}", profile.shell_name));
        env.insert("EDITOR".into(), "nano".into());
        env.insert("PAGER".into(), "cat".into());
        env.insert("USER".into(), username.clone());
        env.insert("HOME".into(), home.clone());
        env.insert("HOSTNAME".into(), profile.hostname.clone());
        env.insert("DISTRO".into(), profile.id.as_str().into());

        let mut aliases = BTreeMap::new();
        aliases.insert("ll".into(), "ls -la".into());
        aliases.insert("la".into(), "ls -A".into());
        aliases.insert("cls".into(), "clear".into());

        Self {
            profile,
            vfs,
            packages,
            processes,
            services,
            network,
            docker,
            ssh,
            git,
            user,
            cwd: home.clone(),
            prev_cwd: home,
            env,
            aliases,
            functions: BTreeMap::new(),
            plugin_commands: BTreeMap::new(),
            return_signal: None,
            local_scopes: Vec::new(),
            history: Vec::new(),
            last_exit_code: 0,
            umask: 0o022,
            positional_args: Vec::new(),
            parsed_commands_acc: Vec::new(),
            trace_enabled: false,
            trace_log: Vec::new(),
            exec_trace_enabled: false,
            exec_trace_pipelines: Vec::new(),
        }
    }

    pub fn home(&self) -> String {
        self.profile.home_dir(&self.user.username)
    }

    pub fn prompt(&self) -> String {
        self.profile.render_prompt(&self.user.username, &self.cwd)
    }

    /// Captures user-defined script variables plus positional params and `$?` for debugger views.
    pub fn snapshot_script_vars(&self) -> BTreeMap<String, String> {
        let mut vars = BTreeMap::new();
        for (k, v) in &self.env {
            if !DEFAULT_ENV_KEYS.contains(&k.as_str()) {
                vars.insert(k.clone(), v.clone());
            }
        }
        for (i, a) in self.positional_args.iter().enumerate() {
            vars.insert((i + 1).to_string(), a.clone());
        }
        vars.insert("#".into(), self.positional_args.len().to_string());
        vars.insert("?".into(), self.last_exit_code.to_string());
        vars
    }

    pub fn push_trace(
        &mut self,
        depth: usize,
        kind: &str,
        summary: String,
        stdout: &str,
        stderr: &str,
        exit_code: i32,
    ) {
        if !self.trace_enabled || self.trace_log.len() >= MAX_TRACE_STEPS {
            return;
        }
        let step = self.trace_log.len() + 1;
        let clip = |s: &str| {
            let trimmed = s.trim_end_matches('\n');
            if trimmed.len() > 240 {
                let mut cut = 240;
                while cut > 0 && !trimmed.is_char_boundary(cut) {
                    cut -= 1;
                }
                format!("{}…", &trimmed[..cut])
            } else {
                trimmed.to_string()
            }
        };
        let variables = self.snapshot_script_vars();
        self.trace_log.push(TraceStep {
            step,
            depth,
            kind: kind.to_string(),
            summary,
            stdout: clip(stdout),
            stderr: clip(stderr),
            exit_code,
            variables,
        });
    }

    /// Executes a command line strictly inside the virtual environment.
    pub fn execute(&mut self, input: &str) -> ExecResult {
        self.execute_with_trace(input, false).0
    }

    /// Executes a command line and optionally captures a real runtime `CommandExecutionTrace`.
    pub fn execute_with_trace(
        &mut self,
        input: &str,
        capture_trace: bool,
    ) -> (ExecResult, Option<CommandExecutionTrace>) {
        let start = Instant::now();
        let trimmed = input.trim();
        let old_cwd = self.cwd.clone();
        self.parsed_commands_acc.clear();
        self.return_signal = None;

        if trimmed.is_empty() {
            return (
                ExecResult {
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: 0,
                    cwd: self.cwd.clone(),
                    prompt: self.prompt(),
                    cleared: false,
                    duration_ms: 0,
                    parsed_commands: Vec::new(),
                    cwd_changed: false,
                    user: self.user.username.clone(),
                },
                None,
            );
        }

        if self.history.last().map(String::as_str) != Some(trimmed) {
            self.history.push(trimmed.to_string());
            if self.history.len() > 1000 {
                self.history.drain(0..self.history.len() - 1000);
            }
        }

        let prev_exec_trace = self.exec_trace_enabled;
        let prev_pipelines = std::mem::take(&mut self.exec_trace_pipelines);
        if capture_trace {
            self.exec_trace_enabled = true;
            self.exec_trace_pipelines.clear();
            self.vfs.start_access_recording();
        }

        let (stdout, stderr, exit_code, cleared) = match tokenize(trimmed) {
            Ok(tokens) => {
                if tokens.is_empty() {
                    (String::new(), String::new(), 0, false)
                } else {
                    match parse(tokens) {
                        Ok(ast) => eval_list(self, &ast, "", 0),
                        Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
                    }
                }
            }
            Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
        };

        self.return_signal = None;
        self.last_exit_code = exit_code;
        let duration_ms = start.elapsed().as_millis() as u64;
        let cwd_changed = self.cwd != old_cwd;

        let trace = if capture_trace {
            let _ = self.vfs.stop_access_recording();
            let pipelines = std::mem::take(&mut self.exec_trace_pipelines);
            self.exec_trace_enabled = prev_exec_trace;
            self.exec_trace_pipelines = prev_pipelines;
            let include_procs = pipelines.iter().any(|p| {
                p.stages.iter().any(|st| {
                    !st.process_events.is_empty()
                        || matches!(
                            st.command.as_str(),
                            "ps" | "kill" | "pkill" | "top" | "htop" | "systemctl"
                        )
                })
            });
            let process_snapshot = if include_procs {
                self.processes.processes.clone()
            } else {
                Vec::new()
            };
            Some(CommandExecutionTrace {
                raw_input: trimmed.to_string(),
                pipelines,
                total_exit_code: exit_code,
                duration_ms,
                process_snapshot,
            })
        } else {
            None
        };

        (
            ExecResult {
                stdout,
                stderr,
                exit_code,
                cwd: self.cwd.clone(),
                prompt: self.prompt(),
                cleared,
                duration_ms,
                parsed_commands: self.parsed_commands_acc.clone(),
                cwd_changed,
                user: self.user.username.clone(),
            },
            trace,
        )
    }

    /// Executes a script string (e.g. from `bash script.sh` or `./script.sh`) with positional arguments.
    pub fn execute_script(
        &mut self,
        script: &str,
        args: Vec<String>,
        depth: usize,
    ) -> (String, String, i32) {
        let prev_args = std::mem::replace(&mut self.positional_args, args);
        let prev_ret = self.return_signal.take();
        let (out, err, code, _) = match tokenize(script) {
            Ok(toks) if !toks.is_empty() => match parse(toks) {
                Ok(ast) => eval_list(self, &ast, "", depth + 1),
                Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
            },
            Ok(_) => (String::new(), String::new(), 0, false),
            Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
        };
        let ret_override = self.return_signal.take();
        self.return_signal = prev_ret;
        self.positional_args = prev_args;
        (out, err, ret_override.unwrap_or(code))
    }

    /// Executes a script inside the simulator with optional step-by-step trace capture for the Bash Playground debugger.
    pub fn execute_script_traced(
        &mut self,
        script: &str,
        args: Vec<String>,
        trace: bool,
    ) -> ScriptRunResult {
        let start = Instant::now();
        let prev_trace = self.trace_enabled;
        let prev_log = std::mem::take(&mut self.trace_log);
        let prev_funcs = self.functions.clone();
        self.trace_enabled = trace;
        self.trace_log.clear();

        let (stdout, stderr, exit_code) = self.execute_script(script, args.clone(), 0);
        self.last_exit_code = exit_code;
        let prev_args = std::mem::replace(&mut self.positional_args, args);
        let final_variables = self.snapshot_script_vars();
        self.positional_args = prev_args;

        let captured = std::mem::take(&mut self.trace_log);
        self.trace_enabled = prev_trace;
        self.trace_log = prev_log;
        self.functions = prev_funcs;

        ScriptRunResult {
            stdout,
            stderr,
            exit_code,
            duration_ms: start.elapsed().as_millis() as u64,
            trace: captured,
            final_variables,
        }
    }

    /// Resets the virtual filesystem and runtime state back to a clean distro snapshot.
    pub fn reset_environment(&mut self) {
        let profile = self.profile.clone();
        let vfs = build_initial_vfs(&profile);
        let packages = PackageDatabase::for_distro(profile.id);
        *self = Self::with_state(profile, vfs, packages);
    }
}
