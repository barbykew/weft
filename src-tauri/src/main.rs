// Weft — many agents, one thread of context.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brief;
mod commands;
mod handoff;
mod hub;
mod launch;
mod pty;
mod util;

use std::sync::Arc;
use tauri::{Manager, RunEvent};

pub struct AppState {
    pub hub: Arc<hub::Hub>,
    pub ptys: pty::Ptys,
    pub vibrancy: bool,
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // The window starts hidden and is shown once the page (with its boot screen) has
            // loaded, so the user never sees an empty frame. Fallback: show it after 4 s anyway.
            let window = app.get_webview_window("main").expect("main window");
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                if !window.is_visible().unwrap_or(true) {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            });
            let vibrancy = false;

            let hub = hub::Hub::start(app.handle().clone())?;
            app.manage(AppState { hub, ptys: pty::Ptys::default(), vibrancy });
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                let window = webview.window();
                if !window.is_visible().unwrap_or(true) {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::env_info,
            commands::open_project,
            commands::get_board,
            commands::pane_spawn,
            commands::pane_write,
            commands::pane_resize,
            commands::pane_kill,
            commands::brief_get,
            commands::brief_rebuild,
            commands::brief_save,
            commands::brief_enhance,
            commands::note_post,
            commands::note_delete,
            commands::claim_release,
            commands::handoff_create,
            commands::handoff_condense,
            commands::handoff_delete,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Weft")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    state.ptys.kill_all();
                }
            }
        });
}
