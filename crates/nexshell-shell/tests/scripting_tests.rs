use nexshell_distro::DistroId;
use nexshell_shell::eval::MAX_OUTPUT_BYTES;
use nexshell_shell::ShellSession;

#[test]
fn executable_script_positional_args_and_shell_aliases() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("echo '#!/bin/bash\necho count=$# first=$1 all=$@' > args.sh");
    assert_eq!(s.execute("./args.sh one two").exit_code, 126);
    assert_eq!(s.execute("chmod +x args.sh").exit_code, 0);
    assert_eq!(
        s.execute("./args.sh one two").stdout,
        "count=2 first=one all=one two\n"
    );
    assert_eq!(
        s.execute("bash args.sh alpha").stdout,
        "count=1 first=alpha all=alpha\n"
    );
    assert_eq!(
        s.execute("sh args.sh beta").stdout,
        "count=1 first=beta all=beta\n"
    );
    assert_eq!(s.execute("zsh -c 'echo sub'").stdout, "sub\n");
}

#[test]
fn source_modifies_caller_environment() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("echo 'export SOURCED_VAL=42' > env.sh");
    assert_eq!(s.execute("source env.sh").exit_code, 0);
    assert_eq!(s.execute("echo $SOURCED_VAL").stdout, "42\n");
    s.execute("echo 'export DOT_VAL=99' > dot.sh");
    assert_eq!(s.execute(". dot.sh").exit_code, 0);
    assert_eq!(s.execute("echo $DOT_VAL").stdout, "99\n");
}

#[test]
fn if_elif_else_for_and_while_loops() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let cond = "export N=2; if [ $N -eq 1 ]; then echo one; elif [ $N -eq 2 ]; then echo two; else echo other; fi";
    assert_eq!(s.execute(cond).stdout, "two\n");

    let loop_sum = "export I=1; while [ $I -le 3 ]; do echo $I; export I=$(expr $I + 1); done";
    assert_eq!(s.execute(loop_sum).stdout, "1\n2\n3\n");
}

#[test]
fn loop_iteration_guard_and_recursion_depth_guard() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let inf = s.execute("while true; do true; done");
    assert_eq!(inf.exit_code, 1);
    assert!(inf.stderr.contains("safety guard"));

    s.execute("echo './rec.sh' > rec.sh && chmod +x rec.sh");
    let rec = s.execute("./rec.sh");
    assert_eq!(rec.exit_code, 1);
    assert!(rec.stderr.contains("recursion limit"));
}

#[test]
fn output_size_cap_prevents_unbounded_growth() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let chunk = "A".repeat(1024);
    let cmd = format!("export LINE='{}'; export K=0; while [ $K -lt 3000 ]; do echo $LINE; export K=$(expr $K + 1); done", chunk);
    let res = s.execute(&cmd);
    assert!(
        res.stdout.len() <= MAX_OUTPUT_BYTES + 128,
        "output exceeded cap: {}",
        res.stdout.len()
    );
    assert!(res.stdout.contains("output truncated"));
}
