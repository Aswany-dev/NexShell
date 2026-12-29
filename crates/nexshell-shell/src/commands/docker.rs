use std::collections::BTreeMap;

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::docker_sim::{
    normalize_image_ref, registry_catalog, DockerContainer, DockerImage, DockerNetwork,
    DockerVolume,
};
use crate::ShellSession;

pub fn cmd_docker(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    if args.is_empty() {
        return CommandOutput::err(
            "usage: docker <ps|images|pull|rmi|run|start|stop|rm|logs|exec|inspect|build|volume|network|compose> [args...]\nNote: Simulated container runtime — no host Docker daemon is used.\n",
            1,
        );
    }
    let sub = args[0].as_str();
    let rest = &args[1..];
    match sub {
        "ps" => docker_ps(session, rest),
        "images" => docker_images(session),
        "pull" => docker_pull(session, rest),
        "rmi" => docker_rmi(session, rest),
        "run" => docker_run(session, rest),
        "start" => docker_start(session, rest),
        "stop" => docker_stop(session, rest),
        "rm" => docker_rm(session, rest),
        "logs" => docker_logs(session, rest),
        "exec" => docker_exec(session, rest),
        "inspect" => docker_inspect(session, rest),
        "build" => docker_build(session, rest),
        "volume" => docker_volume(session, rest),
        "network" => docker_network(session, rest),
        "compose" => docker_compose(session, rest),
        "--version" | "version" => {
            CommandOutput::ok("NexShell Simulated Docker version 27.0.0-sim (no real daemon)\n")
        }
        other => CommandOutput::err(
            format!(
                "docker: '{}' is not a supported simulated docker command.\n",
                other
            ),
            1,
        ),
    }
}

fn docker_ps(session: &ShellSession, args: &[String]) -> CommandOutput {
    let show_all = args.iter().any(|a| a == "-a" || a == "--all");
    let mut out = String::from(
        "CONTAINER ID   IMAGE                COMMAND                 STATUS    PORTS               NAMES\n",
    );
    for c in &session.docker.containers {
        if !show_all && c.state != "running" {
            continue;
        }
        let status = if c.state == "running" { "Up" } else { "Exited" };
        let ports = if c.ports.is_empty() {
            "-".into()
        } else {
            c.ports.join(", ")
        };
        let cmd_short = if c.command.len() > 21 {
            format!("\"{}…\"", &c.command[..18])
        } else {
            format!("\"{}\"", c.command)
        };
        out.push_str(&format!(
            "{:<14} {:<20} {:<23} {:<9} {:<19} {}\n",
            c.id, c.image, cmd_short, status, ports, c.name
        ));
    }
    CommandOutput::ok(out)
}

fn docker_images(session: &ShellSession) -> CommandOutput {
    let mut out = String::from("REPOSITORY          TAG           IMAGE ID       SIZE\n");
    for img in &session.docker.images {
        let short_id = img
            .id
            .trim_start_matches("sha256:")
            .chars()
            .take(12)
            .collect::<String>();
        out.push_str(&format!(
            "{:<19} {:<13} {:<14} {}MB\n",
            img.repository, img.tag, short_id, img.size_mb
        ));
    }
    CommandOutput::ok(out)
}

fn docker_pull(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(raw_ref) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("docker pull requires an image name\n", 1);
    };
    let (repo, tag) = normalize_image_ref(raw_ref);
    if session
        .docker
        .images
        .iter()
        .any(|i| i.repository == repo && i.tag == tag)
    {
        return CommandOutput::ok(format!(
            "{}:{} is already present locally (simulated)\n",
            repo, tag
        ));
    }
    let Some(found) = registry_catalog()
        .into_iter()
        .find(|i| i.repository == repo && i.tag == tag)
    else {
        let available: Vec<String> = registry_catalog()
            .into_iter()
            .map(|i| i.ref_name())
            .collect();
        return CommandOutput::err(
            format!(
                "Error response from simulated registry: image '{}:{}' not found.\nAvailable images: {}\n",
                repo,
                tag,
                available.join(", ")
            ),
            1,
        );
    };
    let bytes = u64::from(found.size_mb) * 1024 * 1024;
    session
        .processes
        .record_net_activity("docker", &format!("{}:{}", repo, tag), bytes, 4096);
    let layers = found.layers.join(", ");
    session.docker.images.push(found);
    CommandOutput::ok(format!(
        "Pulling from simulated library/{}:{}\nDigest layers: {}\nStatus: Downloaded newer image for {}:{} (simulated)\n",
        repo, tag, layers, repo, tag
    ))
}

