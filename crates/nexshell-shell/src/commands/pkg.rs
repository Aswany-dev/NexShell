use chrono::Utc;
use nexshell_distro::DistroId;
use nexshell_vfs::{Mode, UserContext};

use crate::commands::CommandOutput;
use crate::ShellSession;

fn wrong_manager_err(tool: &str, session: &ShellSession) -> CommandOutput {
    CommandOutput::err(
        format!(
            "{}: command not found on {} (this distribution uses '{}')\n",
            tool, session.profile.name, session.profile.package_manager
        ),
        127,
    )
}

fn record_pkg_binary(session: &mut ShellSession, name: &str, desc: &str) {
    let root = UserContext::root();
    let _ = session.vfs.write_file_as(
        &format!("/usr/bin/{}", name),
        format!(
            "#!/bin/sh\n# Installed by NexShell simulated package manager: {}\n",
            desc
        )
        .as_bytes(),
        Mode::new(0o755),
        "root",
        "root",
        0,
        0,
    );
    let _ = session.vfs.write_file_as(
        &format!("/usr/share/doc/{}/README", name),
        format!(
            "Package: {}\nDescription: {}\nSimulated inside NexShell.\n",
            name, desc
        )
        .as_bytes(),
        Mode::new(0o644),
        "root",
        "root",
        0,
        0,
    );
    let _ = root;
}

