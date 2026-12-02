import { open } from "@tauri-apps/plugin-dialog";
import { ArrowRight, FolderOpen } from "lucide-solid";
import { For, Show } from "solid-js";
import { openProject, recents, state } from "../lib/store";
import { WeaveBand } from "./WeaveBand";

export async function pickProject() {
  const dir = await open({ directory: true, multiple: false, title: "Open a project folder" });
  if (typeof dir === "string") await openProject(dir);
}

const LAYERS = [
  { term: "Brief", body: "A ~1.5k-token map of the repo, cached and injected once into every new agent." },
  { term: "Board", body: "Findings and file claims the agents share through the Weft MCP tools." },
  { term: "Handoff", body: "A short summary from a finished agent, so the next one starts warm." },
];

export function Welcome() {
  const list = recents();
  return (
    <div class="weave h-full overflow-auto">
      <div class="mx-auto flex min-h-full max-w-[760px] flex-col justify-center px-8 py-10">
        <div class="overflow-hidden rounded-[4px] border border-rule">
          <WeaveBand picks={18} cell={6} />
          <div class="flex items-center justify-between border-t border-rule bg-ink-0 px-3 py-1.5">
            <span class="label !text-[10px]">2/2 twill · warp: agents · weft: shared context</span>
            <span class="num text-[10.5px] text-linen-3">18 picks</span>
          </div>
        </div>

        <div class="mt-9 grid grid-cols-[1.1fr_1fr] gap-10">
          <div>
            <h1 class="font-cond text-[44px] font-semibold leading-[0.95] tracking-[-0.01em] text-linen">Weft</h1>
            <p class="mt-3 max-w-[30ch] text-[15px] leading-snug text-linen-2">
              Run several Claude Code agents side by side. They share one thread of context instead of each re-reading your repo.
            </p>
            <button class="btn btn-primary mt-6 h-10 px-4 text-[13.5px]" onClick={pickProject}>
              <FolderOpen size={16} stroke-width={1.75} /> Open a project folder
            </button>
            <p class="mt-4 flex items-center gap-2 text-[12px]">
              <Show
                when={state.env?.claude}
                fallback={<span class="text-weld">Claude Code CLI not found on PATH. Install it to start agents.</span>}
              >
                <span class="swatch" style={{ "--c": "var(--color-lichen)" }} />
                <span class="path truncate text-linen-3" title={state.env!.claude!}>
                  claude · {state.env!.claude!.split(/[\\/]/).slice(-2).join("\\")}
                </span>
              </Show>
            </p>
          </div>

          <div>
            <Show
              when={list.length > 0}
              fallback={
                <dl class="rows">
                  <For each={LAYERS}>
                    {(l) => (
                      <div class="grid grid-cols-[72px_1fr] gap-3 py-2.5">
                        <dt class="label pt-[2px]">{l.term}</dt>
                        <dd class="m-0 text-[12.5px] leading-relaxed text-linen-2">{l.body}</dd>
                      </div>
                    )}
                  </For>
                </dl>
              }
            >
              <div class="label mb-2">Recent projects</div>
              <div class="rows border-y border-rule">
                <For each={list}>
                  {(p) => (
                    <button class="group flex w-full items-center gap-3 px-1 py-2.5 text-left transition hover:bg-ink-2" onClick={() => openProject(p)}>
                      <div class="min-w-0 flex-1">
                        <div class="truncate font-medium text-linen">{p.split(/[\\/]/).pop()}</div>
                        <div class="path truncate text-[11px] text-linen-3">{p}</div>
                      </div>
                      <ArrowRight size={14} class="text-linen-3 opacity-0 transition group-hover:opacity-100" />
                    </button>
                  )}
                </For>
              </div>
            </Show>
          </div>
        </div>
      </div>
    </div>
  );
}
