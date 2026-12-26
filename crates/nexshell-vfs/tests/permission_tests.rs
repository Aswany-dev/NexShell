use nexshell_vfs::{parse_chmod, Mode, UserContext, Vfs, VfsError};

#[test]
fn owner_group_other_rwx_and_directory_exec_matrix() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "sim");
    let root = UserContext::root();
    let alice = UserContext::regular("alice", 1000, 1000, &["dev"]);
    let bob = UserContext::regular("bob", 1001, 1001, &["dev"]);
    let eve = UserContext::regular("eve", 1002, 1002, &["other"]);

    vfs.mkdir_all("/", "/shared", Mode::new(0o750), &root)
        .unwrap();
    vfs.chown("/", "/shared", Some("alice"), Some("dev"), false, &root)
        .unwrap();
    vfs.write_file_as(
        "/shared/team.txt",
        b"data",
        Mode::new(0o640),
        "alice",
        "dev",
        1000,
        1000,
    )
    .unwrap();

    // Owner read+write, group read-only, other denied
    assert!(vfs.read_file("/", "/shared/team.txt", &alice).is_ok());
    assert!(vfs
        .write_file("/", "/shared/team.txt", b"ok", &alice)
        .is_ok());
    assert!(vfs.read_file("/", "/shared/team.txt", &bob).is_ok());
    assert!(matches!(
        vfs.write_file("/", "/shared/team.txt", b"nope", &bob),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(matches!(
        vfs.read_file("/", "/shared/team.txt", &eve),
        Err(VfsError::PermissionDenied { .. })
    ));

    // Directory without execute bit blocks entering
    vfs.chmod("/", "/shared", "600", false, &alice).unwrap();
    assert!(matches!(
        vfs.can_enter_dir("/", "/shared", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));
    // Root always bypasses regular permission bits
    assert!(vfs.can_enter_dir("/", "/shared", &root).is_ok());
}

#[test]
fn octal_symbolic_and_recursive_chmod_and_chown_rules() {
    let mut vfs = Vfs::new("arch", "Arch", "arch");
    let root = UserContext::root();
    let user = UserContext::regular("archuser", 1000, 1000, &["wheel"]);

    vfs.mkdir_all("/", "/home/archuser/tree/sub", Mode::new(0o755), &root)
        .unwrap();
    vfs.chown(
        "/",
        "/home/archuser",
        Some("archuser"),
        Some("archuser"),
        true,
        &root,
    )
    .unwrap();
    vfs.write_file("/home/archuser/tree", "a.sh", b"echo hi", &user)
        .unwrap();
    vfs.write_file("/home/archuser/tree/sub", "b.sh", b"echo yo", &user)
        .unwrap();

    vfs.chmod("/", "/home/archuser/tree", "750", true, &user)
        .unwrap();
    assert_eq!(
        vfs.stat("/", "/home/archuser/tree/a.sh")
            .unwrap()
            .meta
            .mode
            .bits(),
        0o750
    );
    assert_eq!(
        vfs.stat("/", "/home/archuser/tree/sub/b.sh")
            .unwrap()
            .meta
            .mode
            .bits(),
        0o750
    );

    // Non-root cannot chown to root
    assert!(matches!(
        vfs.chown(
            "/",
            "/home/archuser/tree/a.sh",
            Some("root"),
            None,
            false,
            &user
        ),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(vfs
        .chown(
            "/",
            "/home/archuser/tree/a.sh",
            Some("root"),
            None,
            false,
            &root
        )
        .is_ok());

    // Special 4-digit modes
    assert_eq!(
        parse_chmod(Mode::new(0o755), true, "1777")
            .unwrap()
            .format_rwx(),
        "rwxrwxrwt"
    );
    assert_eq!(
        parse_chmod(Mode::new(0o644), false, "4755").unwrap().bits(),
        0o4755
    );
    assert_eq!(
        parse_chmod(Mode::new(0o644), false, "u=rwx,g=rx,o=")
            .unwrap()
            .bits(),
        0o750
    );
    assert!(parse_chmod(Mode::new(0o644), false, "999").is_err());
}
