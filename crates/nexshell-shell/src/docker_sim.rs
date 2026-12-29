use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerImage {
    pub id: String,
    pub repository: String,
    pub tag: String,
    pub size_mb: u32,
    pub layers: Vec<String>,
    pub entrypoint: String,
}

impl DockerImage {
    pub fn ref_name(&self) -> String {
        format!("{}:{}", self.repository, self.tag)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub command: String,
    pub state: String,
    pub ports: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub mounts: Vec<String>,
    pub network: String,
    pub ip_address: String,
    pub logs: Vec<String>,
    pub compose_project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerVolume {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerNetwork {
    pub name: String,
    pub driver: String,
    pub subnet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerState {
    pub images: Vec<DockerImage>,
    pub containers: Vec<DockerContainer>,
    pub volumes: Vec<DockerVolume>,
    pub networks: Vec<DockerNetwork>,
    #[serde(default = "default_seq")]
    pub next_seq: u32,
}

fn default_seq() -> u32 {
    1
}

pub fn registry_catalog() -> Vec<DockerImage> {
    vec![
        DockerImage {
            id: "sha256:0a4e8c91d2b1".into(),
            repository: "alpine".into(),
            tag: "3.20".into(),
            size_mb: 7,
            layers: vec!["alpine-minirootfs".into()],
            entrypoint: "/bin/sh".into(),
        },
        DockerImage {
            id: "sha256:1b8f23a7e402".into(),
            repository: "nginx".into(),
            tag: "1.26-alpine".into(),
            size_mb: 44,
            layers: vec![
                "alpine-minirootfs".into(),
                "nginx-1.26".into(),
                "conf.d".into(),
            ],
            entrypoint: "nginx -g 'daemon off;'".into(),
        },
        DockerImage {
            id: "sha256:2c7d41b9f113".into(),
            repository: "ubuntu".into(),
            tag: "24.04".into(),
            size_mb: 78,
            layers: vec!["ubuntu-base".into()],
            entrypoint: "/bin/bash".into(),
        },
        DockerImage {
            id: "sha256:3d91a6c2e504".into(),
            repository: "python".into(),
            tag: "3.12-slim".into(),
            size_mb: 126,
            layers: vec!["debian-slim".into(), "python-3.12".into()],
            entrypoint: "python3".into(),
        },
        DockerImage {
            id: "sha256:4e52b7d3a605".into(),
            repository: "node".into(),
            tag: "22-alpine".into(),
            size_mb: 132,
            layers: vec!["alpine-minirootfs".into(), "node-22".into()],
            entrypoint: "node".into(),
        },
        DockerImage {
            id: "sha256:5f63c8e4b706".into(),
            repository: "redis".into(),
            tag: "7-alpine".into(),
            size_mb: 39,
            layers: vec!["alpine-minirootfs".into(), "redis-7".into()],
            entrypoint: "redis-server".into(),
        },
        DockerImage {
            id: "sha256:6a74d9f5c807".into(),
            repository: "postgres".into(),
            tag: "16-alpine".into(),
            size_mb: 242,
            layers: vec!["alpine-minirootfs".into(), "postgres-16".into()],
            entrypoint: "postgres".into(),
        },
        DockerImage {
            id: "sha256:7b85e0a6d908".into(),
            repository: "busybox".into(),
            tag: "latest".into(),
            size_mb: 4,
            layers: vec!["busybox-static".into()],
            entrypoint: "/bin/sh".into(),
        },
    ]
}

impl Default for DockerState {
    fn default() -> Self {
        let catalog = registry_catalog();
        Self {
            images: catalog.into_iter().take(2).collect(),
            containers: Vec::new(),
            volumes: Vec::new(),
            networks: vec![
                DockerNetwork {
                    name: "bridge".into(),
                    driver: "bridge".into(),
                    subnet: "172.17.0.0/16".into(),
                },
                DockerNetwork {
                    name: "host".into(),
                    driver: "host".into(),
                    subnet: "host".into(),
                },
            ],
            next_seq: 1,
        }
    }
}

pub fn normalize_image_ref(raw: &str) -> (String, String) {
    if let Some((repo, tag)) = raw.rsplit_once(':') {
        if !tag.contains('/') {
            return (repo.to_string(), tag.to_string());
        }
    }
    let default_tag = match raw {
        "alpine" => "3.20",
        "nginx" => "1.26-alpine",
        "ubuntu" => "24.04",
        "python" => "3.12-slim",
        "node" => "22-alpine",
        "redis" => "7-alpine",
        "postgres" => "16-alpine",
        _ => "latest",
    };
    (raw.to_string(), default_tag.to_string())
}

impl DockerState {
    pub fn alloc_id(&mut self, prefix: &str) -> String {
        let n = self.next_seq;
        self.next_seq += 1;
        let hex = format!("{:012x}", n.wrapping_mul(0x27b1_3345) ^ 0x5a00_9c1d);
        if prefix.is_empty() {
            hex
        } else {
            format!("{}{}", prefix, hex)
        }
    }

    pub fn alloc_ip(&self, network_name: &str) -> String {
        if network_name == "host" {
            return "10.10.0.2".into();
        }
        let octet = (2 + self.containers.len()).min(250);
        format!("172.17.0.{}", octet)
    }

    pub fn find_image(&self, ref_or_id: &str) -> Option<&DockerImage> {
        let (repo, tag) = normalize_image_ref(ref_or_id);
        self.images.iter().find(|img| {
            (img.repository == repo && img.tag == tag)
                || img.id == ref_or_id
                || img.id.trim_start_matches("sha256:").starts_with(ref_or_id)
        })
    }

    pub fn find_container_idx(&self, name_or_id: &str) -> Option<usize> {
        self.containers.iter().position(|c| {
            c.name == name_or_id || c.id == name_or_id || c.id.starts_with(name_or_id)
        })
    }

    pub fn find_container(&self, name_or_id: &str) -> Option<&DockerContainer> {
        self.find_container_idx(name_or_id)
            .map(|i| &self.containers[i])
    }
}
