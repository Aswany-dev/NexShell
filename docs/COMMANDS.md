<!-- Auto-generated from nexshell-shell::registry via nexshell-docgen. Do not hand-edit. -->

# Supported Commands Reference

All commands execute strictly inside NexShell's pure-Rust simulation engine and host-isolated virtual filesystem (host process spawning is never imported or called in simulation crates).

## Summary (Generated from Registry)

| Metric | Count |
| ------ | -----:|
| Canonical Commands | 107 |
| Aliases | 9 |
| Total Invocable Names | 116 |
| Fully Implemented | 63 |
| Partially Implemented | 6 |
| Simulated | 38 |

### Status Legend

- **Implemented**: Works end-to-end against NexShell's virtual filesystem and shell runtime.
- **Partial**: Implements a practical subset of real GNU/POSIX behavior; gaps are documented in Notes.
- **Simulated**: Returns deterministic educational fixtures without touching host OS services, packages, or network sockets.

## Navigation (7)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `pwd` | — | Implemented | All | `pwd` | — | Prints the active virtual working directory. |
| `cd` | — | Implemented | All | `cd [DIR \| ~ \| .. \| -]` | — | Enforces VFS directory existence, symlink resolution, and execute bits. |
| `ls` | — | Implemented | All | `ls [OPTIONS] [FILE...]` | `-l`, `-a, --all`, `-A, --almost-all`, `-h, --human-readable`, `-R, --recursive`, `-t`, `-S`, `-r, --reverse`, `-1` | Reads live VFS directory entries with ANSI file-type coloring. |
| `tree` | — | Implemented | All | `tree [-a] [-L DEPTH] [DIR]` | `-a`, `-L DEPTH` | Walks the virtual directory hierarchy with depth control. |
| `realpath` | — | Implemented | All | `realpath PATH...` | — | Normalizes relative segments and resolves VFS symlinks. |
| `basename` | — | Implemented | All | `basename PATH [SUFFIX]` | — | Strips directory components and optional trailing suffix. |
| `dirname` | — | Implemented | All | `dirname PATH` | — | Returns the parent POSIX path component (or '.' if no slash). |

## Files (11)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `mkdir` | — | Implemented | All | `mkdir [OPTIONS] DIR...` | `-p, --parents`, `-m MODE, --mode MODE`, `-v` | Creates real VFS directories respecting umask and permissions. |
| `touch` | — | Implemented | All | `touch FILE...` | — | Creates empty files or updates modification timestamps inside the VFS. |
| `cp` | — | Implemented | All | `cp [OPTIONS] SOURCE... DEST` | `-r, -R`, `-a`, `-v` | Copies files and directory trees inside the VFS; -f and -p are accepted no-ops. |
| `mv` | — | Implemented | All | `mv [OPTIONS] SOURCE... DEST` | `-v`, `-n` | Moves or renames VFS nodes atomically; -f is accepted. |
| `rm` | — | Implemented | All | `rm [OPTIONS] FILE...` | `-r, -R`, `-f`, `-v`, `-d` | Removes VFS files and trees while protecting virtual root '/'. |
| `rmdir` | — | Implemented | All | `rmdir DIR...` | — | Refuses to delete non-empty directories. |
| `ln` | — | Partial | All | `ln [-s] [-f] TARGET LINK_NAME` | `-s`, `-f` | Symbolic links (-s) are real VFS symlinks; hard links fall back to file copy. |
| `stat` | — | Implemented | All | `stat FILE...` | — | Displays virtual inode, link count, size, mode, UID/GID, and timestamps. |
| `file` | — | Implemented | All | `file FILE...` | — | Detects directories, symlinks, devices, gzip, tar, shell scripts, ASCII, and binary data. |
| `readlink` | — | Implemented | All | `readlink [-f] LINK` | `-f` | Reads symlink target directly or canonicalizes with -f. |
| `find` | — | Implemented | All | `find [PATH] [EXPR...]` | `-name GLOB`, `-iname GLOB`, `-type f\|d\|l`, `-perm MODE`, `-empty`, `-maxdepth N`, `-size +N\|-N` | Recursively searches the VFS using name, type, depth, perm, empty, and size predicates. |

