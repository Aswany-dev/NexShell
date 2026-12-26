use nexshell_distro::{all_profiles, build_initial_vfs, get_profile, DistroId, PackageDatabase};
use nexshell_vfs::UserContext;

#[test]
fn all_five_profiles_bootstrap_complete_vfs() {
    let profiles = all_profiles();
    assert_eq!(profiles.len(), 5);
    let root = UserContext::root();

    for profile in profiles {
        let vfs = build_initial_vfs(&profile);
        let os_rel = vfs.read_to_string("/", "/etc/os-release", &root).unwrap();
        assert!(
            os_rel.contains(&format!("ID={}", profile.id.as_str())),
            "bad ID in {}",
            os_rel
        );
        assert!(os_rel.contains("PRETTY_NAME="));
        assert!(vfs.exists("/", "/var/log/auth.log"));
        assert!(vfs.exists("/", "/var/log/nginx/access.log"));
        assert!(vfs.exists("/", "/dev/null"));
        assert!(vfs.exists("/", "/proc/cpuinfo"));
        assert!(vfs.exists("/", "/sys/class/net/eth0/operstate"));
        let home = profile.home_dir(&profile.default_user);
        assert!(vfs.exists("/", &format!("{}/README.txt", home)));
        assert!(vfs.exists("/", &format!("{}/.hidden_note", home)));
        let prompt = profile.render_prompt(&profile.default_user, &home);
        assert!(prompt.contains(&profile.hostname));
        assert!(profile
            .simulation_notice
            .to_lowercase()
            .contains("simulated"));
    }
}

#[test]
fn distinct_package_managers_and_catalogs() {
    assert_eq!(get_profile(DistroId::Ubuntu).package_manager, "apt");
    assert_eq!(get_profile(DistroId::Kali).package_manager, "apt");
    assert_eq!(get_profile(DistroId::Debian).package_manager, "apt");
    assert_eq!(get_profile(DistroId::Arch).package_manager, "pacman");
    assert_eq!(get_profile(DistroId::Fedora).package_manager, "dnf");

    let mut arch_db = PackageDatabase::for_distro(DistroId::Arch);
    assert!(arch_db.available.contains_key("yay"));
    assert!(arch_db.install("htop").is_ok());
    assert!(arch_db.is_installed("htop"));
    assert!(arch_db.remove("htop").is_ok());
    assert!(!arch_db.is_installed("htop"));

    let kali_prompt = get_profile(DistroId::Kali).render_prompt("kali", "/home/kali");
    assert!(
        kali_prompt.contains('\n'),
        "Kali should render a two-line prompt"
    );
}

#[test]
fn distro_profiles_populate_p3_metadata_and_vfs_layout() {
    for profile in all_profiles() {
        assert!(
            !profile.repositories.is_empty(),
            "{} missing repositories",
            profile.id.as_str()
        );
        assert!(
            !profile.config_files.is_empty(),
            "{} missing config_files",
            profile.id.as_str()
        );
        assert!(
            !profile.default_directories.is_empty(),
            "{} missing default_directories",
            profile.id.as_str()
        );
        assert!(
            !profile.available_tools.is_empty(),
            "{} missing available_tools",
            profile.id.as_str()
        );
        assert!(
            !profile.recommended_scenario_ids.is_empty(),
            "{} missing recommended_scenario_ids",
            profile.id.as_str()
        );

        let vfs = build_initial_vfs(&profile);
        for dir in &profile.default_directories {
            assert!(
                vfs.is_dir("/", dir),
                "{} missing bootstrapped default dir '{}'",
                profile.id.as_str(),
                dir
            );
        }
        for cfg in &profile.config_files {
            assert!(
                vfs.exists("/", cfg),
                "{} missing bootstrapped config file '{}'",
                profile.id.as_str(),
                cfg
            );
        }
    }
}
