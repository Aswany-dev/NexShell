use nexshell_vfs::UserContext;

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::network_sim::{broadcast_for, netmask_for_prefix, parse_ipv4};
use crate::runtime::{find_lab_host, lab_hosts};
use crate::ShellSession;

fn read_etc_hosts(session: &ShellSession) -> Option<String> {
    let root = UserContext::root();
    session.vfs.read_to_string("/", "/etc/hosts", &root).ok()
}

/// Simulated `curl` — never opens real outbound sockets.
pub fn cmd_curl(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut head_only = false;
    let mut verbose = false;
    let mut output_file: Option<String> = None;
    let mut url: Option<String> = None;
    let mut method = "GET".to_string();
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-I" | "--head" => head_only = true,
            "-s" | "--silent" | "-L" | "--location" => {}
            "-v" | "--verbose" => verbose = true,
            "-X" => {
                if let Some(m) = args.get(i + 1) {
                    method = m.to_uppercase();
                    i += 1;
                }
            }
            "-o" => {
                if let Some(f) = args.get(i + 1) {
                    output_file = Some(f.clone());
                    i += 1;
                }
            }
            "-H" | "-d" => {
                i += 1;
            }
            other if !other.starts_with('-') => url = Some(other.to_string()),
            _ => {}
        }
        i += 1;
    }

    let Some(target_url) = url else {
        return CommandOutput::err("curl: try 'man curl' for usage (simulated lab client)\n", 2);
    };

    let host_part = target_url
        .split("://")
        .nth(1)
        .unwrap_or(&target_url)
        .split('/')
        .next()
        .unwrap_or(&target_url)
        .split(':')
        .next()
        .unwrap_or(&target_url);

    let (status, content_type, body) = if target_url.contains("localhost")
        || target_url.contains("127.0.0.1")
    {
        if !session.network.is_iface_up("lo") {
            return CommandOutput::err(
                "curl: (7) Failed to connect to localhost port 80: Network unreachable (lo is down)\n",
                7,
            );
        }
        if !session.network.is_incoming_port_allowed(80, "tcp") {
            return CommandOutput::err(
                "curl: (7) Failed to connect to localhost port 80: Blocked by simulated firewall (check 'sudo ufw status')\n",
                7,
            );
        }
        let nginx_up = session
            .services
            .units
            .get("nginx.service")
            .is_some_and(|u| u.active);
        if !nginx_up {
            return CommandOutput::err(
                "curl: (7) Failed to connect to localhost port 80: Connection refused (hint: check 'systemctl status nginx')\n",
                7,
            );
        }
        let html = session
            .vfs
            .read_to_string("/", "/var/www/html/index.html", &session.user)
            .unwrap_or_else(|_| "<h1>Welcome to nginx!</h1>\n".to_string());
        ("200 OK", "text/html; charset=utf-8", html)
    } else {
        let etc_hosts = read_etc_hosts(session);
        let ip = match session
            .network
            .resolve_host(host_part, etc_hosts.as_deref())
        {
            Ok(ip) => ip,
            Err(err) => {
                return CommandOutput::err(
                    format!(
                        "curl: (6) Could not resolve host: {} ({})\n",
                        host_part, err
                    ),
                    6,
                );
            }
        };
        if let Err(err) = session.network.check_reachability(&ip) {
            return CommandOutput::err(
                format!(
                    "curl: (7) Failed to connect to {} ({}): {}\n",
                    host_part, ip, err
                ),
                7,
            );
        }
        if target_url.contains("api.nexshell.local") {
            (
                "200 OK",
                "application/json",
                "{\n  \"service\": \"nexshell-api\",\n  \"status\": \"healthy\",\n  \"simulated\": true,\n  \"version\": \"1.0.0\"\n}\n".to_string(),
            )
        } else {
            (
                "200 OK",
                "text/html; charset=utf-8",
                format!(
                    "<!doctype html>\n<html><head><title>Simulated Response</title></head>\n<body><h1>NexShell Simulated HTTP ({})</h1><p>No live external request was sent.</p></body></html>\n",
                    target_url
                ),
            )
        }
    };

    let headers = format!(
        "HTTP/1.1 {}\r\nServer: nginx/1.26.1 (NexShell-Sim)\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-NexShell-Simulated: true\r\n",
        status, content_type, body.len()
    );

    if let Some(f) = output_file {
        let abs = resolve_arg_path(session, &f);
        if let Err(e) = session
            .vfs
            .write_file("/", &abs, body.as_bytes(), &session.user)
        {
            return CommandOutput::err(format!("curl: {}\n", e), 23);
        }
        session
            .processes
            .record_net_activity("curl", &target_url, body.len() as u64 + 180, 128);
        return CommandOutput::ok(format!(
            "Saved simulated response ({} bytes) to {}\n",
            body.len(),
            f
        ));
    }

    session
        .processes
        .record_net_activity("curl", &target_url, body.len() as u64 + 180, 128);

    if head_only {
        CommandOutput::ok(headers)
    } else if verbose {
        CommandOutput::mixed(
            body,
            format!(
                "> {} {}\n< {}\n",
                method,
                target_url,
                headers.replace('\r', "")
            ),
            0,
        )
    } else {
        CommandOutput::ok(body)
    }
}

