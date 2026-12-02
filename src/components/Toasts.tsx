import { For } from "solid-js";
import { setState, state } from "../lib/store";

const KIND_COLOR = { info: "var(--color-lichen)", warn: "var(--color-weld)", error: "var(--color-madder)" } as const;

export function Toasts() {
  return (
    <div class="pointer-events-none fixed bottom-3 right-3 z-[60] flex w-[310px] flex-col gap-1.5">
      <For each={state.toasts}>
        {(t) => (
          <div
            class="toast pointer-events-auto flex items-start gap-2.5 rounded-[4px] border border-rule-2 bg-ink-2 px-3 py-2.5 shadow-[0_12px_30px_-12px_rgb(0_0_0/0.8)]"
            role="status"
            onClick={() => setState("toasts", (ts) => ts.filter((x) => x.id !== t.id))}
          >
            <span class="swatch mt-[5px]" style={{ "--c": t.kind && t.kind !== "info" ? KIND_COLOR[t.kind] : (t.color ?? KIND_COLOR.info) }} />
            <div class="min-w-0">
              <div class="text-[12.5px] font-medium text-linen">{t.title}</div>
              {t.body && <div class="selectable mt-0.5 break-words text-[11.5px] leading-snug text-linen-3">{t.body}</div>}
            </div>
          </div>
        )}
      </For>
    </div>
  );
}
