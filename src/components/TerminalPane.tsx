import { Channel } from "@tauri-apps/api/core";
import { FitAddon } from "@xterm/addon-fit";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebglAddon } from "@xterm/addon-webgl";
import { Terminal } from "@xterm/xterm";
import { createEffect, createSignal, on, onCleanup, onMount, Show } from "solid-js";
import { api, fmtTokens } from "../lib/ipc";
import { Spool } from "./StatusRing";
import { type Agent, restartAgent, setState, state, terminals } from "../lib/store";

// Indigo well, linen text, ANSI colours drawn from natural dyes.
const TERM_THEME = {
  background: "#0a0d15",
  foreground: "#e3dac6",
  cursor: "#dfb64b",
  cursorAccent: "#0a0d15",
  selectionBackground: "#dfb64b40",
  black: "#1a2030",
  red: "#e0694c",
  green: "#9cc08a",
  yellow: "#e5c062",
  blue: "#7fabd4",
  magenta: "#c97aa2",
  cyan: "#7fbcb6",
  white: "#d8cfbb",
  brightBlack: "#5d6478",
  brightRed: "#f0886c",
  brightGreen: "#b5d6a4",
  brightYellow: "#f0d283",
  brightBlue: "#a2c4e6",
  brightMagenta: "#df9cbd",
  brightCyan: "#a0d6d0",
  brightWhite: "#f5efe2",
};

const fontsReady = (async () => {
  try {
    await Promise.all([document.fonts.load('13px "JetBrains Mono"'), document.fonts.load('500 13px "JetBrains Mono"')]);
  } catch {
    /* fall back to system mono */
  }
})();

