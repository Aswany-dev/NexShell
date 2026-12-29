import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ArrowDown,
  Cpu,
  HardDrive,
  Layers,
  Lock,
  Play,
  RefreshCw,
  Server,
  Terminal,
  Zap,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { DistroId, KernelExplorerSnapshot } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';

interface Props {
  tabId: string;
  distroId: DistroId;
  vfsRevision: number;
  onRunInTerminal: (command: string) => void;
}

type TopicId =
  | 'userspace'
  | 'syscalls'
  | 'processes'
  | 'memory'
  | 'vfs'
  | 'devices'
  | 'permissions'
  | 'boot'
  | 'services'
  | 'signals';

interface KernelTopic {
  id: TopicId;
  title: string;
  layer: 'userspace' | 'syscall' | 'kernel' | 'hardware';
  summary: string;
  beginner: string;
  deepDive: string;
  tryCmd: string;
  syscalls: string[];
}

const TOPICS: KernelTopic[] = [
  {
    id: 'userspace',
    title: 'Kernel vs Userspace',
    layer: 'userspace',
    summary: 'Privilege ring separation keeping applications isolated from hardware.',
    beginner:
      'Everyday programs (your shell, grep, nginx) run in unprivileged userspace (Ring 3). Only the Linux kernel runs in Ring 0 with direct access to CPU scheduling, memory tables, and devices.',
    deepDive:
      'Transitions cross the Ring 3 → Ring 0 boundary strictly via controlled traps (`syscall` on x86_64). Each process gets its own virtual address space so a crash in one userspace process cannot overwrite kernel memory or another process.',
    tryCmd: 'uname -a && id',
    syscalls: ['getuid', 'uname'],
  },
  {
    id: 'syscalls',
    title: 'System Calls',
    layer: 'syscall',
    summary: 'The narrow API contract between glibc/programs and the kernel.',
    beginner:
      'When a program wants to read a file or launch a command, it cannot touch the disk directly. Instead, it asks the kernel politely using a system call such as openat, read, or write.',
    deepDive:
      'On Linux x86_64, the syscall number is placed in `%rax`, arguments in `%rdi, %rsi, %rdx, %r10, %r8, %r9`, and `syscall` jumps to the kernel entry vector, which indexes `sys_call_table` and returns negative `-errno` values on failure.',
    tryCmd: 'cat /etc/hostname',
    syscalls: ['openat', 'read', 'write', 'close'],
  },
  {
    id: 'processes',
    title: 'Processes & Scheduling',
    layer: 'kernel',
    summary: 'PID trees, fork/execve lifecycle, and priority scheduling.',
    beginner:
      'Every running command is a process identified by a PID. Parent processes create children with fork(), and systemd/init (PID 1) anchors the entire tree.',
    deepDive:
      'Each task is represented by a `task_struct` containing PID, PPID, credentials (`cred`), open file descriptor table (`files_struct`), memory map (`mm_struct`), and nice priority (-20 to +19). EEVDF/CFS allocates fair virtual runtime slices.',
    tryCmd: 'ps aux',
    syscalls: ['clone', 'execve', 'wait4', 'setpriority'],
  },
  {
    id: 'memory',
    title: 'Memory Management',
    layer: 'kernel',
    summary: 'Virtual pages, page cache, RSS, and swap pressure.',
    beginner:
      'RAM is divided into pages. Linux keeps recently read files in the page cache for speed, shows resident usage (RSS), and can spill idle anonymous pages to swap when memory fills up.',
    deepDive:
      'MMU page tables map virtual addresses per process to physical frames (typically 4 KiB). Copy-on-write (CoW) lets `fork()` share pages read-only until either process writes, triggering a minor page fault.',
    tryCmd: 'free -h && head -n 5 /proc/meminfo',
    syscalls: ['mmap', 'brk', 'munmap'],
  },
  {
    id: 'vfs',
    title: 'Virtual Filesystem (VFS)',
    layer: 'kernel',
    summary: 'Unified inode/dentry tree covering regular files, symlinks, and virtual mounts.',
    beginner:
      'Everything in Linux looks like a file under `/`. The VFS layer hides differences between real disk filesystems, `/proc` runtime views, and `/sys` device settings.',
    deepDive:
      'Path resolution walks dentries (`dentry` cache) to locate an `inode` (metadata: mode, uid, gid, size, block pointers). Multiple directory entries (hard links) can share one inode; symlinks store a separate target path string.',
    tryCmd: 'ls -la / && stat /etc/hostname',
    syscalls: ['openat', 'newfstatat', 'getdents64', 'symlinkat'],
  },
  {
    id: 'devices',
    title: 'Device Concepts',
    layer: 'hardware',
    summary: 'Character/block device nodes under `/dev` and kernel attributes in `/sys`.',
    beginner:
      'Special files like `/dev/null` (discards all writes) and `/dev/zero` behave like files even though they talk to virtual kernel drivers rather than a disk.',
    deepDive:
      'Major/minor device numbers bind `/dev` nodes to driver file_operations tables. Character devices stream bytes sequentially (`/dev/null`, `/dev/tty`), while block devices expose random-access sectors cached through the page cache.',
    tryCmd: 'ls -l /dev /sys/class/net/eth0',
    syscalls: ['openat', 'ioctl', 'read', 'write'],
  },
  {
    id: 'permissions',
    title: 'Permissions & Credentials',
    layer: 'kernel',
    summary: 'UID/GID checks, rwx bits, directory execute bit, and sticky bit.',
    beginner:
      'Before opening or editing a file, the kernel checks if your user is the owner, a member of the file group, or "others", and applies the matching r/w/x permission trio.',
    deepDive:
      'Lookup requires execute (`x`) on every ancestor directory component. `01000` (sticky bit on `/tmp`) restricts unlinking to the owner or root. UID 0 bypasses standard DAC checks unless restricted by capabilities/LSMs.',
    tryCmd: 'ls -ld /tmp /etc/passwd',
    syscalls: ['fchmodat', 'fchownat', 'faccessat2'],
  },
  {
    id: 'boot',
    title: 'Simulated Boot Process',
    layer: 'hardware',
    summary: 'Firmware → Bootloader → Kernel init → PID 1 → Service targets.',
    beginner:
      'A real Linux host starts firmware (UEFI), loads the kernel & initramfs via GRUB, mounts `/`, and starts PID 1 (`systemd`) to launch SSH, networking, and your login shell.',
    deepDive:
      'During initramfs pivot_root, early drivers locate the root block device. `systemd` parses unit dependency graphs (`Wants=`, `After=`), starts `journald` and network units, and transitions to `multi-user.target` (NexShell simulates this cleanly without booting a real kernel).',
    tryCmd: 'ps -ef | head -n 6',
    syscalls: ['mount', 'pivot_root', 'execve'],
  },
  {
    id: 'services',
    title: 'Services & Daemons',
    layer: 'kernel',
    summary: 'Long-running background processes supervised by systemd units.',
    beginner:
      'Servers like `nginx` and `sshd` run continuously in the background as daemons. `systemctl` starts, stops, enables, and reports their health and listening ports.',
    deepDive:
      'Unit files declare `ExecStart`, restart policies, and cgroup limits. `systemd` tracks main PIDs, captures stdout/stderr streams into `journald`, and isolates failures so a crashed worker does not destabilize PID 1.',
    tryCmd: 'systemctl list-units --type=service',
    syscalls: ['socket', 'bind', 'listen', 'accept4'],
  },
  {
    id: 'signals',
    title: 'Signals & IPC',
    layer: 'syscall',
    summary: 'Asynchronous notifications (`SIGTERM`, `SIGKILL`, `SIGHUP`) between processes.',
    beginner:
      'Signals let you ask a process to reload config (`SIGHUP`), shut down politely (`SIGTERM` / 15), or stop immediately (`SIGKILL` / 9) if it refuses to exit.',
    deepDive:
      '`SIGTERM` (15) is delivered to the process signal handler so it can flush buffers and close sockets cleanly. `SIGKILL` (9) and `SIGSTOP` (19) cannot be caught or ignored; the kernel immediately reaps or suspends the task.',
    tryCmd: 'kill -l',
    syscalls: ['kill', 'rt_sigaction', 'exit_group'],
  },
];