/// Simulated `wget` saving educational fixture content into the VFS.
pub fn cmd_wget(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut out_file: Option<String> = None;
    let mut quiet = false;
    let mut url: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-O" => {
                out_file = args.get(i + 1).cloned();
                i += 1;
            }
            "-q" => quiet = true,
            "-P" => {
                i += 1;
            }
            other if !other.starts_with('-') => url = Some(other.to_string()),
            _ => {}
        }
        i += 1;
    }
    let Some(u) = url else {
        return CommandOutput::err("wget: missing URL\n", 1);
    };
    let name = out_file.unwrap_or_else(|| {
        u.rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("index.html")
            .to_string()
    });
    let payload = format!(
        "# Simulated download from {}\nstatus=ok\nsimulated=true\n",
        u
    );
    let abs = resolve_arg_path(session, &name);
    if let Err(e) = session
        .vfs
        .write_file("/", &abs, payload.as_bytes(), &session.user)
    {
        return CommandOutput::err(format!("wget: {}\n", e), 1);
    }
    session
        .processes
        .record_net_activity("wget", &u, payload.len() as u64 + 240, 140);
    if quiet {
        CommandOutput::ok_empty()
    } else {
        CommandOutput::ok(format!(
            "--2026-12-25 12:00:00--  {}\nHTTP request sent, awaiting simulated response... 200 OK\nSaving to: '{}'\n\n'{}' saved [{} bytes] (simulated)\n",
            u, name, name, payload.len()
        ))
    }
}

/// Simulated `ssh` connecting to predefined benign lab hosts.
pub fn cmd_ssh(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("usage: ssh user@hostname [command]\nAvailable lab hosts: web-prod.local, db-internal.local\n", 255);
    };
    let (user, host) = match target.split_once('@') {
        Some((u, h)) => (u, h),
        None => (session.user.username.as_str(), target.as_str()),
    };
    let Some(info) = find_lab_host(host) else {
        return CommandOutput::err(
            format!(
                "ssh: Could not resolve hostname {}: Name or service not known\nTip: Simulated lab hosts are web-prod.local (10.10.0.5) and db-internal.local (10.10.0.10).\n",
                host
            ),
            255,
        );
    };
    session
        .processes
        .record_net_activity("ssh", info.hostname, 1240, 640);
    CommandOutput::ok(format!(
        "Simulated SSH connection authenticated as '{}@{}' ({})\nBanner: {}\nNote: NexShell does not open real network SSH connections. Try 'cat /etc/hosts' to view lab hosts.\n",
        user, info.hostname, info.ip, info.banner
    ))
}

