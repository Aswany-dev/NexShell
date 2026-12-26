use std::io::{Cursor, Read, Write};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use nexshell_vfs::{Mode, NodeKind};

use crate::commands::{resolve_arg_path, CommandOutput};
use crate::ShellSession;

/// Pure in-memory VFS implementation of `tar` (`-c`, `-x`, `-t`, `-v`, `-f`, `-z`, `-C`).
pub fn cmd_tar(session: &mut ShellSession, args: &[String]) -> CommandOutput {
    let mut create = false;
    let mut extract = false;
    let mut list = false;
    let mut gzip = false;
    let mut verbose = false;
    let mut archive_path: Option<String> = None;
    let mut dest_dir: Option<String> = None;
    let mut inputs = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-C" {
            if let Some(d) = args.get(i + 1) {
                dest_dir = Some(d.clone());
                i += 1;
            }
        } else if a == "-f" {
            if let Some(f) = args.get(i + 1) {
                archive_path = Some(f.clone());
                i += 1;
            }
        } else if (i == 0 || a.starts_with('-'))
            && !a.starts_with("--")
            && a.chars().all(|c| "-cxtzvf".contains(c))
            && a.len() >= 2
        {
            let chars: Vec<char> = a.chars().collect();
            let mut j = 0;
            while j < chars.len() {
                match chars[j] {
                    '-' => {}
                    'c' => create = true,
                    'x' => extract = true,
                    't' => list = true,
                    'z' => gzip = true,
                    'v' => verbose = true,
                    'f' => {
                        let rest: String = chars[j + 1..].iter().collect();
                        if !rest.is_empty() {
                            archive_path = Some(rest);
                            break;
                        } else if let Some(f) = args.get(i + 1) {
                            archive_path = Some(f.clone());
                            i += 1;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        } else {
            inputs.push(a.clone());
        }
        i += 1;
    }

    let Some(arch) = archive_path else {
        return CommandOutput::err("tar: missing archive file (-f FILE)\n", 2);
    };
    let arch_abs = resolve_arg_path(session, &arch);

    if create {
        if inputs.is_empty() {
            return CommandOutput::err("tar: Cowardly refusing to create an empty archive\n", 2);
        }
        let mut raw_tar = Vec::new();
        let mut log = String::new();
        {
            let mut builder = tar::Builder::new(&mut raw_tar);
            for inp in &inputs {
                let abs = resolve_arg_path(session, inp);
                let rel_name = inp
                    .trim_start_matches('/')
                    .trim_start_matches("./")
                    .trim_end_matches('/');
                if let Err(e) =
                    append_vfs_to_tar(session, &abs, rel_name, &mut builder, verbose, &mut log)
                {
                    return CommandOutput::err(format!("tar: {}\n", e), 2);
                }
            }
            if let Err(e) = builder.finish() {
                return CommandOutput::err(format!("tar: failed to finalize archive: {}\n", e), 2);
            }
        }

        let payload = if gzip || arch.ends_with(".gz") || arch.ends_with(".tgz") {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            if let Err(e) = enc.write_all(&raw_tar) {
                return CommandOutput::err(format!("tar: gzip error: {}\n", e), 2);
            }
            match enc.finish() {
                Ok(b) => b,
                Err(e) => return CommandOutput::err(format!("tar: gzip finish error: {}\n", e), 2),
            }
        } else {
            raw_tar
        };

        if let Err(e) = session
            .vfs
            .write_file("/", &arch_abs, &payload, &session.user)
        {
            return CommandOutput::err(format!("tar: {}\n", e), 2);
        }
        return CommandOutput::ok(log);
    }

    if list || extract {
        let bytes = match session.vfs.read_file("/", &arch_abs, &session.user) {
            Ok(b) => b,
            Err(e) => return CommandOutput::err(format!("tar: {}\n", e), 2),
        };
        let tar_bytes = if gzip || bytes.starts_with(&[0x1f, 0x8b]) {
            let mut dec = GzDecoder::new(Cursor::new(bytes));
            let mut out = Vec::new();
            if let Err(e) = dec.read_to_end(&mut out) {
                return CommandOutput::err(format!("tar: invalid gzip archive: {}\n", e), 2);
            }
            out
        } else {
            bytes
        };

        let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
        let entries = match archive.entries() {
            Ok(e) => e,
            Err(e) => return CommandOutput::err(format!("tar: invalid tar archive: {}\n", e), 2),
        };
        let target_base = dest_dir
            .as_deref()
            .map(|d| resolve_arg_path(session, d))
            .unwrap_or_else(|| session.cwd.clone());

        let mut out = String::new();
        for entry_res in entries {
            let mut entry = match entry_res {
                Ok(e) => e,
                Err(e) => return CommandOutput::err(format!("tar: read entry error: {}\n", e), 2),
            };
            let rel = match entry.path() {
                Ok(p) => p.to_string_lossy().replace('\\', "/"),
                Err(e) => return CommandOutput::err(format!("tar: bad entry path: {}\n", e), 2),
            };
            if rel.contains("..") || rel.starts_with('/') {
                return CommandOutput::err("tar: refusing unsafe path in archive\n", 2);
            }
            if list {
                out.push_str(&format!("{}\n", rel));
                continue;
            }
            let full_dest = format!(
                "{}/{}",
                target_base.trim_end_matches('/'),
                rel.trim_start_matches("./")
            );
            let entry_type = entry.header().entry_type();
            if entry_type.is_dir() {
                let _ = session
                    .vfs
                    .mkdir_all("/", &full_dest, Mode::new(0o755), &session.user);
            } else {
                let mut data = Vec::new();
                if let Err(e) = entry.read_to_end(&mut data) {
                    return CommandOutput::err(format!("tar: extract error: {}\n", e), 2);
                }
                let parent = nexshell_vfs::parent_dir(&full_dest);
                let _ = session
                    .vfs
                    .mkdir_all("/", &parent, Mode::new(0o755), &session.user);
                if let Err(e) = session
                    .vfs
                    .write_file("/", &full_dest, &data, &session.user)
                {
                    return CommandOutput::err(format!("tar: {}\n", e), 2);
                }
            }
            if verbose {
                out.push_str(&format!("{}\n", rel));
            }
        }
        return CommandOutput::ok(out);
    }

    CommandOutput::err("tar: must specify one of -c, -x, or -t\n", 2)
}

fn append_vfs_to_tar<W: Write>(
    session: &ShellSession,
    abs: &str,
    rel: &str,
    builder: &mut tar::Builder<W>,
    verbose: bool,
    log: &mut String,
) -> Result<(), String> {
    let info = session.vfs.stat("/", abs).map_err(|e| e.to_string())?;
    let clean_rel = if rel.is_empty() {
        nexshell_vfs::base_name(abs)
    } else {
        rel.to_string()
    };

    match &info.kind {
        NodeKind::Directory { children } => {
            let mut hdr = tar::Header::new_gnu();
            hdr.set_entry_type(tar::EntryType::Directory);
            hdr.set_size(0);
            hdr.set_mode(info.meta.mode.bits() as u32);
            hdr.set_cksum();
            let dir_name = format!("{}/", clean_rel.trim_end_matches('/'));
            builder
                .append_data(&mut hdr, &dir_name, std::io::empty())
                .map_err(|e| e.to_string())?;
            if verbose {
                log.push_str(&format!("{}\n", dir_name));
            }
            for cname in children.keys() {
                let ca = format!("{}/{}", abs.trim_end_matches('/'), cname);
                let cr = format!("{}/{}", clean_rel.trim_end_matches('/'), cname);
                append_vfs_to_tar(session, &ca, &cr, builder, verbose, log)?;
            }
        }
        NodeKind::File { data } => {
            let mut hdr = tar::Header::new_gnu();
            hdr.set_entry_type(tar::EntryType::Regular);
            hdr.set_size(data.len() as u64);
            hdr.set_mode(info.meta.mode.bits() as u32);
            hdr.set_cksum();
            builder
                .append_data(&mut hdr, &clean_rel, Cursor::new(data))
                .map_err(|e| e.to_string())?;
            if verbose {
                log.push_str(&format!("{}\n", clean_rel));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Real in-memory `gzip` / `gunzip` operating strictly on VFS byte buffers.
pub fn cmd_gzip(
    session: &mut ShellSession,
    args: &[String],
    force_decompress: bool,
) -> CommandOutput {
    let mut decompress = force_decompress;
    let mut keep = false;
    let mut to_stdout = false;
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a.chars().skip(1) {
                match c {
                    'd' => decompress = true,
                    'k' => keep = true,
                    'c' => to_stdout = true,
                    'v' | 'f' | '9' | '6' | '1' => {}
                    _ => {
                        return CommandOutput::err(format!("gzip: invalid option -- '{}'\n", c), 1)
                    }
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    if files.is_empty() {
        return CommandOutput::err("gzip: missing file operand\n", 1);
    }

    let mut out = String::new();
    let mut err = String::new();
    let mut code = 0;

    for f in files {
        let abs = resolve_arg_path(session, &f);
        let bytes = match session.vfs.read_file("/", &abs, &session.user) {
            Ok(b) => b,
            Err(e) => {
                err.push_str(&format!("gzip: {}\n", e));
                code = 1;
                continue;
            }
        };

        if decompress {
            let mut dec = GzDecoder::new(Cursor::new(bytes));
            let mut plain = Vec::new();
            if let Err(e) = dec.read_to_end(&mut plain) {
                err.push_str(&format!("gzip: {}: not in gzip format ({})\n", f, e));
                code = 1;
                continue;
            }
            if to_stdout {
                out.push_str(&String::from_utf8_lossy(&plain));
            } else {
                let target = abs.strip_suffix(".gz").unwrap_or(&abs).to_string();
                if let Err(e) = session.vfs.write_file("/", &target, &plain, &session.user) {
                    err.push_str(&format!("gzip: {}\n", e));
                    code = 1;
                    continue;
                }
                if !keep && target != abs {
                    let _ = session.vfs.remove_file("/", &abs, &session.user);
                }
            }
        } else {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            let _ = enc.write_all(&bytes);
            let Ok(comp) = enc.finish() else {
                err.push_str(&format!("gzip: failed to compress {}\n", f));
                code = 1;
                continue;
            };
            let target = format!("{}.gz", abs);
            if let Err(e) = session.vfs.write_file("/", &target, &comp, &session.user) {
                err.push_str(&format!("gzip: {}\n", e));
                code = 1;
                continue;
            }
            if !keep {
                let _ = session.vfs.remove_file("/", &abs, &session.user);
            }
        }
    }
    CommandOutput::mixed(out, err, code)
}
