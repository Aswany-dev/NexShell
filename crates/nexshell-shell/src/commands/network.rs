use crate::commands::{resolve_arg_path, CommandOutput};
use crate::runtime::{find_lab_host, lab_hosts};
use crate::ShellSession;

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

    let (status, content_type, body) = if target_url.contains("api.nexshell.local") {
        (
            "200 OK",
            "application/json",
            "{\n  \"service\": \"nexshell-api\",\n  \"status\": \"healthy\",\n  \"simulated\": true,\n  \"version\": \"1.0.0\"\n}\n".to_string(),
        )
    } else if target_url.contains("localhost") || target_url.contains("127.0.0.1") {
        let nginx_up = session
            .services
            .units
            .get("nginx.service")
            .is_some_and(|u| u.active);
        if !nginx_up {
            return CommandOutput::err("curl: (7) Failed to connect to localhost port 80: Connection refused (hint: check 'systemctl status nginx')\n", 7);
        }
        let html = session
            .vfs
            .read_to_string("/", "/var/www/html/index.html", &session.user)
            .unwrap_or_else(|_| "<h1>Welcome to nginx!</h1>\n".to_string());
        ("200 OK", "text/html; charset=utf-8", html)
    } else {
        (
            "200 OK",
            "text/html; charset=utf-8",
            format!(
                "<!doctype html>\n<html><head><title>Simulated Response</title></head>\n<body><h1>NexShell Simulated HTTP ({})</h1><p>No live external request was sent.</p></body></html>\n",
                target_url
            ),
        )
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
    let ip = find_lab_host(target)
        .map(|h| h.ip)
        .unwrap_or(if target == "localhost" {
            "127.0.0.1"
        } else {
            "93.184.216.34"
        });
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

pub fn cmd_ip(_session: &ShellSession, args: &[String]) -> CommandOutput {
    let sub = args.first().map(String::as_str).unwrap_or("addr");
    if sub.starts_with('r') {
        CommandOutput::ok(
            "default via 10.10.0.1 dev eth0 proto static\n\
             10.10.0.0/24 dev eth0 proto kernel scope link src 10.10.0.2\n",
        )
    } else if sub.starts_with('l') {
        CommandOutput::ok(
            "1: lo: <LOOPBACK,UP,LOWER_UP> mtu 65536 state UNKNOWN\n\
             2: eth0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 state UP\n",
        )
    } else {
        CommandOutput::ok(
            "1: lo: <LOOPBACK,UP,LOWER_UP> mtu 65536 state UNKNOWN\n\
                 link/loopback 00:00:00:00:00:00 brd 00:00:00:00:00:00\n\
                 inet 127.0.0.1/8 scope host lo\n\
             2: eth0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 state UP\n\
                 link/ether 02:42:ac:11:00:02 brd ff:ff:ff:ff:ff:ff\n\
                 inet 10.10.0.2/24 brd 10.10.0.255 scope global eth0\n",
        )
    }
}

pub fn cmd_ifconfig(_session: &ShellSession) -> CommandOutput {
    CommandOutput::ok(
        "eth0: flags=4163<UP,BROADCAST,RUNNING,MULTICAST>  mtu 1500\n\
                 inet 10.10.0.2  netmask 255.255.255.0  broadcast 10.10.0.255\n\
                 ether 02:42:ac:11:00:02  (simulated interface)\n\n\
         lo: flags=73<UP,LOOPBACK,RUNNING>  mtu 65536\n\
                 inet 127.0.0.1  netmask 255.0.0.0\n",
    )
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
    let ip = find_lab_host(domain)
        .map(|h| h.ip)
        .unwrap_or("93.184.216.34");
    session.processes.record_net_activity("dig", domain, 96, 64);
    CommandOutput::ok(format!(
        "; <<>> NexShell simulated dig <<>> {}\n;; ANSWER SECTION:\n{}.\t\t300\tIN\tA\t{}\n;; Query time: 2 msec (simulated)\n",
        domain, domain, ip
    ))
}

pub fn cmd_nslookup(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let domain = args.first().map(String::as_str).unwrap_or("web-prod.local");
    let ip = find_lab_host(domain)
        .map(|h| h.ip)
        .unwrap_or("93.184.216.34");
    session
        .processes
        .record_net_activity("nslookup", domain, 88, 60);
    CommandOutput::ok(format!(
        "Server:\t\t10.10.0.1 (simulated)\nAddress:\t10.10.0.1#53\n\nName:\t{}\nAddress: {}\n",
        domain, ip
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
