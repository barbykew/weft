import { FolderOpen, Hammer, Megaphone, PanelRight, Plus, Search, StickyNote, ScrollText, Users } from "lucide-solid";
import { createMemo, createSignal, For, onMount, Show, type JSX } from "solid-js";
import { api, timeAgo } from "../lib/ipc";
import {
  addAgent,
  DYES,
  dyeName,
  focusAgent,
  type Model,
  MODELS,
  MODES,
  nextColor,
  nextName,
  type PermissionMode,
  ROLES,
  setState,
  startTeam,
  state,
  statusOf,
  TEAMS,
  terminals,
  toast,
} from "../lib/store";
import { Spool, statusLabel } from "./StatusRing";
import { pickProject } from "./Welcome";

function Overlay(props: { children: JSX.Element }) {
  return (
    <div class="overlay" onMouseDown={(e) => e.target === e.currentTarget && setState("modal", null)}>
      {props.children}
    </div>
  );
}

export function Modals() {
  return (
    <>
      <Show when={state.modal === "new"}>
        <Overlay>
          <NewAgent />
        </Overlay>
      </Show>
      <Show when={state.modal === "palette"}>
        <Overlay>
          <Palette />
        </Overlay>
      </Show>
      <Show when={state.modal === "broadcast"}>
        <Overlay>
          <Broadcast />
        </Overlay>
      </Show>
    </>
  );
}

function ModalHead(props: { title: string; sub?: string; children?: JSX.Element }) {
  return (
    <div class="flex items-center gap-3 border-b border-rule px-5 py-3.5">
      {props.children}
      <div>
        <div class="font-cond text-[15px] font-semibold tracking-[0.01em] text-linen">{props.title}</div>
        <Show when={props.sub}>
          <div class="text-[12px] text-linen-3">{props.sub}</div>
        </Show>
      </div>
    </div>
  );
}

/** A row of joined buttons; the selected option's note is shown under it. */
function Segmented<T extends string>(props: { options: { id: T; label: string; note: string }[]; value: T; onChange: (v: T) => void }) {
  const current = () => props.options.find((o) => o.id === props.value);
  return (
    <div>
      <div class="inline-flex overflow-hidden rounded-[3px] border border-rule-2">
        <For each={props.options}>
          {(o, i) => (
            <button
              class="h-7 px-3 text-[12.5px] transition"
              classList={{
                "bg-linen text-ink-1 font-medium": props.value === o.id,
                "text-linen-2 hover:bg-ink-3 hover:text-linen": props.value !== o.id,
                "border-l border-rule-2": i() > 0,
              }}
              onClick={() => props.onChange(o.id)}
            >
              {o.label}
            </button>
          )}
        </For>
      </div>
      <div class="mt-1 text-[11.5px] text-linen-3">{current()?.note}</div>
    </div>
  );
}

