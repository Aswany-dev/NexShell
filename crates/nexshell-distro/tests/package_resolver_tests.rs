use nexshell_distro::{DistroId, PackageDatabase, PackageSpec};

#[test]
fn all_five_distros_satisfy_base_installed_dependency_closure() {
    for distro in [
        DistroId::Ubuntu,
        DistroId::Kali,
        DistroId::Arch,
        DistroId::Debian,
        DistroId::Fedora,
    ] {
        let db = PackageDatabase::for_distro(distro);
        for pkg_name in db.installed.keys() {
            let spec = db.available.get(pkg_name).unwrap_or_else(|| {
                panic!(
                    "{}: installed '{}' missing from catalog",
                    distro.as_str(),
                    pkg_name
                )
            });
            for dep in &spec.dependencies {
                assert!(
                    db.is_installed(dep),
                    "{}: installed '{}' requires '{}' which is not base-installed",
                    distro.as_str(),
                    pkg_name,
                    dep
                );
            }
        }
    }
}

#[test]
fn resolve_and_install_transitive_dependencies_in_post_order() {
    let mut db = PackageDatabase::for_distro(DistroId::Ubuntu);

    let pg_plan = db.resolve_install_plan("postgresql").unwrap();
    assert!(pg_plan.missing_deps.is_empty());
    assert!(pg_plan.already_installed.contains(&"openssl".to_string()));
    assert_eq!(pg_plan.to_install, vec!["libpq", "postgresql"]);
    assert!(pg_plan.total_download_kb > 0);

    // Docker pulls containerd (iptables already base-installed on Ubuntu)
    let docker_plan = db.install_with_deps("docker").unwrap();
    assert_eq!(docker_plan.to_install, vec!["containerd", "docker"]);
    assert!(db.is_installed("containerd"));
    assert!(db.is_installed("docker"));

    // Removing containerd while docker is installed must fail
    let blocked = db.remove_safe("containerd", false).unwrap_err();
    assert!(
        blocked.contains("docker"),
        "expected reverse dependent error mentioning docker, got: {}",
        blocked
    );
    assert!(db.is_installed("containerd"));

    // Removing docker first allows removing containerd
    assert!(db.remove_safe("docker", false).is_ok());
    assert!(db.remove_safe("containerd", false).is_ok());
    assert!(!db.is_installed("containerd"));
}

#[test]
fn essential_packages_refuse_removal_without_force() {
    let mut db = PackageDatabase::for_distro(DistroId::Ubuntu);
    let err_core = db.remove_safe("coreutils", false).unwrap_err();
    assert!(err_core.to_lowercase().contains("essential"));
    let err_bash = db.remove_safe("bash", false).unwrap_err();
    assert!(err_bash.to_lowercase().contains("essential"));
    assert!(db.is_installed("coreutils"));
    assert!(db.is_installed("bash"));
}

#[test]
fn upgrade_single_and_all_packages_clears_available_update() {
    let mut db = PackageDatabase::for_distro(DistroId::Ubuntu);
    let initial = db.list_upgradable();
    assert!(initial.len() >= 3);
    assert!(initial.iter().any(|u| u.name == "curl"));
    assert!(initial.iter().any(|u| u.name == "nginx"));
    assert!(initial.iter().any(|u| u.name == "openssl"));

    let single = db.upgrade_packages(Some("curl"));
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].name, "curl");
    assert_eq!(db.installed["curl"], single[0].candidate_version);
    assert!(!db.list_upgradable().iter().any(|u| u.name == "curl"));

    let rest = db.upgrade_packages(None);
    assert!(rest.len() >= 2);
    assert!(db.list_upgradable().is_empty());
}

#[test]
fn sync_catalog_metadata_migrates_legacy_database_without_dropping_user_packages() {
    let legacy_json = serde_json::json!({
        "distro": "ubuntu",
        "installed": {
            "coreutils": "9.5-1",
            "curl": "8.7.1-2",
            "jq": "1.7.1-1"
        },
        "available": {
            "coreutils": {
                "name": "coreutils",
                "version": "9.5-1",
                "size_kb": 2840,
                "description": "GNU core utilities",
                "section": "base",
                "dependencies": [],
                "aur": false
            },
            "jq": {
                "name": "jq",
                "version": "1.7.1-1",
                "size_kb": 490,
                "description": "JSON processor",
                "section": "utils",
                "dependencies": [],
                "aur": false
            }
        },
        "last_updated": "2026-01-01T00:00:00Z"
    });
    let mut db: PackageDatabase = serde_json::from_value(legacy_json).unwrap();
    db.sync_catalog_metadata();

    assert!(db.is_installed("jq"), "user-installed jq must be preserved");
    assert!(db.available["coreutils"].essential);
    assert!(db.available["curl"].available_update.is_some());
    assert!(db.is_installed("openssl"));
    assert_eq!(db.last_updated.as_deref(), Some("2026-01-01T00:00:00Z"));
}

#[test]
fn resolve_install_plan_handles_dependency_cycles_safely() {
    let mut db = PackageDatabase::for_distro(DistroId::Ubuntu);
    db.available.insert(
        "cyc-a".into(),
        PackageSpec {
            name: "cyc-a".into(),
            version: "1.0-1".into(),
            size_kb: 10,
            description: "Synthetic cycle A".into(),
            section: "test".into(),
            dependencies: vec!["cyc-b".into()],
            aur: false,
            available_update: None,
            essential: false,
        },
    );
    db.available.insert(
        "cyc-b".into(),
        PackageSpec {
            name: "cyc-b".into(),
            version: "1.0-1".into(),
            size_kb: 10,
            description: "Synthetic cycle B".into(),
            section: "test".into(),
            dependencies: vec!["cyc-a".into()],
            aur: false,
            available_update: None,
            essential: false,
        },
    );

    let plan = db.resolve_install_plan("cyc-a").unwrap();
    assert!(plan.missing_deps.is_empty());
    assert_eq!(plan.to_install.len(), 2);
    assert!(plan.to_install.contains(&"cyc-a".to_string()));
    assert!(plan.to_install.contains(&"cyc-b".to_string()));
}
