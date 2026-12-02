//! Builds the per-pane Claude Code launch: a settings file with Weft's hooks, an
//! MCP config pointing at the Hub, and the argv. Nothing touches the user's
//! global Claude configuration.

use crate::util::{slash, weft_dir};
use serde_json::json;
use std::path::{Path, PathBuf};

pub struct Launch {
    pub args: Vec<String>,
}

pub fn system_prompt(name: &str, role: &str) -> String {
    format!(
        "You are {name}, a Claude Code agent (role: {role}) running inside Weft next to other agents in the same repo. \
At session start Weft injected a project brief and the team board: rely on them instead of re-exploring the repo. \
Use the weft MCP tools: search_notes before broad searching, file_summary before reading large files, \
post_note to share durable findings (concrete, with file paths, 1-3 sentences), claim_files before editing and release_files when done, \
who_is_editing to avoid conflicts. Keep notes high-signal; never post progress chatter."
    )
}

pub fn prepare(root: &Path, pane: &str, name: &str, role: &str, hub_addr: &str, token: &str, hook_exe: &Path) -> Result<Launch, String> {
    let dir: PathBuf = weft_dir(root).join("panes").join(pane);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let hook = |event: &str, timeout: u32| json!({ "type": "command", "command": format!("\"{}\" {event}", slash(hook_exe)), "timeout": timeout });
    let settings = json!({
        "permissions": { "allow": ["mcp__weft"] },
        "hooks": {
            "SessionStart":     [{ "hooks": [hook("SessionStart", 15)] }],
            "UserPromptSubmit": [{ "hooks": [hook("UserPromptSubmit", 10)] }],
            "PreToolUse":       [{ "matcher": "*", "hooks": [hook("PreToolUse", 10)] }],
            "PostToolUse":      [{ "matcher": "*", "hooks": [hook("PostToolUse", 10)] }],
            "Notification":     [{ "hooks": [hook("Notification", 10)] }],
            "Stop":             [{ "hooks": [hook("Stop", 10)] }],
            "SessionEnd":       [{ "hooks": [hook("SessionEnd", 10)] }]
        }
    });
    let mcp = json!({
        "mcpServers": {
            "weft": {
                "type": "http",
                "url": format!("http://{hub_addr}/mcp"),
                "headers": { "Authorization": format!("Bearer {token}"), "X-Weft-Pane": pane }
            }
        }
    });
    let settings_path = dir.join("settings.json");
    let mcp_path = dir.join("mcp.json");
    std::fs::write(&settings_path, serde_json::to_string_pretty(&settings).unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&mcp_path, serde_json::to_string_pretty(&mcp).unwrap()).map_err(|e| e.to_string())?;

    Ok(Launch {
        args: vec![
            "--settings".into(),
            settings_path.to_string_lossy().to_string(),
            "--mcp-config".into(),
            mcp_path.to_string_lossy().to_string(),
            "--append-system-prompt".into(),
            system_prompt(name, role),
            "--session-id".into(),
            uuid::Uuid::new_v4().to_string(),
        ],
    })
}

/// weft-hook lives next to the app executable (Tauri copies the sidecar there).
pub fn hook_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no exe dir")?;
    let name = if cfg!(windows) { "weft-hook.exe" } else { "weft-hook" };
    let p = dir.join(name);
    if p.is_file() {
        Ok(p)
    } else {
        Err(format!("{name} not found next to the app. Run `npm run hook` and restart."))
    }
}