function NewAgent() {
  const [name, setName] = createSignal(nextName());
  const [role, setRole] = createSignal("Generalist");
  const [color, setColor] = createSignal(nextColor());
  const [seed, setSeed] = createSignal<string | null>(state.newSeed);
  const [model, setModel] = createSignal<Model>("default");
  const [mode, setMode] = createSignal<PermissionMode>("default");
  let nameInput!: HTMLInputElement;
  onMount(() => nameInput.select());

  const start = () => {
    addAgent({ name: name(), role: role(), color: color(), model: model(), permissionMode: mode(), seedHandoff: seed() });
    setState({ modal: null, newSeed: null });
  };

  return (
    <div
      class="modal"
      onKeyDown={(e) => {
        if (e.key === "Escape") setState("modal", null);
        if (e.key === "Enter" && !e.shiftKey && (e.target as HTMLElement).tagName !== "SELECT") {
          e.preventDefault();
          start();
        }
      }}
    >
      <ModalHead title="New agent" sub="It starts with the project brief and the team board already in context.">
        <Spool color={color()} status="idle" />
      </ModalHead>

      <div class="grid gap-4 px-5 py-4">
        <div class="grid grid-cols-[88px_1fr] items-center gap-3">
          <label class="label" for="agent-name">Name</label>
          <input id="agent-name" ref={nameInput} class="field" value={name()} onInput={(e) => setName(e.currentTarget.value)} />
        </div>

        <div class="grid grid-cols-[88px_1fr] gap-3">
          <span class="label pt-1.5">Role</span>
          <div>
            <div class="flex flex-wrap gap-1">
              <For each={ROLES}>
                {(r) => (
                  <button
                    class="h-7 rounded-[3px] border px-2.5 font-cond text-[12.5px] transition"
                    classList={{
                      "border-linen bg-linen text-ink-1": role() === r,
                      "border-rule-2 text-linen-2 hover:border-linen-3 hover:text-linen": role() !== r,
                    }}
                    onClick={() => setRole(r)}
                  >
                    {r}
                  </button>
                )}
              </For>
            </div>
            <input
              id="agent-role"
              class="field mt-2"
              placeholder="Or describe a role, e.g. “owns the payments module”"
              value={ROLES.includes(role()) ? "" : role()}
              onInput={(e) => setRole(e.currentTarget.value || "Generalist")}
            />
          </div>
        </div>

        <div class="grid grid-cols-[88px_1fr] items-center gap-3">
          <span class="label">Model</span>
          <Segmented options={MODELS} value={model()} onChange={setModel} />
        </div>

        <div class="grid grid-cols-[88px_1fr] items-center gap-3">
          <span class="label">Approvals</span>
          <Segmented options={MODES} value={mode()} onChange={setMode} />
        </div>

        <div class="grid grid-cols-[88px_1fr] items-center gap-3">
          <span class="label">Thread</span>
          <div class="flex items-center gap-3">
            <div class="flex gap-1">
              <For each={DYES}>
                {(d) => (
                  <button
                    class="h-6 w-6 rounded-[2px] transition"
                    style={{ background: d.hex, outline: color() === d.hex ? "1.5px solid var(--color-linen)" : "none", "outline-offset": "2px" }}
                    title={d.name}
                    onClick={() => setColor(d.hex)}
                  />
                )}
              </For>
            </div>
            <span class="text-[12px] text-linen-2">{dyeName(color())}</span>
          </div>
        </div>

        <Show when={state.view.board.handoffs.length > 0}>
          <div class="grid grid-cols-[88px_1fr] items-center gap-3">
            <label class="label" for="agent-seed">Continue</label>
            <select id="agent-seed" class="field" value={seed() ?? ""} onChange={(e) => setSeed(e.currentTarget.value || null)}>
              <option value="">Start fresh</option>
              <For each={state.view.board.handoffs}>
                {(h) => (
                  <option value={h.id}>
                    {h.agent}'s handoff · {h.role} · {timeAgo(h.ts)}
                  </option>
                )}
              </For>
            </select>
          </div>
        </Show>
      </div>

      <div class="flex items-center justify-end gap-2 border-t border-rule px-5 py-3">
        <span class="mr-auto text-[11.5px] text-linen-3">
          <span class="kbd">Enter</span> to start
        </span>
        <button class="btn" onClick={() => setState("modal", null)}>
          Cancel
        </button>
        <button class="btn btn-primary" onClick={start}>
          Start {name().trim() || "agent"}
        </button>
      </div>
    </div>
  );
}

interface Action { id: string; group: string; label: string; hint?: string; icon: JSX.Element; run: () => void }

