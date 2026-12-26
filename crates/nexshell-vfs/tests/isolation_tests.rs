use std::fs;
use std::path::Path;

use nexshell_vfs::{normalize_path, DeviceKind, Mode, ProcKind, UserContext, Vfs, VfsError};

#[test]
fn deep_traversal_and_symlink_escapes_clamp_to_virtual_root() {
    assert_eq!(
        normalize_path("/home/learner", "../../../../../../../../etc/shadow"),
        "/etc/shadow"
    );
    assert_eq!(normalize_path("/", "../../../../.."), "/");
    assert_eq!(normalize_path("/a/b", "/../../../c/./d//e"), "/c/d/e");

    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "sim");
    let root = UserContext::root();
    vfs.mkdir_all("/", "/home/learner", Mode::new(0o755), &root)
        .unwrap();
    vfs.mkdir_all("/", "/etc", Mode::new(0o755), &root).unwrap();
    vfs.write_file("/", "/etc/marker", b"inside", &root)
        .unwrap();

    // Symlink attempting to escape root clamps to /etc/marker inside VFS
    vfs.create_symlink(
        "/",
        "../../../../../../../../etc/marker",
        "/home/learner/esc",
        &root,
    )
    .unwrap();
    assert_eq!(
        vfs.read_to_string("/", "/home/learner/esc", &root).unwrap(),
        "inside"
    );
}

#[test]
fn symlink_loop_virtual_devices_and_root_removal_protection() {
    let mut vfs = Vfs::new("debian", "Debian", "deb");
    let root = UserContext::root();
    vfs.mkdir_all("/", "/dev", Mode::new(0o755), &root).unwrap();
    vfs.mkdir_all("/", "/proc", Mode::new(0o555), &root)
        .unwrap();
    vfs.create_device("/dev/null", DeviceKind::Null, Mode::new(0o666))
        .unwrap();
    vfs.create_proc_file("/proc/cpuinfo", ProcKind::CpuInfo)
        .unwrap();

    vfs.write_file("/", "/dev/null", b"secret", &root).unwrap();
    assert!(vfs.read_file("/", "/dev/null", &root).unwrap().is_empty());
    assert!(vfs
        .read_to_string("/", "/proc/cpuinfo", &root)
        .unwrap()
        .contains("processor"));

    vfs.create_symlink("/", "/l2", "/l1", &root).unwrap();
    vfs.create_symlink("/", "/l1", "/l2", &root).unwrap();
    assert!(matches!(
        vfs.read_file("/", "/l1", &root),
        Err(VfsError::SymlinkLoop { .. })
    ));

    assert!(matches!(
        vfs.remove_all("/", "/", &root),
        Err(VfsError::CannotRemoveRoot { .. })
    ));
}

#[test]
fn simulation_crates_never_reference_std_process_command() {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let crates = [
        "crates/nexshell-vfs/src",
        "crates/nexshell-distro/src",
        "crates/nexshell-shell/src",
        "crates/nexshell-academy/src",
    ];

    fn walk(dir: &Path, hits: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, hits);
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                let src = fs::read_to_string(&p).unwrap_or_default();
                if src.contains("std::process::Command") || src.contains("Command::new(") {
                    hits.push(p.display().to_string());
                }
            }
        }
    }

    let mut violations = Vec::new();
    for rel in crates {
        walk(&workspace_root.join(rel), &mut violations);
    }
    assert!(
        violations.is_empty(),
        "host process execution reference found in simulation crates: {:?}",
        violations
    );
}
