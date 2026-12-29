use nexshell_vfs::{expand_tilde, Mode, UserContext};

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::ShellSession;

fn read_ssh_config_alias(
    session: &ShellSession,
    alias: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let cfg_path = format!("{}/.ssh/config", session.home().trim_end_matches('/'));
    let Ok(text) = session.vfs.read_to_string("/", &cfg_path, &session.user) else {
        return (None, None, None);
    };
    let mut matching = false;
    let mut hostname = None;
    let mut user = None;
    let mut identity = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val) = parts.next() else { continue };
        if key.eq_ignore_ascii_case("host") {
            matching = val.eq_ignore_ascii_case(alias);
        } else if matching {
            if key.eq_ignore_ascii_case("hostname") {
                hostname = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("user") {
                user = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("identityfile") {
                identity = Some(val.to_string());
            }
        }
    }
    (hostname, user, identity)
}

fn check_private_key_perms(session: &ShellSession, key_path: &str) -> Result<(), String> {
    let abs = expand_tilde(key_path, &session.home());
    let Ok(meta) = session.vfs.stat("/", &abs) else {
        return Ok(());
    };
    let mode = meta.meta.mode.bits();
    if mode & 0o077 != 0 {
        return Err(format!(
            "@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\n@         WARNING: UNPROTECTED PRIVATE KEY FILE!          @\n@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\nPermissions {:04o} for '{}' are too open.\nIt is required that your private key files are NOT accessible by others.\nFix with: chmod 600 {}\n",
            mode & 0o777,
            abs,
            abs
        ));
    }
    Ok(())
}

fn check_known_hosts(
    session: &mut ShellSession,
    host: &str,
    expected_fp: &str,
) -> Result<(), String> {
    let kh_path = format!("{}/.ssh/known_hosts", session.home().trim_end_matches('/'));
    if let Ok(text) = session.vfs.read_to_string("/", &kh_path, &session.user) {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let Some(h) = parts.next() else { continue };
            let Some(fp) = parts.next() else { continue };
            if h.eq_ignore_ascii_case(host) && fp != expected_fp {
                return Err(format!(
                    "@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\n@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @\n@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\nHost key for {} has changed (expected {}, got {}).\nRemove the stale entry from {} before reconnecting.\n",
                    host, expected_fp, fp, kh_path
                ));
            }
            if h.eq_ignore_ascii_case(host) {
                return Ok(());
            }
        }
        let next = format!("{}\n{} {}\n", text.trim_end(), host, expected_fp);
        let _ = session
            .vfs
            .write_file("/", &kh_path, next.as_bytes(), &session.user);
    } else {
        let dir = format!("{}/.ssh", session.home().trim_end_matches('/'));
        let _ = session
            .vfs
            .mkdir_all("/", &dir, Mode::new(0o700), &session.user);
        let line = format!("{} {}\n", host, expected_fp);
        let _ = session
            .vfs
            .write_file("/", &kh_path, line.as_bytes(), &session.user);
    }
    Ok(())
}

fn read_default_pubkey(
    session: &ShellSession,
    identity_override: Option<&str>,
) -> Option<(String, String)> {
    let home = session.home();
    let candidates = if let Some(id) = identity_override {
        vec![expand_tilde(id, &home)]
    } else {
        vec![
            format!("{}/.ssh/id_ed25519", home.trim_end_matches('/')),
            format!("{}/.ssh/id_rsa", home.trim_end_matches('/')),
        ]
    };
    for priv_path in candidates {
        let pub_path = format!("{}.pub", priv_path);
        if let Ok(pub_text) = session.vfs.read_to_string("/", &pub_path, &session.user) {
            return Some((priv_path, pub_text.trim().to_string()));
        }
    }
    None
}

fn read_etc_hosts(session: &ShellSession) -> Option<String> {
    let root = UserContext::root();
    session.vfs.read_to_string("/", "/etc/hosts", &root).ok()
}

