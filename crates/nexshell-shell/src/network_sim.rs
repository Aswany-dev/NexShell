use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetInterface {
    pub index: u32,
    pub name: String,
    pub flags: String,
    pub mtu: u32,
    pub state: String,
    pub mac: String,
    pub ip: Option<String>,
    pub prefix_len: u8,
    pub broadcast: Option<String>,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RouteEntry {
    pub destination: String,
    pub gateway: Option<String>,
    pub dev: String,
    pub proto: String,
    pub scope: Option<String>,
    pub src: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirewallRule {
    pub id: u32,
    pub direction: String,
    pub action: String,
    pub port: u16,
    pub proto: String,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirewallState {
    pub enabled: bool,
    pub default_incoming: String,
    pub default_outgoing: String,
    pub rules: Vec<FirewallRule>,
    #[serde(default)]
    pub next_rule_id: u32,
}

impl Default for FirewallState {
    fn default() -> Self {
        Self {
            enabled: true,
            default_incoming: "deny".into(),
            default_outgoing: "allow".into(),
            rules: vec![
                FirewallRule {
                    id: 1,
                    direction: "in".into(),
                    action: "allow".into(),
                    port: 22,
                    proto: "tcp".into(),
                    comment: "OpenSSH".into(),
                },
                FirewallRule {
                    id: 2,
                    direction: "in".into(),
                    action: "allow".into(),
                    port: 80,
                    proto: "tcp".into(),
                    comment: "HTTP".into(),
                },
            ],
            next_rule_id: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetworkState {
    pub interfaces: Vec<NetInterface>,
    pub routes: Vec<RouteEntry>,
    pub dns_servers: Vec<String>,
    pub dns_records: BTreeMap<String, String>,
    pub firewall: FirewallState,
}

impl Default for NetworkState {
    fn default() -> Self {
        let mut dns_records = BTreeMap::new();
        dns_records.insert("web-prod.local".into(), "10.10.0.5".into());
        dns_records.insert("db-internal.local".into(), "10.10.0.10".into());
        dns_records.insert("api.nexshell.local".into(), "10.10.0.20".into());
        dns_records.insert("bastion.local".into(), "10.10.0.25".into());
        dns_records.insert("gateway.local".into(), "10.10.0.1".into());
        dns_records.insert("localhost".into(), "127.0.0.1".into());

        Self {
            interfaces: vec![
                NetInterface {
                    index: 1,
                    name: "lo".into(),
                    flags: "LOOPBACK,UP,LOWER_UP".into(),
                    mtu: 65536,
                    state: "UNKNOWN".into(),
                    mac: "00:00:00:00:00:00".into(),
                    ip: Some("127.0.0.1".into()),
                    prefix_len: 8,
                    broadcast: None,
                    scope: "host".into(),
                },
                NetInterface {
                    index: 2,
                    name: "eth0".into(),
                    flags: "BROADCAST,MULTICAST,UP,LOWER_UP".into(),
                    mtu: 1500,
                    state: "UP".into(),
                    mac: "02:42:ac:11:00:02".into(),
                    ip: Some("10.10.0.2".into()),
                    prefix_len: 24,
                    broadcast: Some("10.10.0.255".into()),
                    scope: "global".into(),
                },
            ],
            routes: vec![
                RouteEntry {
                    destination: "default".into(),
                    gateway: Some("10.10.0.1".into()),
                    dev: "eth0".into(),
                    proto: "static".into(),
                    scope: None,
                    src: None,
                },
                RouteEntry {
                    destination: "10.10.0.0/24".into(),
                    gateway: None,
                    dev: "eth0".into(),
                    proto: "kernel".into(),
                    scope: Some("link".into()),
                    src: Some("10.10.0.2".into()),
                },
            ],
            dns_servers: vec!["10.10.0.1".into()],
            dns_records,
            firewall: FirewallState::default(),
        }
    }
}

pub fn parse_ipv4(raw: &str) -> Option<u32> {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = 0u32;
    for p in parts {
        let octet: u8 = p.parse().ok()?;
        out = (out << 8) | u32::from(octet);
    }
    Some(out)
}

pub fn format_ipv4(val: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (val >> 24) & 0xff,
        (val >> 16) & 0xff,
        (val >> 8) & 0xff,
        val & 0xff
    )
}

pub fn netmask_for_prefix(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else if prefix >= 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix)
    }
}

pub fn broadcast_for(ip: &str, prefix: u8) -> Option<String> {
    let addr = parse_ipv4(ip)?;
    let mask = netmask_for_prefix(prefix);
    Some(format_ipv4(addr | !mask))
}

pub fn network_cidr(ip: &str, prefix: u8) -> Option<String> {
    let addr = parse_ipv4(ip)?;
    let mask = netmask_for_prefix(prefix);
    Some(format!("{}/{}", format_ipv4(addr & mask), prefix))
}

pub fn same_subnet(ip_a: &str, ip_b: &str, prefix: u8) -> bool {
    let (Some(a), Some(b)) = (parse_ipv4(ip_a), parse_ipv4(ip_b)) else {
        return false;
    };
    let mask = netmask_for_prefix(prefix);
    (a & mask) == (b & mask)
}

fn ip_in_cidr(ip: &str, cidr: &str) -> bool {
    if cidr == "default" {
        return true;
    }
    let Some((net_str, pref_str)) = cidr.split_once('/') else {
        return cidr == ip;
    };
    let Ok(prefix) = pref_str.parse::<u8>() else {
        return false;
    };
    same_subnet(ip, net_str, prefix)
}

impl NetworkState {
    pub fn iface(&self, name: &str) -> Option<&NetInterface> {
        self.interfaces.iter().find(|i| i.name == name)
    }

    pub fn iface_mut(&mut self, name: &str) -> Option<&mut NetInterface> {
        self.interfaces.iter_mut().find(|i| i.name == name)
    }

    pub fn is_iface_up(&self, name: &str) -> bool {
        self.iface(name)
            .is_some_and(|i| i.state == "UP" || i.flags.split(',').any(|f| f == "UP"))
    }

    /// Recomputes the connected kernel route for `iface_name` after an IP/CIDR change.
    pub fn sync_connected_route(&mut self, iface_name: &str) {
        self.routes
            .retain(|r| !(r.proto == "kernel" && r.dev == iface_name));
        let Some(iface) = self.iface(iface_name).cloned() else {
            return;
        };
        if let Some(ip) = iface.ip {
            if let Some(cidr) = network_cidr(&ip, iface.prefix_len) {
                self.routes.push(RouteEntry {
                    destination: cidr,
                    gateway: None,
                    dev: iface_name.to_string(),
                    proto: "kernel".into(),
                    scope: Some("link".into()),
                    src: Some(ip),
                });
            }
        }
    }

    /// Checks whether `target_ip` is reachable via active interfaces and routes, returning hops on success.
    pub fn check_reachability(&self, target_ip: &str) -> Result<Vec<String>, String> {
        let Some(addr) = parse_ipv4(target_ip) else {
            return Err(format!("Invalid IPv4 address '{}'", target_ip));
        };
        // Loopback
        if (addr >> 24) == 127 {
            if self.is_iface_up("lo") {
                return Ok(vec!["127.0.0.1".into()]);
            }
            return Err("Network is unreachable (loopback interface lo is down)".into());
        }

        // Direct connected subnet routes first
        for route in &self.routes {
            if route.gateway.is_none()
                && route.destination != "default"
                && ip_in_cidr(target_ip, &route.destination)
            {
                if let Some(iface) = self.iface(&route.dev) {
                    if self.is_iface_up(&route.dev) && iface.ip.is_some() {
                        return Ok(vec![target_ip.to_string()]);
                    }
                }
            }
        }

        // Specific static route or default route via gateway
        let mut candidates: Vec<&RouteEntry> = self
            .routes
            .iter()
            .filter(|r| r.gateway.is_some() && ip_in_cidr(target_ip, &r.destination))
            .collect();
        candidates.sort_by_key(|r| if r.destination == "default" { 1 } else { 0 });

        for route in candidates {
            let Some(gw) = route.gateway.as_deref() else {
                continue;
            };
            let Some(iface) = self.iface(&route.dev) else {
                continue;
            };
            if !self.is_iface_up(&route.dev) {
                continue;
            }
            let Some(local_ip) = iface.ip.as_deref() else {
                continue;
            };
            if !same_subnet(local_ip, gw, iface.prefix_len) {
                continue;
            }
            if gw == target_ip {
                return Ok(vec![gw.to_string()]);
            }
            return Ok(vec![
                gw.to_string(),
                "10.254.0.1".to_string(),
                target_ip.to_string(),
            ]);
        }

        Err("Network is unreachable".into())
    }

    /// Resolves `host` via IP literal, `/etc/hosts`, or reachable DNS server records.
    pub fn resolve_host(&self, host: &str, etc_hosts: Option<&str>) -> Result<String, String> {
        let trimmed = host.trim().trim_end_matches('.');
        if trimmed.is_empty() {
            return Err("Empty hostname".into());
        }
        if parse_ipv4(trimmed).is_some() {
            return Ok(trimmed.to_string());
        }
        let lower = trimmed.to_lowercase();
        if lower == "localhost" {
            return Ok("127.0.0.1".into());
        }

        // /etc/hosts overrides DNS
        if let Some(content) = etc_hosts {
            for line in content.lines() {
                let clean = line.split('#').next().unwrap_or("").trim();
                let mut parts = clean.split_whitespace();
                let Some(ip) = parts.next() else { continue };
                if parse_ipv4(ip).is_none() {
                    continue;
                }
                for alias in parts {
                    if alias.eq_ignore_ascii_case(&lower) {
                        return Ok(ip.to_string());
                    }
                }
            }
        }

        if self.dns_servers.is_empty() {
            return Err("Temporary failure in name resolution (no DNS servers configured)".into());
        }

        let dns_reachable = self
            .dns_servers
            .iter()
            .any(|srv| self.check_reachability(srv).is_ok());
        if !dns_reachable {
            return Err(format!(
                "Temporary failure in name resolution (DNS server {} unreachable)",
                self.dns_servers.join(", ")
            ));
        }

        if let Some(ip) = self.dns_records.get(&lower) {
            return Ok(ip.clone());
        }

        if self.check_reachability("93.184.216.34").is_ok() {
            Ok("93.184.216.34".into())
        } else {
            Err(format!("Could not resolve host '{}'", trimmed))
        }
    }

    pub fn is_incoming_port_allowed(&self, port: u16, proto: &str) -> bool {
        if !self.firewall.enabled {
            return true;
        }
        let p_low = proto.to_ascii_lowercase();
        for rule in &self.firewall.rules {
            if rule.direction == "in"
                && rule.port == port
                && (rule.proto == "any" || rule.proto.eq_ignore_ascii_case(&p_low))
            {
                return rule.action == "allow";
            }
        }
        self.firewall.default_incoming == "allow"
    }

    pub fn add_firewall_rule(
        &mut self,
        direction: &str,
        action: &str,
        port: u16,
        proto: &str,
        comment: &str,
    ) -> FirewallRule {
        let p_low = proto.to_ascii_lowercase();
        // Replace existing rule for same direction+port+proto so toggling allow/deny is deterministic
        self.firewall
            .rules
            .retain(|r| !(r.direction == direction && r.port == port && r.proto == p_low));
        let rule = FirewallRule {
            id: self.firewall.next_rule_id,
            direction: direction.to_string(),
            action: action.to_string(),
            port,
            proto: p_low,
            comment: comment.to_string(),
        };
        self.firewall.next_rule_id += 1;
        self.firewall.rules.push(rule.clone());
        rule
    }
}