function Palette() {
  const [q, setQ] = createSignal("");
  const [sel, setSel] = createSignal(0);
  let input!: HTMLInputElement;
  onMount(() => input.focus());

  const ico = (C: typeof Plus) => <C size={14} stroke-width={1.75} />;

  const actions = createMemo<Action[]>(() => {
    const list: Action[] = [
      ...state.agents.map((a, i) => ({
        id: `focus-${a.id}`,
        group: "Agents",
        label: a.name,
        hint: `${a.role} · ${statusLabel(statusOf(a.id))}${i < 9 ? ` · Alt ${i + 1}` : ""}`,
        icon: <Spool color={a.color} status={statusOf(a.id)} />,
        run: () => focusAgent(a.id),
      })),
      { id: "new", group: "Actions", label: "New agent", hint: "Ctrl⇧T", icon: ico(Plus), run: () => setState({ modal: "new", newSeed: null }) },
      ...TEAMS.map((t) => ({
        id: `team-${t.id}`,
        group: "Start a team",
        label: t.name,
        hint: t.agents.map((a) => a.role).join(", "),
        icon: ico(Users),
        run: () => startTeam(t.id),
      })),
      { id: "broadcast", group: "Actions", label: "Broadcast a prompt", hint: "Ctrl⇧B", icon: ico(Megaphone), run: () => setState("modal", "broadcast") },
      { id: "board", group: "Actions", label: "Open the board", icon: ico(StickyNote), run: () => setState({ drawer: true, drawerTab: "board" }) },
      { id: "handoffs", group: "Actions", label: "Open handoffs", icon: ico(ScrollText), run: () => setState({ drawer: true, drawerTab: "handoffs" }) },
      { id: "drawer", group: "Actions", label: state.drawer ? "Hide The Weft" : "Show The Weft", hint: "Ctrl⇧D", icon: ico(PanelRight), run: () => setState("drawer", !state.drawer) },
      {
        id: "rebuild",
        group: "Actions",
        label: "Rebuild the project brief",
        icon: ico(Hammer),
        run: () =>
          api
            .briefRebuild()
            .then((b) => toast({ title: "Brief rebuilt from the repo", body: `New agents receive about ${b.tokens} tokens.` }))
            .catch((e) => toast({ title: "The brief was not rebuilt", body: String(e), kind: "error" })),
      },
      { id: "open", group: "Actions", label: "Open another project", icon: ico(FolderOpen), run: () => pickProject() },
    ];
    const needle = q().toLowerCase().trim();
    return needle ? list.filter((a) => `${a.label} ${a.hint ?? ""}`.toLowerCase().includes(needle)) : list;
  });

  const runAt = (i: number) => {
    const a = actions()[i];
    if (!a) return;
    setState("modal", null);
    a.run();
  };

  return (
    <div class="modal overflow-hidden">
      <div class="flex items-center gap-2.5 border-b border-rule px-4">
        <Search size={15} stroke-width={1.75} class="text-linen-3" />
        <input
          id="palette-query"
          ref={input}
          class="h-11 flex-1 bg-transparent text-[14px] text-linen outline-none placeholder:text-linen-3"
          placeholder="Jump to an agent or run a command"
          value={q()}
          onInput={(e) => {
            setQ(e.currentTarget.value);
            setSel(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape") setState("modal", null);
            else if (e.key === "ArrowDown") {
              e.preventDefault();
              setSel((s) => Math.min(s + 1, actions().length - 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setSel((s) => Math.max(s - 1, 0));
            } else if (e.key === "Enter") {
              e.preventDefault();
              runAt(sel());
            }
          }}
        />
      </div>
      <div class="scroll max-h-[380px] py-1.5">
        <For each={actions()} fallback={<div class="px-4 py-6 text-[12.5px] text-linen-3">Nothing matches “{q()}”.</div>}>
          {(a, i) => (
            <>
              <Show when={i() === 0 || actions()[i() - 1].group !== a.group}>
                <div class="label px-4 pb-1 pt-2 !text-[10px]">{a.group}</div>
              </Show>
              <button
                class="flex w-full items-center gap-3 px-4 py-[7px] text-left"
                classList={{ "bg-ink-3": sel() === i() }}
                onMouseMove={() => setSel(i())}
                onClick={() => runAt(i())}
              >
                <span class="grid w-4 place-items-center text-linen-3">{a.icon}</span>
                <span class="flex-1 text-linen">{a.label}</span>
                <Show when={a.hint}>
                  <span class="text-[11.5px] text-linen-3">{a.hint}</span>
                </Show>
              </button>
            </>
          )}
        </For>
      </div>
    </div>
  );
}

function Broadcast() {
  const [text, setText] = createSignal("");
  const running = () => state.agents.filter((a) => statusOf(a.id) !== "exited");
  const [picked, setPicked] = createSignal<Set<string>>(new Set(running().map((a) => a.id)));
  let area!: HTMLTextAreaElement;
  onMount(() => area.focus());

  const send = () => {
    const t = text().trim();
    if (!t) return;
    let n = 0;
    for (const id of picked()) {
      const term = terminals.get(id);
      if (term) {
        term.send(t);
        n++;
      }
    }
    setState("modal", null);
    toast({ title: `Sent to ${n} agent${n === 1 ? "" : "s"}` });
  };

  const toggle = (id: string) =>
    setPicked((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <div class="modal" onKeyDown={(e) => e.key === "Escape" && setState("modal", null)}>
      <ModalHead title="Broadcast a prompt" sub="Types the same prompt into each selected agent and submits it." />
      <div class="px-5 py-4">
        <div class="mb-3 flex flex-wrap gap-1">
          <For each={running()}>
            {(a) => (
              <button
                class="flex h-7 items-center gap-2 rounded-[3px] border px-2.5 text-[12.5px] transition"
                classList={{ "border-linen-3 text-linen": picked().has(a.id), "border-rule text-linen-3 line-through": !picked().has(a.id) }}
                onClick={() => toggle(a.id)}
              >
                <span class="swatch" style={{ "--c": a.color }} />
                {a.name}
              </button>
            )}
          </For>
        </div>
        <textarea
          id="broadcast-text"
          ref={area}
          class="field resize-none text-[13px]"
          rows={4}
          placeholder="e.g. Run the test suite and post_note anything that fails"
          value={text()}
          onInput={(e) => setText(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              send();
            }
          }}
        />
      </div>
      <div class="flex items-center justify-end gap-2 border-t border-rule px-5 py-3">
        <span class="mr-auto text-[11.5px] text-linen-3">
          <span class="kbd">Ctrl Enter</span> to send
        </span>
        <button class="btn" onClick={() => setState("modal", null)}>
          Cancel
        </button>
        <button class="btn btn-primary" disabled={picked().size === 0 || !text().trim()} onClick={send}>
          Send to {picked().size}
        </button>
      </div>
    </div>
  );
}