pub fn cmd_ping(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut count = 4usize;
    let mut host = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-c" {
            if let Some(n) = args.get(i + 1) {
                count = n.parse().unwrap_or(4).min(10);
                i += 1;
            }
        } else if !args[i].starts_with('-') {
            host = Some(args[i].as_str());
        }
        i += 1;
    }
    let Some(target) = host else {
        return CommandOutput::err("ping: usage: ping [-c count] destination\n", 2);
    };
    let etc_hosts = read_etc_hosts(session);
    let ip = match session.network.resolve_host(target, etc_hosts.as_deref()) {
        Ok(ip) => ip,
        Err(err) => {
            return CommandOutput::err(format!("ping: {}: {}\n", target, err), 2);
        }
    };
    if let Err(err) = session.network.check_reachability(&ip) {
        return CommandOutput::err(format!("ping: connect: {}\n", err), 1);
    }

    let mut out = format!(
        "PING {} ({}) 56(84) bytes of data. [simulated]\n",
        target, ip
    );
    for seq in 1..=count {
        out.push_str(&format!(
            "64 bytes from {}: icmp_seq={} ttl=64 time={:.2} ms\n",
            ip,
            seq,
            0.35 + (seq as f64) * 0.08
        ));
    }
    out.push_str(&format!(
        "\n--- {} ping statistics ---\n{} packets transmitted, {} received, 0% packet loss, simulated RTT avg 0.51 ms\n",
        target, count, count
    ));
    let bytes = (count as u64) * 84;
    session
        .processes
        .record_net_activity("ping", target, bytes, bytes);
    CommandOutput::ok(out)
}

pub fn cmd_traceroute(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("traceroute: usage: traceroute <host>\n", 2);
    };
    let etc_hosts = read_etc_hosts(session);
    let ip = match session.network.resolve_host(target, etc_hosts.as_deref()) {
        Ok(ip) => ip,
        Err(err) => {
            return CommandOutput::err(format!("traceroute: {}: {}\n", target, err), 2);
        }
    };
    let hops = match session.network.check_reachability(&ip) {
        Ok(h) => h,
        Err(err) => {
            return CommandOutput::err(format!("traceroute to {} ({}): {}\n", target, ip, err), 1);
        }
    };
    let mut out = format!(
        "traceroute to {} ({}), 30 hops max, 60 byte packets [simulated]\n",
        target, ip
    );
    for (idx, hop) in hops.iter().enumerate() {
        let ms = 0.42 + (idx as f64) * 1.15;
        out.push_str(&format!(
            " {:>2}  {} ({})  {:.3} ms  {:.3} ms  {:.3} ms\n",
            idx + 1,
            hop,
            hop,
            ms,
            ms + 0.07,
            ms + 0.03
        ));
    }
    session
        .processes
        .record_net_activity("traceroute", target, 180, 180);
    CommandOutput::ok(out)
}

