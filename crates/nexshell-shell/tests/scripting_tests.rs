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

#[test]
fn bash_functions_local_return_and_arithmetic() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let script = r#"
NAME=global
greet() {
    local NAME=$1
    echo "Hello $NAME ($#)"
}
function add {
    local sum=$(($1 + $2))
    echo "$sum"
    return 7
}
greet Alice
echo "after=$NAME"
add 19 23
echo "rc=$?"
"#;
    let res = s.execute_script_traced(script, vec![], false);
    assert_eq!(res.exit_code, 0);
    assert_eq!(res.stdout, "Hello Alice (1)\nafter=global\n42\nrc=7\n");

    // Pipe/redirect on function call
    let piped = s.execute("shout() { echo hello world; }; shout | tr a-z A-Z");
    assert_eq!(piped.stdout, "HELLO WORLD\n");

    // Early return skips remaining lines inside function
    let early = s.execute("check() { echo first; return 42; echo never; }; check");
    assert_eq!(early.stdout, "first\n");
    assert_eq!(early.exit_code, 42);

    // Arithmetic inside while loop
    let loop_arith = s.execute(
        "I=1; SUM=0; while [ $I -le 5 ]; do SUM=$((SUM + I)); I=$((I + 1)); done; echo $SUM",
    );
    assert_eq!(loop_arith.stdout, "15\n");

    // Division by zero safety
    assert_eq!(s.execute("echo $((10 / 0))").stdout, "0\n");
    assert_eq!(s.execute("echo $((10 % 0))").stdout, "0\n");

    // Nested parenthesized arithmetic and unary negation
    assert_eq!(s.execute("echo $((-(2 + 3) * 4))").stdout, "-20\n");

    // Function recursion guard
    let rec = s.execute("boom() { boom; }; boom");
    assert_eq!(rec.exit_code, 1);
    assert!(rec.stderr.contains("recursion limit"));
}

#[test]
fn traced_script_execution_records_steps_and_variables() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    let script = r#"
TARGET=$1
COUNT=0
while [ $COUNT -lt 2 ]; do
    COUNT=$((COUNT + 1))
    echo "iter $COUNT -> $TARGET"
done
"#;
    let res = s.execute_script_traced(script, vec!["nex".into()], true);
    assert_eq!(res.exit_code, 0);
    assert_eq!(res.stdout, "iter 1 -> nex\niter 2 -> nex\n");
    assert!(!res.trace.is_empty());
    assert!(res
        .trace
        .iter()
        .any(|t| t.kind == "assignment" && t.summary.contains("TARGET=nex")));
    assert!(res.trace.iter().any(|t| t.kind == "while"));
    assert_eq!(
        res.final_variables.get("COUNT").map(String::as_str),
        Some("2")
    );
    assert_eq!(
        res.final_variables.get("TARGET").map(String::as_str),
        Some("nex")
    );
    assert_eq!(
        res.final_variables.get("1").map(String::as_str),
        Some("nex")
    );
}
