import { Show } from "solid-js";
import { fmtTokens } from "../lib/ipc";
import { setState, state, statusOf } from "../lib/store";

/** The status strip along the bottom edge of the window. */
export function Selvedge() {
  const working = () => state.agents.filter((a) => statusOf(a.id) === "busy").length;
  const waiting = () => state.agents.filter((a) => statusOf(a.id) === "waiting").length;
  const b = () => state.view.board;
  return (
    <footer class="selvedge">
      <span class="flex items-center gap-1.5" title="Local hub the agents connect to over MCP">
        <span class="swatch" style={{ "--c": state.env ? "var(--color-lichen)" : "var(--color-madder)" }} />
        hub <b>127.0.0.1:{state.env?.hubPort ?? "—"}</b>
      </span>
      <span>
        <b>{working()}</b> working
        <Show when={waiting() > 0}>
          {" · "}
          <span class="text-weld">{waiting()} need approval</span>
        </Show>
      </span>
      <button class="hover:text-linen" onClick={() => setState({ drawer: true, drawerTab: "board" })}>
        <b>{b().notes.length}</b> notes · <b>{b().claims.length}</b> claimed
      </button>
      <button class="hover:text-linen" onClick={() => setState({ drawer: true, drawerTab: "handoffs" })}>
        <b>{b().handoffs.length}</b> handoffs
      </button>
      <button class="ml-auto hover:text-linen" onClick={() => setState({ drawer: true, drawerTab: "brief" })} title="Project brief injected into each new agent">
        brief <b>~{fmtTokens(state.project?.brief.tokens ?? 0)}</b> tok
      </button>
      <span>
        <b>Ctrl⇧P</b> commands
      </span>
    </footer>
  );
}