fn docker_rmi(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let force = args.iter().any(|a| a == "-f" || a == "--force");
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("docker rmi requires an image name or ID\n", 1);
    };
    let Some(img) = session.docker.find_image(target).cloned() else {
        return CommandOutput::err(format!("No such image: {}\n", target), 1);
    };
    let ref_name = img.ref_name();
    let in_use = session
        .docker
        .containers
        .iter()
        .any(|c| c.image == ref_name || c.image == *target);
    if in_use && !force {
        return CommandOutput::err(
            format!(
                "Error: image '{}' is referenced by a container (use -f to force removal)\n",
                ref_name
            ),
            1,
        );
    }
    session.docker.images.retain(|i| i.id != img.id);
    CommandOutput::ok(format!("Untagged: {}\nDeleted: {}\n", ref_name, img.id))
}

fn docker_run(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut detached = false;
    let mut custom_name: Option<String> = None;
    let mut ports = Vec::new();
    let mut env = BTreeMap::new();
    let mut mounts = Vec::new();
    let mut network = String::from("bridge");
    let mut image_ref: Option<String> = None;
    let mut cmd_parts = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if image_ref.is_some() {
            cmd_parts.push(args[i].clone());
            i += 1;
            continue;
        }
        match a {
            "-d" | "--detach" => detached = true,
            "--rm" | "-i" | "-t" | "-it" | "-ti" => {}
            "--name" => {
                if let Some(v) = args.get(i + 1) {
                    custom_name = Some(v.clone());
                    i += 1;
                }
            }
            "-p" | "--publish" => {
                if let Some(v) = args.get(i + 1) {
                    ports.push(v.clone());
                    i += 1;
                }
            }
            "-e" | "--env" => {
                if let Some(v) = args.get(i + 1) {
                    if let Some((k, val)) = v.split_once('=') {
                        env.insert(k.to_string(), val.to_string());
                    }
                    i += 1;
                }
            }
            "-v" | "--volume" => {
                if let Some(v) = args.get(i + 1) {
                    mounts.push(v.clone());
                    i += 1;
                }
            }
            "--network" | "--net" => {
                if let Some(v) = args.get(i + 1) {
                    network = v.clone();
                    i += 1;
                }
            }
            s if s.starts_with('-') => {}
            _ => image_ref = Some(args[i].clone()),
        }
        i += 1;
    }

    let Some(raw_img) = image_ref else {
        return CommandOutput::err("docker run requires an image name\n", 1);
    };
    let img = if let Some(found) = session.docker.find_image(&raw_img).cloned() {
        found
    } else {
        let pull_out = docker_pull(session, std::slice::from_ref(&raw_img));
        if pull_out.exit_code != 0 {
            return pull_out;
        }
        match session.docker.find_image(&raw_img).cloned() {
            Some(found) => found,
            None => return CommandOutput::err(format!("Image '{}' unavailable\n", raw_img), 1),
        }
    };

    if !session.docker.networks.iter().any(|n| n.name == network) {
        return CommandOutput::err(format!("Error: network '{}' not found\n", network), 1);
    }

    let seq = session.docker.next_seq;
    let name =
        custom_name.unwrap_or_else(|| format!("{}-{}", img.repository.replace('/', "_"), seq));
    if session.docker.containers.iter().any(|c| c.name == name) {
        return CommandOutput::err(
            format!("Error: container name '/{}' is already in use\n", name),
            125,
        );
    }

    let id = session.docker.alloc_id("");
    let ip_address = session.docker.alloc_ip(&network);
    let command = if cmd_parts.is_empty() {
        img.entrypoint.clone()
    } else {
        cmd_parts.join(" ")
    };

    let mut logs = vec![format!(
        "[sim] Container {} ({}) started from {}",
        name,
        id,
        img.ref_name()
    )];
    if img.repository == "nginx" {
        logs.push("nginx: [notice] start worker processes (listening on 80)".into());
    } else if img.repository == "redis" {
        logs.push("Ready to accept connections tcp (6379)".into());
    } else if img.repository == "postgres" {
        logs.push("database system is ready to accept connections (5432)".into());
    } else if !cmd_parts.is_empty() {
        logs.push(format!("Executed: {}", command));
    }

    let state = if detached || matches!(img.repository.as_str(), "nginx" | "redis" | "postgres") {
        "running"
    } else {
        "exited"
    };

    let out_msg = if detached {
        format!("{}\n", id)
    } else {
        format!("{}\n", logs.join("\n"))
    };

    session.docker.containers.push(DockerContainer {
        id,
        name,
        image: img.ref_name(),
        command,
        state: state.into(),
        ports,
        env,
        mounts,
        network,
        ip_address,
        logs,
        compose_project: None,
    });

    CommandOutput::ok(out_msg)
}