pub fn cmd_ssh(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut identity: Option<String> = None;
    let mut target: Option<String> = None;
    let mut remote_cmd_parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if target.is_some() {
            remote_cmd_parts.push(args[i].clone());
            i += 1;
            continue;
        }
        match a {
            "-i" => {
                if let Some(v) = args.get(i + 1) {
                    identity = Some(v.clone());
                    i += 1;
                }
            }
            "-p" | "-l" | "-o" => {
                i += 1;
            }
            s if s.starts_with('-') => {}
            _ => target = Some(args[i].clone()),
        }
        i += 1;
    }

    let Some(raw_target) = target else {
        return CommandOutput::err(
            "usage: ssh [-i key] user@hostname [command]\nAvailable lab hosts: web-prod.local, db-internal.local, bastion.local\n",
            255,
        );
    };

    let (mut user_opt, raw_host) = match raw_target.split_once('@') {
        Some((u, h)) => (Some(u.to_string()), h.to_string()),
        None => (None, raw_target.clone()),
    };

    let (cfg_host, cfg_user, cfg_id) = read_ssh_config_alias(session, &raw_host);
    let host_lookup = cfg_host.unwrap_or(raw_host);
    let user = user_opt
        .take()
        .or(cfg_user)
        .unwrap_or_else(|| session.user.username.clone());
    let key_override = identity.or(cfg_id);

    // Check private key permissions if an explicit or default key exists
    if let Some(ref kp) = key_override {
        if let Err(msg) = check_private_key_perms(session, kp) {
            return CommandOutput::err(msg, 255);
        }
    } else if let Some((priv_path, _)) = read_default_pubkey(session, None) {
        if let Err(msg) = check_private_key_perms(session, &priv_path) {
            return CommandOutput::err(msg, 255);
        }
    }

    // Resolve host via NetworkState (DNS / /etc/hosts) and reachability
    let etc_hosts = read_etc_hosts(session);
    let resolved_ip = match session
        .network
        .resolve_host(&host_lookup, etc_hosts.as_deref())
    {
        Ok(ip) => ip,
        Err(err) => {
            return CommandOutput::err(
                format!("ssh: Could not resolve hostname {}: {}\n", host_lookup, err),
                255,
            );
        }
    };
    if let Err(err) = session.network.check_reachability(&resolved_ip) {
        return CommandOutput::err(
            format!(
                "ssh: connect to host {} ({}) port 22: {}\n",
                host_lookup, resolved_ip, err
            ),
            255,
        );
    }

    let Some(host_info) = session
        .ssh
        .find_host(&host_lookup)
        .or_else(|| session.ssh.find_host(&resolved_ip))
        .cloned()
    else {
        return CommandOutput::err(
            format!(
                "ssh: Could not find simulated lab host {} ({}).\nAvailable lab hosts: web-prod.local, db-internal.local, bastion.local\n",
                host_lookup, resolved_ip
            ),
            255,
        );
    };

    if !host_info.sshd_running {
        session.ssh.record_log(format!(
            "REFUSED {}@{} (sshd stopped)",
            user, host_info.hostname
        ));
        return CommandOutput::err(
            format!(
                "ssh: connect to host {} port 22: Connection refused (sshd service is stopped)\n",
                host_info.hostname
            ),
            255,
        );
    }

    if let Err(err) = check_known_hosts(session, &host_info.hostname, &host_info.fingerprint) {
        session
            .ssh
            .record_log(format!("HOSTKEY_MISMATCH {}", host_info.hostname));
        return CommandOutput::err(err, 255);
    }

    // Key-only authentication check
    if host_info.key_only {
        let Some((_, pubkey)) = read_default_pubkey(session, key_override.as_deref()) else {
            session.ssh.record_log(format!(
                "DENIED {}@{} (no SSH key)",
                user, host_info.hostname
            ));
            return CommandOutput::err(
                format!(
                    "{}@{}: Permission denied (publickey). Generate a key with `ssh-keygen` and copy it with `ssh-copy-id {}@{}`.\n",
                    user, host_info.hostname, user, host_info.hostname
                ),
                255,
            );
        };
        if !host_info
            .authorized_keys
            .iter()
            .any(|k| k.trim() == pubkey.trim())
        {
            session.ssh.record_log(format!(
                "DENIED {}@{} (key not authorized)",
                user, host_info.hostname
            ));
            return CommandOutput::err(
                format!(
                    "{}@{}: Permission denied (publickey). Key not present in authorized_keys — run `ssh-copy-id {}@{}`.\n",
                    user, host_info.hostname, user, host_info.hostname
                ),
                255,
            );
        }
    }

    session
        .processes
        .record_net_activity("ssh", &host_info.hostname, 1240, 640);

    if remote_cmd_parts.is_empty() {
        session
            .ssh
            .record_log(format!("OK {}@{} (session)", user, host_info.hostname));
        return CommandOutput::ok(format!(
            "Simulated SSH connection authenticated as '{}@{}' ({})\nBanner: {}\nNote: NexShell does not open real network SSH connections. Try 'cat /etc/hosts' to view lab hosts.\n",
            user, host_info.hostname, host_info.ip, host_info.banner
        ));
    }

    let rcmd = remote_cmd_parts.join(" ");
    session
        .ssh
        .record_log(format!("EXEC {}@{}: {}", user, host_info.hostname, rcmd));
    let out = match remote_cmd_parts[0].as_str() {
        "hostname" => format!("{}\n", host_info.hostname),
        "whoami" => format!("{}\n", user),
        "uname" => "Linux remote-sim 6.8.0-nexshell x86_64 GNU/Linux\n".into(),
        "uptime" => " 12:00:00 up 14 days,  3:22,  1 user,  load average: 0.14, 0.11, 0.08\n".into(),
        "df" => "Filesystem      Size  Used Avail Use% Mounted on\n/dev/vda1        40G  6.2G   32G  17% /\n".into(),
        "ls" => {
            let mut items: Vec<&String> = host_info.files.keys().collect();
            items.sort();
            items
                .into_iter()
                .map(|p| format!("{}\n", p))
                .collect::<String>()
        }
        "cat" => {
            if let Some(p) = remote_cmd_parts.get(1) {
                match host_info.files.get(p) {
                    Some(content) => content.clone(),
                    None => {
                        return CommandOutput::err(format!("cat: {}: No such file or directory\n", p), 1);
                    }
                }
            } else {
                String::new()
            }
        }
        "systemctl" => {
            if remote_cmd_parts.get(1).map(String::as_str) == Some("status") {
                let svc = remote_cmd_parts
                    .get(2)
                    .map(|s| s.trim_end_matches(".service"))
                    .unwrap_or("sshd");
                let status = host_info
                    .services
                    .get(svc)
                    .map(String::as_str)
                    .unwrap_or("unknown");
                format!("● {}.service - simulated remote unit\n   Active: {}\n", svc, status)
            } else {
                format!("[remote {}]: ran `{}`\n", host_info.hostname, rcmd)
            }
        }
        _ => format!("[remote {}]: ran `{}`\n", host_info.hostname, rcmd),
    };
    CommandOutput::ok(out)
}

