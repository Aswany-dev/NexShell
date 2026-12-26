# Supported Commands Reference

All commands run strictly inside NexShell's pure-Rust simulation engine and isolated virtual filesystem.

## Beginner
`pwd`, `cd`, `ls`, `mkdir`, `touch`, `echo`, `printf`, `cat`, `clear`, `whoami`, `hostname`, `date`, `history`, `man`, `help`, `tree`, `which`, `type`, `uname`, `uptime`, `cal`, `neofetch`

## Intermediate
`cp`, `mv`, `rm`, `rmdir`, `ln`, `readlink`, `stat`, `file`, `find`, `grep`, `head`, `tail`, `wc`, `chmod`, `chown`, `chgrp`, `umask`, `id`, `groups`, `sudo`, `su`, `ps`, `kill`, `pkill`, `top`, `htop`, `free`, `df`, `du`, `lsblk`, `tar`, `gzip`, `gunzip`, `tee`, `env`, `export`, `unset`, `alias`, `unalias`, `realpath`, `basename`, `dirname`

## Advanced
`awk`, `sed`, `xargs`, `sort`, `uniq`, `cut`, `tr`, `diff`, `systemctl`, `journalctl`, `curl` (simulated), `wget` (simulated), `ssh` (simulated), `ping` (simulated), `ip` (simulated), `ifconfig` (simulated), `ss` (simulated), `netstat` (simulated), `dig` (simulated), `nslookup` (simulated), `nmap` (lab-only simulation), `bash`, `sh`, `source`, `test`, `[`, `seq`, `expr`

## Distribution-Specific Package Managers
- **Ubuntu / Kali Linux / Debian**: `apt`, `apt-get`, `dpkg`
- **Arch Linux**: `pacman`, `yay` (AUR simulation)
- **Fedora**: `dnf`

## Shell Language Features
- Single quotes (`'...'`), double quotes (`"..."`), backslash escapes (`\`)
- Environment variables (`$VAR`, `${VAR}`, `$?`, `$1..$9`, `$#`, `$@`, `$0`)
- Command substitution (`$(...)`, guarded recursion depth 8)
- Glob expansion (`*`, `?`, `[a-z]`, `[!a-z]`) disabled cleanly inside quotes
- Pipelines (`|`), logical chaining (`&&`, `||`, `;`)
- Redirections (`>`, `>>`, `<`, `2>`, `2>>`, `2>&1`, `&>`, `&>>`) honoring `/dev/null`
- Control flow: `if`/`elif`/`else`/`fi`, `for ... in ...; do ...; done`, `while ...; do ...; done`
- Executable VFS scripts (`chmod +x script.sh && ./script.sh`)
