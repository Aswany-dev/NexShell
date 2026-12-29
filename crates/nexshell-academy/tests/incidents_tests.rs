use nexshell_academy::{
    apply_setup, incident_cards, incident_catalog, verify_checks_with_history, UserProgress,
};
use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn all_seven_incidents_fail_before_fix_and_solve_across_all_five_distros() {
    let incidents = incident_catalog();
    assert_eq!(incidents.len(), 7);

    let distros = [
        DistroId::Ubuntu,
        DistroId::Kali,
        DistroId::Arch,
        DistroId::Debian,
        DistroId::Fedora,
    ];

    for distro in distros {
        for inc in incidents {
            let mut session = ShellSession::new(distro);
            apply_setup(&mut session, &inc.setup_vfs);

            // Must NOT already be solved before fix
            let initial_exec = session.execute("true");
            let initial_rep = verify_checks_with_history(&session, &initial_exec, &[], &inc.checks);
            assert!(
                !initial_rep.passed,
                "incident '{}' unexpectedly passed before fix on {:?}",
                inc.id, distro
            );

            let commands: Vec<String> = if inc.id == "inc-pkg-dependency" {
                match distro {
                    DistroId::Arch => vec![
                        "cat /etc/os-release".to_string(),
                        "sudo pacman -S jq".to_string(),
                        "/opt/release/parse.sh".to_string(),
                    ],
                    DistroId::Fedora => vec![
                        "cat /etc/os-release".to_string(),
                        "sudo dnf install -y jq".to_string(),
                        "/opt/release/parse.sh".to_string(),
                    ],
                    _ => inc.solution_commands.clone(),
                }
            } else {
                inc.solution_commands.clone()
            };

            let mut lab_cmds = Vec::new();
            let mut last_exec = initial_exec;
            for cmd in &commands {
                last_exec = session.execute(cmd);
                lab_cmds.extend(last_exec.parsed_commands.clone());
            }

            let rep = verify_checks_with_history(&session, &last_exec, &lab_cmds, &inc.checks);
            assert!(
                rep.passed,
                "incident '{}' failed on {:?}: checks={:?}, last_stdout={:?}, last_stderr={:?}",
                inc.id, distro, rep.checks, last_exec.stdout, last_exec.stderr
            );

            assert!(!inc.what_went_wrong.trim().is_empty());
            assert!(!inc.how_diagnosed.trim().is_empty());
            assert!(!inc.what_fixed_it.trim().is_empty());
            assert!(!inc.how_to_prevent.trim().is_empty());
            assert!(!inc.alert_summary.trim().is_empty());
            assert!(inc.severity == "SEV-1" || inc.severity == "SEV-2");
        }
    }
}

#[test]
fn incident_cards_hide_solutions_and_record_idempotently() {
    let mut prog = UserProgress::default();
    let cards_before = incident_cards(&prog);
    assert_eq!(cards_before.len(), 7);
    assert!(cards_before.iter().all(|c| !c.solved));

    let (xp1, ach) = prog.record_incident_complete("inc-disk-full", 240);
    assert_eq!(xp1, 240);
    assert!(prog.xp >= 240, "expected >= 240 XP, got {}", prog.xp);
    let xp_after_first = prog.xp;
    assert!(!ach.is_empty());
    assert!(prog.completed_incidents.contains("inc-disk-full"));

    let (xp_dup, _) = prog.record_incident_complete("inc-disk-full", 240);
    assert_eq!(xp_dup, 0);
    assert_eq!(prog.xp, xp_after_first);

    let cards_after = incident_cards(&prog);
    assert!(
        cards_after
            .iter()
            .find(|c| c.id == "inc-disk-full")
            .unwrap()
            .solved
    );
}
