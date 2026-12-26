use nexshell_distro::DistroId;
use nexshell_shell::plugins::{
    bundled_sample_plugins, execute_plugin_command, validate_plugin_manifest, PluginCommandAction,
    PluginCommandSpec, PluginManifest, PluginPermission, RegisteredPluginCommand,
    PLUGIN_API_VERSION,
};
use nexshell_shell::ShellSession;

fn sample_valid_manifest() -> PluginManifest {
    PluginManifest {
        api_version: PLUGIN_API_VERSION.into(),
        id: "demo-plugin".into(),
        name: "Demo Plugin".into(),
        version: "1.0.0".into(),
        min_app_version: "1.0.0".into(),
        author: "Tester".into(),
        description: "Safe test plugin.".into(),
        permissions: vec![PluginPermission::ReadEnv],
        commands: vec![PluginCommandSpec {
            name: "democmd".into(),
            summary: "Print greeting.".into(),
            syntax: "democmd [NAME]".into(),
            args: vec![],
            flags: vec![],
            examples: vec!["democmd world".into()],
            action: PluginCommandAction::PrintTemplate {
                template: "Hello {{arg1}} as {{user}}".into(),
            },
        }],
        modules: vec![],
    }
}

#[test]
fn plugin_manifest_validation_enforces_api_version_collisions_and_sandbox() {
    let ok = sample_valid_manifest();
    assert!(validate_plugin_manifest(&ok, "1.0.0").is_ok());

    let mut bad_api = ok.clone();
    bad_api.api_version = "2.0".into();
    assert!(validate_plugin_manifest(&bad_api, "1.0.0").is_err());

    let mut high_min = ok.clone();
    high_min.min_app_version = "9.9.9".into();
    assert!(validate_plugin_manifest(&high_min, "1.0.0").is_err());

    for builtin in ["ls", "chmod"] {
        let mut collide = ok.clone();
        collide.commands[0].name = builtin.into();
        assert!(
            validate_plugin_manifest(&collide, "1.0.0").is_err(),
            "built-in '{}' must be rejected",
            builtin
        );
    }

    let mut missing_env_perm = ok.clone();
    missing_env_perm.permissions.clear();
    missing_env_perm.commands[0].action = PluginCommandAction::PrintTemplate {
        template: "{{env:HOME}}".into(),
    };
    assert!(validate_plugin_manifest(&missing_env_perm, "1.0.0").is_err());

    let mut missing_read_perm = ok.clone();
    missing_read_perm.commands[0].action = PluginCommandAction::ReadVfsFile {
        path: "/etc/os-release".into(),
        arg_index: None,
    };
    assert!(validate_plugin_manifest(&missing_read_perm, "1.0.0").is_err());

    let mut bad_write_path = ok.clone();
    bad_write_path.permissions = vec![PluginPermission::WriteVfs];
    bad_write_path.commands[0].action = PluginCommandAction::WriteVfsFile {
        path: "/etc/passwd".into(),
        template: "boom".into(),
        append: false,
    };
    assert!(validate_plugin_manifest(&bad_write_path, "1.0.0").is_err());

    let mut missing_write_perm = ok;
    missing_write_perm.commands[0].action = PluginCommandAction::WriteVfsFile {
        path: "/tmp/note.txt".into(),
        template: "ok".into(),
        append: false,
    };
    assert!(validate_plugin_manifest(&missing_write_perm, "1.0.0").is_err());
}

#[test]
fn bundled_plugins_register_run_and_surface_in_help_man_type() {
    let mut session = ShellSession::new(DistroId::Ubuntu);
    let samples = bundled_sample_plugins("1.0.0");
    assert_eq!(samples.len(), 3);

    for plugin in &samples {
        assert!(plugin.compatible);
        assert!(validate_plugin_manifest(&plugin.manifest, "1.0.0").is_ok());
        for spec in &plugin.manifest.commands {
            session.plugin_commands.insert(
                spec.name.clone(),
                RegisteredPluginCommand {
                    plugin_id: plugin.manifest.id.clone(),
                    plugin_name: plugin.manifest.name.clone(),
                    plugin_version: plugin.manifest.version.clone(),
                    permissions: plugin.manifest.permissions.clone(),
                    spec: spec.clone(),
                },
            );
        }
    }

    let check = session.execute("syscheck");
    assert_eq!(check.exit_code, 0);
    assert!(check.stdout.contains("Services"));

    let perm = session.execute("permcalc 755");
    assert_eq!(perm.exit_code, 0);
    assert!(perm.stdout.contains("755"));

    let note = session.execute("lognote Service check ok");
    assert_eq!(note.exit_code, 0);
    let read_back = session.execute("cat /tmp/incident_notes.log");
    assert_eq!(read_back.exit_code, 0);
    assert!(read_back.stdout.contains("Service check ok"));

    let help = session.execute("help");
    assert!(help.stdout.contains("syscheck"));
    assert!(help.stdout.contains("permcalc"));
    assert!(help.stdout.contains("lognote"));

    let man = session.execute("man permcalc");
    assert_eq!(man.exit_code, 0);
    assert!(man.stdout.contains("permcalc"));

    let ty = session.execute("type syscheck");
    assert_eq!(ty.exit_code, 0);
    assert!(ty.stdout.contains("plugin"));
}

#[test]
fn runtime_plugin_write_outside_tmp_and_home_is_blocked() {
    let mut session = ShellSession::new(DistroId::Ubuntu);
    let bad_cmd = RegisteredPluginCommand {
        plugin_id: "escape-test".into(),
        plugin_name: "Escape Test".into(),
        plugin_version: "1.0.0".into(),
        permissions: vec![PluginPermission::WriteVfs],
        spec: PluginCommandSpec {
            name: "badwrite".into(),
            summary: "Attempts write outside sandbox.".into(),
            syntax: "badwrite".into(),
            args: vec![],
            flags: vec![],
            examples: vec![],
            action: PluginCommandAction::WriteVfsFile {
                path: "/etc/evil.conf".into(),
                template: "nope".into(),
                append: false,
            },
        },
    };
    let out = execute_plugin_command(&mut session, &bad_cmd, &[], "");
    assert_ne!(out.exit_code, 0);
    assert!(!session.vfs.exists("/", "/etc/evil.conf"));
}
