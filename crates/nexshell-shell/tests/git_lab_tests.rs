use nexshell_distro::DistroId;
use nexshell_shell::git_sim::GitCommit;
use nexshell_shell::ShellSession;

#[test]
fn git_init_branch_merge_conflict_rebase_remote_push_pull_and_clone() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    assert_eq!(s.execute("mkdir -p ~/proj && cd ~/proj").exit_code, 0);
    assert_eq!(s.execute("git init").exit_code, 0);
    assert_eq!(s.execute("git config user.name \"Ada\"").exit_code, 0);
    assert_eq!(s.execute("echo line1 > app.txt").exit_code, 0);
    assert_eq!(s.execute("git add .").exit_code, 0);
    let c1 = s.execute("git commit -m \"init\"");
    assert_eq!(c1.exit_code, 0, "stderr={}", c1.stderr);

    // Branch + fast-forward merge
    assert_eq!(s.execute("git switch -c feat").exit_code, 0);
    assert_eq!(s.execute("echo feat > feat.txt").exit_code, 0);
    assert_eq!(s.execute("git add feat.txt").exit_code, 0);
    assert_eq!(s.execute("git commit -m \"add feat\"").exit_code, 0);
    assert_eq!(s.execute("git switch main").exit_code, 0);
    let ff = s.execute("git merge feat");
    assert_eq!(ff.exit_code, 0, "stderr={}", ff.stderr);
    assert!(s.execute("cat feat.txt").stdout.contains("feat"));

    // 3-way merge conflict + resolution
    assert_eq!(s.execute("git switch -c side").exit_code, 0);
    assert_eq!(s.execute("echo from-side > app.txt").exit_code, 0);
    assert_eq!(
        s.execute("git add app.txt && git commit -m \"side edit\"")
            .exit_code,
        0
    );
    assert_eq!(s.execute("git switch main").exit_code, 0);
    assert_eq!(s.execute("echo from-main > app.txt").exit_code, 0);
    assert_eq!(
        s.execute("git add app.txt && git commit -m \"main edit\"")
            .exit_code,
        0
    );
    let conflict = s.execute("git merge side");
    assert_ne!(conflict.exit_code, 0);
    let body = s.execute("cat app.txt").stdout;
    assert!(body.contains("<<<<<<< HEAD") && body.contains(">>>>>>> side"));
    assert_eq!(
        s.execute("echo resolved > app.txt && git add app.txt && git commit -m \"resolve\"")
            .exit_code,
        0
    );

    // Rebase linear replay
    assert_eq!(s.execute("git switch -c reb").exit_code, 0);
    assert_eq!(
        s.execute("echo reb > reb.txt && git add reb.txt && git commit -m \"reb work\"")
            .exit_code,
        0
    );
    assert_eq!(s.execute("git switch main").exit_code, 0);
    assert_eq!(
        s.execute("echo m2 > m2.txt && git add m2.txt && git commit -m \"main ahead\"")
            .exit_code,
        0
    );
    assert_eq!(s.execute("git switch reb").exit_code, 0);
    let reb = s.execute("git rebase main");
    assert_eq!(reb.exit_code, 0, "stderr={}", reb.stderr);
    assert!(s.execute("git log --oneline").stdout.contains("main ahead"));

    // Remote push, non-ff rejection, pull, and clone
    let url = "sim://origin/demo.git";
    assert_eq!(s.execute("git switch main").exit_code, 0);
    assert_eq!(
        s.execute(&format!("git remote add origin {}", url))
            .exit_code,
        0
    );
    let push_ok = s.execute("git push origin main");
    assert_eq!(push_ok.exit_code, 0, "stderr={}", push_ok.stderr);

    // Advance remote independently to trigger non-ff rejection
    if let Some(rem) = s.git.remotes.get_mut(url) {
        let parent = rem.branches["main"].clone();
        let mut files = rem.commits[&parent].files.clone();
        files.insert("remote.txt".into(), "upstream\n".into());
        rem.commits.insert(
            "rem9999".into(),
            GitCommit {
                id: "rem9999".into(),
                parents: vec![parent],
                message: "upstream commit".into(),
                author: "Bot <bot@nexshell.local>".into(),
                files,
                timestamp: 1_735_500_000,
            },
        );
        rem.branches.insert("main".into(), "rem9999".into());
    }
    assert_eq!(
        s.execute("echo loc > loc.txt && git add loc.txt && git commit -m \"local\"")
            .exit_code,
        0
    );
    let rej = s.execute("git push origin main");
    assert_ne!(rej.exit_code, 0);
    assert!(rej.stderr.contains("non-fast-forward"));

    let pull = s.execute("git pull origin main");
    assert_eq!(pull.exit_code, 0, "stderr={}", pull.stderr);
    assert!(s.execute("cat remote.txt").stdout.contains("upstream"));

    assert_eq!(
        s.execute(&format!("cd ~ && git clone {} cloned", url))
            .exit_code,
        0
    );
    assert!(s.git.repos.values().any(|r| r.root.ends_with("/cloned")));
}
