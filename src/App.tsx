import { listen } from "@tauri-apps/api/event";
import { Plus } from "lucide-solid";
import { onCleanup, onMount, Show } from "solid-js";
import { Modals } from "./components/Modals";
import { PaneGrid } from "./components/PaneGrid";
import { Sidebar } from "./components/Sidebar";
import { Titlebar } from "./components/Titlebar";
import { Toasts } from "./components/Toasts";
import { WeftDrawer } from "./components/WeftDrawer";
import { Welcome } from "./components/Welcome";
import { WeaveBand } from "./components/WeaveBand";
import { Selvedge } from "./components/Selvedge";
import { api, type BoardView, fmtTokens } from "./lib/ipc";
import { applyBoard, closeAgent, focusAgent, setState, state } from "./lib/store";

export default function App() {
  onMount(async () => {
    const env = await api.env().catch(() => null);
    setState("env", env);
    // Fade out the boot screen once fonts are in, so text never reflows under the user.
    const boot = document.getElementById("boot");
    if (boot) {
      const fonts = Promise.all([
        document.fonts.load('13px "IBM Plex Sans"'),
        document.fonts.load('600 13px "IBM Plex Sans Condensed"'),
        document.fonts.load('13px "JetBrains Mono"'),
      ]).catch(() => {});
      Promise.race([fonts, new Promise((r) => setTimeout(r, 1500))]).then(() => {
        requestAnimationFrame(() => boot.classList.add("done"));
        setTimeout(() => boot.remove(), 500);
      });
    }

    const un1 = await listen<BoardView>("weft://board", (e) => applyBoard(e.payload));
    const un2 = await listen<{ pane: string; code: number }>("weft://exit", (e) => setState("exits", e.payload.pane, e.payload.code));
    onCleanup(() => {
      un1();
      un2();
    });

    const onKey = (e: KeyboardEvent) => {
      if (!state.project) return;
      const mod = e.ctrlKey || e.metaKey;
      const hit = (code: string) => mod && e.shiftKey && e.code === code;
      let handled = true;
      if (hit("KeyP")) setState("modal", state.modal === "palette" ? null : "palette");
      else if (hit("KeyT")) setState({ modal: "new", newSeed: null });
      else if (hit("KeyD")) setState("drawer", !state.drawer);
      else if (hit("KeyB") && state.agents.length > 0) setState("modal", "broadcast");
      else if (hit("KeyW") && state.focused) closeAgent(state.focused);
      else if (hit("KeyM") && state.focused) setState("maximized", state.maximized ? null : state.focused);
      else if (e.altKey && /^Digit[1-9]$/.test(e.code)) focusAgent(state.agents[Number(e.code.slice(5)) - 1]?.id ?? null);
      else handled = false;
      if (handled) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    window.addEventListener("keydown", onKey, true);
    onCleanup(() => window.removeEventListener("keydown", onKey, true));
  });

  return (
    <div class="flex h-full flex-col bg-ink-1">
      <Titlebar />
      <Show when={state.project} fallback={<Welcome />}>
        <div class="flex min-h-0 flex-1">
          <Sidebar />
          <main class="relative min-w-0 flex-1 bg-ink-1 p-[3px]">
            <Show
              when={state.agents.length > 0}
              fallback={
                <div class="flex h-full items-center px-12">
                  <div class="w-full max-w-[520px]">
                    <div class="overflow-hidden rounded-[4px] border border-rule">
                      <WeaveBand picks={10} cell={6} />
                    </div>
                    <h2 class="mt-6 font-cond text-[24px] font-semibold leading-tight text-linen">The loom is set up for {state.project!.name}</h2>
                    <p class="mt-2 max-w-[52ch] text-[13px] leading-relaxed text-linen-2">
                      Each agent you add starts with a <span class="num text-linen">~{fmtTokens(state.project!.brief.tokens)}</span>-token brief of this repo and whatever the other agents have posted, so it can get to work without re-reading the codebase.
                    </p>
                    <div class="mt-5 flex items-center gap-3">
                      <button class="btn btn-primary h-9 px-4" onClick={() => setState({ modal: "new", newSeed: null })}>
                        <Plus size={15} stroke-width={2} /> Start the first agent
                      </button>
                      <span class="text-[12px] text-linen-3">
                        or press <span class="kbd">Ctrl⇧T</span>
                      </span>
                    </div>
                  </div>
                </div>
              }
            >
              <PaneGrid />
            </Show>
          </main>
          <WeftDrawer />
        </div>
        <Selvedge />
      </Show>
      <Modals />
      <Toasts />
    </div>
  );
}