fn docker_start(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.first() else {
        return CommandOutput::err("docker start requires a container name or ID\n", 1);
    };
    let Some(idx) = session.docker.find_container_idx(target) else {
        return CommandOutput::err(format!("No such container: {}\n", target), 1);
    };
    session.docker.containers[idx].state = "running".into();
    session.docker.containers[idx]
        .logs
        .push("[sim] Container started".into());
    CommandOutput::ok(format!("{}\n", session.docker.containers[idx].name))
}

fn docker_stop(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.first() else {
        return CommandOutput::err("docker stop requires a container name or ID\n", 1);
    };
    let Some(idx) = session.docker.find_container_idx(target) else {
        return CommandOutput::err(format!("No such container: {}\n", target), 1);
    };
    session.docker.containers[idx].state = "exited".into();
    session.docker.containers[idx]
        .logs
        .push("[sim] Received SIGTERM — container stopped".into());
    CommandOutput::ok(format!("{}\n", session.docker.containers[idx].name))
}

fn docker_rm(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let force = args.iter().any(|a| a == "-f" || a == "--force");
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("docker rm requires a container name or ID\n", 1);
    };
    let Some(idx) = session.docker.find_container_idx(target) else {
        return CommandOutput::err(format!("No such container: {}\n", target), 1);
    };
    if session.docker.containers[idx].state == "running" && !force {
        return CommandOutput::err(
            format!(
                "Error: cannot remove running container '{}' (stop it first or use -f)\n",
                session.docker.containers[idx].name
            ),
            1,
        );
    }
    let removed = session.docker.containers.remove(idx);
    CommandOutput::ok(format!("{}\n", removed.name))
}

fn docker_logs(session: &ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("docker logs requires a container name or ID\n", 1);
    };
    let Some(c) = session.docker.find_container(target) else {
        return CommandOutput::err(format!("No such container: {}\n", target), 1);
    };
    CommandOutput::ok(format!("{}\n", c.logs.join("\n")))
}

