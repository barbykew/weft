import { Maximize2, Minimize2, RotateCw, ScrollText, X } from "lucide-solid";
import { createEffect, createMemo, createSignal, For, on, Show } from "solid-js";
import { api, fmtTokens } from "../lib/ipc";
import { type Agent, closeAgent, paneInfo, pick, restartAgent, setState, state, statusOf, toast } from "../lib/store";
import { Spool } from "./StatusRing";
import { TerminalPane } from "./TerminalPane";

const GAP = 6;

function dims(n: number): [cols: number, rows: number] {
  if (n <= 1) return [1, 1];
  if (n === 2) return [2, 1];
  if (n === 3) return [3, 1];
  if (n === 4) return [2, 2];
  if (n <= 6) return [3, 2];
  if (n <= 9) return [3, 3];
  return [4, Math.ceil(n / 4)];
}

interface Weights { n: number; rows: number[]; cols: number[][] }

function equalWeights(n: number): Weights {
  const [cols, rows] = dims(n);
  const perRow = Array.from({ length: rows }, (_, r) => (r === rows - 1 ? n - cols * (rows - 1) : cols));
  return { n, rows: Array(rows).fill(1), cols: perRow.map((k) => Array(k).fill(1)) };
}

const sum = (a: number[], end = a.length) => a.slice(0, end).reduce((x, y) => x + y, 0);