pub fn cmd_ip(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let sub = args.first().map(String::as_str).unwrap_or("addr");
    if sub.starts_with('r') {
        let op = args.get(1).map(String::as_str).unwrap_or("show");
        match op {
            "add" => {
                if !session.user.is_root() {
                    return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
                }
                let Some(dest) = args.get(2) else {
                    return CommandOutput::err(
                        "Usage: ip route add <dest> via <gw> [dev <iface>]\n",
                        1,
                    );
                };
                let gw_idx = args.iter().position(|a| a == "via");
                let dev_idx = args.iter().position(|a| a == "dev");
                let gw = gw_idx.and_then(|i| args.get(i + 1)).cloned();
                let dev = dev_idx
                    .and_then(|i| args.get(i + 1))
                    .cloned()
                    .unwrap_or_else(|| "eth0".into());
                if session.network.iface(&dev).is_none() {
                    return CommandOutput::err(format!("Cannot find device \"{}\"\n", dev), 1);
                }
                session
                    .network
                    .routes
                    .retain(|r| !(r.destination == *dest && r.dev == dev));
                session.network.routes.push(crate::network_sim::RouteEntry {
                    destination: dest.clone(),
                    gateway: gw,
                    dev,
                    proto: "static".into(),
                    scope: None,
                    src: None,
                });
                CommandOutput::ok_empty()
            }
            "del" | "delete" => {
                if !session.user.is_root() {
                    return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
                }
                let Some(dest) = args.get(2) else {
                    return CommandOutput::err("Usage: ip route del <dest>\n", 1);
                };
                let before = session.network.routes.len();
                session.network.routes.retain(|r| r.destination != *dest);
                if session.network.routes.len() == before {
                    CommandOutput::err("RTNETLINK answers: No such process\n", 2)
                } else {
                    CommandOutput::ok_empty()
                }
            }
            _ => {
                let mut out = String::new();
                for r in &session.network.routes {
                    if let Some(gw) = &r.gateway {
                        out.push_str(&format!(
                            "{} via {} dev {} proto {}\n",
                            r.destination, gw, r.dev, r.proto
                        ));
                    } else {
                        out.push_str(&format!(
                            "{} dev {} proto {} scope {} src {}\n",
                            r.destination,
                            r.dev,
                            r.proto,
                            r.scope.as_deref().unwrap_or("link"),
                            r.src.as_deref().unwrap_or("")
                        ));
                    }
                }
                CommandOutput::ok(out)
            }
        }
    } else if sub.starts_with('l') {
        let op = args.get(1).map(String::as_str).unwrap_or("show");
        if op == "set" {
            if !session.user.is_root() {
                return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
            }
            let Some(dev) = args.get(2) else {
                return CommandOutput::err("Usage: ip link set <iface> up|down\n", 1);
            };
            let Some(state_arg) = args.get(3).map(|s| s.to_ascii_lowercase()) else {
                return CommandOutput::err("Usage: ip link set <iface> up|down\n", 1);
            };
            let Some(iface) = session.network.iface_mut(dev) else {
                return CommandOutput::err(format!("Cannot find device \"{}\"\n", dev), 1);
            };
            match state_arg.as_str() {
                "up" => {
                    iface.state = if dev == "lo" {
                        "UNKNOWN".into()
                    } else {
                        "UP".into()
                    };
                    let mut flags: Vec<&str> = iface.flags.split(',').collect();
                    if !flags.contains(&"UP") {
                        flags.push("UP");
                    }
                    iface.flags = flags.join(",");
                }
                "down" => {
                    iface.state = "DOWN".into();
                    let flags: Vec<&str> = iface
                        .flags
                        .split(',')
                        .filter(|f| *f != "UP" && *f != "LOWER_UP")
                        .collect();
                    iface.flags = flags.join(",");
                }
                _ => {
                    return CommandOutput::err("Usage: ip link set <iface> up|down\n", 1);
                }
            }
            let root = UserContext::root();
            let oper = if state_arg == "up" { "up\n" } else { "down\n" };
            let _ = session
                .vfs
                .create_sys_file(&format!("/sys/class/net/{}/operstate", dev), oper);
            let _ = root;
            CommandOutput::ok_empty()
        } else {
            let mut out = String::new();
            for iface in &session.network.interfaces {
                out.push_str(&format!(
                    "{}: {}: <{}> mtu {} state {}\n",
                    iface.index, iface.name, iface.flags, iface.mtu, iface.state
                ));
            }
            CommandOutput::ok(out)
        }
    } else {
        let op = args.get(1).map(String::as_str).unwrap_or("show");
        match op {
            "add" => {
                if !session.user.is_root() {
                    return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
                }
                let Some(cidr) = args.get(2) else {
                    return CommandOutput::err("Usage: ip addr add <ip>/<prefix> dev <iface>\n", 1);
                };
                let Some(dev_idx) = args.iter().position(|a| a == "dev") else {
                    return CommandOutput::err("Usage: ip addr add <ip>/<prefix> dev <iface>\n", 1);
                };
                let Some(dev) = args.get(dev_idx + 1) else {
                    return CommandOutput::err("Missing device name after dev\n", 1);
                };
                let (ip_str, pref) = match cidr.split_once('/') {
                    Some((ip, p)) => (ip, p.parse::<u8>().unwrap_or(24).min(32)),
                    None => (cidr.as_str(), 24),
                };
                if parse_ipv4(ip_str).is_none() {
                    return CommandOutput::err(
                        format!("Error: invalid IPv4 address '{}'\n", ip_str),
                        1,
                    );
                }
                let brd = broadcast_for(ip_str, pref);
                let Some(iface) = session.network.iface_mut(dev) else {
                    return CommandOutput::err(format!("Cannot find device \"{}\"\n", dev), 1);
                };
                iface.ip = Some(ip_str.to_string());
                iface.prefix_len = pref;
                iface.broadcast = if dev == "lo" { None } else { brd };
                session.network.sync_connected_route(dev);
                CommandOutput::ok_empty()
            }
            "del" | "delete" => {
                if !session.user.is_root() {
                    return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
                }
                let Some(dev_idx) = args.iter().position(|a| a == "dev") else {
                    return CommandOutput::err("Usage: ip addr del <ip>/<prefix> dev <iface>\n", 1);
                };
                let Some(dev) = args.get(dev_idx + 1) else {
                    return CommandOutput::err("Missing device name after dev\n", 1);
                };
                let Some(iface) = session.network.iface_mut(dev) else {
                    return CommandOutput::err(format!("Cannot find device \"{}\"\n", dev), 1);
                };
                iface.ip = None;
                iface.broadcast = None;
                session.network.sync_connected_route(dev);
                CommandOutput::ok_empty()
            }
            "flush" => {
                if !session.user.is_root() {
                    return CommandOutput::err("RTNETLINK answers: Operation not permitted\n", 2);
                }
                let Some(dev_idx) = args.iter().position(|a| a == "dev") else {
                    return CommandOutput::err("Usage: ip addr flush dev <iface>\n", 1);
                };
                let Some(dev) = args.get(dev_idx + 1) else {
                    return CommandOutput::err("Missing device name after dev\n", 1);
                };
                let Some(iface) = session.network.iface_mut(dev) else {
                    return CommandOutput::err(format!("Cannot find device \"{}\"\n", dev), 1);
                };
                iface.ip = None;
                iface.broadcast = None;
                session.network.sync_connected_route(dev);
                CommandOutput::ok_empty()
            }
            _ => {
                let mut out = String::new();
                for iface in &session.network.interfaces {
                    let link_type = if iface.name == "lo" {
                        "loopback"
                    } else {
                        "ether"
                    };
                    let link_brd = if iface.name == "lo" {
                        "00:00:00:00:00:00"
                    } else {
                        "ff:ff:ff:ff:ff:ff"
                    };
                    out.push_str(&format!(
                        "{}: {}: <{}> mtu {} state {}\n",
                        iface.index, iface.name, iface.flags, iface.mtu, iface.state
                    ));
                    out.push_str(&format!(
                        "link/{} {} brd {}\n",
                        link_type, iface.mac, link_brd
                    ));
                    if let Some(ip) = &iface.ip {
                        if let Some(brd) = &iface.broadcast {
                            out.push_str(&format!(
                                "inet {}/{} brd {} scope {} {}\n",
                                ip, iface.prefix_len, brd, iface.scope, iface.name
                            ));
                        } else {
                            out.push_str(&format!(
                                "inet {}/{} scope {} {}\n",
                                ip, iface.prefix_len, iface.scope, iface.name
                            ));
                        }
                    }
                }
                CommandOutput::ok(out)
            }
        }
    }
}