fn docker_exec(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let positional: Vec<&str> = args
        .iter()
        .filter(|a| !matches!(a.as_str(), "-i" | "-t" | "-it" | "-ti"))
        .map(String::as_str)
        .collect();
    if positional.len() < 2 {
        return CommandOutput::err("usage: docker exec [-it] <container> <command...>\n", 1);
    }
    let target = positional[0];
    let exec_cmd = positional[1..].join(" ");
    let Some(idx) = session.docker.find_container_idx(target) else {
        return CommandOutput::err(format!("No such container: {}\n", target), 1);
    };
    if session.docker.containers[idx].state != "running" {
        return CommandOutput::err(format!("Error: container '{}' is not running\n", target), 1);
    }
    let c = &mut session.docker.containers[idx];
    let reply = match positional[1] {
        "hostname" => format!("{}\n", c.id),
        "whoami" => "root\n".into(),
        "env" => c
            .env
            .iter()
            .map(|(k, v)| format!("{}={}\n", k, v))
            .collect::<String>(),
        "uname" => "Linux nexshell-container 6.8.0-sim x86_64 GNU/Linux\n".into(),
        "echo" => format!("{}\n", positional[2..].join(" ")),
        "ls" => "app  bin  etc  lib  tmp  usr  var\n".into(),
        _ => format!("[sim exec in {}]: ran `{}`\n", c.name, exec_cmd),
    };
    c.logs.push(format!("[exec] {}", exec_cmd));
    CommandOutput::ok(reply)
}

fn docker_inspect(session: &ShellSession, args: &[String]) -> CommandOutput {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        return CommandOutput::err("docker inspect requires a container or image name\n", 1);
    };
    if let Some(c) = session.docker.find_container(target) {
        let json = serde_json::to_string_pretty(c).unwrap_or_default();
        return CommandOutput::ok(format!("{}\n", json));
    }
    if let Some(img) = session.docker.find_image(target) {
        let json = serde_json::to_string_pretty(img).unwrap_or_default();
        return CommandOutput::ok(format!("{}\n", json));
    }
    CommandOutput::err(format!("Error: no such object: {}\n", target), 1)
}

fn docker_build(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut tag = String::from("custom:latest");
    let mut dir_arg = String::from(".");
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-t" | "--tag" => {
                if let Some(v) = args.get(i + 1) {
                    tag = v.clone();
                    i += 1;
                }
            }
            s if s.starts_with('-') => {}
            other => dir_arg = other.to_string(),
        }
        i += 1;
    }

    let context_dir = resolve_arg_path(session, &dir_arg);
    let dockerfile_path = format!("{}/Dockerfile", context_dir.trim_end_matches('/'));
    let content = match session
        .vfs
        .read_to_string("/", &dockerfile_path, &session.user)
    {
        Ok(c) => c,
        Err(_) => {
            return CommandOutput::err(
                format!(
                    "ERROR: failed to read Dockerfile at '{}' (create one or click Seed Sample)\n",
                    dockerfile_path
                ),
                1,
            );
        }
    };

    let mut layers = Vec::new();
    let mut entrypoint = String::from("/bin/sh");
    let mut log = String::new();
    let mut step = 1usize;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        log.push_str(&format!("Step {} : {}\n", step, line));
        if let Some(rest) = line.strip_prefix("FROM ") {
            layers.push(format!("from:{}", rest.trim()));
            log.push_str(&format!(" ---> Using simulated base {}\n", rest.trim()));
        } else if let Some(rest) = line.strip_prefix("RUN ") {
            layers.push(format!("run:{}", rest.trim()));
            log.push_str(" ---> Running in simulated build layer\n");
        } else if let Some(rest) = line.strip_prefix("COPY ") {
            layers.push(format!("copy:{}", rest.trim()));
            log.push_str(" ---> Copied context files into layer\n");
        } else if let Some(rest) = line.strip_prefix("CMD ") {
            entrypoint = rest
                .trim()
                .trim_matches(|c| c == '[' || c == ']' || c == '"')
                .to_string();
        } else if let Some(rest) = line.strip_prefix("ENTRYPOINT ") {
            entrypoint = rest
                .trim()
                .trim_matches(|c| c == '[' || c == ']' || c == '"')
                .to_string();
        }
        step += 1;
    }

    if layers.is_empty() {
        return CommandOutput::err("ERROR: Dockerfile contains no build instructions\n", 1);
    }

    let (repo, img_tag) = normalize_image_ref(&tag);
    let id = session.docker.alloc_id("sha256:");
    let size_mb = (16 + layers.len() * 12) as u32;
    session
        .docker
        .images
        .retain(|img| !(img.repository == repo && img.tag == img_tag));
    session.docker.images.push(DockerImage {
        id: id.clone(),
        repository: repo.clone(),
        tag: img_tag.clone(),
        size_mb,
        layers,
        entrypoint,
    });
    log.push_str(&format!(
        "Successfully built {}\nSuccessfully tagged {}:{}\n",
        id.trim_start_matches("sha256:"),
        repo,
        img_tag
    ));
    CommandOutput::ok(log)
}

