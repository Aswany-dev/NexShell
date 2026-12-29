use nexshell_vfs::{Mode, UserContext, Vfs, VfsError};

#[test]
fn move_node_rejects_self_containment_cycle_and_non_empty_dir_overwrite() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "nexshell");
    let root = UserContext::root();

    vfs.mkdir_all("/", "/a/b/c", Mode::new(0o755), &root)
        .unwrap();
    let err = vfs.move_node("/", "/a", "/a/b/nested", &root).unwrap_err();
    assert!(matches!(err, VfsError::InvalidOperation { .. }));

    // Non-empty directory overwrite must fail and preserve both trees intact
    vfs.mkdir_all("/", "/src_dir", Mode::new(0o755), &root)
        .unwrap();
    vfs.mkdir_all("/", "/dst_parent/src_dir", Mode::new(0o755), &root)
        .unwrap();
    vfs.write_file("/", "/dst_parent/src_dir/keep.txt", b"safe", &root)
        .unwrap();

    let overwrite_err = vfs
        .move_node("/", "/src_dir", "/dst_parent", &root)
        .unwrap_err();
    assert!(matches!(overwrite_err, VfsError::DirectoryNotEmpty { .. }));
    assert!(vfs.exists("/", "/src_dir"));
    assert!(vfs.exists("/", "/dst_parent/src_dir/keep.txt"));
}

#[test]
fn sticky_bit_protects_other_users_files_in_tmp() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "nexshell");
    let root = UserContext::root();
    let alice = UserContext::regular("alice", 1000, 1000, &[]);
    let bob = UserContext::regular("bob", 1001, 1001, &[]);

    vfs.mkdir_all("/", "/tmp", Mode::new(0o1777), &root)
        .unwrap();
    vfs.write_file("/tmp", "alice.txt", b"mine", &alice)
        .unwrap();
    vfs.write_file("/tmp", "bob.txt", b"not mine", &bob)
        .unwrap();

    // Alice cannot delete or move Bob's file inside sticky /tmp
    assert!(matches!(
        vfs.remove_file("/tmp", "bob.txt", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(matches!(
        vfs.move_node("/tmp", "bob.txt", "stolen.txt", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));

    // Alice CAN delete her own file
    vfs.remove_file("/tmp", "alice.txt", &alice).unwrap();
    assert!(!vfs.exists("/tmp", "alice.txt"));

    // Root CAN delete Bob's file
    vfs.remove_file("/tmp", "bob.txt", &root).unwrap();
    assert!(!vfs.exists("/tmp", "bob.txt"));
}

#[test]
fn intermediate_directory_exec_bit_is_enforced_for_non_root() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "nexshell");
    let root = UserContext::root();
    let alice = UserContext::regular("alice", 1000, 1000, &[]);

    vfs.mkdir_all("/", "/home/alice/vault", Mode::new(0o755), &root)
        .unwrap();
    vfs.chown(
        "/",
        "/home/alice/vault",
        Some("alice"),
        Some("alice"),
        false,
        &root,
    )
    .unwrap();
    vfs.write_file("/", "/home/alice/vault/secret.txt", b"top-secret", &alice)
        .unwrap();

    // Remove +x (mode 600: rw- only, no traverse)
    vfs.chmod("/", "/home/alice/vault", "600", false, &alice)
        .unwrap();

    assert!(matches!(
        vfs.read_file("/", "/home/alice/vault/secret.txt", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(matches!(
        vfs.write_file("/", "/home/alice/vault/secret.txt", b"new", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));
    assert!(matches!(
        vfs.can_enter_dir("/", "/home/alice/vault", &alice),
        Err(VfsError::PermissionDenied { .. })
    ));

    // Root still succeeds
    assert_eq!(
        vfs.read_file("/", "/home/alice/vault/secret.txt", &root)
            .unwrap(),
        b"top-secret"
    );

    // Restoring +x allows access again
    vfs.chmod("/", "/home/alice/vault", "700", false, &alice)
        .unwrap();
    assert_eq!(
        vfs.read_file("/", "/home/alice/vault/secret.txt", &alice)
            .unwrap(),
        b"top-secret"
    );
}

#[test]
fn is_broken_symlink_tracks_dangling_and_restored_targets() {
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "nexshell");
    let root = UserContext::root();

    vfs.create_symlink("/", "/missing/target.txt", "/dangling", &root)
        .unwrap();
    assert!(vfs.is_broken_symlink("/", "/dangling"));

    vfs.mkdir_all("/", "/missing", Mode::new(0o755), &root)
        .unwrap();
    vfs.write_file("/", "/missing/target.txt", b"ok", &root)
        .unwrap();
    assert!(!vfs.is_broken_symlink("/", "/dangling"));

    // Regular file is never reported as broken symlink
    assert!(!vfs.is_broken_symlink("/", "/missing/target.txt"));
}