export function TerminalPane(props: { agent: Agent }) {
  let host!: HTMLDivElement;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;
  let lastSize = "";
  let fitTimer: number | undefined;
  const [error, setError] = createSignal<string | null>(null);
  const [booted, setBooted] = createSignal(false);
  const id = props.agent.id;

  const sendResize = () => {
    if (!term) return;
    const key = `${term.cols}x${term.rows}`;
    if (key === lastSize) return;
    lastSize = key;
    api.resize(id, term.cols, term.rows).catch(() => {});
  };

  const safeFit = () => {
    if (!term || !fit || host.clientWidth < 40 || host.clientHeight < 40) return;
    try {
      fit.fit();
      sendResize();
    } catch {
      /* not attached yet */
    }
  };

  const start = async () => {
    if (!term) return;
    setError(null);
    setBooted(false);
    term.reset();
    safeFit();
    lastSize = `${term.cols}x${term.rows}`;
    let seen = 0;
    const bootTimer = window.setTimeout(() => setBooted(true), 15000);
    const ch = new Channel<ArrayBuffer>();
    ch.onmessage = (msg) => {
      const bytes = msg instanceof ArrayBuffer ? new Uint8Array(msg) : Uint8Array.from(msg as unknown as number[]);
      term?.write(bytes);
      // Claude Code first emits a few control sequences; wait for real screen content.
      if (!booted() && (seen += bytes.length) > 400) {
        clearTimeout(bootTimer);
        setBooted(true);
      }
    };
    try {
      await api.spawn(
        {
          id,
          name: props.agent.name,
          color: props.agent.color,
          role: props.agent.role,
          cols: term.cols,
          rows: term.rows,
          seedHandoff: props.agent.seedHandoff,
          model: props.agent.model === "default" ? null : props.agent.model,
          permissionMode: props.agent.permissionMode === "default" ? null : props.agent.permissionMode,
        },
        ch,
      );
    } catch (e) {
      setError(String(e));
    }
  };

  onMount(async () => {
    await fontsReady;
    term = new Terminal({
      fontFamily: '"JetBrains Mono", "Cascadia Mono", Consolas, monospace',
      fontSize: 13,
      fontWeight: "400",
      fontWeightBold: "500",
      // The DOM renderer (demo captures) leaves gaps in box-drawing characters above 1.0.
      lineHeight: (window as { __WEFT_NO_WEBGL__?: boolean }).__WEFT_NO_WEBGL__ ? 1 : 1.15,
      letterSpacing: 0,
      cursorBlink: true,
      cursorStyle: "bar",
      cursorWidth: 2,
      allowProposedApi: true,
      scrollback: 10000,
      theme: TERM_THEME,
      drawBoldTextInBrightColors: false,
      minimumContrastRatio: 1,
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    const uni = new Unicode11Addon();
    term.loadAddon(uni);
    term.unicode.activeVersion = "11";
    term.open(host);
    if (!(window as { __WEFT_NO_WEBGL__?: boolean }).__WEFT_NO_WEBGL__) try {
      const gl = new WebglAddon();
      gl.onContextLoss(() => gl.dispose());
      term.loadAddon(gl);
    } catch {
      /* DOM renderer fallback */
    }

    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown") return true;
      const mod = e.ctrlKey || e.metaKey;
      // App-level shortcuts are handled by the window listener.
      if (mod && e.shiftKey && ["KeyP", "KeyT", "KeyD", "KeyB", "KeyW", "KeyM"].includes(e.code)) return false;
      if (e.altKey && /^Digit[1-9]$/.test(e.code)) return false;
      if (mod && e.code === "KeyC" && term!.hasSelection()) {
        navigator.clipboard.writeText(term!.getSelection()).catch(() => {});
        term!.clearSelection();
        return false;
      }
      if (mod && e.code === "KeyV") return false; // browser paste event -> xterm
      if (e.shiftKey && e.key === "Enter") {
        api.write(id, "\x1b\r").catch(() => {}); // newline in Claude Code's prompt
        return false;
      }
      return true;
    });
    term.onData((d) => api.write(id, d).catch(() => {}));
    host.addEventListener("focusin", () => setState("focused", id));

    const ro = new ResizeObserver(() => {
      clearTimeout(fitTimer);
      fitTimer = window.setTimeout(safeFit, 30);
    });
    ro.observe(host);
    onCleanup(() => ro.disconnect());

    terminals.set(id, {
      focus: () => term?.focus(),
      send: (text: string) => {
        api.write(id, text).then(() => setTimeout(() => api.write(id, "\r").catch(() => {}), 60)).catch(() => {});
      },
    });

    await start();
    if (state.focused === id) term.focus();
  });

  // Restart when the agent's epoch bumps.
  createEffect(on(() => props.agent.epoch, () => start(), { defer: true }));

  onCleanup(() => {
    clearTimeout(fitTimer);
    terminals.delete(id);
    term?.dispose();
  });

  const exitCode = () => state.exits[id];

  return (
    <div class="pane-body" onMouseDown={() => setState("focused", id)}>
      <div ref={host} class="h-full w-full" />
      <div class="pane-boot" classList={{ gone: booted() || !!error() || exitCode() !== undefined }} style={{ "--c": props.agent.color }} aria-hidden={booted()}>
        <div class="flex items-center gap-2.5">
          <Spool color={props.agent.color} status="busy" />
          <span class="text-[13px] font-medium text-linen">Starting {props.agent.name}</span>
        </div>
        <ul class="pane-boot-steps">
          <li>Launching Claude Code{props.agent.model !== "default" ? ` on ${props.agent.model}` : ""}</li>
          <li>
            Loading the project brief{state.project ? ` · ~${fmtTokens(state.project.brief.tokens)} tokens` : ""}
          </li>
          <li>
            {state.view.board.notes.length > 0
              ? `Catching up on ${Math.min(12, state.view.board.notes.length)} board note${state.view.board.notes.length === 1 ? "" : "s"}`
              : "Connecting to the team board"}
          </li>
          <Show when={props.agent.seedHandoff}>
            <li>Reading the handoff it continues</li>
          </Show>
        </ul>
      </div>
      <Show when={error() || exitCode() !== undefined}>
        <div class="absolute inset-0 flex items-end bg-ink-0/85 p-4">
          <div class="flex w-full max-w-[560px] flex-col items-start gap-2 border-l-2 pl-3" style={{ "border-color": error() ? "var(--color-madder)" : "var(--color-linen-3)" }}>
            <div class="text-[13px] font-medium text-linen">{error() ? "This agent could not start" : `${props.agent.name} has stopped`}</div>
            <div class="selectable num text-[11.5px] text-linen-3">{error() ?? `Process exited with code ${exitCode()}. A handoff was saved if it did any work.`}</div>
            <button class="btn mt-1 h-7 text-[12px]" onClick={() => restartAgent(id)}>
              Restart {props.agent.name}
            </button>
          </div>
        </div>
      </Show>
    </div>
  );
}
