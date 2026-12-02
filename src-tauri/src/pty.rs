//! PTY management: each pane is a real ConPTY running `claude`. Output is read
//! on a dedicated thread, coalesced for a few ms, and pushed to the UI as raw
//! bytes over a Tauri Channel (no JSON encoding), so many busy panes stay smooth.

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager};

const COALESCE: Duration = Duration::from_millis(4);
const MAX_FRAME: usize = 512 * 1024;

struct PtyHandle {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    gen: u64,
}

#[derive(Default)]
pub struct Ptys {
    map: Mutex<HashMap<String, PtyHandle>>,
    gen: AtomicU64,
}

pub struct SpawnSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

impl Ptys {
    pub fn spawn(&self, app: &AppHandle, id: &str, spec: SpawnSpec, on_data: Channel<InvokeResponseBody>) -> Result<(), String> {
        self.kill(id);
        let pair = native_pty_system()
            .openpty(PtySize { rows: spec.rows.max(4), cols: spec.cols.max(20), pixel_width: 0, pixel_height: 0 })
            .map_err(|e| format!("openpty failed: {e}"))?;

        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&spec.cwd);
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        let mut child = pair.slave.spawn_command(cmd).map_err(|e| format!("could not start {}: {e}", spec.program.display()))?;
        drop(pair.slave);

        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.map
            .lock()
            .unwrap()
            .insert(id.to_string(), PtyHandle { master: pair.master, writer, killer, gen });

        // Reader thread -> coalescing flusher thread -> UI channel.
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        std::thread::Builder::new()
            .name(format!("pty-read-{id}"))
            .spawn(move || {
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        std::thread::Builder::new()
            .name(format!("pty-flush-{id}"))
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut out = first;
                    let deadline = Instant::now() + COALESCE;
                    while out.len() < MAX_FRAME {
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        match rx.recv_timeout(deadline - now) {
                            Ok(more) => out.extend_from_slice(&more),
                            Err(_) => break,
                        }
                    }
                    if on_data.send(InvokeResponseBody::Raw(out)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        // Waiter: when claude exits, drop the PTY (unblocks the reader on ConPTY) and tell the UI.
        let app2 = app.clone();
        let id2 = id.to_string();
        std::thread::Builder::new()
            .name(format!("pty-wait-{id}"))
            .spawn(move || {
                let code = child.wait().map(|s| s.exit_code()).unwrap_or(1);
                std::thread::sleep(Duration::from_millis(150)); // let the last output drain
                let state = app2.state::<crate::AppState>();
                let current = state.ptys.remove_if_gen(&id2, gen);
                if current {
                    state.hub.pane_exited(&id2);
                    let _ = app2.emit("weft://exit", serde_json::json!({ "pane": id2, "code": code }));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn remove_if_gen(&self, id: &str, gen: u64) -> bool {
        let mut map = self.map.lock().unwrap();
        if map.get(id).map(|h| h.gen == gen).unwrap_or(false) {
            map.remove(id);
            true
        } else {
            false
        }
    }

    pub fn write(&self, id: &str, data: &[u8]) -> Result<(), String> {
        let mut map = self.map.lock().unwrap();
        let h = map.get_mut(id).ok_or("pane is not running")?;
        h.writer.write_all(data).map_err(|e| e.to_string())?;
        h.writer.flush().map_err(|e| e.to_string())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let map = self.map.lock().unwrap();
        let h = map.get(id).ok_or("pane is not running")?;
        h.master
            .resize(PtySize { rows: rows.max(4), cols: cols.max(20), pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string())
    }

    pub fn kill(&self, id: &str) {
        let h = self.map.lock().unwrap().remove(id);
        if let Some(mut h) = h {
            let _ = h.killer.kill();
        }
    }

    pub fn kill_all(&self) {
        let all: Vec<PtyHandle> = self.map.lock().unwrap().drain().map(|(_, h)| h).collect();
        for mut h in all {
            let _ = h.killer.kill();
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.map.lock().unwrap().contains_key(id)
    }
}
