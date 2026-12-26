/// Pure POSIX virtual path manipulation utilities.
///
/// Never uses `std::path::PathBuf` so that Windows and Linux produce identical behavior.
pub fn normalize_path(cwd: &str, raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return normalize_absolute(cwd);
    }
    let combined = if raw.starts_with('/') {
        raw.to_string()
    } else if cwd == "/" {
        format!("/{}", raw)
    } else {
        format!("{}/{}", cwd.trim_end_matches('/'), raw)
    };
    normalize_absolute(&combined)
}

/// Normalizes an already-rooted POSIX path, clamping `..` at `/`.
pub fn normalize_absolute(path: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    if stack.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", stack.join("/"))
    }
}

/// Expands a leading `~` or `~/` using `home`.
pub fn expand_tilde(path: &str, home: &str) -> String {
    if path == "~" {
        home.to_string()
    } else if let Some(rest) = path.strip_prefix("~/") {
        if home == "/" {
            format!("/{}", rest)
        } else {
            format!("{}/{}", home.trim_end_matches('/'), rest)
        }
    } else {
        path.to_string()
    }
}

/// Splits a normalized path into `(parent_dir, base_name)`.
/// For `"/"`, returns `("/", "")`.
pub fn split_parent_name(path: &str) -> (String, String) {
    let norm = normalize_absolute(path);
    if norm == "/" {
        return ("/".to_string(), String::new());
    }
    match norm.rfind('/') {
        Some(0) => ("/".to_string(), norm[1..].to_string()),
        Some(idx) => (norm[..idx].to_string(), norm[idx + 1..].to_string()),
        None => ("/".to_string(), norm),
    }
}

/// Returns the parent directory of a normalized POSIX path.
pub fn parent_dir(path: &str) -> String {
    split_parent_name(path).0
}

/// Returns the basename (final component) of a POSIX path.
pub fn base_name(path: &str) -> String {
    let norm = normalize_absolute(path);
    if norm == "/" {
        return "/".to_string();
    }
    split_parent_name(&norm).1
}

/// Joins two POSIX path segments.
pub fn join_path(base: &str, child: &str) -> String {
    if child.starts_with('/') {
        normalize_absolute(child)
    } else if base == "/" {
        normalize_absolute(&format!("/{}", child))
    } else {
        normalize_absolute(&format!("{}/{}", base.trim_end_matches('/'), child))
    }
}

/// Returns true if a filename starts with `.` (hidden in Linux).
pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.') && name != "." && name != ".."
}

/// Returns true if a pattern contains shell glob metacharacters.
pub fn has_glob_chars(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '*' | '?' | '['))
}

/// Matches a POSIX shell glob pattern (`*`, `?`, `[abc]`, `[a-z]`, `[!a-z]`) against `text`.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    glob_match_inner(&pat, &txt)
}

fn glob_match_inner(pat: &[char], txt: &[char]) -> bool {
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < txt.len() {
        if pi < pat.len() && pat[pi] == '\\' && pi + 1 < pat.len() {
            if pat[pi + 1] == txt[ti] {
                pi += 2;
                ti += 1;
                continue;
            }
        } else if pi < pat.len() && pat[pi] == '?' {
            pi += 1;
            ti += 1;
            continue;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
            continue;
        } else if pi < pat.len() && pat[pi] == '[' {
            if let Some((matched, next_pi)) = match_char_class(&pat[pi..], txt[ti]) {
                if matched {
                    pi += next_pi;
                    ti += 1;
                    continue;
                }
            } else if pat[pi] == txt[ti] {
                pi += 1;
                ti += 1;
                continue;
            }
        } else if pi < pat.len() && pat[pi] == txt[ti] {
            pi += 1;
            ti += 1;
            continue;
        }

        if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}

fn match_char_class(pat: &[char], ch: char) -> Option<(bool, usize)> {
    if pat.len() < 2 || pat[0] != '[' {
        return None;
    }
    let mut i = 1;
    let negated = if i < pat.len() && (pat[i] == '!' || pat[i] == '^') {
        i += 1;
        true
    } else {
        false
    };

    let mut matched = false;
    let start = i;
    while i < pat.len() {
        if pat[i] == ']' && i > start {
            let result = if negated { !matched } else { matched };
            return Some((result, i + 1));
        }
        if i + 2 < pat.len() && pat[i + 1] == '-' && pat[i + 2] != ']' {
            if ch >= pat[i] && ch <= pat[i + 2] {
                matched = true;
            }
            i += 3;
        } else {
            if ch == pat[i] {
                matched = true;
            }
            i += 1;
        }
    }
    None
}