pub fn cmd_ifconfig(session: &ShellSession) -> CommandOutput {
    let mut out = String::new();
    for iface in session.network.interfaces.iter().rev() {
        out.push_str(&format!(
            "{}: flags=<{}>  mtu {}\n",
            iface.name, iface.flags, iface.mtu
        ));
        if let Some(ip) = &iface.ip {
            let mask_u32 = netmask_for_prefix(iface.prefix_len);
            let mask = format!(
                "{}.{}.{}.{}",
                (mask_u32 >> 24) & 0xff,
                (mask_u32 >> 16) & 0xff,
                (mask_u32 >> 8) & 0xff,
                mask_u32 & 0xff
            );
            if let Some(brd) = &iface.broadcast {
                out.push_str(&format!(
                    "        inet {}  netmask {}  broadcast {}\n",
                    ip, mask, brd
                ));
            } else {
                out.push_str(&format!("        inet {}  netmask {}\n", ip, mask));
            }
        }
        if iface.name != "lo" {
            out.push_str(&format!(
                "        ether {}  (simulated interface)\n",
                iface.mac
            ));
        }
        out.push('\n');
    }
    CommandOutput::ok(out)
}

pub fn cmd_ufw(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(sub) = args.first().map(|s| s.to_ascii_lowercase()) else {
        return CommandOutput::err(
            "Usage: ufw status [numbered] | enable | disable | allow <port[/proto]> | deny <port[/proto]> | delete <num> | default allow|deny incoming|outgoing\n",
            1,
        );
    };
    match sub.as_str() {
        "status" => {
            if !session.network.firewall.enabled {
                return CommandOutput::ok("Status: inactive\n");
            }
            let numbered = args.get(1).is_some_and(|a| a == "numbered");
            let mut out = format!(
                "Status: active\nDefault: {} (incoming), {} (outgoing)\n\n",
                session.network.firewall.default_incoming,
                session.network.firewall.default_outgoing
            );
            if numbered {
                for (idx, r) in session.network.firewall.rules.iter().enumerate() {
                    out.push_str(&format!(
                        "[ {:>2}] {}/{:<10} {:<10} {}\n",
                        idx + 1,
                        r.port,
                        r.proto,
                        format!("{} {}", r.action.to_uppercase(), r.direction.to_uppercase()),
                        r.comment
                    ));
                }
            } else {
                out.push_str("To                         Action      From\n--                         ------      ----\n");
                for r in &session.network.firewall.rules {
                    out.push_str(&format!(
                        "{}/{:<22} {:<11} Anywhere\n",
                        r.port,
                        r.proto,
                        format!("{} {}", r.action.to_uppercase(), r.direction.to_uppercase())
                    ));
                }
            }
            CommandOutput::ok(out)
        }
        "enable" | "disable" => {
            if !session.user.is_root() {
                return CommandOutput::err("ERROR: You need to be root to run this script\n", 1);
            }
            let en = sub == "enable";
            session.network.firewall.enabled = en;
            CommandOutput::ok(if en {
                "Firewall is active and enabled on system startup [simulated]\n"
            } else {
                "Firewall stopped and disabled on system startup [simulated]\n"
            })
        }
        "allow" | "deny" => {
            if !session.user.is_root() {
                return CommandOutput::err("ERROR: You need to be root to run this script\n", 1);
            }
            let Some(spec) = args.get(1) else {
                return CommandOutput::err(format!("ERROR: missing port for 'ufw {}'\n", sub), 1);
            };
            let (port_str, proto) = match spec.split_once('/') {
                Some((p, pr)) => (p, pr.to_ascii_lowercase()),
                None => (spec.as_str(), "tcp".to_string()),
            };
            let Ok(port) = port_str.parse::<u16>() else {
                return CommandOutput::err(format!("ERROR: invalid port '{}'\n", port_str), 1);
            };
            session
                .network
                .add_firewall_rule("in", &sub, port, &proto, "User rule");
            CommandOutput::ok(format!(
                "Rule updated: {} {}/{} [simulated]\n",
                sub, port, proto
            ))
        }
        "delete" => {
            if !session.user.is_root() {
                return CommandOutput::err("ERROR: You need to be root to run this script\n", 1);
            }
            let Some(num_str) = args.get(1) else {
                return CommandOutput::err("ERROR: specify rule number to delete\n", 1);
            };
            let Ok(num) = num_str.parse::<usize>() else {
                return CommandOutput::err("ERROR: invalid rule number\n", 1);
            };
            if num == 0 || num > session.network.firewall.rules.len() {
                return CommandOutput::err("ERROR: Could not find rule number\n", 1);
            }
            let removed = session.network.firewall.rules.remove(num - 1);
            CommandOutput::ok(format!(
                "Deleted rule {} ({}/{})\n",
                num, removed.port, removed.proto
            ))
        }
        "default" => {
            if !session.user.is_root() {
                return CommandOutput::err("ERROR: You need to be root to run this script\n", 1);
            }
            let Some(policy) = args.get(1).map(|s| s.to_ascii_lowercase()) else {
                return CommandOutput::err("Usage: ufw default allow|deny incoming|outgoing\n", 1);
            };
            let dir = args
                .get(2)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "incoming".into());
            if policy != "allow" && policy != "deny" {
                return CommandOutput::err("ERROR: policy must be allow or deny\n", 1);
            }
            if dir == "outgoing" {
                session.network.firewall.default_outgoing = policy.clone();
            } else {
                session.network.firewall.default_incoming = policy.clone();
            }
            CommandOutput::ok(format!("Default {} policy changed to '{}'\n", dir, policy))
        }
        other => CommandOutput::err(format!("ERROR: unknown ufw subcommand '{}'\n", other), 1),
    }
}

