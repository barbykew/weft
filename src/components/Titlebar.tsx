import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, PanelRight, Search, Square, X } from "lucide-solid";
import { Show } from "solid-js";
import { setState, state } from "../lib/store";
import { Logo } from "./Logo";

export function Titlebar() {
  const win = getCurrentWindow();
  return (
    <header data-tauri-drag-region class="relative z-20 flex h-9 flex-none items-center border-b border-rule bg-ink-1 pl-3">
      <div data-tauri-drag-region class="flex min-w-0 items-center gap-2.5">
        <Logo size={15} />
        <span data-tauri-drag-region class="font-cond text-[13px] font-semibold tracking-[0.02em] text-linen">Weft</span>
        <Show when={state.project}>
          <span data-tauri-drag-region class="h-3.5 w-px bg-rule-2" />
          <span data-tauri-drag-region class="path max-w-[320px] truncate text-[11.5px] text-linen-3" title={state.project!.root}>
            {state.project!.root}
          </span>
        </Show>
      </div>

      <div data-tauri-drag-region class="flex flex-1 justify-center px-4">
        <Show when={state.project}>
          <button
            class="flex h-[24px] w-[300px] items-center gap-2 rounded-[3px] border border-rule bg-ink-0 px-2 text-[12px] text-linen-3 transition hover:border-rule-2 hover:text-linen-2"
            onClick={() => setState("modal", "palette")}
          >
            <Search size={12} stroke-width={1.75} />
            <span>Commands and agents</span>
            <span class="kbd ml-auto">Ctrl⇧P</span>
          </button>
        </Show>
      </div>

      <Show when={state.project}>
        <button
          class="icon-btn mr-1"
          classList={{ "!text-linen": state.drawer }}
          title="Show or hide The Weft (Ctrl+Shift+D)"
          onClick={() => setState("drawer", !state.drawer)}
        >
          <PanelRight size={15} stroke-width={1.75} />
        </button>
      </Show>
      <div class="flex h-full">
        <button class="winctl" title="Minimize" onClick={() => win.minimize()}>
          <Minus size={14} stroke-width={1.5} />
        </button>
        <button class="winctl" title="Maximize" onClick={() => win.toggleMaximize()}>
          <Square size={11} stroke-width={1.5} />
        </button>
        <button class="winctl close" title="Close" onClick={() => win.close()}>
          <X size={15} stroke-width={1.5} />
        </button>
      </div>
    </header>
  );
}
