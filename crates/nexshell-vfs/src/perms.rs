use serde::{Deserialize, Serialize};

use crate::error::{VfsError, VfsResult};
use crate::node::NodeKind;

/// POSIX file permission bits (including setuid/setgid/sticky bits in upper octal digit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode(pub u16);

impl Mode {
    pub fn new(bits: u16) -> Self {
        Self(bits & 0o7777)
    }

    pub fn bits(self) -> u16 {
        self.0 & 0o7777
    }

    pub fn format_rwx(self) -> String {
        let m = self.bits();
        let mut s = String::with_capacity(9);
        // Owner
        s.push(if m & 0o400 != 0 { 'r' } else { '-' });
        s.push(if m & 0o200 != 0 { 'w' } else { '-' });
        s.push(match (m & 0o100 != 0, m & 0o4000 != 0) {
            (true, true) => 's',
            (false, true) => 'S',
            (true, false) => 'x',
            (false, false) => '-',
        });
        // Group
        s.push(if m & 0o040 != 0 { 'r' } else { '-' });
        s.push(if m & 0o020 != 0 { 'w' } else { '-' });
        s.push(match (m & 0o010 != 0, m & 0o2000 != 0) {
            (true, true) => 's',
            (false, true) => 'S',
            (true, false) => 'x',
            (false, false) => '-',
        });
        // Other
        s.push(if m & 0o004 != 0 { 'r' } else { '-' });
        s.push(if m & 0o002 != 0 { 'w' } else { '-' });
        s.push(match (m & 0o001 != 0, m & 0o1000 != 0) {
            (true, true) => 't',
            (false, true) => 'T',
            (true, false) => 'x',
            (false, false) => '-',
        });
        s
    }

    pub fn format_octal(self) -> String {
        format!("{:04o}", self.bits())
    }
}

/// Formats a full 10-character `ls -l` mode string (e.g. `drwxr-xr-x`).
pub fn format_mode(kind: &NodeKind, mode: Mode) -> String {
    let type_char = match kind {
        NodeKind::Directory { .. } => 'd',
        NodeKind::File { .. } => '-',
        NodeKind::Symlink { .. } => 'l',
        NodeKind::Device(_) => 'c',
        NodeKind::ProcVirtual(_) | NodeKind::SysVirtual(_) => '-',
    };
    let mut s = String::with_capacity(10);
    s.push(type_char);
    s.push_str(&mode.format_rwx());
    s
}

/// Identity of the user performing a virtual filesystem operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserContext {
    pub uid: u32,
    pub gid: u32,
    pub username: String,
    pub groups: Vec<String>,
}

impl UserContext {
    pub fn root() -> Self {
        Self {
            uid: 0,
            gid: 0,
            username: "root".to_string(),
            groups: vec!["root".to_string()],
        }
    }

    pub fn regular(username: &str, uid: u32, gid: u32, extra_groups: &[&str]) -> Self {
        let mut groups = vec![username.to_string()];
        for g in extra_groups {
            if !groups.iter().any(|x| x == g) {
                groups.push((*g).to_string());
            }
        }
        Self {
            uid,
            gid,
            username: username.to_string(),
            groups,
        }
    }

    pub fn is_root(&self) -> bool {
        self.uid == 0
    }
}

/// Evaluates whether `user` has read permission on a node owned by `(owner_uid, owner_gid, owner_group)`.
pub fn can_read(
    user: &UserContext,
    mode: Mode,
    owner_uid: u32,
    owner_gid: u32,
    owner_group: &str,
) -> bool {
    if user.is_root() {
        return true;
    }
    let m = mode.bits();
    if user.uid == owner_uid {
        m & 0o400 != 0
    } else if user.gid == owner_gid || user.groups.iter().any(|g| g == owner_group) {
        m & 0o040 != 0
    } else {
        m & 0o004 != 0
    }
}

/// Evaluates whether `user` has write permission on a node.
pub fn can_write(
    user: &UserContext,
    mode: Mode,
    owner_uid: u32,
    owner_gid: u32,
    owner_group: &str,
) -> bool {
    if user.is_root() {
        return true;
    }
    let m = mode.bits();
    if user.uid == owner_uid {
        m & 0o200 != 0
    } else if user.gid == owner_gid || user.groups.iter().any(|g| g == owner_group) {
        m & 0o020 != 0
    } else {
        m & 0o002 != 0
    }
}

/// Evaluates whether `user` has execute/search permission on a node.
pub fn can_exec(
    user: &UserContext,
    mode: Mode,
    owner_uid: u32,
    owner_gid: u32,
    owner_group: &str,
) -> bool {
    let m = mode.bits();
    if user.is_root() {
        // Root can traverse any directory; for regular files, require at least one exec bit.
        return true;
    }
    if user.uid == owner_uid {
        m & 0o100 != 0
    } else if user.gid == owner_gid || user.groups.iter().any(|g| g == owner_group) {
        m & 0o010 != 0
    } else {
        m & 0o001 != 0
    }
}

