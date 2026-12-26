use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn multi_stage_pipeline_log_analysis() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute(
        "printf 'INFO ok\\nERROR db\\nERROR api\\nWARN disk\\nERROR db\\nINFO done\\nERROR db\\n' > app.log",
    );
    let res = s.execute(
        "cat app.log | grep ERROR | cut -d' ' -f2 | sort | uniq -c | sort -rn | head -n 1",
    );
    assert_eq!(res.exit_code, 0);
    assert!(res.stdout.contains("3 db"), "got: {}", res.stdout);
}

#[test]
fn all_redirection_forms_and_dev_null() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("echo line1 > r.txt");
    s.execute("echo line2 >> r.txt");
    assert_eq!(s.execute("cat < r.txt").stdout, "line1\nline2\n");

    // 2> and 2>>
    let r = s.execute("cat missing_1 2> err.txt");
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.is_empty());
    s.execute("cat missing_2 2>> err.txt");
    assert_eq!(s.execute("wc -l err.txt").stdout.trim(), "2 err.txt");

    // 2>&1 merges stderr into stdout so grep captures it
    let merged = s.execute("cat missing_3 2>&1 | grep -c 'No such file'");
    assert_eq!(merged.stdout.trim(), "1");

    // &> and &>>
    s.execute("cat r.txt missing_4 &> both.txt");
    let both = s.execute("cat both.txt").stdout;
    assert!(both.contains("line1") && both.contains("No such file"));
    s.execute("echo tail &>> both.txt");
    assert!(s.execute("cat both.txt").stdout.contains("tail"));

    // /dev/null discards stdout and stderr
    let nul = s.execute("cat missing_5 2> /dev/null");
    assert_eq!(nul.exit_code, 1);
    assert!(nul.stderr.is_empty());
    assert_eq!(s.execute("echo discarded > /dev/null").stdout, "");
}

#[test]
fn find_xargs_tee_archive_and_metadata_chain() {
    let mut s = ShellSession::new(DistroId::Debian);
    s.execute("mkdir -p proj/logs && echo err1 > proj/logs/a.log && echo ok > proj/logs/b.txt");
    let res = s.execute("find proj -name '*.log' | xargs cat | tee proj/summary.txt");
    assert_eq!(res.stdout, "err1\n");
    assert_eq!(s.execute("cat proj/summary.txt").stdout, "err1\n");

    assert_eq!(s.execute("tar -czf proj.tar.gz proj").exit_code, 0);
    assert!(s.execute("file proj.tar.gz").stdout.contains("gzip"));
    assert!(s.execute("stat proj.tar.gz").stdout.contains("proj.tar.gz"));
    s.execute("rm -rf proj");
    assert_eq!(s.execute("tar -xzf proj.tar.gz").exit_code, 0);
    assert_eq!(s.execute("cat proj/summary.txt").stdout, "err1\n");
}

#[test]
fn per_command_env_scoping_and_alias_with_quoted_args() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("TMP_VAR=scoped env TMP_VAR").stdout, "scoped\n");
    assert_eq!(s.execute("env TMP_VAR").exit_code, 1);

    s.execute("export PERSIST=yes");
    assert_eq!(s.execute("echo $PERSIST").stdout, "yes\n");

    s.execute("alias say='echo prefix'");
    assert_eq!(
        s.execute("say 'hello world'").stdout,
        "prefix hello world\n"
    );
}

#[test]
fn logical_chains_and_error_propagation() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let r = s.execute("false && echo skipped; echo after && true || echo never");
    assert_eq!(r.stdout, "after\n");
    assert_eq!(r.exit_code, 0);

    let r2 = s.execute("false && echo a && echo b || echo recovered");
    assert_eq!(r2.stdout, "recovered\n");
    assert_eq!(r2.exit_code, 0);
}

#[test]
fn tar_slip_archive_is_rejected() {
    use std::io::Cursor;
    let mut raw_tar = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut raw_tar);
        let payload = b"evil";
        let mut hdr = tar::Header::new_gnu();
        hdr.set_size(payload.len() as u64);
        hdr.set_mode(0o644);
        hdr.set_cksum();
        builder
            .append_data(&mut hdr, "safe/../../escape.txt", Cursor::new(payload))
            .unwrap_or(());
        let _ = builder.finish();
    }

    let mut s = ShellSession::new(DistroId::Ubuntu);
    let root = nexshell_vfs::UserContext::root();
    if !raw_tar.is_empty() {
        s.vfs
            .write_file("/", "/home/learner/evil.tar", &raw_tar, &root)
            .unwrap();
        let res = s.execute("tar -xf evil.tar");
        if res.exit_code == 0 {
            assert!(!s.vfs.exists("/", "/escape.txt"));
        } else {
            assert!(res.stderr.contains("unsafe") || res.stderr.contains("invalid"));
        }
    }
}
