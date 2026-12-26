use nexshell_vfs::{
    glob_match, normalize_path, parse_chmod, DeviceKind, Mode, ProcKind, UserContext, Vfs, VfsError,
};
use tempfile::tempdir;

#[test]
fn path_normalization_and_traversal_clamping() {
    assert_eq!(
        normalize_path("/home/alex", "../bob/./docs"),
        "/home/bob/docs"
    );
    assert_eq!(
        normalize_path("/home/alex", "../../../../../../etc/passwd"),
        "/etc/passwd"
    );
    assert_eq!(normalize_path("/", "var/log//nginx/"), "/var/log/nginx");
    assert_eq!(normalize_path("/tmp", ""), "/tmp");
    assert_eq!(normalize_path("/tmp", "/"), "/");
}

#[test]
fn glob_matching_rules() {
    assert!(glob_match("*.log", "access.log"));
    assert!(glob_match("file?.txt", "file1.txt"));
    assert!(glob_match("[a-c]*.rs", "alpha.rs"));
    assert!(!glob_match("[!a-c]*.rs", "alpha.rs"));
    assert!(glob_match("[!a-c]*.rs", "zeta.rs"));
    assert!(!glob_match("*.log", "access.txt"));
}

#[test]
fn octal_and_symbolic_chmod() {
    let m = parse_chmod(Mode::new(0o644), false, "755").unwrap();
    assert_eq!(m.format_rwx(), "rwxr-xr-x");

    let m2 = parse_chmod(Mode::new(0o644), false, "u+x,go-r").unwrap();
    assert_eq!(m2.bits(), 0o700);

    let m3 = parse_chmod(Mode::new(0o755), false, "a=rx").unwrap();
    assert_eq!(m3.bits(), 0o555);

    let m4 = parse_chmod(Mode::new(0o640), false, "+x").unwrap();
    assert_eq!(m4.bits(), 0o751);

    let m5 = parse_chmod(Mode::new(0o755), true, "1777").unwrap();
    assert_eq!(m5.format_rwx(), "rwxrwxrwt");

    assert!(parse_chmod(Mode::new(0o644), false, "u=zzz").is_err());
}

#[test]
fn permissions_enforce_owner_group_other_and_root() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu 24.04", "nexbox");
    let root = UserContext::root();
    let alice = UserContext::regular("alice", 1000, 1000, &["dev"]);
    let bob = UserContext::regular("bob", 1001, 1001, &[]);

    vfs.mkdir_all("/", "/home/alice", Mode::new(0o755), &root)
        .unwrap();
    vfs.chown(
        "/",
        "/home/alice",
        Some("alice"),
        Some("alice"),
        false,
        &root,
    )
    .unwrap();
    vfs.mkdir_all("/", "/etc", Mode::new(0o755), &root).unwrap();
    vfs.write_file("/", "/etc/secret", b"top-secret", &root)
        .unwrap();
    vfs.chmod("/", "/etc/secret", "600", false, &root).unwrap();

    assert!(matches!(
        vfs.read_file("/", "/etc/secret", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert_eq!(
        vfs.read_file("/", "/etc/secret", &root).unwrap(),
        b"top-secret"
    );

    vfs.write_file("/home/alice", "note.txt", b"hello", &alice)
        .unwrap();
    vfs.chmod("/home/alice", "note.txt", "640", false, &alice)
        .unwrap();
    assert!(matches!(
        vfs.read_file("/", "/home/alice/note.txt", &bob),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(matches!(
        vfs.write_file("/", "/home/alice/note.txt", b"hack", &bob),
        Err(VfsError::PermissionDenied { .. })
    ));
}

#[test]
fn symlinks_and_loop_detection() {
    let mut vfs = Vfs::new("arch", "Arch Linux", "archbox");
    let root = UserContext::root();
    vfs.mkdir_all("/", "/data", Mode::new(0o755), &root)
        .unwrap();
    vfs.write_file("/", "/data/hello.txt", b"hi there", &root)
        .unwrap();
    vfs.create_symlink("/", "/data/hello.txt", "/link.txt", &root)
        .unwrap();

    assert_eq!(vfs.read_link("/", "/link.txt").unwrap(), "/data/hello.txt");
    assert_eq!(
        vfs.read_to_string("/", "/link.txt", &root).unwrap(),
        "hi there"
    );

    vfs.create_symlink("/", "/b", "/a", &root).unwrap();
    vfs.create_symlink("/", "/a", "/b", &root).unwrap();
    assert!(matches!(
        vfs.read_file("/", "/a", &root),
        Err(VfsError::SymlinkLoop { .. })
    ));
}

#[test]
fn binary_persistence_roundtrip_and_virtual_nodes() {
    let mut vfs = Vfs::new("debian", "Debian 13", "debbox");
    let root = UserContext::root();
    let binary = vec![0x1f, 0x8b, 0x08, 0x00, 0xff, 0x00, 0xab, 0xcd];
    vfs.mkdir_all("/", "/var/backups", Mode::new(0o755), &root)
        .unwrap();
    vfs.mkdir_all("/", "/dev", Mode::new(0o755), &root).unwrap();
    vfs.mkdir_all("/", "/proc", Mode::new(0o555), &root)
        .unwrap();
    vfs.create_device("/dev/null", DeviceKind::Null, Mode::new(0o666))
        .unwrap();
    vfs.create_proc_file("/proc/meminfo", ProcKind::MemInfo)
        .unwrap();
    vfs.write_file("/", "/var/backups/archive.gz", &binary, &root)
        .unwrap();

    // Writing to /dev/null discards cleanly
    vfs.write_file("/", "/dev/null", b"discarded", &root)
        .unwrap();
    assert!(vfs.read_file("/", "/dev/null", &root).unwrap().is_empty());
    assert!(vfs
        .read_to_string("/", "/proc/meminfo", &root)
        .unwrap()
        .contains("MemTotal:"));

    let dir = tempdir().unwrap();
    let snapshot = dir.path().join("vfs.json");
    vfs.save_to_file(&snapshot).unwrap();
    let loaded = Vfs::load_from_file(&snapshot).unwrap();

    assert_eq!(loaded.distro_id, "debian");
    assert_eq!(
        loaded
            .read_file("/", "/var/backups/archive.gz", &root)
            .unwrap(),
        binary
    );
}

#[test]
fn recursive_copy_move_remove_and_root_protection() {
    let mut vfs = Vfs::new("fedora", "Fedora 42", "fedbox");
    let root = UserContext::root();
    vfs.mkdir_all("/", "/a/b/c", Mode::new(0o755), &root)
        .unwrap();
    vfs.write_file("/", "/a/b/c/file.txt", b"payload", &root)
        .unwrap();

    vfs.copy_node("/", "/a", "/a_copy", true, &root).unwrap();
    assert_eq!(
        vfs.read_to_string("/", "/a_copy/b/c/file.txt", &root)
            .unwrap(),
        "payload"
    );

    vfs.move_node("/", "/a_copy", "/moved", &root).unwrap();
    assert!(!vfs.exists("/", "/a_copy"));
    assert!(vfs.exists("/", "/moved/b/c/file.txt"));
    assert!(vfs.disk_usage("/", "/moved").unwrap() >= 4096 * 3 + 7);

    assert!(matches!(
        vfs.remove_all("/", "/", &root),
        Err(VfsError::CannotRemoveRoot { .. })
    ));
    vfs.remove_all("/", "/moved", &root).unwrap();
    assert!(!vfs.exists("/", "/moved"));
}