pub fn cmd_ssh_keygen(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut key_type = String::from("ed25519");
    let mut comment = format!("{}@{}", session.user.username, session.profile.hostname);
    let mut file_path = format!("{}/.ssh/id_ed25519", session.home().trim_end_matches('/'));
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-t" => {
                if let Some(v) = args.get(i + 1) {
                    key_type = v.clone();
                    file_path = format!(
                        "{}/.ssh/id_{}",
                        session.home().trim_end_matches('/'),
                        key_type
                    );
                    i += 1;
                }
            }
            "-f" => {
                if let Some(v) = args.get(i + 1) {
                    file_path = expand_tilde(v, &session.home());
                    i += 1;
                }
            }
            "-C" => {
                if let Some(v) = args.get(i + 1) {
                    comment = v.clone();
                    i += 1;
                }
            }
            "-N" => {
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let ssh_dir = file_path
        .rsplit_once('/')
        .map(|(p, _)| if p.is_empty() { "/" } else { p })
        .unwrap_or("/");
    let _ = session
        .vfs
        .mkdir_all("/", ssh_dir, Mode::new(0o700), &session.user);

    let priv_body = format!(
        "-----BEGIN SIMULATED OPENSSH PRIVATE KEY-----\nTYPE={}\nCOMMENT={}\nNOTE=Educational placeholder only — never use for real SSH.\n-----END SIMULATED OPENSSH PRIVATE KEY-----\n",
        key_type, comment
    );
    let pub_body = format!(
        "ssh-{} AAAAC3NzaC1lZDI1NTE5SIMULATEDKEY{} {}\n",
        key_type,
        comment.len() * 7 + 13,
        comment
    );
    let pub_path = format!("{}.pub", file_path);
    let _ = session
        .vfs
        .write_file("/", &file_path, priv_body.as_bytes(), &session.user);
    let _ = session
        .vfs
        .chmod("/", &file_path, "0600", false, &session.user);
    let _ = session
        .vfs
        .write_file("/", &pub_path, pub_body.as_bytes(), &session.user);
    let _ = session
        .vfs
        .chmod("/", &pub_path, "0644", false, &session.user);

    session
        .ssh
        .record_log(format!("KEYGEN {} ({})", file_path, key_type));
    CommandOutput::ok(format!(
        "Generating public/private {} key pair (simulated).\nYour identification has been saved in {}\nYour public key has been saved in {}\n",
        key_type, file_path, pub_path
    ))
}