/// Checks file execution permission (root still requires at least one x bit on regular files).
pub fn can_exec_file(
    user: &UserContext,
    mode: Mode,
    owner_uid: u32,
    owner_gid: u32,
    owner_group: &str,
) -> bool {
    let m = mode.bits();
    if user.is_root() {
        return m & 0o111 != 0;
    }
    can_exec(user, mode, owner_uid, owner_gid, owner_group)
}

/// Parses either octal (`755`, `0644`, `4755`, `1777`) or symbolic (`u+x`, `go-w`, `a=rx`, `+x`, `u=rwx,g=rx,o=`) chmod specifications.
pub fn parse_chmod(current: Mode, is_dir: bool, spec: &str) -> VfsResult<Mode> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(VfsError::InvalidMode {
            spec: spec.to_string(),
        });
    }

    // Octal form
    if trimmed.chars().all(|c| ('0'..='7').contains(&c)) && trimmed.len() <= 4 {
        let bits = u16::from_str_radix(trimmed, 8).map_err(|_| VfsError::InvalidMode {
            spec: spec.to_string(),
        })?;
        return Ok(Mode::new(bits));
    }

    let mut mode = current.bits();
    for clause in trimmed.split(',') {
        if clause.is_empty() {
            return Err(VfsError::InvalidMode {
                spec: spec.to_string(),
            });
        }
        let mut chars = clause.chars().peekable();
        let mut who_u = false;
        let mut who_g = false;
        let mut who_o = false;
        let mut explicit_who = false;

        while let Some(&c) = chars.peek() {
            match c {
                'u' => {
                    who_u = true;
                    explicit_who = true;
                    chars.next();
                }
                'g' => {
                    who_g = true;
                    explicit_who = true;
                    chars.next();
                }
                'o' => {
                    who_o = true;
                    explicit_who = true;
                    chars.next();
                }
                'a' => {
                    who_u = true;
                    who_g = true;
                    who_o = true;
                    explicit_who = true;
                    chars.next();
                }
                _ => break,
            }
        }
        if !explicit_who {
            who_u = true;
            who_g = true;
            who_o = true;
        }

        let mut any_op = false;
        while let Some(op) = chars.next() {
            if !matches!(op, '+' | '-' | '=') {
                return Err(VfsError::InvalidMode {
                    spec: spec.to_string(),
                });
            }
            any_op = true;

            let mut perm_r = false;
            let mut perm_w = false;
            let mut perm_x = false;
            let mut perm_s = false;
            let mut perm_t = false;

            while let Some(&p) = chars.peek() {
                match p {
                    'r' => {
                        perm_r = true;
                        chars.next();
                    }
                    'w' => {
                        perm_w = true;
                        chars.next();
                    }
                    'x' => {
                        perm_x = true;
                        chars.next();
                    }
                    'X' => {
                        if is_dir || (mode & 0o111 != 0) {
                            perm_x = true;
                        }
                        chars.next();
                    }
                    's' => {
                        perm_s = true;
                        chars.next();
                    }
                    't' => {
                        perm_t = true;
                        chars.next();
                    }
                    '+' | '-' | '=' => break,
                    _ => {
                        return Err(VfsError::InvalidMode {
                            spec: spec.to_string(),
                        });
                    }
                }
            }

            let mut mask = 0u16;
            let mut who_clear = 0u16;
            if who_u {
                who_clear |= 0o4700;
                if perm_r {
                    mask |= 0o400;
                }
                if perm_w {
                    mask |= 0o200;
                }
                if perm_x {
                    mask |= 0o100;
                }
                if perm_s {
                    mask |= 0o4000;
                }
            }
            if who_g {
                who_clear |= 0o2070;
                if perm_r {
                    mask |= 0o040;
                }
                if perm_w {
                    mask |= 0o020;
                }
                if perm_x {
                    mask |= 0o010;
                }
                if perm_s {
                    mask |= 0o2000;
                }
            }
            if who_o {
                who_clear |= 0o1007;
                if perm_r {
                    mask |= 0o004;
                }
                if perm_w {
                    mask |= 0o002;
                }
                if perm_x {
                    mask |= 0o001;
                }
                if perm_t {
                    mask |= 0o1000;
                }
            }

            match op {
                '+' => mode |= mask,
                '-' => mode &= !mask,
                '=' => {
                    // On `=`, preserve special bits unless explicitly set for who
                    let clear_bits = if !explicit_who {
                        who_clear & 0o0777
                    } else {
                        who_clear
                    };
                    mode = (mode & !clear_bits) | mask;
                }
                _ => unreachable!(),
            }
        }

        if !any_op {
            return Err(VfsError::InvalidMode {
                spec: spec.to_string(),
            });
        }
    }

    Ok(Mode::new(mode))
}
