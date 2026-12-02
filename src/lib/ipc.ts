import { Channel, invoke } from "@tauri-apps/api/core";

export type Status = "starting" | "idle" | "busy" | "waiting" | "exited";

export interface Note { id: number; pane: string; agent: string; color: string; text: string; tags: string[]; ts: number }
export interface Claim { path: string; pane: string; agent: string; color: string; ts: number }
export interface Handoff { id: string; pane: string; agent: string; color: string; role: string; summary: string; condensed: boolean; ts: number }
export interface PaneInfo {
  id: string; name: string; color: string; role: string; status: Status;
  transcript?: string | null; lastSeen: number; seedHandoff?: string | null; injectedTokens: number; started: number;
  activity?: string | null;
}
export interface BoardView { board: { notes: Note[]; claims: Claim[]; handoffs: Handoff[]; nextId: number }; panes: PaneInfo[] }
export interface BriefInfo { text: string; tokens: number; stale: boolean; edited: boolean; enhanced: boolean; files: number }
export interface ProjectInfo { root: string; name: string; brief: BriefInfo }
export interface Env { claude: string | null; vibrancy: boolean; hubPort: number }

export interface SpawnArgs {
  id: string; name: string; color: string; role: string; cols: number; rows: number;
  seedHandoff?: string | null; model?: string | null; permissionMode?: string | null;
}

export const api = {
  env: () => invoke<Env>("env_info"),
  openProject: (path: string) => invoke<ProjectInfo>("open_project", { path }),
  board: () => invoke<BoardView>("get_board"),
  spawn: (a: SpawnArgs, onData: Channel<ArrayBuffer>) => invoke<void>("pane_spawn", { ...a, seedHandoff: a.seedHandoff ?? null, model: a.model ?? null, permissionMode: a.permissionMode ?? null, onData }),
  write: (id: string, data: string) => invoke<void>("pane_write", { id, data }),
  resize: (id: string, cols: number, rows: number) => invoke<void>("pane_resize", { id, cols, rows }),
  kill: (id: string, forget: boolean) => invoke<void>("pane_kill", { id, forget }),
  briefGet: () => invoke<BriefInfo>("brief_get"),
  briefRebuild: () => invoke<BriefInfo>("brief_rebuild"),
  briefSave: (text: string) => invoke<BriefInfo>("brief_save", { text }),
  briefEnhance: () => invoke<BriefInfo>("brief_enhance"),
  notePost: (text: string) => invoke<void>("note_post", { text }),
  noteDelete: (id: number) => invoke<void>("note_delete", { id }),
  claimRelease: (path: string) => invoke<void>("claim_release", { path }),
  handoffCreate: (id: string) => invoke<Handoff>("handoff_create", { id }),
  handoffCondense: (id: string) => invoke<void>("handoff_condense", { id }),
  handoffDelete: (id: string) => invoke<void>("handoff_delete", { id }),
};

export function timeAgo(ts: number): string {
  const s = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (s < 45) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}

export function fmtTokens(n: number): string {
  return n >= 1000 ? `${(n / 1000).toFixed(1)}k` : `${n}`;
}