pub fn cmd_ssh_copy_id(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut identity: Option<String> = None;
    let mut target: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-i" {
            if let Some(v) = args.get(i + 1) {
                identity = Some(v.clone());
                i += 1;
            }
        } else if !args[i].starts_with('-') {
            target = Some(args[i].clone());
        }
        i += 1;
    }

    let Some(raw_target) = target else {
        return CommandOutput::err("usage: ssh-copy-id [-i identity_file] user@hostname\n", 1);
    };
    let host_raw = raw_target
        .split_once('@')
        .map(|(_, h)| h)
        .unwrap_or(&raw_target);
    let Some((_, pubkey)) = read_default_pubkey(session, identity.as_deref()) else {
        return CommandOutput::err(
            "ssh-copy-id: ERROR: No public key found. Run `ssh-keygen` first.\n",
            1,
        );
    };
    let Some(host) = session.ssh.find_host_mut(host_raw) else {
        return CommandOutput::err(
            format!("ssh-copy-id: Could not resolve lab host '{}'\n", host_raw),
            1,
        );
    };
    if !host
        .authorized_keys
        .iter()
        .any(|k| k.trim() == pubkey.trim())
    {
        host.authorized_keys.push(pubkey);
    }
    let hname = host.hostname.clone();
    session
        .ssh
        .record_log(format!("COPY_ID -> {} authorized_keys", hname));
    CommandOutput::ok(format!(
        "Number of key(s) added: 1\nSimulated public key installed in {}:.ssh/authorized_keys\n",
        hname
    ))
}

pub fn cmd_scp(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let positional: Vec<&str> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    if positional.len() < 2 {
        return CommandOutput::err("usage: scp <source> <destination>\n", 1);
    }
    let src = positional[0];
    let dst = positional[1];

    // Local -> Remote
    if let Some((target, remote_path)) = dst.split_once(':') {
        let host_raw = target.split_once('@').map(|(_, h)| h).unwrap_or(target);
        let local_abs = resolve_arg_path(session, src);
        let content = match session.vfs.read_to_string("/", &local_abs, &session.user) {
            Ok(c) => c,
            Err(e) => return CommandOutput::err(format!("scp: {}: {}\n", src, e), 1),
        };
        let bytes = content.len() as u64;
        let Some(host) = session.ssh.find_host_mut(host_raw) else {
            return CommandOutput::err(format!("scp: unknown host '{}'\n", host_raw), 1);
        };
        if !host.sshd_running {
            return CommandOutput::err("scp: Connection refused (sshd stopped)\n", 1);
        }
        host.files.insert(remote_path.to_string(), content);
        let hname = host.hostname.clone();
        session
            .processes
            .record_net_activity("scp", &hname, 128, bytes);
        session
            .ssh
            .record_log(format!("SCP {} -> {}:{}", src, hname, remote_path));
        return CommandOutput::ok(format!(
            "{} -> {}:{}  100%  {} bytes (simulated)\n",
            src, hname, remote_path, bytes
        ));
    }

    // Remote -> Local
    if let Some((target, remote_path)) = src.split_once(':') {
        let host_raw = target.split_once('@').map(|(_, h)| h).unwrap_or(target);
        let content = {
            let Some(host) = session.ssh.find_host(host_raw) else {
                return CommandOutput::err(format!("scp: unknown host '{}'\n", host_raw), 1);
            };
            if !host.sshd_running {
                return CommandOutput::err("scp: Connection refused (sshd stopped)\n", 1);
            }
            match host.files.get(remote_path) {
                Some(c) => c.clone(),
                None => {
                    return CommandOutput::err(
                        format!(
                            "scp: {}:{}: No such file or directory\n",
                            host_raw, remote_path
                        ),
                        1,
                    );
                }
            }
        };
        let local_abs = resolve_arg_path(session, dst);
        let bytes = content.len() as u64;
        if let Err(e) = session
            .vfs
            .write_file("/", &local_abs, content.as_bytes(), &session.user)
        {
            return CommandOutput::err(format!("scp: {}: {}\n", dst, e), 1);
        }
        session
            .processes
            .record_net_activity("scp", host_raw, bytes, 128);
        session
            .ssh
            .record_log(format!("SCP {}:{} -> {}", host_raw, remote_path, local_abs));
        return CommandOutput::ok(format!(
            "{}:{} -> {}  100%  {} bytes (simulated)\n",
            host_raw, remote_path, dst, bytes
        ));
    }

    CommandOutput::err("scp: specify one remote endpoint using host:/path\n", 1)
}
