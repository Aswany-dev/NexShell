use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

fn make_session() -> ShellSession {
    ShellSession::new(DistroId::Ubuntu)
}

#[test]
fn pipeline_trace_captures_real_stages_streams_and_read_events() {
    let mut session = make_session();
    session.execute("printf 'zebra\\nhello world\\nalpha\\nhello again\\n' > notes.txt");

    let (res, trace) = session.execute_with_trace("cat notes.txt | grep hello | sort", true);
    assert_eq!(res.exit_code, 0);
    assert!(
        res.stdout.contains("again") && res.stdout.contains("world"),
        "unexpected stdout: {:?}",
        res.stdout
    );
    assert!(res.stdout.find("again") < res.stdout.find("world"));

    let trace = trace.expect("expected execution trace");
    assert_eq!(trace.total_exit_code, 0);
    assert_eq!(trace.pipelines.len(), 1);
    let p = &trace.pipelines[0];
    assert!(!p.skipped);
    assert_eq!(p.stages.len(), 3);

    // Stage 0: cat notes.txt
    assert_eq!(p.stages[0].command, "cat");
    assert!(
        p.stages[0]
            .file_events
            .iter()
            .any(|ev| ev.kind == "read" && ev.path.ends_with("/notes.txt")),
        "expected read file event for notes.txt, got {:?}",
        p.stages[0].file_events
    );
    assert_eq!(p.stages[0].stdout_lines, 4);

    // Stage 1: grep hello
    assert_eq!(p.stages[1].command, "grep");
    assert_eq!(p.stages[1].stdin_bytes, p.stages[0].stdout_bytes);
    assert_eq!(p.stages[1].stdout_lines, 2);
    assert!(p.stages[1].stdout_preview.contains("hello world"));

    // Stage 2: sort
    assert_eq!(p.stages[2].command, "sort");
    assert_eq!(p.stages[2].stdin_bytes, p.stages[1].stdout_bytes);
    assert_eq!(p.stages[2].stdout_preview, "hello again\nhello world");
}

#[test]
fn redirect_trace_preserves_pre_redirect_stdout_and_records_vfs_mutation() {
    let mut session = make_session();
    let (res, trace) = session.execute_with_trace("echo secret > out.txt", true);
    assert_eq!(res.exit_code, 0);
    assert!(res.stdout.is_empty());

    let stage = &trace.expect("expected trace").pipelines[0].stages[0];
    assert_eq!(stage.stdout_preview, "secret");
    assert_eq!(stage.stdout_bytes, 7);
    assert_eq!(stage.redirections.len(), 1);
    assert_eq!(stage.redirections[0].kind, ">");
    assert!(stage.redirections[0].target.ends_with("/out.txt"));
    assert_eq!(stage.redirections[0].bytes, 7);
    assert!(stage.redirections[0].error.is_none());
    assert!(
        stage
            .file_events
            .iter()
            .any(|ev| (ev.kind == "create" || ev.kind == "write") && ev.path.ends_with("/out.txt")),
        "expected create/write VFS event, got {:?}",
        stage.file_events
    );

    // Verify 2>&1 redirection is captured explicitly
    let (_res2, trace2) = session.execute_with_trace("cat /no-such-file 2>&1", true);
    let stage2 = &trace2.expect("expected trace").pipelines[0].stages[0];
    assert!(stage2.redirections.iter().any(|r| r.kind == "2>&1"));
    assert!(stage2.stderr_bytes > 0);
}

#[test]
fn short_circuit_operators_record_skipped_pipelines() {
    let mut session = make_session();

    let (res_and, trace_and) = session.execute_with_trace("false && echo skipped", true);
    assert_ne!(res_and.exit_code, 0);
    assert!(res_and.stdout.is_empty());
    let t_and = trace_and.expect("expected trace");
    assert_eq!(t_and.pipelines.len(), 2);
    assert!(!t_and.pipelines[0].skipped);
    assert!(t_and.pipelines[1].skipped);
    assert!(t_and.pipelines[1]
        .skip_reason
        .as_deref()
        .is_some_and(|s| s.contains("&&")));

    let (res_or, trace_or) = session.execute_with_trace("true || echo skipped", true);
    assert_eq!(res_or.exit_code, 0);
    assert!(res_or.stdout.is_empty());
    let t_or = trace_or.expect("expected trace");
    assert_eq!(t_or.pipelines.len(), 2);
    assert!(!t_or.pipelines[0].skipped);
    assert!(t_or.pipelines[1].skipped);
    assert!(t_or.pipelines[1]
        .skip_reason
        .as_deref()
        .is_some_and(|s| s.contains("||")));
}

#[test]
fn process_commands_capture_process_events_and_snapshot() {
    let mut session = make_session();
    let (res_bg, trace_bg) = session.execute_with_trace("sleep 5 &", true);
    assert_eq!(res_bg.exit_code, 0);
    let t_bg = trace_bg.expect("expected trace");
    assert!(t_bg.pipelines[0].stages[0]
        .process_events
        .iter()
        .any(|pe| pe.action == "spawn"));
    assert!(!t_bg.process_snapshot.is_empty());

    let (_res_ps, trace_ps) = session.execute_with_trace("ps", true);
    let t_ps = trace_ps.expect("expected trace");
    assert!(!t_ps.process_snapshot.is_empty());
}

#[test]
fn execute_with_trace_disabled_returns_none_and_stops_vfs_recording() {
    let mut session = make_session();
    let (res, trace) = session.execute_with_trace("echo hi > quiet.txt", false);
    assert_eq!(res.exit_code, 0);
    assert!(trace.is_none());
    assert!(session.vfs.take_access_log().is_empty());
}
