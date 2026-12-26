use std::env;
use std::fs;
use std::path::Path;

use nexshell_distro::{get_profile, DistroId};
use nexshell_shell::ShellSession;

fn assert_golden(name: &str, actual: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let path = dir.join(format!("{}.golden", name));
    if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::create_dir_all(&dir).expect("create golden dir");
        fs::write(&path, actual).expect("write golden file");
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden snapshot {} ({}); run with UPDATE_GOLDEN=1",
            path.display(),
            e
        )
    });
    assert_eq!(actual, expected, "golden mismatch for '{}'", name);
}

#[test]
fn golden_terminal_outputs() {
    let mut s = ShellSession::new(DistroId::Ubuntu);
    s.execute("mkdir -p gdir/sub && printf 'alpha\\nbeta\\ngamma\\n' > gdir/sample.txt");
    s.execute("printf 'alpha\\nBETA\\ngamma\\n' > gdir/sample2.txt");

    assert_golden("ls_gdir", &s.execute("ls gdir").stdout);
    assert_golden("tree_gdir", &s.execute("tree gdir").stdout);
    assert_golden("cat_n", &s.execute("cat -n gdir/sample.txt").stdout);
    assert_golden("wc", &s.execute("wc gdir/sample.txt").stdout);
    assert_golden("cut", &s.execute("echo 'a:b:c:d' | cut -d: -f2,4").stdout);
    assert_golden("tr", &s.execute("echo 'hello world' | tr a-z A-Z").stdout);
    assert_golden(
        "diff_u",
        &s.execute("diff -u gdir/sample.txt gdir/sample2.txt").stdout,
    );
    assert_golden(
        "awk",
        &s.execute(
            "printf 'web 10\\ndb 20\\n' | awk '{sum+=$2; print NR, $1} END {print \"total\", sum}'",
        )
        .stdout,
    );
    assert_golden(
        "sed",
        &s.execute("sed 's/alpha/OMEGA/g' gdir/sample.txt").stdout,
    );
    assert_golden("seq", &s.execute("seq 2 2 10").stdout);
    assert_golden("expr", &s.execute("expr 7 * 6").stdout);
    assert_golden("id", &s.execute("id").stdout);
    assert_golden("groups", &s.execute("groups").stdout);
    assert_golden("lsblk", &s.execute("lsblk").stdout);
    assert_golden("free_h", &s.execute("free -h").stdout);
    assert_golden("ip_addr", &s.execute("ip addr").stdout);
    assert_golden("nmap_lab", &s.execute("nmap 10.10.0.5").stdout);
    assert_golden("uname_a", &s.execute("uname -a").stdout);
    assert_golden("man_chmod", &s.execute("man chmod").stdout);
}

#[test]
fn golden_distro_prompts() {
    let mut combined = String::new();
    for id in [
        DistroId::Ubuntu,
        DistroId::Kali,
        DistroId::Arch,
        DistroId::Debian,
        DistroId::Fedora,
    ] {
        let p = get_profile(id);
        let home = p.home_dir(&p.default_user);
        combined.push_str(&format!(
            "=== {} ===\n{}\n",
            id.as_str(),
            p.render_prompt(&p.default_user, &home)
        ));
    }
    assert_golden("distro_prompts", &combined);
}
