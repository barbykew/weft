//! Handoffs: when an agent ends, condense its transcript into a short summary a
//! fresh agent can start from, instead of resuming a huge transcript.

use crate::util::{run_claude_print, truncate};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const TAIL_BYTES: u64 = 6 * 1024 * 1024;

fn read_tail(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > TAIL_BYTES {
        f.seek(SeekFrom::Start(len - TAIL_BYTES)).ok()?;
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let s = String::from_utf8_lossy(&buf).to_string();
    // Drop a possibly partial first line when we seeked.
    Some(if len > TAIL_BYTES { s.split_once('\n').map(|x| x.1.to_string()).unwrap_or_default() } else { s })
}

fn text_of(content: &Value) -> Vec<String> {
    match content {
        Value::String(s) => vec![s.clone()],
        Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str().map(String::from))
            .collect(),
        _ => vec![],
    }
}

/// Deterministic handoff built from a Claude Code transcript (.jsonl).
pub fn from_transcript(path: &Path, agent: &str, role: &str) -> Option<String> {
    let raw = read_tail(path)?;
    let mut prompts: Vec<String> = Vec::new();
    let mut last_texts: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();

    for line in raw.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v["isMeta"] == true || v["isSidechain"] == true {
            continue;
        }
        let content = &v["message"]["content"];
        match v["type"].as_str() {
            Some("user") => {
                for t in text_of(content) {
                    let t = t.trim();
                    if t.is_empty() || t.starts_with('<') || t.starts_with("Caveat:") || t.starts_with("[Request interrupted") {
                        continue;
                    }
                    prompts.push(truncate(t, 400));
                }
            }
            Some("assistant") => {
                if let Value::Array(blocks) = content {
                    for b in blocks {
                        match b["type"].as_str() {
                            Some("text") => {
                                if let Some(t) = b["text"].as_str() {
                                    if !t.trim().is_empty() {
                                        last_texts.push(t.trim().to_string());
                                        if last_texts.len() > 3 {
                                            last_texts.remove(0);
                                        }
                                    }
                                }
                            }
                            Some("tool_use") => {
                                let name = b["name"].as_str().unwrap_or("");
                                let input = &b["input"];
                                if matches!(name, "Edit" | "Write" | "MultiEdit" | "NotebookEdit") {
                                    if let Some(p) = input["file_path"].as_str().or(input["notebook_path"].as_str()) {
                                        let p = p.replace('\\', "/");
                                        files.retain(|f| f != &p);
                                        files.push(p);
                                    }
                                } else if name == "Bash" || name == "PowerShell" {
                                    if let Some(c) = input["command"].as_str() {
                                        commands.push(truncate(c.lines().next().unwrap_or(c), 100));
                                        if commands.len() > 6 {
                                            commands.remove(0);
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if prompts.is_empty() {
        return None;
    }

    let mut out = format!("### Handoff from {agent} ({role})\n");
    out.push_str("**What they were asked (oldest → newest):**\n");
    let start = prompts.len().saturating_sub(4);
    for p in &prompts[start..] {
        out.push_str(&format!("- {}\n", p.replace('\n', " ")));
    }
    if !files.is_empty() {
        let start = files.len().saturating_sub(15);
        out.push_str(&format!(
            "**Files changed:** {}\n",
            files[start..].iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ")
        ));
    }
    if !commands.is_empty() {
        out.push_str(&format!(
            "**Recent commands:** {}\n",
            commands.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(last) = last_texts.last() {
        out.push_str("**Where it left off:**\n");
        for l in truncate(last, 1500).lines() {
            out.push_str(&format!("> {l}\n"));
        }
    }
    Some(out)
}

/// Optionally squeeze a handoff further with one tool-less Haiku call.
pub fn condense(root: &Path, raw: &str) -> Result<String, String> {
    let prompt = format!(
        "Condense this coding-agent handoff into at most 180 words of markdown for the next agent: Goal, Done so far, Key decisions, Next steps, Gotchas. Keep file paths exact. No preamble.\n\n{raw}"
    );
    run_claude_print(root, &prompt)
}