## Text (16)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `echo` | — | Implemented | All | `echo [-n] [-e] [TEXT...]` | `-n`, `-e`, `-ne` | Prints arguments with optional -n and -e escape interpretation. |
| `printf` | — | Partial | All | `printf FORMAT [ARG...]` | — | Supports %s, %d, and \n/\t/\\ escapes; width/precision specifiers are not yet implemented. |
| `cat` | — | Implemented | All | `cat [OPTIONS] [FILE...]` | `-n`, `-b`, `-E, -A` | Concatenates VFS files or stdin; -T and -v are accepted no-ops. |
| `head` | — | Implemented | All | `head [-n NUM] [-c NUM] [FILE...]` | `-n NUM`, `-c NUM` | Supports line counts (-n, -nN, -N), byte counts (-c), and multi-file headers. |
| `tail` | — | Implemented | All | `tail [-n NUM] [-c NUM] [FILE...]` | `-n NUM`, `-c NUM`, `-f` | Supports line/byte slices from the end; -f is accepted without live streaming. |
| `wc` | — | Implemented | All | `wc [-l] [-w] [-c] [-m] [FILE...]` | `-l`, `-w`, `-c, -m` | Counts lines, words, and bytes with multi-file totals. |
| `grep` | `egrep` | Implemented | All | `grep [OPTIONS] PATTERN [FILE...]` | `-i`, `-n`, `-v`, `-r, -R`, `-c`, `-l`, `-o`, `-w` | Uses Rust regex matching with ANSI match highlighting; -E/-P/-H are accepted. |
| `sort` | — | Implemented | All | `sort [OPTIONS] [FILE...]` | `-r`, `-n`, `-u`, `-f`, `-k COL`, `-t SEP` | Supports lexical, numeric, reverse, unique, case-insensitive, and column sorting. |
| `uniq` | — | Implemented | All | `uniq [-c] [-d] [-u] [-i] [FILE...]` | `-c`, `-d`, `-u`, `-i` | Filters or counts adjacent duplicate lines from files or stdin. |
| `cut` | — | Implemented | All | `cut [-d DELIM] [-f FIELDS \| -c CHARS] [FILE...]` | `-d DELIM`, `-f FIELDS`, `-c CHARS` | Extracts delimited field lists/ranges or character indices. |
| `tr` | — | Implemented | All | `tr [-d] [-s] SET1 [SET2]` | `-d`, `-s` | Supports character ranges, [:lower:]/[:upper:]/[:digit:], -d, and -s. |
| `diff` | — | Partial | All | `diff [-u] [-i] [-q] FILE1 FILE2` | `-u`, `-i`, `-q` | Uses index-by-index line comparison rather than Myers/LCS hunk alignment. |
| `tee` | — | Implemented | All | `tee [-a] FILE...` | `-a` | Copies stdin to stdout and simultaneously writes or appends to VFS files. |
| `xargs` | — | Implemented | All | `xargs [-n N] [-I REP] [COMMAND [ARGS...]]` | `-n N`, `-I REP` | Dispatches commands strictly inside NexShell's simulator with recursion guard. |
| `sed` | — | Partial | All | `sed [-n] [-i] [-e SCRIPT] SCRIPT [FILE...]` | `-n`, `-i`, `-e SCRIPT` | Supports s/pat/rep/[g][i] and single/range/regex d/p commands; executes first script only. |
| `awk` | `gawk` | Partial | All | `awk [-F SEP] 'PROGRAM' [FILE...]` | `-F SEP` | Supports -F, BEGIN/END, NR comparisons, /regex/, print, $0..$N, NF, $NF, and +=/++/=. |

## Permissions (9)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `chmod` | — | Implemented | All | `chmod [OPTIONS] MODE FILE...` | `-R, --recursive`, `-v` | Enforces real octal (including sticky/suid bits) and symbolic modes inside the VFS. |
| `chown` | — | Implemented | All | `chown [-R] OWNER[:GROUP] FILE...` | `-R, --recursive` | Requires simulated root/sudo privileges to reassign owner or group. |
| `chgrp` | — | Implemented | All | `chgrp GROUP FILE...` | — | Delegates to VFS ownership updates via chown. |
| `umask` | — | Implemented | All | `umask [OCTAL]` | — | Reads or updates the session's octal file-creation mask. |
| `id` | — | Implemented | All | `id [USER]` | — | Prints simulated UID, GID, and supplementary groups for current user or root. |
| `groups` | — | Implemented | All | `groups` | — | Prints supplementary groups for the active session user. |
| `whoami` | — | Implemented | All | `whoami` | — | Prints the active simulated session username. |
| `sudo` | — | Implemented | All | `sudo COMMAND [ARGS...]` | — | Temporarily elevates to simulated root, logs to /var/log/auth.log, then restores user. |
| `su` | — | Implemented | All | `su [USER]` | — | Switches between the default user and simulated root inside the sandbox. |