pub fn cmd_ss(session: &ShellSession, _args: &[String]) -> CommandOutput {
    let mut out = String::from(
        "Netid  State   Recv-Q  Send-Q  Local Address:Port   Peer Address:Port  Process\n",
    );
    for u in session.services.units.values() {
        if u.active {
            if let Some((port, proto)) = &u.listen_port {
                let pid = u.main_pid.unwrap_or(0);
                out.push_str(&format!(
                    "{:<6} LISTEN  0       128     0.0.0.0:{:<12} 0.0.0.0:*          users:((\"{}\",pid={}))\n",
                    proto,
                    port,
                    u.name.trim_end_matches(".service"),
                    pid
                ));
            }
        }
    }
    CommandOutput::ok(out)
}

pub fn cmd_dig(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let domain = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(String::as_str)
        .unwrap_or("web-prod.local");
    let etc_hosts = read_etc_hosts(session);
    let ip = match session.network.resolve_host(domain, etc_hosts.as_deref()) {
        Ok(ip) => ip,
        Err(err) => {
            return CommandOutput::err(
                format!(
                    ";; connection timed out; no servers could be reached ({})\n",
                    err
                ),
                9,
            );
        }
    };
    let dns = session
        .network
        .dns_servers
        .first()
        .map(String::as_str)
        .unwrap_or("none");
    session.processes.record_net_activity("dig", domain, 96, 64);
    CommandOutput::ok(format!(
        "; <<>> NexShell simulated dig <<>> {}\n;; SERVER: {}#53\n;; ANSWER SECTION:\n{}.\t\t300\tIN\tA\t{}\n;; Query time: 2 msec (simulated)\n",
        domain, dns, domain, ip
    ))
}

