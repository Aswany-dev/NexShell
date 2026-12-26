use nexshell_distro::{get_profile, DistroId};
use nexshell_shell::ShellSession;

#[test]
fn all_five_distros_os_release_home_and_prompts() {
    let cases = [
        (DistroId::Ubuntu, "ubuntu", "/home/learner", "apt"),
        (DistroId::Kali, "kali", "/home/kali", "apt"),
        (DistroId::Arch, "arch", "/home/archuser", "pacman"),
        (DistroId::Debian, "debian", "/home/debian", "apt"),
        (DistroId::Fedora, "fedora", "/home/fedora", "dnf"),
    ];

    for (id, expected_id, expected_home, expected_mgr) in cases {
        let profile = get_profile(id);
        assert_eq!(profile.package_manager, expected_mgr);
        let mut s = ShellSession::new(id);
        assert_eq!(s.cwd, expected_home);
        assert!(s.prompt().contains(&profile.hostname));
        let os = s.execute("cat /etc/os-release");
        assert_eq!(os.exit_code, 0);
        assert!(os.stdout.contains(&format!("ID={}", expected_id)));
    }
}

#[test]
fn native_package_lifecycle_and_strict_cross_distro_rejection() {
    // Ubuntu / Kali / Debian accept apt/apt-get/dpkg and reject pacman/yay/dnf
    for id in [DistroId::Ubuntu, DistroId::Kali, DistroId::Debian] {
        let mut s = ShellSession::new(id);
        assert_eq!(s.execute("pacman -S jq").exit_code, 127);
        assert_eq!(s.execute("yay -S paru").exit_code, 127);
        assert_eq!(s.execute("dnf install jq").exit_code, 127);
        assert_eq!(s.execute("sudo apt update").exit_code, 0);
        assert!(s.execute("apt search jq").stdout.contains("jq"));
        assert_eq!(s.execute("sudo apt install -y jq").exit_code, 0);
        assert!(s
            .execute("dpkg -s jq")
            .stdout
            .contains("install ok installed"));
        assert_eq!(s.execute("sudo apt remove jq").exit_code, 0);
        assert_eq!(s.execute("dpkg -s jq").exit_code, 1);
    }

    // Arch accepts pacman/yay and rejects apt/apt-get/dpkg/dnf
    let mut arch = ShellSession::new(DistroId::Arch);
    assert_eq!(arch.execute("apt update").exit_code, 127);
    assert_eq!(arch.execute("apt-get update").exit_code, 127);
    assert_eq!(arch.execute("dpkg -l").exit_code, 127);
    assert_eq!(arch.execute("dnf check-update").exit_code, 127);
    assert_eq!(arch.execute("pacman -Sy").exit_code, 0);
    assert!(arch.execute("pacman -Ss htop").stdout.contains("htop"));
    assert_eq!(arch.execute("pacman -S htop").exit_code, 0);
    assert!(arch.execute("pacman -Q").stdout.contains("htop"));
    assert_eq!(arch.execute("pacman -R htop").exit_code, 0);
    assert_eq!(arch.execute("pacman -S paru").exit_code, 1);
    assert!(!arch.packages.is_installed("paru"));
    assert_eq!(arch.execute("yay -S paru").exit_code, 0);
    assert!(arch.packages.is_installed("paru"));

    // Fedora accepts dnf and rejects apt/pacman/yay
    let mut fedora = ShellSession::new(DistroId::Fedora);
    assert_eq!(fedora.execute("apt update").exit_code, 127);
    assert_eq!(fedora.execute("pacman -Q").exit_code, 127);
    assert_eq!(fedora.execute("yay -Q").exit_code, 127);
    assert_eq!(fedora.execute("dnf check-update").exit_code, 0);
    assert!(fedora.execute("dnf search btop").stdout.contains("btop"));
    assert_eq!(fedora.execute("dnf install -y btop").exit_code, 0);
    assert!(fedora.execute("dnf list installed").stdout.contains("btop"));
    assert_eq!(fedora.execute("dnf remove btop").exit_code, 0);
}