## System (28)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `hostname` | — | Implemented | All | `hostname [-I]` | `-I` | Prints the simulated distro hostname or lab IP with -I. |
| `uname` | — | Simulated | All | `uname [-a\|-r\|-m\|-n\|-s]` | `-a`, `-r`, `-m`, `-n`, `-s` | Prints simulated Linux kernel metadata matching the active distro profile. |
| `date` | — | Implemented | All | `date [+FORMAT]` | — | Uses current UTC clock and supports strftime +FORMAT strings. |
| `uptime` | — | Simulated | All | `uptime` | — | Shows simulated uptime derived from VFS age plus static load averages. |
| `cal` | — | Implemented | All | `cal` | — | Computes the exact weekday alignment and day count for the current UTC month. |
| `env` | `printenv` | Implemented | All | `env [VAR]` | — | Lists sorted session environment variables or queries a single variable. |
| `export` | — | Implemented | All | `export [KEY=VALUE...]` | — | Stores variables in the active session environment. |
| `unset` | — | Implemented | All | `unset KEY...` | — | Removes variables from the session environment. |
| `alias` | — | Implemented | All | `alias [NAME='CMD' \| NAME]` | — | Supports defining, inspecting, listing, and single-level expansion of aliases. |
| `unalias` | — | Implemented | All | `unalias NAME...` | — | Deletes defined aliases from the current session. |
| `history` | — | Implemented | All | `history [-c]` | `-c` | Displays up to 1,000 recent session commands or clears with -c. |
| `clear` | — | Implemented | All | `clear` | — | Signals the terminal UI to clear its visible output buffer. |
| `which` | — | Implemented | All | `which COMMAND...` | — | Resolves registered NexShell commands and simulated /usr/bin entries. |
| `type` | — | Implemented | All | `type COMMAND...` | — | Uses the command registry to distinguish aliases, builtins, and utilities. |
| `help` | — | Implemented | All | `help` | — | Generated dynamically from nexshell-shell::registry. |
| `man` | — | Implemented | All | `man COMMAND` | — | Generates manual pages dynamically from nexshell-shell::registry. |
| `neofetch` | — | Simulated | All | `neofetch` | — | Renders simulated distro ASCII art, live VFS node count, and package count. |
| `true` | — | Implemented | All | `true` | — | Always exits with status code 0. |
| `false` | — | Implemented | All | `false` | — | Always exits with status code 1. |
| `exit` | — | Implemented | All | `exit [CODE]` | — | Logs out of simulated root; otherwise prints a tab note and returns optional code. |
| `sleep` | — | Simulated | All | `sleep [SECONDS]` | — | Returns immediately without blocking the terminal simulator. |
| `test` | `[` | Partial | All | `test EXPR \| [ EXPR ]` | `-e PATH`, `-f FILE`, `-d DIR`, `-x FILE`, `-z STR`, `-n STR`, `!` | Supports -e/-f/-d/-x/-z/-n, !, =/==/!=, and integer comparisons; no -a/-o chains. |
| `seq` | — | Implemented | All | `seq [FIRST [INC]] LAST` | — | Supports ascending/descending integer sequences (capped at 5,000 items). |
| `expr` | — | Implemented | All | `expr A OP B` | — | Evaluates binary integer arithmetic (+, -, *, /, %). |
| `bash` | `sh`, `zsh` | Implemented | All | `bash [-c CMD \| SCRIPT [ARGS...]]` | `-c CMD` | Executes VFS scripts or -c strings purely inside NexShell with recursion guards. |
| `source` | `.` | Implemented | All | `source SCRIPT [ARGS...] \| . SCRIPT [ARGS...]` | — | Runs commands from a VFS file in the current session environment. |
| `docker` | — | Simulated | All | `docker <SUBCOMMAND> [ARGS...]` | `-d`, `-a` | Simulates containers, images, volumes, networks, Dockerfile builds & Compose without a real Docker daemon. |
| `git` | — | Simulated | All | `git <SUBCOMMAND> [ARGS...]` | `-m`, `--oneline` | Simulates Git repositories, branching, 3-way merges, conflicts, rebase, remotes & PRs directly against NexShell's VFS. |