fn docker_volume(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    match args.first().map(String::as_str) {
        Some("ls") | None => {
            let mut out = String::from("DRIVER    VOLUME NAME\n");
            for v in &session.docker.volumes {
                out.push_str(&format!("{:<9} {}\n", v.driver, v.name));
            }
            CommandOutput::ok(out)
        }
        Some("create") => {
            let Some(name) = args.get(1) else {
                return CommandOutput::err("docker volume create requires a volume name\n", 1);
            };
            if !session.docker.volumes.iter().any(|v| v.name == *name) {
                session.docker.volumes.push(DockerVolume {
                    name: name.clone(),
                    driver: "local".into(),
                    mountpoint: format!("/var/lib/docker/volumes/{}/_data", name),
                });
            }
            CommandOutput::ok(format!("{}\n", name))
        }
        Some("rm") => {
            let Some(name) = args.get(1) else {
                return CommandOutput::err("docker volume rm requires a volume name\n", 1);
            };
            let before = session.docker.volumes.len();
            session.docker.volumes.retain(|v| v.name != *name);
            if session.docker.volumes.len() == before {
                return CommandOutput::err(format!("No such volume: {}\n", name), 1);
            }
            CommandOutput::ok(format!("{}\n", name))
        }
        Some(other) => CommandOutput::err(format!("Unknown volume subcommand '{}'\n", other), 1),
    }
}

fn docker_network(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    match args.first().map(String::as_str) {
        Some("ls") | None => {
            let mut out = String::from("NAME            DRIVER    SUBNET\n");
            for n in &session.docker.networks {
                out.push_str(&format!("{:<15} {:<9} {}\n", n.name, n.driver, n.subnet));
            }
            CommandOutput::ok(out)
        }
        Some("create") => {
            let Some(name) = args.iter().skip(1).find(|a| !a.starts_with('-')) else {
                return CommandOutput::err("docker network create requires a network name\n", 1);
            };
            if !session.docker.networks.iter().any(|n| n.name == *name) {
                let third = (18 + session.docker.networks.len()).min(250);
                session.docker.networks.push(DockerNetwork {
                    name: name.clone(),
                    driver: "bridge".into(),
                    subnet: format!("172.{}.0.0/16", third),
                });
            }
            CommandOutput::ok(format!("{}\n", name))
        }
        Some("rm") => {
            let Some(name) = args.get(1) else {
                return CommandOutput::err("docker network rm requires a network name\n", 1);
            };
            if matches!(name.as_str(), "bridge" | "host") {
                return CommandOutput::err(
                    format!("Cannot remove built-in network '{}'\n", name),
                    1,
                );
            }
            let before = session.docker.networks.len();
            session.docker.networks.retain(|n| n.name != *name);
            if session.docker.networks.len() == before {
                return CommandOutput::err(format!("No such network: {}\n", name), 1);
            }
            CommandOutput::ok(format!("{}\n", name))
        }
        Some(other) => CommandOutput::err(format!("Unknown network subcommand '{}'\n", other), 1),
    }
}

fn find_compose_file(session: &ShellSession) -> Option<(String, String)> {
    let base = session.cwd.trim_end_matches('/');
    for candidate in [
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ] {
        let p = format!("{}/{}", base, candidate);
        if let Ok(text) = session.vfs.read_to_string("/", &p, &session.user) {
            return Some((p, text));
        }
    }
    None
}