interface SyscallFlow {
  id: string;
  label: string;
  steps: { stage: string; detail: string; layer: string }[];
}

const SYSCALL_FLOWS: SyscallFlow[] = [
  {
    id: 'cat',
    label: 'cat /etc/hostname',
    steps: [
      { stage: '1. Userspace (shell)', detail: 'Shell forks child and runs execve("/bin/cat", ["cat", "/etc/hostname"])', layer: 'Ring 3' },
      { stage: '2. Syscall: openat()', detail: 'VFS walks dentries / -> etc -> hostname, checks read permission bit', layer: 'Ring 0' },
      { stage: '3. Syscall: read()', detail: 'Kernel copies bytes from page cache/inode buffer into fd=3 userspace buf', layer: 'Ring 0' },
      { stage: '4. Syscall: write(1)', detail: 'cat writes bytes to stdout (fd=1) which renders in NexShell terminal', layer: 'Ring 3 → 0' },
      { stage: '5. Syscall: close() / exit(0)', detail: 'Kernel releases fd=3 and returns exit status 0 to parent shell', layer: 'Ring 0' },
    ],
  },
  {
    id: 'mkdir',
    label: 'mkdir /tmp/demo',
    steps: [
      { stage: '1. Userspace (mkdir)', detail: 'Parses target path and invokes libc wrapper mkdir("/tmp/demo", 0755)', layer: 'Ring 3' },
      { stage: '2. Syscall: mkdirat()', detail: 'VFS checks write+exec bits on parent /tmp and verifies "demo" does not exist', layer: 'Ring 0' },
      { stage: '3. Inode Allocation', detail: 'Allocates directory inode, applies umask (0755 & ~0022), sets owner uid/gid', layer: 'Ring 0' },
      { stage: '4. Return 0', detail: 'Returns 0 to userspace; Visual VFS Explorer updates immediately', layer: 'Ring 3' },
    ],
  },
  {
    id: 'kill',
    label: 'kill -15 <pid>',
    steps: [
      { stage: '1. Userspace (kill)', detail: 'Parses signal 15 (SIGTERM) and target PID from arguments', layer: 'Ring 3' },
      { stage: '2. Syscall: kill(pid, 15)', detail: 'Kernel verifies caller UID matches target owner or caller is root', layer: 'Ring 0' },
      { stage: '3. Signal Queue', detail: 'Enqueues SIGTERM in target task pending mask; invokes handler if registered', layer: 'Ring 0' },
      { stage: '4. Cleanup & Reap', detail: 'Process exits cleanly, kernel frees memory & closes open fds/sockets', layer: 'Ring 0' },
    ],
  },
  {
    id: 'ls',
    label: 'ls /var/log',
    steps: [
      { stage: '1. Syscall: openat(O_DIR)', detail: 'Opens /var/log directory fd after checking read+execute bits', layer: 'Ring 0' },
      { stage: '2. Syscall: getdents64()', detail: 'Reads directory entries (name, inode, node type) into userspace buffer', layer: 'Ring 0' },
      { stage: '3. Format & write(1)', detail: 'Sorts entries, optionally calls newfstatat() for -l, writes to stdout', layer: 'Ring 3 → 0' },
    ],
  },
];