## Processes (10)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `ps` | — | Simulated | All | `ps [aux \| -ef \| -e \| -f \| -A]` | `aux`, `-ef`, `-e, -A` | Reads NexShell's simulated process table (updated by kill/pkill and background jobs). |
| `kill` | — | Simulated | All | `kill [-9 \| -15 \| -TERM \| -KILL \| -HUP \| -l] PID...` | `-9, -KILL`, `-15, -TERM`, `-1, -HUP`, `-l` | Removes target PID from the simulated process table and logs to journalctl. |
| `pkill` | — | Simulated | All | `pkill PATTERN` | — | Removes non-init simulated processes matching a case-insensitive command substring. |
| `nice` | — | Simulated | All | `nice [-n ADJUSTMENT] [COMMAND [ARG]...]` | `-n` | Runs a simulated command with an adjusted scheduling priority (-20 to 19); negative values require root. |
| `renice` | — | Simulated | All | `renice [-n] PRIORITY [-p] PID...` | `-n`, `-p` | Modifies simulated process niceness in ProcessTable; negative values and other users' PIDs require root. |
| `top` | `htop` | Simulated | All | `top` | — | Prints a non-interactive snapshot of simulated CPU, memory, and processes. |
| `free` | — | Simulated | All | `free [-h \| -m]` | `-h`, `-m` | Displays static simulated RAM and swap figures. |
| `df` | — | Simulated | All | `df [-h] [-T]` | `-h`, `-T` | Combines live VFS disk usage with a simulated 48G root partition layout. |
| `du` | — | Implemented | All | `du [-h] [-s] [--max-depth=N] [PATH...]` | `-h`, `-s`, `--max-depth=N` | Computes real recursive size totals from VFS node data. |
| `lsblk` | — | Simulated | All | `lsblk` | — | Displays a static educational block-device tree. |

## Archives (3)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `tar` | — | Implemented | All | `tar [-c\|-x\|-t] [-z] [-v] [-f ARCHIVE] [-C DIR] [PATHS...]` | `-c`, `-x`, `-t`, `-z`, `-v`, `-f FILE`, `-C DIR` | Creates, lists, and extracts real in-memory tar/gzip archives with path-traversal protection. |
| `gzip` | — | Implemented | All | `gzip [-d] [-k] [-c] FILE...` | `-d`, `-k`, `-c` | Performs real flate2 gzip compression/decompression on VFS files. |
| `gunzip` | — | Implemented | All | `gunzip [-k] [-c] FILE.gz...` | `-k`, `-c` | Performs real flate2 gzip decompression on VFS files. |

## Services (2)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `systemctl` | — | Simulated | All | `systemctl ACTION [UNIT]` | — | Controls NexShell's simulated service manager (synced with `ss` and `curl localhost`). |
| `journalctl` | — | Simulated | All | `journalctl [-u UNIT] [-n N] [-p PRIO] [-r]` | `-u, --unit UNIT`, `-n, --lines N`, `-p, --priority PRIO`, `-r, --reverse`, `--no-pager, -b` | Queries structured logs from NexShell's simulated systemd journal. |

