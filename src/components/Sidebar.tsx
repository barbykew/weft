import { FolderOpen, Megaphone, Plus } from "lucide-solid";
import { For, Show } from "solid-js";
import { fmtTokens } from "../lib/ipc";
import { focusAgent, paneInfo, setState, state, statusOf } from "../lib/store";
import { PunchStrip, Spool, statusLabel } from "./StatusRing";
import { pickProject } from "./Welcome";

export function Sidebar() {
  const injected = () => state.view.panes.reduce((n, p) => n + p.injectedTokens, 0);
  const working = () => state.agents.filter((a) => statusOf(a.id) === "busy").length;
  return (
    <aside class="weave flex w-[244px] flex-none flex-col border-r border-rule">
      <div class="flex items-center justify-between px-3.5 pb-2 pt-3.5">
        <span class="label">Agents</span>
        <span class="num text-[11px] text-linen-3">
          {working()}/{state.agents.length} working
        </span>
      </div>

      <div class="scroll flex-1 px-1.5">
        <Show
          when={state.agents.length > 0}
          fallback={<p class="px-2 py-1 text-[12px] leading-relaxed text-linen-3">No agents on the loom yet.</p>}
        >
          <For each={state.agents}>
            {(a, i) => {
              const st = () => statusOf(a.id);
              const focused = () => state.focused === a.id;
              return (
                <button
                  class="enter group relative mb-px flex w-full items-start gap-2.5 rounded-[3px] px-2 py-2 text-left transition"
                  classList={{ "bg-ink-3": focused(), "hover:bg-ink-2": !focused() }}
                  onClick={() => focusAgent(a.id)}
                >
                  <span class="mt-[2px]">
                    <Spool color={a.color} status={st()} />
                  </span>
                  <div class="min-w-0 flex-1">
                    <div class="flex items-baseline gap-2">
                      <span class="truncate text-[13px] font-medium text-linen">{a.name}</span>
                      <span class="truncate font-cond text-[11.5px] text-linen-3">{a.role}</span>
                    </div>
                    <div class="mt-1 flex items-center gap-2">
                      <span
                        class="min-w-0 truncate text-[11px]"
                        classList={{ "text-weld": st() === "waiting", "text-linen-2": st() === "busy", "text-linen-3": st() !== "waiting" && st() !== "busy" }}
                        title={paneInfo(a.id)?.activity ?? statusLabel(st())}
                      >
                        {(st() === "busy" || st() === "waiting") && paneInfo(a.id)?.activity ? paneInfo(a.id)!.activity : statusLabel(st())}
                      </span>
                      <span class="ml-auto flex-none">
                        <PunchStrip tokens={paneInfo(a.id)?.injectedTokens ?? 0} slots={8} />
                      </span>
                    </div>
                  </div>
                  <Show when={i() < 9}>
                    <span class="kbd absolute right-2 top-2 bg-ink-2 opacity-0 transition group-hover:opacity-100">Alt {i() + 1}</span>
                  </Show>
                </button>
              );
            }}
          </For>
        </Show>
        <button
          class="mt-1 flex w-full items-center gap-2.5 rounded-[3px] border border-dashed border-rule-2 px-2 py-2 text-left text-[12.5px] text-linen-2 transition hover:border-linen-3 hover:text-linen"
          onClick={() => setState({ modal: "new", newSeed: null })}
        >
          <Plus size={14} stroke-width={1.75} />
          New agent
          <span class="kbd ml-auto">Ctrl⇧T</span>
        </button>
      </div>

      <div class="border-t border-rule px-3.5 py-3">
        <div class="mb-2.5" title="Brief, board notes and handoffs Weft injected into agents, instead of them re-reading the repo">
          <div class="label !text-[10px]">Context shared so far</div>
          <div class="num text-[20px] leading-tight text-linen">
            {fmtTokens(injected())}
            <span class="ml-1 text-[11px] text-linen-3">tokens</span>
          </div>
        </div>
        <Show when={state.agents.length > 1}>
          <button class="btn mb-2 h-7 w-full justify-start px-2 text-[12px]" onClick={() => setState("modal", "broadcast")}>
            <Megaphone size={13} stroke-width={1.75} /> Broadcast
            <span class="kbd ml-auto">Ctrl⇧B</span>
          </button>
        </Show>
        <button class="flex w-full items-center gap-2 text-left text-[12px] text-linen-3 hover:text-linen" onClick={pickProject} title={`${state.project?.root}\nClick to open another project`}>
          <FolderOpen size={13} stroke-width={1.75} />
          <span class="truncate">{state.project?.name}</span>
        </button>
      </div>
    </aside>
  );
}
