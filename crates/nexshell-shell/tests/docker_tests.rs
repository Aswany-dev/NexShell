use nexshell_distro::DistroId;
use nexshell_shell::ShellSession;

#[test]
fn docker_lifecycle_build_volumes_networks_and_compose() {
    let mut s = ShellSession::new(DistroId::Ubuntu);

    // Preloaded images
    assert!(s.execute("docker images").stdout.contains("alpine"));
    assert!(s.execute("docker images").stdout.contains("nginx"));

    // Pull image from simulated registry & verify network bytes increment
    let rx_before = s.processes.net_stats.rx_bytes;
    let pull = s.execute("docker pull redis:7-alpine");
    assert_eq!(pull.exit_code, 0, "stderr={}", pull.stderr);
    assert!(s.processes.net_stats.rx_bytes > rx_before);

    // Run, ps, logs, exec, stop, rm
    let run = s.execute("docker run -d --name web -p 8080:80 nginx:1.26-alpine");
    assert_eq!(run.exit_code, 0, "stderr={}", run.stderr);
    assert!(s.execute("docker ps").stdout.contains("web"));
    assert!(s.execute("docker logs web").stdout.contains("nginx"));
    assert_eq!(s.execute("docker exec web whoami").stdout.trim(), "root");
    assert_eq!(s.execute("docker stop web").exit_code, 0);
    assert!(!s.execute("docker ps").stdout.contains("web"));
    assert!(s.execute("docker ps -a").stdout.contains("web"));
    assert_eq!(s.execute("docker rm web").exit_code, 0);

    // Volume & network management
    assert_eq!(s.execute("docker volume create appdata").exit_code, 0);
    assert!(s.execute("docker volume ls").stdout.contains("appdata"));
    assert_eq!(s.execute("docker network create appnet").exit_code, 0);
    assert!(s.execute("docker network ls").stdout.contains("appnet"));

    // Build from VFS Dockerfile
    assert_eq!(s.execute("mkdir -p ~/docker-lab").exit_code, 0);
    assert_eq!(
        s.execute(
            "echo 'FROM alpine:3.20\nRUN apk add curl\nCMD [\"sh\"]' > ~/docker-lab/Dockerfile"
        )
        .exit_code,
        0
    );
    let build = s.execute("docker build -t myapp:1.0 ~/docker-lab");
    assert_eq!(build.exit_code, 0, "stderr={}", build.stderr);
    assert!(s.execute("docker images").stdout.contains("myapp"));

    // Compose up/ps/down
    assert_eq!(
        s.execute("echo 'services:\n  api:\n    image: nginx:1.26-alpine\n    ports:\n      - \"8081:80\"\n  cache:\n    image: redis:7-alpine' > ~/docker-lab/docker-compose.yml")
            .exit_code,
        0
    );
    assert_eq!(
        s.execute("cd ~/docker-lab && docker compose up -d")
            .exit_code,
        0
    );
    assert!(s
        .execute("cd ~/docker-lab && docker compose ps")
        .stdout
        .contains("docker-lab-api-1"));
    assert_eq!(
        s.execute("cd ~/docker-lab && docker compose down")
            .exit_code,
        0
    );
}
