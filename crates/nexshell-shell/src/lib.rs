pub mod ast;
pub mod commands;
pub mod eval;
pub mod lexer;
pub mod parser;
pub mod registry;
pub mod runtime;

pub use registry::{
    all_command_specs, all_invocable_names, command_counts, find_command_spec, is_known_command,
    ArgSpec, CommandCategory, CommandCounts, CommandSpec, CommandStatus, FlagSpec,
};

use std::collections::BTreeMap;
use std::time::Instant;

use nexshell_distro::{build_initial_vfs, get_profile, DistroId, DistroProfile, PackageDatabase};
use nexshell_vfs::{UserContext, Vfs};
use serde::{Deserialize, Serialize};

use crate::eval::eval_list;
use crate::lexer::tokenize;
use crate::parser::parse;
use crate::runtime::{ProcessTable, ServiceManager};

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
    pub user: UserContext,
    pub cwd: String,
    pub prev_cwd: String,
    pub env: BTreeMap<String, String>,
    pub aliases: BTreeMap<String, String>,
    pub history: Vec<String>,
    pub last_exit_code: i32,
    pub umask: u16,
    pub positional_args: Vec<String>,
    pub parsed_commands_acc: Vec<String>,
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
            user,
            cwd: home.clone(),
            prev_cwd: home,
            env,
            aliases,
            history: Vec::new(),
            last_exit_code: 0,
            umask: 0o022,
            positional_args: Vec::new(),
            parsed_commands_acc: Vec::new(),
        }
    }

    pub fn home(&self) -> String {
        self.profile.home_dir(&self.user.username)
    }

    pub fn prompt(&self) -> String {
        self.profile.render_prompt(&self.user.username, &self.cwd)
    }

    /// Executes a command line strictly inside the virtual environment.
    pub fn execute(&mut self, input: &str) -> ExecResult {
        let start = Instant::now();
        let trimmed = input.trim();
        let old_cwd = self.cwd.clone();
        self.parsed_commands_acc.clear();

        if trimmed.is_empty() {
            return ExecResult {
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
            };
        }

        if self.history.last().map(String::as_str) != Some(trimmed) {
            self.history.push(trimmed.to_string());
            if self.history.len() > 1000 {
                self.history.drain(0..self.history.len() - 1000);
            }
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

        self.last_exit_code = exit_code;
        let duration_ms = start.elapsed().as_millis() as u64;
        let cwd_changed = self.cwd != old_cwd;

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
        }
    }

    /// Executes a script string (e.g. from `bash script.sh` or `./script.sh`) with positional arguments.
    pub fn execute_script(
        &mut self,
        script: &str,
        args: Vec<String>,
        depth: usize,
    ) -> (String, String, i32) {
        let prev_args = std::mem::replace(&mut self.positional_args, args);
        let (out, err, code, _) = match tokenize(script) {
            Ok(toks) if !toks.is_empty() => match parse(toks) {
                Ok(ast) => eval_list(self, &ast, "", depth + 1),
                Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
            },
            Ok(_) => (String::new(), String::new(), 0, false),
            Err(e) => (String::new(), format!("bash: {}\n", e), 2, false),
        };
        self.positional_args = prev_args;
        (out, err, code)
    }

    /// Resets the virtual filesystem and runtime state back to a clean distro snapshot.
    pub fn reset_environment(&mut self) {
        let profile = self.profile.clone();
        let vfs = build_initial_vfs(&profile);
        let packages = PackageDatabase::for_distro(profile.id);
        *self = Self::with_state(profile, vfs, packages);
    }
}
