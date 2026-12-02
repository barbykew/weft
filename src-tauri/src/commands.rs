use crate::brief::{self, BriefInfo};
use crate::hub::{BoardView, Handoff};
use crate::launch;
use crate::pty::SpawnSpec;
use crate::util::{find_claude, is_batch};
use crate::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    root: String,
    name: String,
    brief: BriefInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Env {
    claude: Option<String>,
    vibrancy: bool,
    hub_port: u16,
}

fn root_of(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    state.hub.root().ok_or_else(|| "no project open".to_string())
}

#[tauri::command]
pub fn env_info(state: State<'_, AppState>) -> Env {
    Env { claude: find_claude().map(|p| p.to_string_lossy().to_string()), vibrancy: state.vibrancy, hub_port: state.hub.port }
}

#[tauri::command]
pub async fn open_project(state: State<'_, AppState>, path: String) -> Result<ProjectInfo, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    state.ptys.kill_all();
    state.hub.open_project(&root);
    let r = root.clone();
    let brief = tauri::async_runtime::spawn_blocking(move || brief::load(&r)).await.map_err(|e| e.to_string())??;
    Ok(ProjectInfo {
        name: root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.clone()),
        root: path,
        brief,
    })
}

#[tauri::command]
pub fn get_board(state: State<'_, AppState>) -> BoardView {
    state.hub.view()
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn pane_spawn(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    color: String,
    role: String,
    cols: u16,
    rows: u16,
    seed_handoff: Option<String>,
    model: Option<String>,
    permission_mode: Option<String>,
    on_data: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let root = root_of(&state)?;
    let claude = find_claude().ok_or("Claude Code CLI (`claude`) was not found on PATH. Install it, then restart Weft.")?;
    let hook = launch::hook_exe()?;
    let mut l = launch::prepare(&root, &id, &name, &role, &state.hub.hub_addr(), &state.hub.token, &hook)?;
    // Only pass through values Claude Code accepts; anything else uses the user's defaults.
    if let Some(m) = model.filter(|m| ["fable", "opus", "sonnet", "haiku"].contains(&m.as_str())) {
        l.args.extend(["--model".to_string(), m]);
    }
    if let Some(p) = permission_mode.filter(|p| ["acceptEdits", "plan", "auto"].contains(&p.as_str())) {
        l.args.extend(["--permission-mode".to_string(), p]);
    }

    let (program, args) = if is_batch(&claude) {
        let mut a = vec!["/c".to_string(), claude.to_string_lossy().to_string()];
        a.extend(l.args);
        (PathBuf::from("cmd.exe"), a)
    } else {
        (claude, l.args)
    };
    let env = vec![
        ("WEFT_HUB".to_string(), state.hub.hub_addr()),
        ("WEFT_TOKEN".to_string(), state.hub.token.clone()),
        ("WEFT_PANE".to_string(), id.clone()),
        ("TERM".to_string(), "xterm-256color".to_string()),
        ("COLORTERM".to_string(), "truecolor".to_string()),
    ];
    state.hub.register_pane(&id, &name, &color, &role, seed_handoff);
    state.ptys.spawn(&app, &id, SpawnSpec { program, args, cwd: root, env, cols, rows }, on_data)
}

#[tauri::command]
pub fn pane_write(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    state.ptys.write(&id, data.as_bytes())
}

#[tauri::command]
pub fn pane_resize(state: State<'_, AppState>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    state.ptys.resize(&id, cols, rows)
}

/// Kill the process. `forget` also removes the agent from the hub (pane closed).
#[tauri::command]
pub fn pane_kill(state: State<'_, AppState>, id: String, forget: bool) {
    let was_running = state.ptys.is_running(&id);
    state.ptys.kill(&id);
    if forget {
        state.hub.forget_pane(&id);
    } else if was_running {
        state.hub.pane_exited(&id);
    }
}

#[tauri::command]
pub async fn brief_get(state: State<'_, AppState>) -> Result<BriefInfo, String> {
    let root = root_of(&state)?;
    tauri::async_runtime::spawn_blocking(move || brief::load(&root)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn brief_rebuild(state: State<'_, AppState>) -> Result<BriefInfo, String> {
    let root = root_of(&state)?;
    tauri::async_runtime::spawn_blocking(move || brief::rebuild(&root)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn brief_save(state: State<'_, AppState>, text: String) -> Result<BriefInfo, String> {
    let root = root_of(&state)?;
    tauri::async_runtime::spawn_blocking(move || brief::save(&root, &text)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn brief_enhance(state: State<'_, AppState>) -> Result<BriefInfo, String> {
    let root = root_of(&state)?;
    tauri::async_runtime::spawn_blocking(move || brief::enhance(&root)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn note_post(state: State<'_, AppState>, text: String) -> Result<(), String> {
    state.hub.post_note("user", &text, vec![]).map(|_| ())
}

#[tauri::command]
pub fn note_delete(state: State<'_, AppState>, id: u64) {
    state.hub.delete_note(id)
}

#[tauri::command]
pub fn claim_release(state: State<'_, AppState>, path: String) {
    state.hub.release_claim(&path)
}

#[tauri::command]
pub async fn handoff_create(state: State<'_, AppState>, id: String) -> Result<Handoff, String> {
    let hub = state.hub.clone();
    tauri::async_runtime::spawn_blocking(move || hub.handoff_now(&id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn handoff_condense(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let hub = state.hub.clone();
    tauri::async_runtime::spawn_blocking(move || hub.handoff_condense(&id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn handoff_delete(state: State<'_, AppState>, id: String) {
    state.hub.handoff_delete(&id)
}