fn parse_compose_services(yaml: &str) -> Vec<(String, String, Vec<String>)> {
    let mut services: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut in_services = false;
    let mut cur_name: Option<String> = None;
    let mut cur_image = String::from("alpine:3.20");
    let mut cur_ports = Vec::new();

    for raw in yaml.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if indent == 0 {
            if let Some(name) = cur_name.take() {
                services.push((name, cur_image.clone(), cur_ports.clone()));
                cur_ports.clear();
            }
            in_services = trimmed == "services:";
            continue;
        }
        if !in_services {
            continue;
        }
        if indent == 2 && trimmed.ends_with(':') {
            if let Some(name) = cur_name.take() {
                services.push((name, cur_image.clone(), cur_ports.clone()));
                cur_ports.clear();
            }
            cur_name = Some(trimmed.trim_end_matches(':').to_string());
            cur_image = String::from("alpine:3.20");
        } else if let Some(img) = trimmed.strip_prefix("image:") {
            cur_image = img.trim().trim_matches('"').trim_matches('\'').to_string();
        } else if let Some(port) = trimmed.strip_prefix("- ") {
            let p = port.trim().trim_matches('"').trim_matches('\'');
            if p.contains(':') {
                cur_ports.push(p.to_string());
            }
        }
    }
    if let Some(name) = cur_name {
        services.push((name, cur_image, cur_ports));
    }
    services
}

fn docker_compose(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let sub = args.first().map(String::as_str).unwrap_or("ps");
    let project = session
        .cwd
        .rsplit('/')
        .find(|s| !s.is_empty())
        .unwrap_or("compose")
        .to_string();

    match sub {
        "up" => {
            let Some((path, yaml)) = find_compose_file(session) else {
                return CommandOutput::err(
                    "no configuration file provided: not found (expected docker-compose.yml in current directory)\n",
                    1,
                );
            };
            let services = parse_compose_services(&yaml);
            if services.is_empty() {
                return CommandOutput::err(format!("No services defined in {}\n", path), 1);
            }
            let mut out = format!(
                "[sim compose] Bringing up project '{}' from {}\n",
                project, path
            );
            for (svc, img_ref, ports) in services {
                let cname = format!("{}-{}-1", project, svc);
                if session.docker.containers.iter().any(|c| c.name == cname) {
                    if let Some(idx) = session.docker.find_container_idx(&cname) {
                        session.docker.containers[idx].state = "running".into();
                    }
                    out.push_str(&format!("Container {}  Running\n", cname));
                    continue;
                }
                if session.docker.find_image(&img_ref).is_none() {
                    let _ = docker_pull(session, std::slice::from_ref(&img_ref));
                }
                let id = session.docker.alloc_id("");
                let ip = session.docker.alloc_ip("bridge");
                session.docker.containers.push(DockerContainer {
                    id,
                    name: cname.clone(),
                    image: img_ref.clone(),
                    command: "compose-entrypoint".into(),
                    state: "running".into(),
                    ports,
                    env: BTreeMap::new(),
                    mounts: Vec::new(),
                    network: "bridge".into(),
                    ip_address: ip,
                    logs: vec![format!("[sim compose] {} started ({})", svc, img_ref)],
                    compose_project: Some(project.clone()),
                });
                out.push_str(&format!("Container {}  Started\n", cname));
            }
            CommandOutput::ok(out)
        }
        "down" => {
            let before = session.docker.containers.len();
            session
                .docker
                .containers
                .retain(|c| c.compose_project.as_deref() != Some(project.as_str()));
            let removed = before - session.docker.containers.len();
            CommandOutput::ok(format!(
                "[sim compose] Stopped and removed {} container(s) for project '{}'\n",
                removed, project
            ))
        }
        "ps" => {
            let mut out = String::from("NAME                     IMAGE                STATUS\n");
            for c in &session.docker.containers {
                if c.compose_project.is_some() {
                    out.push_str(&format!("{:<24} {:<20} {}\n", c.name, c.image, c.state));
                }
            }
            CommandOutput::ok(out)
        }
        other => CommandOutput::err(
            format!("Unknown docker compose subcommand '{}'\n", other),
            1,
        ),
    }
}