export const KernelExplorerPanel: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  onRunInTerminal,
}) => {
  const { t } = useI18n();
  const [snap, setSnap] = useState<KernelExplorerSnapshot | null>(null);
  const [depth, setDepth] = useState<'beginner' | 'deep'>('beginner');
  const [selectedTopicId, setSelectedTopicId] = useState<TopicId>('vfs');
  const [flowId, setFlowId] = useState<string>('cat');
  const [flowStep, setFlowStep] = useState<number>(0);
  const [loading, setLoading] = useState(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await api.getKernelExplorer(tabId);
        if (cancelled) return;
        setSnap(data);
        setErrorMsg(null);
      } catch (err) {
        if (!cancelled) setErrorMsg(String(err));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [tabId, distroId, vfsRevision]);

  const refresh = async () => {
    try {
      const data = await api.getKernelExplorer(tabId);
      setSnap(data);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const activeTopic = TOPICS.find((tp) => tp.id === selectedTopicId) ?? TOPICS[0];
  const activeFlow = SYSCALL_FLOWS.find((f) => f.id === flowId) ?? SYSCALL_FLOWS[0];

  if (loading && !snap) {
    return <div className="lab-empty">{t('netlab.refresh')}…</div>;
  }

  return (
    <div className="netlab-root">
      <div className="lab-banner">
        <AlertTriangle size={14} />
        <span>{t('kernel.simBanner')}</span>
        <div className="lab-banner-stats mono">
          <span>{snap?.kernel_sim_version}</span>
        </div>
      </div>

      {errorMsg && (
        <div className="lab-error" role="alert">
          {errorMsg}
        </div>
      )}

      <div className="lab-toolbar">
        <div className="lab-presets">
          <span className="lab-section-label">{t('kernel.depth')}</span>
          <Button
            variant={depth === 'beginner' ? 'primary' : 'ghost'}
            size="sm"
            onClick={() => setDepth('beginner')}
          >
            {t('kernel.beginner')}
          </Button>
          <Button
            variant={depth === 'deep' ? 'primary' : 'ghost'}
            size="sm"
            onClick={() => setDepth('deep')}
          >
            {t('kernel.deepDive')}
          </Button>
        </div>
        <Button variant="ghost" size="sm" onClick={() => void refresh()}>
          <RefreshCw size={13} />
          {t('netlab.refresh')}
        </Button>
      </div>

      {snap && (
        <div className="kern-metrics">
          <div className="kern-metric">
            <span className="lab-muted">VFS Nodes</span>
            <strong className="mono tabular">{snap.vfs_node_count}</strong>
            <span className="lab-muted tabular">
              {snap.vfs_file_count}f · {snap.vfs_dir_count}d · {snap.vfs_symlink_count}l · {snap.vfs_device_count}dev
            </span>
          </div>
          <div className="kern-metric">
            <span className="lab-muted">Processes</span>
            <strong className="mono tabular">{snap.process_count}</strong>
            <span className="lab-muted tabular">{snap.running_processes} running</span>
          </div>
          <div className="kern-metric">
            <span className="lab-muted">Services</span>
            <strong className="mono tabular">{snap.active_services}</strong>
            <span className="lab-muted tabular">{snap.failed_services} failed</span>
          </div>
          <div className="kern-metric">
            <span className="lab-muted">Memory (sim)</span>
            <strong className="mono tabular">
              {Math.round(snap.mem_used_mb)} / {Math.round(snap.mem_total_mb)} MB
            </strong>
            <span className="lab-muted mono">eth0: {snap.eth0_operstate}</span>
          </div>
        </div>
      )}

      <div className="netlab-grid">
        {/* Interactive Stack Diagram */}
        <section className="lab-card">
          <header className="lab-card-head">
            <Layers size={15} />
            <h3>{t('kernel.stack')}</h3>
          </header>
          <div className="kern-stack">
            <button
              type="button"
              className={`kern-layer ${activeTopic.layer === 'userspace' ? 'is-active' : ''}`}
              onClick={() => setSelectedTopicId('userspace')}
            >
              <span className="kern-layer-tag">Ring 3</span>
              <strong>Userspace Apps & Shell</strong>
              <span className="lab-muted">bash, grep, nginx, git, docker (sim)</span>
            </button>
            <ArrowDown size={14} className="kern-arrow" />
            <button
              type="button"
              className={`kern-layer ${activeTopic.layer === 'syscall' ? 'is-active' : ''}`}
              onClick={() => setSelectedTopicId('syscalls')}
            >
              <span className="kern-layer-tag">Trap</span>
              <strong>System Call Interface (ABI)</strong>
              <span className="lab-muted">openat · read · write · clone · kill</span>
            </button>
            <ArrowDown size={14} className="kern-arrow" />
            <div className="kern-subgrid">
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'vfs' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('vfs')}
              >
                <HardDrive size={13} /> VFS
              </button>
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'processes' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('processes')}
              >
                <Cpu size={13} /> Scheduler
              </button>
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'memory' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('memory')}
              >
                <Zap size={13} /> Memory
              </button>
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'permissions' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('permissions')}
              >
                <Lock size={13} /> DAC/Perms
              </button>
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'services' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('services')}
              >
                <Server size={13} /> Services
              </button>
              <button
                type="button"
                className={`kern-sub ${selectedTopicId === 'devices' ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId('devices')}
              >
                <Terminal size={13} /> Devices
              </button>
            </div>
            <ArrowDown size={14} className="kern-arrow" />
            <button
              type="button"
              className={`kern-layer ${activeTopic.layer === 'hardware' ? 'is-active' : ''}`}
              onClick={() => setSelectedTopicId('boot')}
            >
              <span className="kern-layer-tag">Sim HW</span>
              <strong>NexShell Virtual Machine Layer</strong>
              <span className="lab-muted">
                {snap?.distro_name} · {snap?.net_interface_count} NICs · {snap?.net_route_count} routes
              </span>
            </button>
          </div>
        </section>

        {/* Topic Inspector */}
        <section className="lab-card">
          <header className="lab-card-head">
            <Cpu size={15} />
            <h3>{activeTopic.title}</h3>
            <span className="lab-head-spacer" />
            <Badge tone="accent">{depth === 'beginner' ? t('kernel.beginner') : t('kernel.deepDive')}</Badge>
          </header>
          <div className="lab-quick-cmds">
            {TOPICS.map((tp) => (
              <button
                key={tp.id}
                type="button"
                className={`lab-chip ${selectedTopicId === tp.id ? 'is-active' : ''}`}
                onClick={() => setSelectedTopicId(tp.id)}
              >
                {tp.title}
              </button>
            ))}
          </div>
          <p className="kern-summary">{activeTopic.summary}</p>
          <p className="kern-body">
            {depth === 'beginner' ? activeTopic.beginner : activeTopic.deepDive}
          </p>
          <div className="lab-quick-cmds">
            {activeTopic.syscalls.map((sc) => (
              <span key={sc} className="tag mono">
                {sc}()
              </span>
            ))}
          </div>
          <div className="lab-toolbar-actions">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onRunInTerminal(activeTopic.tryCmd)}
            >
              <Play size={13} />
              Try `{activeTopic.tryCmd}`
            </Button>
          </div>
        </section>

        {/* Interactive Syscall Flow Explorer */}
        <section className="lab-card lab-card-wide">
          <header className="lab-card-head">
            <Zap size={15} />
            <h3>{t('kernel.syscallFlow')}</h3>
          </header>
          <div className="lab-quick-cmds">
            {SYSCALL_FLOWS.map((f) => (
              <button
                key={f.id}
                type="button"
                className={`lab-chip mono ${flowId === f.id ? 'is-active' : ''}`}
                onClick={() => {
                  setFlowId(f.id);
                  setFlowStep(0);
                }}
              >
                {f.label}
              </button>
            ))}
          </div>
          <div className="kern-flow-steps">
            {activeFlow.steps.map((st, idx) => (
              <button
                key={st.stage}
                type="button"
                className={`kern-flow-step ${idx === flowStep ? 'is-active' : ''}`}
                onClick={() => setFlowStep(idx)}
              >
                <div className="kern-flow-top">
                  <strong>{st.stage}</strong>
                  <Badge tone={st.layer.includes('0') ? 'warning' : 'neutral'}>{st.layer}</Badge>
                </div>
                <span className="lab-row-sub">{st.detail}</span>
              </button>
            ))}
          </div>
        </section>

        {snap && (
          <section className="lab-card lab-card-wide">
            <header className="lab-card-head">
              <Server size={15} />
              <h3>{t('kernel.liveState')}</h3>
            </header>
            <div className="netlab-grid">
              <pre className="lab-output mono">{snap.proc_meminfo_excerpt}</pre>
              <div className="lab-list">
                {snap.top_processes.map(([pid, ppid, user, cmd, cpu, mem]) => (
                  <div key={pid} className="lab-row lab-row-compact mono">
                    <span>PID {pid}</span>
                    <span className="lab-muted">ppid {ppid}</span>
                    <span className="lab-muted">{user}</span>
                    <span style={{ flex: 1 }}>{cmd}</span>
                    <span className="tabular">{cpu.toFixed(1)}% CPU · {mem.toFixed(1)}% MEM</span>
                  </div>
                ))}
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
};
