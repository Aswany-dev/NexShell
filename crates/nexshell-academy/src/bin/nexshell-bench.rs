use std::fs;
use std::hint::black_box;
use std::time::Instant;

use nexshell_academy::{all_commands_ref, analyze_input, AssistantMode, LessonCatalog};
use nexshell_distro::DistroId;
use nexshell_shell::runtime::ProcessTable;
use nexshell_shell::ShellSession;
use nexshell_vfs::{Mode, UserContext, Vfs};

fn read_rss_kib() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn fmt_rss(kib: Option<u64>) -> String {
    match kib {
        Some(k) => format!("{:.2} MiB ({} KiB)", k as f64 / 1024.0, k),
        None => "N/A".to_string(),
    }
}

fn percentile_us(sorted_ns: &[u128], pct: f64) -> f64 {
    if sorted_ns.is_empty() {
        return 0.0;
    }
    let idx = (((sorted_ns.len() - 1) as f64) * pct).round() as usize;
    sorted_ns[idx] as f64 / 1000.0
}

fn main() {
    println!("# NexShell Performance Benchmark Report");
    println!();
    println!("OS: {} / {}", std::env::consts::OS, std::env::consts::ARCH);
    println!("Baseline RSS (before init): {}", fmt_rss(read_rss_kib()));
    println!();

    // 1. Cold startup latency (all 5 distros + catalog index + command DB init)
    let t0 = Instant::now();
    let _cmds = all_commands_ref();
    let mut catalog = LessonCatalog::new(None);
    let levels = catalog.index().expect("load curriculum index");
    let sessions: Vec<_> = [
        DistroId::Ubuntu,
        DistroId::Kali,
        DistroId::Arch,
        DistroId::Debian,
        DistroId::Fedora,
    ]
    .into_iter()
    .map(ShellSession::new)
    .collect();
    let startup_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let idle_rss = read_rss_kib();
    println!(
        "1. Cold startup (registry + {} levels + 5 distro sessions): {:.3} ms",
        levels.len(),
        startup_ms
    );
    println!(
        "2. Idle RSS (5 live distro sessions + catalog): {}",
        fmt_rss(idle_rss)
    );
    drop(sessions);

    // 3. VFS benchmark (1,000 creates, stats, reads, deletes + JSON snapshot roundtrip)
    let mut vfs = Vfs::new("ubuntu", "Ubuntu", "bench");
    let root = UserContext::root();
    vfs.mkdir_all("/", "/bench", Mode::new(0o755), &root)
        .unwrap();
    let payload = vec![b'x'; 256];

    let t = Instant::now();
    for i in 0..1000 {
        let p = format!("/bench/file_{}.txt", i);
        vfs.write_file("/", &p, &payload, &root).unwrap();
    }
    let vfs_create_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    for i in 0..1000 {
        let p = format!("/bench/file_{}.txt", i);
        black_box(vfs.stat("/", &p).unwrap());
    }
    let vfs_stat_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    for i in 0..1000 {
        let p = format!("/bench/file_{}.txt", i);
        black_box(vfs.read_file("/", &p, &root).unwrap());
    }
    let vfs_read_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let entries = vfs.list_dir("/", "/bench", &root).unwrap();
    let vfs_list_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(entries.len(), 1000);

    let snap_path = std::env::temp_dir().join("nexshell_bench_vfs.json");
    let t = Instant::now();
    vfs.save_to_file(&snap_path).unwrap();
    let snap_save_ms = t.elapsed().as_secs_f64() * 1000.0;
    let snap_size = fs::metadata(&snap_path).unwrap().len();
    let t = Instant::now();
    let loaded = Vfs::load_from_file(&snap_path).unwrap();
    let snap_load_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(loaded.exists("/", "/bench/file_999.txt"));
    let _ = fs::remove_file(&snap_path);

    let t = Instant::now();
    for i in 0..1000 {
        let p = format!("/bench/file_{}.txt", i);
        vfs.remove_file("/", &p, &root).unwrap();
    }
    let vfs_delete_ms = t.elapsed().as_secs_f64() * 1000.0;

    println!(
        "3. VFS 1,000 files: create={:.2}ms stat={:.2}ms read={:.2}ms list={:.2}ms delete={:.2}ms | snapshot save={:.2}ms load={:.2}ms ({} bytes)",
        vfs_create_ms, vfs_stat_ms, vfs_read_ms, vfs_list_ms, vfs_delete_ms, snap_save_ms, snap_load_ms, snap_size
    );

    // 4. Shell throughput & 10,000-line log processing + tar/gzip roundtrip
    let mut session = ShellSession::new(DistroId::Ubuntu);
    let t = Instant::now();
    for _ in 0..1000 {
        black_box(session.execute("echo hello world"));
    }
    let simple_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    for _ in 0..100 {
        black_box(session.execute("echo 'a:b:c:d' | cut -d: -f2 | tr a-z A-Z"));
    }
    let pipe_ms = t.elapsed().as_secs_f64() * 1000.0;

    let mut big_log = String::with_capacity(10_000 * 48);
    for i in 0..10_000 {
        let lvl = if i % 20 == 0 { "ERROR" } else { "INFO" };
        big_log.push_str(&format!("2026-12-26T00:00:00Z {} worker req={}\n", lvl, i));
    }
    session
        .vfs
        .write_file("/", "/tmp/big.log", big_log.as_bytes(), &root)
        .unwrap();

    let t = Instant::now();
    let grep_res = session.execute("grep -c ERROR /tmp/big.log");
    let grep_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(grep_res.stdout.trim(), "500");

    let t = Instant::now();
    let awk_res = session.execute("awk '/ERROR/ {c++} END {print c}' /tmp/big.log");
    let awk_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(awk_res.stdout.trim(), "500");

    let t = Instant::now();
    let sed_res = session.execute("sed 's/INFO/OK/g' /tmp/big.log");
    let sed_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(!sed_res.stdout.is_empty());

    let t = Instant::now();
    assert_eq!(
        session
            .execute("tar -czf /tmp/big.tar.gz /tmp/big.log")
            .exit_code,
        0
    );
    assert_eq!(
        session
            .execute("tar -xzf /tmp/big.tar.gz -C /tmp/ext")
            .exit_code,
        0
    );
    let tar_ms = t.elapsed().as_secs_f64() * 1000.0;

    println!(
        "4. Shell: 1,000 simple={:.2}ms | 100 pipes={:.2}ms | 10k-line grep={:.2}ms awk={:.2}ms sed={:.2}ms | tar.gz roundtrip={:.2}ms",
        simple_ms, pipe_ms, grep_ms, awk_ms, sed_ms, tar_ms
    );

    // 5. Large output handling & memory stability
    let t = Instant::now();
    let seq_res = session.execute("seq 1 5000");
    let seq_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(seq_res.stdout.lines().count(), 5000);

    let rss_before = read_rss_kib();
    for i in 0..2000 {
        let cmd = if i % 2 == 0 { "pwd" } else { "ls /etc" };
        black_box(session.execute(cmd));
    }
    let rss_after = read_rss_kib();
    println!(
        "5. Stability: seq 1..5000={:.2}ms ({} bytes) | 2,000 cmds RSS before={} after={}",
        seq_ms,
        seq_res.stdout.len(),
        fmt_rss(rss_before),
        fmt_rss(rss_after)
    );

    // 6. Real-time assistant analyze_input latency percentiles
    let mut latencies_ns = Vec::with_capacity(1000);
    let sample_inputs = [
        "chm",
        "chmod -R 755 ",
        "grep -in error /var/log/",
        "ls -la | wc -l",
    ];
    for i in 0..1000 {
        let inp = sample_inputs[i % sample_inputs.len()];
        let t = Instant::now();
        black_box(analyze_input(
            inp,
            inp.len(),
            &session.cwd,
            DistroId::Ubuntu,
            &session.vfs,
            &session.env,
            AssistantMode::Guided,
        ));
        latencies_ns.push(t.elapsed().as_nanos());
    }
    latencies_ns.sort_unstable();
    println!(
        "6. Assistant analyze_input (1,000 calls): p50={:.1}us p95={:.1}us p99={:.1}us",
        percentile_us(&latencies_ns, 0.50),
        percentile_us(&latencies_ns, 0.95),
        percentile_us(&latencies_ns, 0.99)
    );

    // 7. Long-running simulated process stress test
    let t = Instant::now();
    for i in 0..500 {
        let pid = session.processes.spawn("learner", &format!("job_{}", i));
        if i % 3 == 0 {
            let _ = session.processes.kill_pid(pid);
        }
    }
    let proc_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(session.processes.processes.len() <= ProcessTable::MAX_PROCESSES);
    println!(
        "7. Process stress (500 spawns w/ kills): {:.2}ms | live count={} (cap={})",
        proc_ms,
        session.processes.processes.len(),
        ProcessTable::MAX_PROCESSES
    );
}
