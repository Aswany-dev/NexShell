use nexshell_distro::DistroId;
use nexshell_shell::lexer::tokenize;
use nexshell_shell::parser::parse;
use nexshell_shell::ShellSession;

#[test]
fn rejects_malformed_quotes_substitutions_and_trailing_pipe() {
    assert!(tokenize("echo 'unclosed").is_err());
    assert!(tokenize("echo \"unclosed").is_err());
    assert!(tokenize("echo $(whoami").is_err());
    assert!(tokenize("echo ${UNCLOSED").is_err());

    let toks = tokenize("ls |").unwrap();
    assert!(parse(toks).is_err());
}

#[test]
fn handles_comments_continuations_escapes_and_adjacent_quotes() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("echo ok # trailing comment").stdout, "ok\n");
    assert_eq!(s.execute("echo \\\ncontinued").stdout, "continued\n");
    assert_eq!(s.execute("echo \"a\\\"b\\$HOME\"").stdout, "a\"b$HOME\n");
    assert_eq!(s.execute("echo 'foo'\"bar\"baz").stdout, "foobarbaz\n");
    assert_eq!(s.execute("echo \\*").stdout, "*\n");
}

#[test]
fn quoted_vs_unquoted_globs_and_non_matching_glob_passthrough() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("touch g1.log g2.log g3.txt");
    assert_eq!(s.execute("echo g?.log").stdout, "g1.log g2.log\n");
    assert_eq!(s.execute("echo 'g?.log'").stdout, "g?.log\n");
    assert_eq!(s.execute("echo \"*.log\"").stdout, "*.log\n");
    assert_eq!(s.execute("echo *.nomatch").stdout, "*.nomatch\n");
}

#[test]
fn nested_command_substitution_and_depth_guard() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("echo $(echo $(whoami))").stdout, "learner\n");

    let mut deep = "echo ok".to_string();
    for _ in 0..12 {
        deep = format!("echo $({})", deep);
    }
    let res = s.execute(&deep);
    assert_eq!(res.exit_code, 0);
}

#[test]
fn control_flow_missing_keywords_fail_cleanly() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("if true; then echo hi").exit_code, 2);
    assert_eq!(s.execute("if true; echo hi; fi").exit_code, 2);
    assert_eq!(s.execute("for x in 1 2; do echo $x").exit_code, 2);
    assert_eq!(s.execute("while true; do echo x").exit_code, 2);
}

#[test]
fn redirections_in_arbitrary_token_positions() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("> pos.txt echo placed").exit_code, 0);
    assert_eq!(s.execute("cat pos.txt").stdout, "placed\n");
    assert_eq!(s.execute("echo -n mid >> pos.txt").exit_code, 0);
    assert_eq!(s.execute("cat pos.txt").stdout, "placed\nmid");
}