pub fn cmd_apt(session: &mut ShellSession, tool: &str, args: &[String]) -> CommandOutput {
    if !matches!(
        session.profile.id,
        DistroId::Ubuntu | DistroId::Kali | DistroId::Debian
    ) {
        return wrong_manager_err(tool, session);
    }

    let clean: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "-y" && *a != "--yes")
        .collect();
    let Some(sub) = clean.first().copied() else {
        return CommandOutput::ok(format!(
            "{} (NexShell simulated Debian/Ubuntu package manager)\nUsage: {} update | upgrade | install <pkg> | remove <pkg> | search <term> | list --installed\n",
            tool, tool
        ));
    };

    match sub {
        "update" => {
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            CommandOutput::ok(format!(
                "Hit:1 http://archive.{}.org/stable InRelease\nReading package lists... Done\nBuilding dependency tree... Done\n{} packages available in simulated index.\n",
                session.profile.id.as_str(),
                session.packages.available.len()
            ))
        }
        "upgrade" => {
            let upgraded = session.packages.upgrade_packages(None);
            if upgraded.is_empty() {
                return CommandOutput::ok(
                    "Reading package lists... Done\nCalculating upgrade... Done\n0 upgraded, 0 newly installed, 0 to remove (simulated).\n",
                );
            }
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            let mut out = String::from("Reading package lists... Done\nCalculating upgrade... Done\nThe following packages will be upgraded:\n  ");
            out.push_str(
                &upgraded
                    .iter()
                    .map(|u| u.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            out.push('\n');
            for u in &upgraded {
                out.push_str(&format!(
                    "Unpacking {} ({}) over ({}) ...\nSetting up {} ({}) ... [simulated]\n",
                    u.name, u.candidate_version, u.installed_version, u.name, u.candidate_version
                ));
            }
            out.push_str(&format!(
                "{} upgraded, 0 newly installed, 0 to remove (simulated).\n",
                upgraded.len()
            ));
            CommandOutput::ok(out)
        }
        "install" => {
            let pkgs = &clean[1..];
            if pkgs.is_empty() {
                return CommandOutput::err(format!("{}: missing package name\n", tool), 100);
            }
            let mut out =
                String::from("Reading package lists... Done\nBuilding dependency tree... Done\n");
            let mut err = String::new();
            let mut code = 0;
            for p in pkgs {
                match session.packages.install_with_deps(p) {
                    Ok(plan) => {
                        if plan.to_install.is_empty() {
                            let ver = session
                                .packages
                                .installed
                                .get(*p)
                                .cloned()
                                .unwrap_or_default();
                            out.push_str(&format!(
                                "{} is already the newest version ({}).\n",
                                p, ver
                            ));
                            continue;
                        }
                        if plan.to_install.len() > 1 {
                            let extra: Vec<&str> = plan
                                .to_install
                                .iter()
                                .filter(|name| name.as_str() != *p)
                                .map(String::as_str)
                                .collect();
                            if !extra.is_empty() {
                                out.push_str(&format!(
                                    "The following additional packages will be installed:\n  {}\n",
                                    extra.join(" ")
                                ));
                            }
                        }
                        for installed_name in &plan.to_install {
                            if let Some(spec) =
                                session.packages.available.get(installed_name).cloned()
                            {
                                record_pkg_binary(session, &spec.name, &spec.description);
                                out.push_str(&format!(
                                    "Selecting previously unselected package {}.\nUnpacking {} ({}) ...\nSetting up {} ({}) ... [simulated]\n",
                                    spec.name, spec.name, spec.version, spec.name, spec.version
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        err.push_str(&format!("E: Unable to locate package {} ({})\n", p, e));
                        code = 100;
                    }
                }
            }
            CommandOutput::mixed(out, err, code)
        }
        "remove" | "purge" => {
            let pkgs = &clean[1..];
            if pkgs.is_empty() {
                return CommandOutput::err(format!("{}: missing package name\n", tool), 100);
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for p in pkgs {
                match session.packages.remove_safe(p, false) {
                    Ok(ver) => {
                        let root = UserContext::root();
                        let _ = session
                            .vfs
                            .remove_file("/", &format!("/usr/bin/{}", p), &root);
                        out.push_str(&format!("Removing {} ({}) ... [simulated]\n", p, ver));
                    }
                    Err(msg) => {
                        err.push_str(&format!("E: {}\n", msg));
                        code = 100;
                    }
                }
            }
            CommandOutput::mixed(out, err, code)
        }
        "search" => {
            let q = clean.get(1).copied().unwrap_or("");
            let hits = session.packages.search(q);
            let mut out = String::new();
            for p in hits {
                let tag = if session.packages.is_installed(&p.name) {
                    " [installed]"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "{}/stable {}{}\n  {}\n",
                    p.name, p.version, tag, p.description
                ));
            }
            CommandOutput::ok(out)
        }
        "list" => {
            let mut out = String::from("Listing... Done\n");
            for (name, ver) in &session.packages.installed {
                out.push_str(&format!("{}/stable {} amd64 [installed]\n", name, ver));
            }
            CommandOutput::ok(out)
        }
        other => CommandOutput::err(format!("E: Invalid operation {}\n", other), 100),
    }
}

pub fn cmd_dpkg(session: &ShellSession, args: &[String]) -> CommandOutput {
    if !matches!(
        session.profile.id,
        DistroId::Ubuntu | DistroId::Kali | DistroId::Debian
    ) {
        return wrong_manager_err("dpkg", session);
    }
    let flag = args.first().map(String::as_str).unwrap_or("-l");
    match flag {
        "-l" => {
            let mut out = String::from("Desired=Unknown/Install/Remove/Purge/Hold\n||/ Name                 Version          Description\n+++-====================-================-=================================\n");
            for (name, ver) in &session.packages.installed {
                let desc = session
                    .packages
                    .available
                    .get(name)
                    .map(|p| p.description.as_str())
                    .unwrap_or("Simulated package");
                out.push_str(&format!("ii  {:<20} {:<16} {}\n", name, ver, desc));
            }
            CommandOutput::ok(out)
        }
        "-s" => {
            let Some(pkg) = args.get(1) else {
                return CommandOutput::err("dpkg-query: --status needs a package name\n", 1);
            };
            if let Some(ver) = session.packages.installed.get(pkg) {
                let desc = session
                    .packages
                    .available
                    .get(pkg)
                    .map(|p| p.description.as_str())
                    .unwrap_or("");
                CommandOutput::ok(format!(
                    "Package: {}\nStatus: install ok installed\nVersion: {}\nDescription: {}\n",
                    pkg, ver, desc
                ))
            } else {
                CommandOutput::err(
                    format!("dpkg-query: package '{}' is not installed\n", pkg),
                    1,
                )
            }
        }
        _ => CommandOutput::err("dpkg: supported flags: -l, -s <pkg>\n", 1),
    }
}

pub fn cmd_pacman(session: &mut ShellSession, tool: &str, args: &[String]) -> CommandOutput {
    if session.profile.id != DistroId::Arch {
        return wrong_manager_err(tool, session);
    }
    let Some(flag) = args.first().map(String::as_str) else {
        return CommandOutput::err(
            "error: no operation specified (use -Sy, -S <pkg>, -R <pkg>, -Q, -Ss <term>)\n"
                .to_string(),
            1,
        );
    };

    match flag {
        "-Sy" => {
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            CommandOutput::ok(format!(
                ":: Synchronizing package databases (simulated {}):\n core is up to date\n extra is up to date\n",
                tool
            ))
        }
        "-Syu" => {
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            let upgraded = session.packages.upgrade_packages(None);
            let mut out = format!(
                ":: Synchronizing package databases (simulated {}):\n core is up to date\n extra is up to date\n:: Starting full system upgrade...\n",
                tool
            );
            if upgraded.is_empty() {
                out.push_str(" there is nothing to do\n");
            } else {
                for u in &upgraded {
                    out.push_str(&format!(
                        "upgrading {} ({} -> {}) ... [simulated]\n",
                        u.name, u.installed_version, u.candidate_version
                    ));
                }
            }
            CommandOutput::ok(out)
        }
        "-S" => {
            let pkgs: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with('-')).collect();
            if pkgs.is_empty() {
                return CommandOutput::err("error: no targets specified\n", 1);
            }
            let mut out = String::new();
            let mut err = String::new();
            let mut code = 0;
            for p in pkgs {
                let Some(avail) = session.packages.available.get(p.as_str()).cloned() else {
                    err.push_str(&format!("error: target not found: {}\n", p));
                    code = 1;
                    continue;
                };
                if avail.aur && tool != "yay" {
                    err.push_str(&format!(
                        "error: target not found: {} (AUR package — try 'yay -S {}')\n",
                        p, p
                    ));
                    code = 1;
                    continue;
                }
                match session.packages.install_with_deps(p) {
                    Ok(plan) => {
                        out.push_str("resolving dependencies...\n");
                        for installed_name in &plan.to_install {
                            if let Some(spec) =
                                session.packages.available.get(installed_name).cloned()
                            {
                                record_pkg_binary(session, &spec.name, &spec.description);
                                out.push_str(&format!(
                                    "installing {} ({}) ... [simulated]\n",
                                    spec.name, spec.version
                                ));
                            }
                        }
                        if plan.to_install.is_empty() {
                            out.push_str(&format!(
                                "warning: {} is up to date -- reinstalling\n",
                                p
                            ));
                        }
                    }
                    Err(msg) => {
                        err.push_str(&format!("error: {}\n", msg));
                        code = 1;
                    }
                }
            }
            CommandOutput::mixed(out, err, code)
        }
        "-R" | "-Rns" => {
            let Some(pkg) = args.get(1) else {
                return CommandOutput::err("error: no targets specified\n", 1);
            };
            match session.packages.remove_safe(pkg, false) {
                Ok(ver) => {
                    let root = UserContext::root();
                    let _ = session
                        .vfs
                        .remove_file("/", &format!("/usr/bin/{}", pkg), &root);
                    CommandOutput::ok(format!("removing {} ({}) ... [simulated]\n", pkg, ver))
                }
                Err(msg) => CommandOutput::err(format!("error: {}\n", msg), 1),
            }
        }
        "-Q" => {
            let out: Vec<String> = session
                .packages
                .installed
                .iter()
                .map(|(k, v)| format!("{} {}", k, v))
                .collect();
            CommandOutput::ok(format!("{}\n", out.join("\n")))
        }
        "-Ss" => {
            let q = args.get(1).map(String::as_str).unwrap_or("");
            let mut out = String::new();
            for p in session.packages.search(q) {
                if p.aur && tool != "yay" {
                    continue;
                }
                let repo = if p.aur { "aur" } else { "extra" };
                let tag = if session.packages.is_installed(&p.name) {
                    " [installed]"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "{}/{} {}{}\n    {}\n",
                    repo, p.name, p.version, tag, p.description
                ));
            }
            CommandOutput::ok(out)
        }
        _ => CommandOutput::err(format!("{}: unsupported flag '{}'\n", tool, flag), 1),
    }
}

pub fn cmd_dnf(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if session.profile.id != DistroId::Fedora {
        return wrong_manager_err("dnf", session);
    }
    let clean: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "-y")
        .collect();
    let Some(sub) = clean.first().copied() else {
        return CommandOutput::ok("dnf (NexShell simulated Fedora package manager)\nUsage: dnf check-update | upgrade | install <pkg> | remove <pkg> | search <term> | list installed\n");
    };
    match sub {
        "check-update" | "makecache" => {
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            let upgradable = session.packages.list_upgradable();
            let mut out = String::from(
                "Fedora 42 - x86_64 (simulated)\nLast metadata expiration check: just now.\n",
            );
            for u in upgradable {
                out.push_str(&format!(
                    "{:<24} {:<16} updates\n",
                    u.name, u.candidate_version
                ));
            }
            CommandOutput::ok(out)
        }
        "upgrade" | "update" => {
            let upgraded = session.packages.upgrade_packages(None);
            if upgraded.is_empty() {
                return CommandOutput::ok("Nothing to do.\nComplete!\n");
            }
            session.packages.last_updated = Some(Utc::now().to_rfc3339());
            let mut out = String::from("Upgrading:\n");
            for u in &upgraded {
                out.push_str(&format!(
                    "  {} x86_64 {} ({} -> {}) updates [simulated]\n",
                    u.name, u.candidate_version, u.installed_version, u.candidate_version
                ));
            }
            out.push_str("Complete!\n");
            CommandOutput::ok(out)
        }
        "install" => {
            let Some(p) = clean.get(1) else {
                return CommandOutput::err("dnf install: missing package name\n", 1);
            };
            match session.packages.install_with_deps(p) {
                Ok(plan) => {
                    let mut out = String::from("Installing:\n");
                    for installed_name in &plan.to_install {
                        if let Some(spec) = session.packages.available.get(installed_name).cloned()
                        {
                            record_pkg_binary(session, &spec.name, &spec.description);
                            out.push_str(&format!(
                                "  {} x86_64 {} fedora  {}k\n",
                                spec.name, spec.version, spec.size_kb
                            ));
                        }
                    }
                    out.push_str("Installed:\n");
                    for installed_name in &plan.to_install {
                        if let Some(spec) = session.packages.available.get(installed_name) {
                            out.push_str(&format!(
                                "  {}-{}.x86_64 [simulated]\n",
                                spec.name, spec.version
                            ));
                        }
                    }
                    out.push_str("Complete!\n");
                    CommandOutput::ok(out)
                }
                Err(_) => CommandOutput::err(format!("No match for argument: {}\n", p), 1),
            }
        }
        "remove" => {
            let Some(p) = clean.get(1) else {
                return CommandOutput::err("dnf remove: missing package name\n", 1);
            };
            match session.packages.remove_safe(p, false) {
                Ok(ver) => {
                    let root = UserContext::root();
                    let _ = session
                        .vfs
                        .remove_file("/", &format!("/usr/bin/{}", p), &root);
                    CommandOutput::ok(format!(
                        "Removed:\n  {}-{}.x86_64 [simulated]\nComplete!\n",
                        p, ver
                    ))
                }
                Err(msg) => CommandOutput::err(format!("Error: {}\n", msg), 1),
            }
        }
        "search" => {
            let q = clean.get(1).copied().unwrap_or("");
            let mut out = String::new();
            for p in session.packages.search(q) {
                out.push_str(&format!("{}.x86_64 : {}\n", p.name, p.description));
            }
            CommandOutput::ok(out)
        }
        "list" => {
            let mut out = String::from("Installed Packages\n");
            for (k, v) in &session.packages.installed {
                out.push_str(&format!("{:<24} {:<16} @fedora\n", k, v));
            }
            CommandOutput::ok(out)
        }
        other => CommandOutput::err(format!("No such command: {}\n", other), 1),
    }
}