pub fn cmd_nslookup(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let domain = args.first().map(String::as_str).unwrap_or("web-prod.local");
    let etc_hosts = read_etc_hosts(session);
    let ip = match session.network.resolve_host(domain, etc_hosts.as_deref()) {
        Ok(ip) => ip,
        Err(err) => {
            return CommandOutput::err(format!(";; connection timed out; {}\n", err), 1);
        }
    };
    let dns = session
        .network
        .dns_servers
        .first()
        .map(String::as_str)
        .unwrap_or("none");
    session
        .processes
        .record_net_activity("nslookup", domain, 88, 60);
    CommandOutput::ok(format!(
        "Server:\t\t{} (simulated)\nAddress:\t{}#53\n\nName:\t{}\nAddress: {}\n",
        dns, dns, domain, ip
    ))
}

/// Strictly benign educational port-inspector over predefined local lab hosts only.
pub fn cmd_nmap(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        let hosts: Vec<&str> = lab_hosts().iter().map(|h| h.hostname).collect();
        return CommandOutput::err(
            format!(
                "nmap (simulated lab only): specify target: {}\n",
                hosts.join(", ")
            ),
            1,
        );
    };
    let Some(host) = find_lab_host(target) else {
        return CommandOutput::err(
            format!(
                "nmap (simulated safety guard): '{}' is not an authorized local lab target.\nValid targets: web-prod.local (10.10.0.5), db-internal.local (10.10.0.10), api.nexshell.local (10.10.0.20)\n",
                target
            ),
            1,
        );
    };
    let mut out = format!(
        "Starting Nmap 7.95-sim (NexShell Educational Lab — NO live packets sent)\nNmap scan report for {} ({})\nHost is up (0.0004s latency).\nPORT      STATE SERVICE    VERSION\n",
        host.hostname, host.ip
    );
    for (port, svc, ver) in host.open_ports {
        out.push_str(&format!(
            "{:<9} open  {:<10} {}\n",
            format!("{}/tcp", port),
            svc,
            ver
        ));
    }
    out.push_str("Nmap done: 1 simulated lab host scanned.\n");
    session
        .processes
        .record_net_activity("nmap", host.hostname, 512, 320);
    CommandOutput::ok(out)
}
