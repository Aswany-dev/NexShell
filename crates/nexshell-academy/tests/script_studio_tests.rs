use nexshell_academy::{apply_setup, script_studio_catalog, verify_checks};
use nexshell_distro::DistroId;
use nexshell_shell::{ExecResult, ShellSession};

#[test]
fn all_script_studio_starters_fail_and_solutions_pass() {
    let catalog = script_studio_catalog();
    assert_eq!(catalog.len(), 6);

    for ex in catalog {
        // Starter must fail
        let mut s_start = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut s_start, &ex.setup_vfs);
        let run_start =
            s_start.execute_script_traced(&ex.starter_code, ex.sample_args.clone(), false);
        let exec_start = ExecResult {
            stdout: run_start.stdout,
            stderr: run_start.stderr,
            exit_code: run_start.exit_code,
            cwd: s_start.cwd.clone(),
            prompt: String::new(),
            cleared: false,
            duration_ms: run_start.duration_ms,
            parsed_commands: Vec::new(),
            cwd_changed: false,
            user: s_start.user.username.clone(),
        };
        let rep_start = verify_checks(&s_start, &exec_start, &ex.checks);
        assert!(
            !rep_start.passed,
            "Starter code for '{}' unexpectedly passed!",
            ex.id
        );

        // Solution must pass
        let mut s_sol = ShellSession::new(DistroId::Ubuntu);
        apply_setup(&mut s_sol, &ex.setup_vfs);
        let run_sol = s_sol.execute_script_traced(&ex.solution_code, ex.sample_args.clone(), false);
        let exec_sol = ExecResult {
            stdout: run_sol.stdout,
            stderr: run_sol.stderr,
            exit_code: run_sol.exit_code,
            cwd: s_sol.cwd.clone(),
            prompt: String::new(),
            cleared: false,
            duration_ms: run_sol.duration_ms,
            parsed_commands: Vec::new(),
            cwd_changed: false,
            user: s_sol.user.username.clone(),
        };
        let rep_sol = verify_checks(&s_sol, &exec_sol, &ex.checks);
        assert!(
            rep_sol.passed,
            "Solution code for '{}' failed: {:?} (stdout={:?}, stderr={:?}, exit={})",
            ex.id, rep_sol.checks, exec_sol.stdout, exec_sol.stderr, exec_sol.exit_code
        );
    }
}
