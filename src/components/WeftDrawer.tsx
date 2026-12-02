import { CornerDownLeft, Loader2, Play, Trash2, X } from "lucide-solid";
import { createEffect, createSignal, For, on, Show } from "solid-js";
import { api, type BriefInfo, fmtTokens, timeAgo } from "../lib/ipc";
import { addAgent, setState, state, toast } from "../lib/store";
import { Md } from "./Md";
import { PunchStrip } from "./StatusRing";

const TABS = [
  { id: "board", label: "Board" },
  { id: "handoffs", label: "Handoffs" },
  { id: "brief", label: "Brief" },
] as const;

export function WeftDrawer() {
  return (
    <aside class="drawer flex flex-none flex-col overflow-hidden border-l border-rule bg-ink-1" style={{ width: state.drawer ? "368px" : "0px" }}>
      <div class="flex w-[368px] flex-none items-center gap-5 border-b border-rule px-4">
        <For each={TABS}>
          {(t) => (
            <button class="tab" classList={{ active: state.drawerTab === t.id }} onClick={() => setState("drawerTab", t.id)}>
              {t.label}
              <Show when={t.id === "handoffs" && state.view.board.handoffs.length > 0}>
                <span class="num ml-1.5 text-[10.5px] text-linen-3">{state.view.board.handoffs.length}</span>
              </Show>
              <Show when={t.id === "board" && state.view.board.notes.length > 0}>
                <span class="num ml-1.5 text-[10.5px] text-linen-3">{state.view.board.notes.length}</span>
              </Show>
            </button>
          )}
        </For>
      </div>
      <div class="min-h-0 w-[368px] flex-1">
        <Show when={state.drawerTab === "board"}>
          <BoardTab />
        </Show>
        <Show when={state.drawerTab === "handoffs"}>
          <HandoffsTab />
        </Show>
        <Show when={state.drawerTab === "brief"}>
          <BriefTab />
        </Show>
      </div>
    </aside>
  );
}

function BoardTab() {
  const [text, setText] = createSignal("");
  const post = async () => {
    const t = text().trim();
    if (!t) return;
    await api.notePost(t).catch((e) => toast({ title: "The note was not posted", body: String(e), kind: "error" }));
    setText("");
  };
  const notes = () => [...state.view.board.notes].reverse();
  return (
    <div class="flex h-full flex-col">
      <div class="border-b border-rule p-3">
        <div class="relative">
          <textarea
            id="board-note"
            class="field resize-none pr-9 text-[12.5px]"
            rows={2}
            placeholder="Note for every agent, e.g. “API types live in src/types/api.ts”"
            value={text()}
            onInput={(e) => setText(e.currentTarget.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                post();
              }
            }}
          />
          <button class="icon-btn absolute bottom-1.5 right-1.5" onClick={post} title="Post (Enter)">
            <CornerDownLeft size={13} stroke-width={1.75} />
          </button>
        </div>
        <p class="mt-1.5 text-[11px] text-linen-3">Agents receive new notes with their next prompt.</p>
      </div>

      <div class="scroll flex-1">
        <Show when={state.view.board.claims.length > 0}>
          <section class="border-b border-rule px-4 py-3">
            <div class="label mb-2">Being edited</div>
            <div class="rows">
              <For each={state.view.board.claims}>
                {(c) => (
                  <div class="enter group flex items-center gap-2 py-1.5">
                    <span class="swatch" style={{ "--c": c.color }} />
                    <span class="path min-w-0 flex-1 truncate text-[11.5px] text-linen-2" title={c.path}>
                      {c.path}
                    </span>
                    <span class="text-[11px] text-linen-3">{c.agent}</span>
                    <button class="icon-btn !h-5 !w-5 opacity-0 group-hover:opacity-100" onClick={() => api.claimRelease(c.path)} title="Release this claim">
                      <X size={11} />
                    </button>
                  </div>
                )}
              </For>
            </div>
          </section>
        </Show>

        <section class="px-4 py-3">
          <div class="label mb-1">Notes</div>
          <Show
            when={notes().length > 0}
            fallback={
              <p class="mt-2 text-[12px] leading-relaxed text-linen-3">
                Empty. Agents post findings here with the <span class="path text-linen-2">post_note</span> tool, and every new agent starts with the latest twelve.
              </p>
            }
          >
            <div class="rows">
              <For each={notes()}>
                {(n) => (
                  <article class="enter group py-2.5">
                    <header class="mb-1 flex items-center gap-2 text-[11.5px]">
                      <span class="swatch" style={{ "--c": n.color }} />
                      <span class="font-medium text-linen-2">{n.agent}</span>
                      <span class="num text-[10.5px] text-linen-3">#{n.id}</span>
                      <span class="ml-auto text-[11px] text-linen-3">{timeAgo(n.ts)}</span>
                      <button class="icon-btn danger !h-5 !w-5 opacity-0 group-hover:opacity-100" onClick={() => api.noteDelete(n.id)} title="Delete note">
                        <Trash2 size={11} />
                      </button>
                    </header>
                    <p class="selectable m-0 text-[12.5px] leading-relaxed text-linen">{n.text}</p>
                    <Show when={n.tags.length > 0}>
                      <div class="mt-1.5 flex flex-wrap gap-1">
                        <For each={n.tags}>{(t) => <span class="tag !h-[17px]">{t}</span>}</For>
                      </div>
                    </Show>
                  </article>
                )}
              </For>
            </div>
          </Show>
        </section>
      </div>
    </div>
  );
}