## Networking (15)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `curl` | — | Simulated | All | `curl [OPTIONS] URL` | `-I, --head`, `-v, --verbose`, `-s, --silent`, `-X METHOD`, `-o FILE` | Returns simulated HTTP fixtures without opening any host network socket. |
| `wget` | — | Simulated | All | `wget [-O FILE] [-q] URL` | `-O FILE`, `-q` | Writes simulated download fixtures into the VFS with no live network access. |
| `ssh` | — | Simulated | All | `ssh USER@HOST` | — | Simulates authentication banner checks for predefined lab hosts only. |
| `ping` | — | Simulated | All | `ping [-c COUNT] HOST` | `-c COUNT` | Simulates ICMP echo replies locally (no raw sockets or external packets). |
| `ip` | — | Simulated | All | `ip [addr \| route \| link]` | — | Displays static simulated lo/eth0 interface and routing table fixtures. |
| `ifconfig` | — | Simulated | All | `ifconfig` | — | Legacy simulated view of eth0 and lo interfaces. |
| `ss` | `netstat` | Simulated | All | `ss [-tuln]` | `-tuln` | Lists listening sockets dynamically derived from active simulated services. |
| `dig` | — | Simulated | All | `dig [DOMAIN]` | — | Returns simulated DNS A-records for lab hosts or placeholder IP. |
| `nslookup` | — | Simulated | All | `nslookup [DOMAIN]` | — | Returns simulated DNS resolution records locally. |
| `nmap` | — | Simulated | All | `nmap LAB_HOST` | — | Lab-only simulation: strictly rejects non-lab targets and sends zero packets. |
| `traceroute` | — | Simulated | All | `traceroute HOST` | — | Traces simulated IPv4 routing hops using NetworkState without real sockets. |
| `ufw` | — | Simulated | All | `sudo ufw ACTION [ARGS...]` | `numbered` | Modifies NexShell's simulated firewall ruleset (no host firewall changes). |
| `ssh-keygen` | — | Simulated | All | `ssh-keygen [-t ed25519\|rsa] [-f FILE] [-C COMMENT]` | `-t`, `-f`, `-C` | Generates placeholder educational SSH keypairs inside the isolated VFS (~/.ssh). |
| `ssh-copy-id` | — | Simulated | All | `ssh-copy-id [-i KEY] USER@HOST` | `-i` | Installs a simulated public key into a lab host's authorized_keys list. |
| `scp` | — | Simulated | All | `scp SOURCE DEST` | — | Copies files between the isolated VFS and simulated SSH lab hosts (no real network). |

## Packages (6)

| Command | Aliases | Status | Distros | Syntax | Flags | Notes |
| ------- | ------- | ------ | ------- | ------ | ----- | ----- |
| `apt` | — | Simulated | ubuntu, kali, debian | `sudo apt ACTION [PKG...]` | `-y, --yes` | Updates NexShell's simulated Debian/Ubuntu/Kali package DB and /usr/bin stubs. |
| `apt-get` | — | Simulated | ubuntu, kali, debian | `sudo apt-get ACTION [PKG...]` | `-y, --yes` | Shares simulated Debian/Ubuntu/Kali package state with `apt`. |
| `dpkg` | — | Simulated | ubuntu, kali, debian | `dpkg [-l \| -s PKG]` | `-l`, `-s PKG` | Inspects installed packages in the simulated Debian package database. |
| `pacman` | — | Simulated | arch | `sudo pacman FLAG [PKG...]` | `-Sy, -Syu`, `-S PKG`, `-R, -Rns PKG`, `-Q`, `-Ss TERM` | Manages simulated Arch Linux core/extra packages; refuses AUR packages. |
| `yay` | — | Simulated | arch | `yay FLAG [PKG...]` | `-Ss TERM`, `-S PKG`, `-Q` | Extends simulated Arch package management with AUR catalog entries. |
| `dnf` | — | Simulated | fedora | `sudo dnf ACTION [PKG...]` | `-y` | Manages simulated Fedora RPM package state and /usr/bin stubs. |

## Shell Language Features

- Single quotes (`'...'`), double quotes (`"..."`), backslash escapes (`\`)
- Environment variables (`$VAR`, `${VAR}`, `$?`, `$1..$9`, `$#`, `$@`, `$0`)
- Command substitution (`$(...)`, guarded recursion depth 8)
- Glob expansion (`*`, `?`, `[a-z]`, `[!a-z]`) disabled cleanly inside quotes
- Pipelines (`|`), logical chaining (`&&`, `||`, `;`)
- Redirections (`>`, `>>`, `<`, `2>`, `2>>`, `2>&1`, `&>`, `&>>`) honoring `/dev/null`
- Control flow: `if`/`elif`/`else`/`fi`, `for ... in ...; do ...; done`, `while ...; do ...; done`
- Executable VFS scripts (`chmod +x script.sh && ./script.sh`)
- Output safety cap (2 MiB) and loop iteration guard (10,000 iterations)

---

Regenerate with `cargo run -p nexshell-shell --bin nexshell-docgen` and verify in CI with `--check`.
