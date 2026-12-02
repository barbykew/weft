//! The Hub: a localhost server that every Claude Code pane talks to.
//!
//! - `POST /mcp`         — a minimal MCP (Streamable HTTP, JSON responses) server
//!                         exposing the shared board as tools.
//! - `POST /hook/{event}` — called by `weft-hook` from Claude Code hooks; returns
//!                         context to inject (brief, board deltas, handoffs) and
//!                         drives pane status (busy / idle / waiting).
//!
//! Everything is guarded by a per-launch bearer token and bound to 127.0.0.1.

use crate::util::{abs_path, ensure_git_exclude, est_tokens, now_ms, rel_path, time_ago, truncate, weft_dir};
use crate::{brief, handoff};
use axum::extract::{Path as AxPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

const MAX_NOTES: usize = 300;
const MAX_HANDOFFS: usize = 40;
const DIGEST_NOTES: usize = 12;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: u64,
    pub pane: String,
    pub agent: String,
    pub color: String,
    pub text: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    pub path: String,
    pub pane: String,
    pub agent: String,
    pub color: String,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Handoff {
    pub id: String,
    pub pane: String,
    pub agent: String,
    pub color: String,
    pub role: String,
    pub summary: String,
    pub condensed: bool,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub notes: Vec<Note>,
    pub claims: Vec<Claim>,
    pub handoffs: Vec<Handoff>,
    pub next_id: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PaneInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub role: String,
    pub status: String,
    pub transcript: Option<String>,
    pub last_seen: u64,
    pub seed_handoff: Option<String>,
    pub injected_tokens: usize,
    pub started: u64,
    /// What the agent is doing right now, e.g. "Editing src/app.ts".
    pub activity: Option<String>,
    #[serde(skip)]
    pub handoff_for: Option<String>,
}

/// Human description of a tool call, from the PreToolUse hook payload.
fn describe_tool(root: &Path, tool: &str, input: &Value) -> String {
    let file = || {
        input["file_path"]
            .as_str()
            .or(input["notebook_path"].as_str())
            .or(input["path"].as_str())
            .map(|p| rel_path(root, p))
            .unwrap_or_default()
    };
    let first_line = |s: &str| truncate(s.lines().next().unwrap_or(""), 80);
    match tool {
        "Read" => format!("Reading {}", file()),
        "Edit" | "MultiEdit" | "NotebookEdit" => format!("Editing {}", file()),
        "Write" => format!("Writing {}", file()),
        "Bash" | "PowerShell" => format!("Running {}", first_line(input["command"].as_str().unwrap_or("a command"))),
        "Grep" => format!("Searching for {}", truncate(input["pattern"].as_str().unwrap_or(""), 50)),
        "Glob" => format!("Finding {}", truncate(input["pattern"].as_str().unwrap_or("files"), 50)),
        "WebFetch" => "Reading a web page".into(),
        "WebSearch" => format!("Searching the web for {}", truncate(input["query"].as_str().unwrap_or(""), 50)),
        "Task" | "Agent" => "Delegating to a subagent".into(),
        "TodoWrite" => "Updating its plan".into(),
        "mcp__weft__post_note" => "Posting a note to the board".into(),
        "mcp__weft__file_summary" => format!("Outlining {}", file()),
        "mcp__weft__claim_files" => "Claiming files".into(),
        t if t.starts_with("mcp__weft__") => "Checking the board".into(),
        t if t.starts_with("mcp__") => format!("Using {}", t.trim_start_matches("mcp__").replace("__", " · ")),
        t => format!("Using {t}"),
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BoardView {
    pub board: Board,
    pub panes: Vec<PaneInfo>,
}

#[derive(Default)]
struct HubState {
    root: Option<PathBuf>,
    board: Board,
    panes: HashMap<String, PaneInfo>,
    outline_cache: HashMap<String, (u64, u64, String)>,
}

pub struct Hub {
    pub port: u16,
    pub token: String,
    app: AppHandle,
    st: Mutex<HubState>,
}

fn header(h: &HeaderMap, name: &str) -> String {
    h.get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string()
}

fn ctx_json(event: &str, ctx: &str) -> String {
    json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": ctx } }).to_string()
}

impl Hub {
    pub fn start(app: AppHandle) -> Result<Arc<Hub>, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let hub = Arc::new(Hub {
            port,
            token: uuid::Uuid::new_v4().simple().to_string(),
            app,
            st: Mutex::new(HubState::default()),
        });
        let h = hub.clone();
        tauri::async_runtime::spawn(async move {
            let listener = match tokio::net::TcpListener::from_std(listener) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("weft hub: {e}");
                    return;
                }
            };
            let router = Router::new()
                .route("/mcp", post(mcp_handler).get(|| async { StatusCode::METHOD_NOT_ALLOWED }).delete(|| async { StatusCode::OK }))
                .route("/hook/{event}", post(hook_handler))
                .with_state(h);
            if let Err(e) = axum::serve(listener, router).await {
                eprintln!("weft hub stopped: {e}");
            }
        });
        Ok(hub)
    }

    fn authed(&self, h: &HeaderMap) -> bool {
        header(h, "authorization") == format!("Bearer {}", self.token)
    }

    pub fn hub_addr(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    // ---------------------------------------------------------------- state

    pub fn root(&self) -> Option<PathBuf> {
        self.st.lock().unwrap().root.clone()
    }

    pub fn open_project(&self, root: &Path) {
        let _ = std::fs::create_dir_all(weft_dir(root));
        ensure_git_exclude(root);
        let mut board: Board = std::fs::read_to_string(weft_dir(root).join("board.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        board.claims.clear(); // nobody is running yet
        {
            let mut st = self.st.lock().unwrap();
            st.root = Some(root.to_path_buf());
            st.board = board;
            st.panes.clear();
            st.outline_cache.clear();
        }
        self.commit();
    }

    /// Persist the board and push a fresh snapshot to the UI.
    fn commit(&self) {
        let (root, view) = {
            let st = self.st.lock().unwrap();
            let mut panes: Vec<PaneInfo> = st.panes.values().cloned().collect();
            panes.sort_by_key(|p| p.started);
            (st.root.clone(), BoardView { board: st.board.clone(), panes })
        };
        if let Some(root) = root {
            if let Ok(s) = serde_json::to_string(&view.board) {
                let _ = std::fs::write(weft_dir(&root).join("board.json"), s);
            }
        }
        let _ = self.app.emit("weft://board", &view);
    }

    pub fn view(&self) -> BoardView {
        let st = self.st.lock().unwrap();
        let mut panes: Vec<PaneInfo> = st.panes.values().cloned().collect();
        panes.sort_by_key(|p| p.started);
        BoardView { board: st.board.clone(), panes }
    }

    pub fn register_pane(&self, id: &str, name: &str, color: &str, role: &str, seed_handoff: Option<String>) {
        {
            let mut st = self.st.lock().unwrap();
            let last_seen = st.board.next_id;
            st.claims_release(id, None);
            st.panes.insert(
                id.to_string(),
                PaneInfo {
                    id: id.into(),
                    name: name.into(),
                    color: color.into(),
                    role: role.into(),
                    status: "starting".into(),
                    transcript: None,
                    last_seen,
                    seed_handoff,
                    injected_tokens: 0,
                    started: now_ms(),
                    activity: None,
                    handoff_for: None,
                },
            );
        }
        self.commit();
    }

    pub fn forget_pane(self: &Arc<Self>, id: &str) {
        self.pane_exited(id);
        self.st.lock().unwrap().panes.remove(id);
        self.commit();
    }

    /// PTY ended (or was killed): release claims, auto-write a handoff.
    pub fn pane_exited(self: &Arc<Self>, id: &str) {
        let job = {
            let mut st = self.st.lock().unwrap();
            st.claims_release(id, None);
            let root = st.root.clone();
            match st.panes.get_mut(id) {
                Some(p) => {
                    p.status = "exited".into();
                    p.activity = None;
                    let job = match (&p.transcript, &root) {
                        (Some(t), Some(r)) if p.handoff_for.as_deref() != Some(t.as_str()) => {
                            p.handoff_for = Some(t.clone());
                            Some((r.clone(), PathBuf::from(t), p.clone()))
                        }
                        _ => None,
                    };
                    job
                }
                None => None,
            }
        };
        self.commit();
        if let Some((root, transcript, pane)) = job {
            let hub = self.clone();
            std::thread::spawn(move || hub.write_handoff(&root, &transcript, &pane));
        }
    }

    fn write_handoff(&self, _root: &Path, transcript: &Path, pane: &PaneInfo) -> Option<Handoff> {
        let summary = handoff::from_transcript(transcript, &pane.name, &pane.role)?;
        let h = Handoff {
            id: uuid::Uuid::new_v4().simple().to_string()[..10].to_string(),
            pane: pane.id.clone(),
            agent: pane.name.clone(),
            color: pane.color.clone(),
            role: pane.role.clone(),
            summary,
            condensed: false,
            ts: now_ms(),
        };
        {
            let mut st = self.st.lock().unwrap();
            st.board.handoffs.insert(0, h.clone());
            st.board.handoffs.truncate(MAX_HANDOFFS);
        }
        self.commit();
        Some(h)
    }

    /// Handoff on demand (pane still running) from its current transcript.
    pub fn handoff_now(&self, pane_id: &str) -> Result<Handoff, String> {
        let (root, pane) = {
            let st = self.st.lock().unwrap();
            (st.root.clone().ok_or("no project open")?, st.panes.get(pane_id).cloned().ok_or("unknown pane")?)
        };
        let t = pane.transcript.clone().ok_or("this agent has no transcript yet — send it a prompt first")?;
        self.write_handoff(&root, Path::new(&t), &pane).ok_or_else(|| "nothing to hand off yet".to_string())
    }

    pub fn handoff_condense(&self, id: &str) -> Result<(), String> {
        let (root, raw) = {
            let st = self.st.lock().unwrap();
            let h = st.board.handoffs.iter().find(|h| h.id == id).ok_or("handoff not found")?;
            (st.root.clone().ok_or("no project open")?, h.summary.clone())
        };
        let short = handoff::condense(&root, &raw)?;
        {
            let mut st = self.st.lock().unwrap();
            if let Some(h) = st.board.handoffs.iter_mut().find(|h| h.id == id) {
                h.summary = format!("### Handoff from {} ({})\n{}", h.agent, h.role, short);
                h.condensed = true;
            }
        }
        self.commit();
        Ok(())
    }

    pub fn handoff_delete(&self, id: &str) {
        self.st.lock().unwrap().board.handoffs.retain(|h| h.id != id);
        self.commit();
    }

    pub fn post_note(&self, pane_id: &str, text: &str, tags: Vec<String>) -> Result<Note, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("note text is empty".into());
        }
        let note = {
            let mut st = self.st.lock().unwrap();
            let (agent, color) = match st.panes.get(pane_id) {
                Some(p) => (p.name.clone(), p.color.clone()),
                None => ("You".to_string(), "#a1a1aa".to_string()),
            };
            st.board.next_id += 1;
            let note = Note {
                id: st.board.next_id,
                pane: pane_id.into(),
                agent,
                color,
                text: truncate(text, 700),
                tags: tags.into_iter().map(|t| t.trim().trim_start_matches('#').to_lowercase()).filter(|t| !t.is_empty()).take(6).collect(),
                ts: now_ms(),
            };
            st.board.notes.push(note.clone());
            if st.board.notes.len() > MAX_NOTES {
                let excess = st.board.notes.len() - MAX_NOTES;
                st.board.notes.drain(..excess);
            }
            note
        };
        self.commit();
        Ok(note)
    }

    pub fn delete_note(&self, id: u64) {
        self.st.lock().unwrap().board.notes.retain(|n| n.id != id);
        self.commit();
    }

    pub fn release_claim(&self, path: &str) {
        self.st.lock().unwrap().board.claims.retain(|c| c.path != path);
        self.commit();
    }

    pub fn set_injected(&self, pane: &str, tokens: usize) {
        if let Some(p) = self.st.lock().unwrap().panes.get_mut(pane) {
            p.injected_tokens = tokens;
        }
    }

    // ---------------------------------------------------------------- hooks

    pub fn handle_hook(self: &Arc<Self>, event: &str, pane_id: &str, body: Value) -> String {
        let transcript = body["transcript_path"].as_str().map(String::from);
        let Some(root) = self.root() else { return String::new() };
        if !self.st.lock().unwrap().panes.contains_key(pane_id) {
            return String::new();
        }
        // The brief is read outside the lock (file IO).
        let brief_text = if event == "SessionStart" { brief::read_text(&root) } else { String::new() };

        let mut out = String::new();
        let mut end_job = false;
        {
            let mut st = self.st.lock().unwrap();
            let st = &mut *st;
            if let (Some(t), Some(p)) = (transcript, st.panes.get_mut(pane_id)) {
                p.transcript = Some(t);
            }
            match event {
                "SessionStart" => {
                    let ctx = st.start_context(pane_id, &brief_text);
                    let next = st.board.next_id;
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.status = "idle".into();
                        p.last_seen = next;
                        p.injected_tokens = est_tokens(&ctx);
                        p.seed_handoff = None; // only injected once
                        p.handoff_for = None;
                    }
                    out = ctx_json("SessionStart", &ctx);
                }
                "UserPromptSubmit" => {
                    let last = st.panes.get(pane_id).map(|p| p.last_seen).unwrap_or(0);
                    let fresh: Vec<&Note> = st.board.notes.iter().filter(|n| n.id > last && n.pane != pane_id).collect();
                    if !fresh.is_empty() {
                        let mut ctx = String::from("Weft board — new notes from other agents since your last prompt:\n");
                        for n in fresh.iter().rev().take(DIGEST_NOTES).rev() {
                            ctx.push_str(&format!("- [{}] {} (#{})\n", n.agent, n.text.replace('\n', " "), n.id));
                        }
                        let claims = st.claims_by_others(pane_id);
                        if !claims.is_empty() {
                            ctx.push_str(&format!("Files claimed by other agents: {claims}\n"));
                        }
                        out = ctx_json("UserPromptSubmit", &ctx);
                        let add = est_tokens(&ctx);
                        if let Some(p) = st.panes.get_mut(pane_id) {
                            p.injected_tokens += add;
                        }
                    }
                    let next = st.board.next_id;
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.last_seen = next;
                        p.status = "busy".into();
                        p.activity = Some("Thinking".into());
                    }
                }
                "PreToolUse" => {
                    let input = &body["tool_input"];
                    let tool = body["tool_name"].as_str().unwrap_or("");
                    let activity = describe_tool(&root, tool, input);
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.activity = Some(activity);
                    }
                    let edits = matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit");
                    if let Some(fp) = input["file_path"].as_str().or(input["notebook_path"].as_str()).filter(|_| edits) {
                        let rel = rel_path(&root, fp);
                        match st.claim_conflict(&rel, pane_id) {
                            Some(owner) => {
                                out = json!({ "hookSpecificOutput": {
                                    "hookEventName": "PreToolUse",
                                    "permissionDecision": "ask",
                                    "permissionDecisionReason": format!("Weft: `{rel}` is being edited by agent {owner}. Coordinate (post_note / who_is_editing) before changing it.")
                                }})
                                .to_string();
                            }
                            None => st.claim(&rel, pane_id),
                        }
                    }
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.status = "busy".into();
                    }
                }
                "PostToolUse" => {
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.status = "busy".into();
                    }
                }
                "Notification" => {
                    let msg = body["message"].as_str().unwrap_or("").to_lowercase();
                    let kind = body["notification_type"].as_str().unwrap_or("");
                    if kind == "permission_prompt" || msg.contains("permission") {
                        if let Some(p) = st.panes.get_mut(pane_id) {
                            p.status = "waiting".into();
                            p.activity = Some(truncate(body["message"].as_str().unwrap_or("Waiting for your approval"), 90));
                        }
                    }
                }
                "Stop" => {
                    if let Some(p) = st.panes.get_mut(pane_id) {
                        p.status = "idle".into();
                        p.activity = None;
                    }
                }
                "SessionEnd" => {
                    end_job = true;
                }
                _ => {}
            }
        }
        if end_job {
            // /clear, /exit, etc. Write a handoff and free this agent's claims.
            self.pane_exited(pane_id);
            if let Some(p) = self.st.lock().unwrap().panes.get_mut(pane_id) {
                p.status = "idle".into();
            }
        }
        self.commit();
        out
    }

    // ---------------------------------------------------------------- MCP

    pub fn handle_mcp(&self, pane: &str, msg: Value) -> Option<Value> {
        if let Value::Array(items) = msg {
            let out: Vec<Value> = items.into_iter().filter_map(|m| self.handle_mcp_one(pane, m)).collect();
            return if out.is_empty() { None } else { Some(Value::Array(out)) };
        }
        self.handle_mcp_one(pane, msg)
    }

    fn handle_mcp_one(&self, pane: &str, msg: Value) -> Option<Value> {
        let id = msg.get("id").cloned()?; // notifications get no response
        let method = msg["method"].as_str()?;
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "weft", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Weft shares context between the Claude Code agents working in this repo. Check search_notes before broad exploration, use file_summary before reading large files, post_note durable findings, and claim_files before editing."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_defs() })),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let args = &msg["params"]["arguments"];
                Ok(match self.call_tool(pane, name, args) {
                    Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                    Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                })
            }
            "resources/list" => Ok(json!({ "resources": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        Some(match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
        })
    }

    fn call_tool(&self, pane: &str, name: &str, args: &Value) -> Result<String, String> {
        let root = self.root().ok_or("no project open in Weft")?;
        let str_list = |v: &Value| -> Vec<String> {
            match v {
                Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                Value::String(s) => vec![s.clone()],
                _ => vec![],
            }
        };
        match name {
            "get_brief" => {
                let text = brief::read_text(&root);
                match args["section"].as_str().filter(|s| !s.is_empty()) {
                    Some(sec) => brief::section(&text, sec).ok_or_else(|| format!("no section matching '{sec}'")),
                    None => Ok(text),
                }
            }
            "search_notes" => {
                let limit = args["limit"].as_u64().unwrap_or(10).clamp(1, 50) as usize;
                let query = args["query"].as_str().unwrap_or("").to_lowercase();
                let terms: Vec<&str> = query.split_whitespace().collect();
                let st = self.st.lock().unwrap();
                let mut scored: Vec<(usize, &Note)> = st
                    .board
                    .notes
                    .iter()
                    .map(|n| {
                        let hay = format!("{} {} {}", n.text, n.tags.join(" "), n.agent).to_lowercase();
                        (terms.iter().filter(|t| hay.contains(*t)).count(), n)
                    })
                    .filter(|(s, _)| terms.is_empty() || *s > 0)
                    .collect();
                scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.id.cmp(&a.1.id)));
                if scored.is_empty() {
                    return Ok("No matching notes. If you learn something other agents would need, post_note it.".into());
                }
                Ok(scored
                    .iter()
                    .take(limit)
                    .map(|(_, n)| {
                        let tags = if n.tags.is_empty() { String::new() } else { format!(" [{}]", n.tags.join(", ")) };
                        format!("#{} {} ({}){}: {}", n.id, n.agent, time_ago(n.ts), tags, n.text)
                    })
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            "post_note" => {
                let text = args["text"].as_str().ok_or("`text` is required")?;
                let n = self.post_note(pane, text, str_list(&args["tags"]))?;
                Ok(format!("Posted note #{}. Other agents will see it on their next prompt.", n.id))
            }
            "file_summary" => {
                let p = args["path"].as_str().ok_or("`path` is required")?;
                let abs = abs_path(&root, p);
                let rel = rel_path(&root, &abs.to_string_lossy());
                let meta = std::fs::metadata(&abs).map_err(|e| format!("cannot read {rel}: {e}"))?;
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                let key = abs.to_string_lossy().to_lowercase();
                if let Some((m, s, text)) = self.st.lock().unwrap().outline_cache.get(&key) {
                    if *m == mtime && *s == meta.len() {
                        return Ok(text.clone());
                    }
                }
                let text = brief::file_outline(&abs, &rel)?;
                let mut st = self.st.lock().unwrap();
                let owner = st.claim_owner(&rel);
                let text = match owner {
                    Some(o) => format!("{text}\n(Currently claimed by agent {o}.)"),
                    None => text,
                };
                st.outline_cache.insert(key, (mtime, meta.len(), text.clone()));
                Ok(text)
            }
            "claim_files" => {
                let paths = str_list(&args["paths"]);
                if paths.is_empty() {
                    return Err("`paths` is required".into());
                }
                let mut ok = Vec::new();
                let mut taken = Vec::new();
                {
                    let mut st = self.st.lock().unwrap();
                    for p in paths {
                        let rel = rel_path(&root, &p);
                        match st.claim_conflict(&rel, pane) {
                            Some(owner) => taken.push(format!("{rel} (held by {owner})")),
                            None => {
                                st.claim(&rel, pane);
                                ok.push(rel);
                            }
                        }
                    }
                }
                self.commit();
                let mut out = String::new();
                if !ok.is_empty() {
                    out.push_str(&format!("Claimed: {}\n", ok.join(", ")));
                }
                if !taken.is_empty() {
                    out.push_str(&format!("Not claimed, already held: {}. Coordinate with that agent before editing.", taken.join(", ")));
                }
                Ok(out)
            }
            "release_files" => {
                let paths = str_list(&args["paths"]);
                {
                    let mut st = self.st.lock().unwrap();
                    if paths.is_empty() {
                        st.claims_release(pane, None);
                    } else {
                        let rels: Vec<String> = paths.iter().map(|p| rel_path(&root, p)).collect();
                        st.claims_release(pane, Some(&rels));
                    }
                }
                self.commit();
                Ok("Released.".into())
            }
            "who_is_editing" => {
                let st = self.st.lock().unwrap();
                let filter = args["path"].as_str().map(|p| rel_path(&root, p).to_lowercase());
                let list: Vec<String> = st
                    .board
                    .claims
                    .iter()
                    .filter(|c| filter.as_ref().map(|f| c.path.to_lowercase().starts_with(f)).unwrap_or(true))
                    .map(|c| format!("{} — {}{} ({})", c.path, c.agent, if c.pane == pane { " (you)" } else { "" }, time_ago(c.ts)))
                    .collect();
                Ok(if list.is_empty() { "No files are claimed.".into() } else { list.join("\n") })
            }
            "list_agents" => {
                let st = self.st.lock().unwrap();
                let mut panes: Vec<&PaneInfo> = st.panes.values().collect();
                panes.sort_by_key(|p| p.started);
                Ok(panes
                    .iter()
                    .map(|p| {
                        let files: Vec<&str> = st.board.claims.iter().filter(|c| c.pane == p.id).map(|c| c.path.as_str()).collect();
                        format!(
                            "{}{} — role: {}, status: {}{}",
                            p.name,
                            if p.id == pane { " (you)" } else { "" },
                            p.role,
                            p.status,
                            if files.is_empty() { String::new() } else { format!(", editing: {}", files.join(", ")) }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            "get_handoff" => {
                let st = self.st.lock().unwrap();
                match args["id"].as_str().filter(|s| !s.is_empty()) {
                    Some(id) => st.board.handoffs.iter().find(|h| h.id == id).map(|h| h.summary.clone()).ok_or_else(|| format!("no handoff {id}")),
                    None => Ok(if st.board.handoffs.is_empty() {
                        "No handoffs yet.".into()
                    } else {
                        st.board
                            .handoffs
                            .iter()
                            .take(15)
                            .map(|h| format!("{} — {} ({}) {}", h.id, h.agent, h.role, time_ago(h.ts)))
                            .collect::<Vec<_>>()
                            .join("\n")
                    }),
                }
            }
            _ => Err(format!("unknown tool {name}")),
        }
    }
}

impl HubState {
    fn alive(&self, pane: &str) -> bool {
        self.panes.get(pane).map(|p| p.status != "exited").unwrap_or(false)
    }

    fn claim_owner(&self, rel: &str) -> Option<String> {
        let key = rel.to_lowercase();
        self.board.claims.iter().find(|c| c.path.to_lowercase() == key).map(|c| c.agent.clone())
    }

    /// Name of another live agent holding `rel`, if any.
    fn claim_conflict(&self, rel: &str, pane: &str) -> Option<String> {
        let key = rel.to_lowercase();
        self.board
            .claims
            .iter()
            .find(|c| c.path.to_lowercase() == key && c.pane != pane && self.alive(&c.pane))
            .map(|c| c.agent.clone())
    }

    fn claim(&mut self, rel: &str, pane: &str) {
        let key = rel.to_lowercase();
        self.board.claims.retain(|c| c.path.to_lowercase() != key);
        let (agent, color) = self.panes.get(pane).map(|p| (p.name.clone(), p.color.clone())).unwrap_or(("?".into(), "#888".into()));
        self.board.claims.push(Claim { path: rel.to_string(), pane: pane.into(), agent, color, ts: now_ms() });
    }

    fn claims_release(&mut self, pane: &str, only: Option<&[String]>) {
        match only {
            None => self.board.claims.retain(|c| c.pane != pane),
            Some(rels) => {
                let keys: Vec<String> = rels.iter().map(|r| r.to_lowercase()).collect();
                self.board.claims.retain(|c| !(c.pane == pane && keys.contains(&c.path.to_lowercase())));
            }
        }
    }

    fn claims_by_others(&self, pane: &str) -> String {
        self.board
            .claims
            .iter()
            .filter(|c| c.pane != pane)
            .take(20)
            .map(|c| format!("{} ({})", c.path, c.agent))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn start_context(&self, pane_id: &str, brief_text: &str) -> String {
        let me = self.panes.get(pane_id);
        let mut ctx = String::from("# Weft shared context\nInjected by Weft at session start. It covers the repo layout and what other agents already learned, so do not re-explore what is described here.\n\n");
        if let Some(p) = me {
            ctx.push_str(&format!("You are **{}** (role: {}).", p.name, p.role));
        }
        let others: Vec<String> = self
            .panes
            .values()
            .filter(|p| p.id != pane_id && p.status != "exited")
            .map(|p| format!("{} ({}, {})", p.name, p.role, p.status))
            .collect();
        if others.is_empty() {
            ctx.push_str(" No other agents are running right now.\n\n");
        } else {
            ctx.push_str(&format!(" Other agents in this repo right now: {}.\n\n", others.join(", ")));
        }
        if !brief_text.trim().is_empty() {
            ctx.push_str(brief_text.trim());
            ctx.push_str("\n\n");
        }
        if !self.board.notes.is_empty() {
            ctx.push_str("## Team board (latest notes)\n");
            for n in self.board.notes.iter().rev().take(DIGEST_NOTES).rev() {
                ctx.push_str(&format!("- [{}] {} (#{})\n", n.agent, n.text.replace('\n', " "), n.id));
            }
            ctx.push('\n');
        }
        let claims = self.claims_by_others(pane_id);
        if !claims.is_empty() {
            ctx.push_str(&format!("## Files other agents are editing\n{claims}\n\n"));
        }
        if let Some(h) = me.and_then(|p| p.seed_handoff.as_ref()).and_then(|id| self.board.handoffs.iter().find(|h| &h.id == id)) {
            ctx.push_str("## You are continuing this handoff\n");
            ctx.push_str(&h.summary);
            ctx.push_str("\n\n");
        }
        ctx.push_str("Weft MCP tools: search_notes, post_note, file_summary, claim_files, release_files, who_is_editing, list_agents, get_handoff, get_brief.");
        ctx
    }
}

fn tool_defs() -> Value {
    json!([
        { "name": "get_brief", "description": "Get the project brief (repo map, stack, commands). You already received it at session start; use `section` to re-read one part, e.g. 'Commands' or 'Layout'.",
          "inputSchema": { "type": "object", "properties": { "section": { "type": "string" } } } },
        { "name": "search_notes", "description": "Search the shared team board: findings other agents posted (where things live, gotchas, decisions). Do this before broad exploration.",
          "inputSchema": { "type": "object", "properties": { "query": { "type": "string", "description": "Keywords; empty returns the latest notes" }, "limit": { "type": "integer", "minimum": 1, "maximum": 50 } } } },
        { "name": "post_note", "description": "Share a durable, high-signal finding with the other agents (1-3 sentences with concrete file paths). Examples: where a feature lives, a non-obvious gotcha, a decision you made. Do not post progress chatter.",
          "inputSchema": { "type": "object", "properties": { "text": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } } }, "required": ["text"] } },
        { "name": "file_summary", "description": "Cheap outline of a file or directory: size, header comment, imports and top-level symbols with line numbers. Use before reading a large file so you can Read only the lines you need.",
          "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] } },
        { "name": "claim_files", "description": "Claim files you are about to edit so other agents avoid them. Edits are also auto-claimed.",
          "inputSchema": { "type": "object", "properties": { "paths": { "type": "array", "items": { "type": "string" } } }, "required": ["paths"] } },
        { "name": "release_files", "description": "Release your claims (all of them if `paths` is omitted) when you are done editing.",
          "inputSchema": { "type": "object", "properties": { "paths": { "type": "array", "items": { "type": "string" } } } } },
        { "name": "who_is_editing", "description": "List files claimed by agents, optionally filtered by a path prefix.",
          "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } } } },
        { "name": "list_agents", "description": "List the agents running in this repo with their roles, status and claimed files.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "get_handoff", "description": "List recent handoffs (summaries left by agents that ended), or fetch one by id.",
          "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } } } }
    ])
}

async fn mcp_handler(State(hub): State<Arc<Hub>>, headers: HeaderMap, body: String) -> Response {
    if !hub.authed(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let pane = header(&headers, "x-weft-pane");
    let Ok(msg) = serde_json::from_str::<Value>(&body) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }))).into_response();
    };
    let h = hub.clone();
    match tokio::task::spawn_blocking(move || h.handle_mcp(&pane, msg)).await.ok().flatten() {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn hook_handler(State(hub): State<Arc<Hub>>, AxPath(event): AxPath<String>, headers: HeaderMap, body: String) -> Response {
    if !hub.authed(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let pane = header(&headers, "x-weft-pane");
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let h = hub.clone();
    let out = tokio::task::spawn_blocking(move || h.handle_hook(&event, &pane, v)).await.unwrap_or_default();
    out.into_response()
}