function HandoffsTab() {
  const [busy, setBusy] = createSignal<string | null>(null);
  const condense = async (id: string) => {
    setBusy(id);
    try {
      await api.handoffCondense(id);
    } catch (e) {
      toast({ title: "Haiku could not condense this handoff", body: String(e), kind: "error" }, 7000);
    } finally {
      setBusy(null);
    }
  };
  return (
    <div class="scroll h-full px-4 py-3">
      <Show
        when={state.view.board.handoffs.length > 0}
        fallback={
          <p class="text-[12px] leading-relaxed text-linen-3">
            When an agent stops, Weft writes a short handoff from its transcript. You can also save one at any time from a pane's header. Start a new agent from a handoff instead of resuming a long transcript.
          </p>
        }
      >
        <div class="rows">
          <For each={state.view.board.handoffs}>
            {(h) => (
              <article class="enter py-3">
                <header class="mb-2 flex items-center gap-2 text-[11.5px]">
                  <span class="swatch" style={{ "--c": h.color }} />
                  <span class="font-medium text-linen-2">{h.agent}</span>
                  <span class="font-cond text-linen-3">{h.role}</span>
                  <span class="ml-auto text-[11px] text-linen-3">{timeAgo(h.ts)}</span>
                </header>
                <div class="selectable scroll max-h-[240px] overflow-auto rounded-[3px] border border-rule bg-ink-0 p-2.5 text-[12px] leading-relaxed text-linen-2"><Md text={h.summary} /></div>
                <div class="mt-2 flex items-center gap-1.5">
                  <button class="btn btn-primary h-7 px-2.5 text-[12px]" onClick={() => addAgent({ role: h.role, seedHandoff: h.id })}>
                    <Play size={11} stroke-width={2} /> Continue in a new agent
                  </button>
                  <Show
                    when={!h.condensed}
                    fallback={<span class="ml-1 text-[11px] text-linen-3">Condensed by Haiku</span>}
                  >
                    <button class="btn h-7 px-2.5 text-[12px]" disabled={busy() === h.id} onClick={() => condense(h.id)} title="Shorten it with one Haiku call that uses no tools">
                      <Show when={busy() === h.id}>
                        <Loader2 size={12} class="animate-spin" />
                      </Show>
                      Condense
                    </button>
                  </Show>
                  <button class="icon-btn danger ml-auto" onClick={() => api.handoffDelete(h.id)} title="Delete handoff">
                    <Trash2 size={13} stroke-width={1.75} />
                  </button>
                </div>
              </article>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

function BriefTab() {
  const [info, setInfo] = createSignal<BriefInfo | null>(state.project?.brief ?? null);
  const [draft, setDraft] = createSignal(info()?.text ?? "");
  const [busy, setBusy] = createSignal<null | "save" | "rebuild" | "enhance">(null);

  createEffect(
    on(
      () => state.project?.root,
      () => {
        api.briefGet().then((b) => {
          setInfo(b);
          setDraft(b.text);
        }).catch(() => {});
      },
    ),
  );

  const run = async (kind: "save" | "rebuild" | "enhance") => {
    setBusy(kind);
    try {
      const b = kind === "save" ? await api.briefSave(draft()) : kind === "rebuild" ? await api.briefRebuild() : await api.briefEnhance();
      setInfo(b);
      setDraft(b.text);
      const title = kind === "save" ? "Brief saved" : kind === "rebuild" ? "Brief rebuilt from the repo" : "Summary added to the brief";
      toast({ title, body: `New agents receive about ${fmtTokens(b.tokens)} tokens.` });
    } catch (e) {
      toast({ title: "The brief was not updated", body: String(e), kind: "error" }, 7000);
    } finally {
      setBusy(null);
    }
  };
  const dirty = () => draft() !== info()?.text;

  return (
    <div class="flex h-full flex-col p-3">
      <dl class="mb-3 grid grid-cols-3 gap-2 px-1">
        <div>
          <dt class="label !text-[10px]">Per agent</dt>
          <dd class="num m-0 text-[15px] text-linen">~{fmtTokens(info()?.tokens ?? 0)}</dd>
        </div>
        <div>
          <dt class="label !text-[10px]">Files mapped</dt>
          <dd class="num m-0 text-[15px] text-linen">{info()?.files ?? 0}</dd>
        </div>
        <div>
          <dt class="label !text-[10px]">State</dt>
          <dd class="m-0 text-[12.5px] leading-[22px]" classList={{ "text-weld": !!info()?.stale, "text-linen-2": !info()?.stale }}>
            {info()?.stale ? "Repo changed" : info()?.edited ? "Hand-edited" : "Up to date"}
          </dd>
        </div>
      </dl>
      <div class="mb-2 px-1">
        <PunchStrip tokens={info()?.tokens ?? 0} slots={12} />
      </div>
      <textarea
        id="brief-text"
        class="field scroll min-h-0 flex-1 resize-none font-mono text-[11.5px] leading-relaxed"
        spellcheck={false}
        value={draft()}
        onInput={(e) => setDraft(e.currentTarget.value)}
      />
      <div class="mt-2 flex gap-1.5">
        <button class="btn btn-primary h-7 text-[12px]" disabled={!dirty() || !!busy()} onClick={() => run("save")}>
          Save
        </button>
        <button class="btn h-7 text-[12px]" disabled={!!busy()} onClick={() => run("rebuild")} title="Regenerate from the file tree and manifests. Free.">
          <Show when={busy() === "rebuild"}>
            <Loader2 size={12} class="animate-spin" />
          </Show>
          Rebuild
        </button>
        <button class="btn h-7 text-[12px]" disabled={!!busy()} onClick={() => run("enhance")} title="Add a short summary at the top with one Haiku call that uses no tools">
          <Show when={busy() === "enhance"}>
            <Loader2 size={12} class="animate-spin" />
          </Show>
          Add summary
        </button>
      </div>
      <p class="mt-2 px-1 text-[11px] leading-relaxed text-linen-3">
        Injected once into each new agent. Weft rebuilds it when files are added or removed, unless you edited it by hand.
      </p>
    </div>
  );
}