export function PaneGrid() {
  let box!: HTMLDivElement;
  const [w, setW] = createSignal<Weights>(equalWeights(0));
  const [dragging, setDragging] = createSignal(false);

  createEffect(on(() => state.agents.length, (n) => setW(equalWeights(n))));

  const rects = createMemo(() => {
    const ws = w();
    const out: { left: number; top: number; width: number; height: number }[] = [];
    const rowTotal = sum(ws.rows);
    const [cols] = dims(ws.n);
    for (let i = 0; i < ws.n; i++) {
      const r = Math.floor(i / cols);
      const c = i % cols;
      const rowW = ws.cols[r];
      if (!rowW) continue;
      const colTotal = sum(rowW);
      out.push({
        top: sum(ws.rows, r) / rowTotal,
        height: ws.rows[r] / rowTotal,
        left: sum(rowW, c) / colTotal,
        width: rowW[c] / colTotal,
      });
    }
    return out;
  });

  const startDrag = (e: PointerEvent, kind: "v" | "h", row: number, idx: number) => {
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    el.classList.add("dragging");
    setDragging(true);
    const rect = box.getBoundingClientRect();
    let last = kind === "v" ? e.clientX : e.clientY;
    const move = (ev: PointerEvent) => {
      const pos = kind === "v" ? ev.clientX : ev.clientY;
      const span = kind === "v" ? rect.width : rect.height;
      const delta = (pos - last) / span;
      last = pos;
      setW((cur) => {
        const next: Weights = { n: cur.n, rows: [...cur.rows], cols: cur.cols.map((r) => [...r]) };
        const arr = kind === "v" ? next.cols[row] : next.rows;
        const total = sum(arr);
        const d = delta * total;
        const min = total * 0.12;
        if (arr[idx] + d < min || arr[idx + 1] - d < min) return cur;
        arr[idx] += d;
        arr[idx + 1] -= d;
        return next;
      });
    };
    const up = () => {
      el.classList.remove("dragging");
      setDragging(false);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  };

  const place = (i: number, agent: Agent) => {
    if (state.maximized) {
      if (state.maximized === agent.id) return { left: "0px", top: "0px", width: "100%", height: "100%", "z-index": 3 };
    }
    const r = rects()[i];
    if (!r) return { display: "none" };
    return {
      left: `calc(${r.left * 100}% + ${GAP / 2}px)`,
      top: `calc(${r.top * 100}% + ${GAP / 2}px)`,
      width: `calc(${r.width * 100}% - ${GAP}px)`,
      height: `calc(${r.height * 100}% - ${GAP}px)`,
    };
  };

  const handoff = async (a: Agent) => {
    try {
      await api.handoffCreate(a.id);
      setState({ drawer: true, drawerTab: "handoffs" });
      toast({ title: `Saved a handoff from ${a.name}`, body: "Start a new agent from it in the Handoffs tab.", color: a.color });
    } catch (e) {
      toast({ title: "No handoff", body: String(e), kind: "warn" });
    }
  };

  return (
    <div ref={box} class="relative h-full w-full">
      <For each={state.agents}>
        {(agent, i) => {
          const info = () => paneInfo(agent.id);
          const claims = () => state.view.board.claims.filter((c) => c.pane === agent.id);
          const hidden = () => !!state.maximized && state.maximized !== agent.id;
          return (
            <div
              class="pane"
              data-s={statusOf(agent.id)}
              classList={{ focused: state.focused === agent.id, "no-anim": dragging() }}
              style={{ "--c": agent.color, ...place(i(), agent), visibility: hidden() ? "hidden" : "visible" }}
            >
              <div class="pane-head" onDblClick={() => setState("maximized", state.maximized === agent.id ? null : agent.id)}>
                <Spool color={agent.color} status={statusOf(agent.id)} />
                <span class="text-[12.5px] font-medium text-linen">{agent.name}</span>
                <span class="font-cond text-[11.5px] text-linen-3">{agent.role}</span>
                <Show when={agent.model !== "default" || agent.permissionMode !== "default"}>
                  <span class="tag !h-[17px] flex-none !px-1.5 !text-[10px]" title="Model and approval mode this agent was started with">
                    {[agent.model !== "default" ? agent.model : null, agent.permissionMode === "acceptEdits" ? "auto-edit" : agent.permissionMode !== "default" ? agent.permissionMode : null]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </Show>
                <Show when={(info()?.injectedTokens ?? 0) > 0}>
                  <span class="num text-[10.5px] text-linen-3" title="Shared context Weft injected into this agent">
                    {fmtTokens(info()!.injectedTokens)} ctx
                  </span>
                </Show>
                <div class="ml-1 flex min-w-0 flex-1 items-center gap-2 overflow-hidden">
                  <Show when={info()?.activity && statusOf(agent.id) !== "exited"}>
                    <span
                      class="num min-w-0 truncate text-[11px]"
                      classList={{ "text-weld": statusOf(agent.id) === "waiting", "text-linen-2": statusOf(agent.id) !== "waiting" }}
                      title={info()!.activity!}
                    >
                      {info()!.activity}
                    </span>
                  </Show>
                  <Show when={claims().length > 0}>
                    <span class="tag ml-auto !h-[18px] flex-none" title={`Editing:\n${claims().map((c) => c.path).join("\n")}`}>
                      {claims().length} {claims().length === 1 ? "file" : "files"}
                    </span>
                  </Show>
                </div>
                <button class="icon-btn" title="Save a handoff from this agent" onClick={() => handoff(agent)}>
                  <ScrollText size={13} stroke-width={1.75} />
                </button>
                <button class="icon-btn" title="Restart" onClick={() => restartAgent(agent.id)}>
                  <RotateCw size={13} stroke-width={1.75} />
                </button>
                <button
                  class="icon-btn"
                  title={state.maximized === agent.id ? "Restore (Ctrl+Shift+M)" : "Maximize (Ctrl+Shift+M)"}
                  onClick={() => setState("maximized", state.maximized === agent.id ? null : agent.id)}
                >
                  <Show when={state.maximized === agent.id} fallback={<Maximize2 size={13} stroke-width={1.75} />}>
                    <Minimize2 size={13} stroke-width={1.75} />
                  </Show>
                </button>
                <button class="icon-btn danger" title="Close agent (Ctrl+Shift+W)" onClick={() => closeAgent(agent.id)}>
                  <X size={14} stroke-width={1.75} />
                </button>
              </div>
              <TerminalPane agent={agent} />
            </div>
          );
        }}
      </For>

      {/* A shared note is thrown across the loom like a weft pick. */}
      <Show when={pick()} keyed>
        {(n) => {
          const idx = state.agents.findIndex((a) => a.id === n.pane);
          const r = idx >= 0 && !state.maximized ? rects()[idx] : undefined;
          const top = r ? `calc(${r.top * 100}% + ${GAP / 2 + 30}px)` : "3px";
          const left = r ? `calc(${r.left * 100}% + ${GAP / 2 + 10}px)` : "12px";
          return (
            <div class="pick" style={{ top, "--c": n.color }}>
              <span class="pick-label" style={{ left }}>
                <b>{n.agent}</b> shared #{n.id} · {n.text.length > 70 ? `${n.text.slice(0, 70)}…` : n.text}
              </span>
            </div>
          );
        }}
      </Show>

      {/* Split handles */}
      <Show when={!state.maximized}>
        <For each={w().rows.slice(0, -1)}>
          {(_, r) => (
            <div
              class="split-handle h"
              style={{ left: "8px", right: "8px", top: `${(sum(w().rows, r() + 1) / sum(w().rows)) * 100}%` }}
              onPointerDown={(e) => startDrag(e, "h", 0, r())}
            />
          )}
        </For>
        <For each={w().cols}>
          {(row, r) => (
            <For each={row.slice(0, -1)}>
              {(_, c) => (
                <div
                  class="split-handle v"
                  style={{
                    left: `${(sum(row, c() + 1) / sum(row)) * 100}%`,
                    top: `calc(${(sum(w().rows, r()) / sum(w().rows)) * 100}% + 10px)`,
                    height: `calc(${(w().rows[r()] / sum(w().rows)) * 100}% - 20px)`,
                  }}
                  onPointerDown={(e) => startDrag(e, "v", r(), c())}
                />
              )}
            </For>
          )}
        </For>
      </Show>
    </div>
  );
}
