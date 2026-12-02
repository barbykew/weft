import { ArrowRight, History, Plus } from "lucide-solid";
import { For, Show } from "solid-js";
import { fmtTokens } from "../lib/ipc";
import { COLORS, restoreSession, savedSession, setState, startTeam, state, TEAMS } from "../lib/store";
import { WeaveBand } from "./WeaveBand";

const modelLabel = (m?: string) => (m && m !== "default" ? m : "default model");

/** What the main area shows before any agent is running in this project. */
export function EmptyLoom() {
  const saved = () => (state.project ? savedSession(state.project.root) : []);
  return (
    <div class="scroll h-full">
      <div class="mx-auto flex min-h-full max-w-[620px] flex-col justify-center px-10 py-10">
        <div class="overflow-hidden rounded-[4px] border border-rule">
          <WeaveBand picks={8} cell={6} />
        </div>
        <h2 class="mt-6 font-cond text-[24px] font-semibold leading-tight text-linen">The loom is set up for {state.project!.name}</h2>
        <p class="mt-2 max-w-[56ch] text-[13px] leading-relaxed text-linen-2">
          Each agent you add starts with a <span class="num text-linen">~{fmtTokens(state.project!.brief.tokens)}</span>-token brief of this repo and whatever the other agents have posted, so it gets to work without re-reading the codebase.
        </p>

        <Show when={saved().length > 0}>
          <section class="mt-6 rounded-[4px] border border-rule-2 bg-ink-2 p-3.5">
            <div class="flex items-center gap-2">
              <History size={14} stroke-width={1.75} class="text-linen-3" />
              <span class="text-[13px] font-medium text-linen">Pick up where you left off</span>
              <button class="btn btn-primary ml-auto h-7 px-3 text-[12px]" onClick={restoreSession}>
                Restore {saved().length} {saved().length === 1 ? "agent" : "agents"}
              </button>
            </div>
            <div class="mt-2.5 flex flex-wrap gap-x-4 gap-y-1.5">
              <For each={saved()}>
                {(a) => (
                  <span class="flex items-center gap-1.5 text-[12px]">
                    <span class="swatch" style={{ "--c": a.color ?? COLORS[0] }} />
                    <span class="text-linen-2">{a.name}</span>
                    <span class="text-linen-3">
                      {a.role} · {modelLabel(a.model)}
                    </span>
                  </span>
                )}
              </For>
            </div>
            <p class="mt-2 text-[11.5px] text-linen-3">Each one starts a new Claude Code session with the current brief and board.</p>
          </section>
        </Show>

        <div class="mt-6 flex items-center gap-3">
          <button class="btn h-9 px-4" classList={{ "btn-primary": saved().length === 0 }} onClick={() => setState({ modal: "new", newSeed: null })}>
            <Plus size={15} stroke-width={2} /> Start one agent
          </button>
          <span class="text-[12px] text-linen-3">
            or press <span class="kbd">Ctrl⇧T</span>
          </span>
        </div>

        <div class="label mb-1 mt-8">Or start a team</div>
        <div class="rows border-y border-rule">
          <For each={TEAMS}>
            {(t) => (
              <button class="group grid w-full grid-cols-[1fr_auto] items-center gap-4 px-1 py-3 text-left transition hover:bg-ink-2" onClick={() => startTeam(t.id)}>
                <div class="min-w-0">
                  <div class="text-[13px] font-medium text-linen">{t.name}</div>
                  <div class="mt-0.5 text-[12px] text-linen-3">{t.blurb}</div>
                  <div class="mt-2 flex flex-wrap gap-x-3.5 gap-y-1">
                    <For each={t.agents}>
                      {(a, i) => (
                        <span class="flex items-center gap-1.5 text-[11.5px]">
                          <span class="swatch" style={{ "--c": COLORS[i() % COLORS.length] }} />
                          <span class="text-linen-2">{a.role}</span>
                          <span class="text-linen-3">{modelLabel(a.model)}</span>
                        </span>
                      )}
                    </For>
                  </div>
                </div>
                <span class="flex items-center gap-1.5 text-[12px] text-linen-3 transition group-hover:text-linen">
                  Start {t.agents.length}
                  <ArrowRight size={13} />
                </span>
              </button>
            )}
          </For>
        </div>
      </div>
    </div>
  );
}
