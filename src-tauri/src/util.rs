use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn weft_dir(root: &Path) -> PathBuf {
    root.join(".weft")
}

/// Rough token estimate (~4 chars per token) used for UI hints only.
pub fn est_tokens(s: &str) -> usize {
    s.len().div_ceil(4)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max).collect();
        t.push('…');
        t
    }
}

pub fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Path relative to `root` with forward slashes (case-insensitive prefix match,
/// because Windows tools disagree about drive-letter casing).
pub fn rel_path(root: &Path, p: &str) -> String {
    let p = p.replace('\\', "/");
    let root_s = slash(root).trim_end_matches('/').to_string();
    if p.len() > root_s.len() + 1
        && p[..root_s.len()].eq_ignore_ascii_case(&root_s)
        && p.as_bytes()[root_s.len()] == b'/'
    {
        return p[root_s.len() + 1..].to_string();
    }
    p.trim_start_matches("./").to_string()
}

pub fn abs_path(root: &Path, p: &str) -> PathBuf {
    let pb = PathBuf::from(p);
    if pb.is_absolute() {
        pb
    } else {
        root.join(pb)
    }
}

pub fn time_ago(ts: u64) -> String {
    let secs = now_ms().saturating_sub(ts) / 1000;
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86_399 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86_400),
    }
}

/// Locate the Claude Code CLI.
pub fn find_claude() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut cands = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            for n in names {
                cands.push(d.join(n));
            }
        }
    }
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        let h = PathBuf::from(home);
        cands.push(h.join(".local").join("bin").join(names[0]));
        cands.push(h.join("AppData/Local/Microsoft/WinGet/Links/claude.exe"));
        cands.push(h.join("AppData/Roaming/npm/claude.cmd"));
    }
    cands.into_iter().find(|p| p.is_file())
}

pub fn is_batch(p: &Path) -> bool {
    p.extension()
        .map(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
        .unwrap_or(false)
}

/// A std Command that never flashes a console window on Windows.
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// One-shot, tool-less `claude -p --model haiku` call. Used for small, cheap
/// summaries (brief summary, handoff condensing). The prompt goes in on stdin.
pub fn run_claude_print(root: &Path, prompt: &str) -> Result<String, String> {
    let claude = find_claude().ok_or("Claude Code CLI not found on PATH")?;
    let mut cmd = if is_batch(&claude) {
        let mut c = hidden_command("cmd.exe");
        c.arg("/c").arg(&claude);
        c
    } else {
        hidden_command(&claude)
    };
    cmd.args(["-p", "--model", "haiku", "--tools", "", "--strict-mcp-config"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("could not start claude: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(prompt.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "claude -p failed: {}",
            truncate(String::from_utf8_lossy(&out.stderr).trim(), 400)
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        return Err("claude -p returned nothing".into());
    }
    Ok(text)
}

/// Keep `.weft/` out of git without touching the user's .gitignore.
pub fn ensure_git_exclude(root: &Path) {
    let info = root.join(".git").join("info");
    if !root.join(".git").is_dir() {
        return;
    }
    let _ = std::fs::create_dir_all(&info);
    let exclude = info.join("exclude");
    let cur = std::fs::read_to_string(&exclude).unwrap_or_default();
    if !cur.lines().any(|l| l.trim() == ".weft/" || l.trim() == ".weft") {
        let mut next = cur;
        if !next.is_empty() && !next.ends_with('\n') {
            next.push('\n');
        }
        next.push_str(".weft/\n");
        let _ = std::fs::write(exclude, next);
    }
}
