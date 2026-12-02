import { createSignal } from "solid-js";
import { createStore, produce } from "solid-js/store";
import { api, type BoardView, type Env, type Note, type PaneInfo, type ProjectInfo, type Status } from "./ipc";

/** The most recently shared note, thrown across the loom like a pick. */
export const [pick, setPick] = createSignal<Note | null>(null);
let boardPrimed = false;
let pickTimer: number | undefined;

/** Natural dyes: each agent's thread colour. */
export const DYES = [
  { name: "Madder", hex: "#d4573b" },
  { name: "Woad", hex: "#6d9cc7" },
  { name: "Weld", hex: "#dfb64b" },
  { name: "Lichen", hex: "#8fb07f" },
  { name: "Cochineal", hex: "#c95b8a" },
  { name: "Saffron", hex: "#e3893f" },
  { name: "Logwood", hex: "#9384d6" },
  { name: "Walnut", hex: "#ad8a66" },
];
export const COLORS = DYES.map((d) => d.hex);
export const dyeName = (hex: string) => DYES.find((d) => d.hex === hex)?.name ?? "Thread";
/** Agents are named after weavers and loom inventors. */
export const NAMES = ["Ada", "Anni", "Gunta", "Basile", "Otti", "Kay", "Lenore", "Sheila", "Herman", "Olga", "Benita", "Joseph", "Ethel", "Jack"];
export const ROLES = ["Generalist", "Frontend", "Backend", "Tests", "Reviewer", "Debugger", "Docs", "Refactor"];

export interface Agent { id: string; name: string; role: string; color: string; seedHandoff?: string | null; epoch: number }
export interface Toast { id: number; title: string; body?: string; color?: string; kind?: "info" | "warn" | "error" }
export type Modal = null | "new" | "palette" | "broadcast";
export type DrawerTab = "board" | "handoffs" | "brief";

interface State {
  env: Env | null;
  project: ProjectInfo | null;
  agents: Agent[];
  focused: string | null;
  maximized: string | null;
  view: BoardView;
  exits: Record<string, number>;
  drawer: boolean;
  drawerTab: DrawerTab;
  modal: Modal;
  newSeed: string | null;
  toasts: Toast[];
}

const empty: BoardView = { board: { notes: [], claims: [], handoffs: [], nextId: 0 }, panes: [] };

export const [state, setState] = createStore<State>({
  env: null,
  project: null,
  agents: [],
  focused: null,
  maximized: null,
  view: empty,
  exits: {},
  drawer: true,
  drawerTab: "board",
  modal: null,
  newSeed: null,
  toasts: [],
});

/** Live terminals, for focus + broadcast. */
export const terminals = new Map<string, { focus(): void; send(text: string): void }>();

export function paneInfo(id: string): PaneInfo | undefined {
  return state.view.panes.find((p) => p.id === id);
}

export function statusOf(id: string): Status {
  if (state.exits[id] !== undefined) return "exited";
  return paneInfo(id)?.status ?? "starting";
}

let toastSeq = 0;
export function toast(t: Omit<Toast, "id">, ms = 4200) {
  const id = ++toastSeq;
  setState("toasts", (ts) => [...ts.slice(-3), { ...t, id }]);
  setTimeout(() => setState("toasts", (ts) => ts.filter((x) => x.id !== id)), ms);
}

export function nextName(): string {
  const used = new Set(state.agents.map((a) => a.name));
  return NAMES.find((n) => !used.has(n)) ?? `Agent ${state.agents.length + 1}`;
}

export function nextColor(): string {
  const used = new Set(state.agents.map((a) => a.color));
  return COLORS.find((c) => !used.has(c)) ?? COLORS[state.agents.length % COLORS.length];
}

export function addAgent(opts: { name?: string; role?: string; color?: string; seedHandoff?: string | null }) {
  const agent: Agent = {
    id: crypto.randomUUID().slice(0, 8),
    name: opts.name?.trim() || nextName(),
    role: opts.role?.trim() || "Generalist",
    color: opts.color || nextColor(),
    seedHandoff: opts.seedHandoff ?? null,
    epoch: 0,
  };
  setState(produce((s) => {
    s.agents.push(agent);
    s.focused = agent.id;
    s.maximized = null;
  }));
  return agent;
}

export function closeAgent(id: string) {
  api.kill(id, true).catch(() => {});
  terminals.delete(id);
  setState(produce((s) => {
    s.agents = s.agents.filter((a) => a.id !== id);
    delete s.exits[id];
    if (s.focused === id) s.focused = s.agents[0]?.id ?? null;
    if (s.maximized === id) s.maximized = null;
  }));
}

export function restartAgent(id: string) {
  setState(produce((s) => {
    const a = s.agents.find((x) => x.id === id);
    if (a) {
      a.epoch++;
      a.seedHandoff = null;
    }
    delete s.exits[id];
  }));
}

export function focusAgent(id: string | null) {
  if (!id) return;
  setState("focused", id);
  queueMicrotask(() => terminals.get(id)?.focus());
}

/** Toasts on meaningful status transitions. */
export function applyBoard(view: BoardView) {
  const prev = new Map(state.view.panes.map((p) => [p.id, p.status]));
  for (const p of view.panes) {
    const before = prev.get(p.id);
    if (!before || before === p.status) continue;
    const unseen = p.id !== state.focused || !document.hasFocus();
    if (p.status === "waiting") toast({ title: `${p.name} needs your approval`, body: p.role, color: p.color, kind: "warn" }, 6000);
    else if (before === "busy" && p.status === "idle" && unseen) toast({ title: `${p.name} finished`, body: "Ready for the next prompt", color: p.color });
  }
  const prevNext = state.view.board.nextId;
  const fresh = view.board.notes.filter((n) => n.id > prevNext);
  if (boardPrimed && fresh.length > 0) {
    clearTimeout(pickTimer);
    setPick(null);
    queueMicrotask(() => setPick(fresh[fresh.length - 1]));
    pickTimer = window.setTimeout(() => setPick(null), 2400);
  }
  boardPrimed = true;
  setState("view", view);
}

const RECENTS_KEY = "weft.recents";
export function recents(): string[] {
  try {
    return JSON.parse(localStorage.getItem(RECENTS_KEY) || "[]");
  } catch {
    return [];
  }
}
export function pushRecent(path: string) {
  try {
    const next = [path, ...recents().filter((p) => p !== path)].slice(0, 6);
    localStorage.setItem(RECENTS_KEY, JSON.stringify(next));
  } catch {
    /* storage unavailable */
  }
}

export async function openProject(path: string) {
  for (const a of state.agents) api.kill(a.id, true).catch(() => {});
  terminals.clear();
  boardPrimed = false;
  setState("view", { board: { notes: [], claims: [], handoffs: [], nextId: 0 }, panes: [] });
  try {
    const project = await api.openProject(path);
    pushRecent(project.root);
    setState(produce((s) => {
      s.project = project;
      s.agents = [];
      s.exits = {};
      s.focused = null;
      s.maximized = null;
    }));
    applyBoard(await api.board());
  } catch (e) {
    toast({ title: "Could not open project", body: String(e), kind: "error" }, 7000);
  }
}
