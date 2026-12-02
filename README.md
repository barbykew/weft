# Weft

**Many agents, one thread of context.**

Weft is a fast Windows desktop app that runs several [Claude Code](https://docs.claude.com/en/docs/claude-code) agents side by side, each in its own GPU-rendered terminal. They share one thread of context, so new agents don't burn tokens re-learning the repo.

> On a loom, the *weft* is the thread that runs across all the others and ties them into one cloth.

## How it saves tokens

| Layer | What it is | When an agent gets it |
|---|---|---|
| **Project brief** | A ~1.5k-token repo map (stack, commands, layout, entry points, README excerpt), built from the file tree for free. It is cached in `.weft/brief.md` and rebuilt only when files are added or removed. | Injected once, at session start (SessionStart hook) |
| **Team board** | Short findings the agents post (`post_note`), plus which files each agent is editing | The latest notes at start; afterwards, only the new ones on each prompt (UserPromptSubmit hook) |
| **Hub MCP tools** | `search_notes`, `post_note`, `file_summary` (an outline of a file with line numbers), `claim_files`, `release_files`, `who_is_editing`, `list_agents`, `get_handoff`, `get_brief` | On demand only |
| **Handoffs** | A short summary written from an agent's transcript when it exits. It can optionally be condensed with one tool-less Haiku call. | "Continue in new agent" starts a fresh agent from it, instead of resuming a giant transcript |

It also coordinates the agents. Each edit auto-claims the file. If another live agent already holds that file, Claude asks you before editing it.

Weft never touches your global Claude config. Each pane is launched with its own `--settings` (hooks), `--mcp-config` (the local Hub) and `--append-system-prompt`. All of these live in `<project>/.weft/`, and Weft adds that folder to `.git/info/exclude`.

## Stack

- **Tauri 2 (Rust)**: native WebView2, small installer, low RAM.
  - `portable-pty` (ConPTY) streams raw bytes to the UI over a Tauri Channel, coalesced every 4 ms.
  - `axum` serves the Hub on `127.0.0.1:<random>` with a per-launch bearer token.
  - Mica window background on Windows 11.
- **SolidJS + Vite + Tailwind v4**: fine-grained reactivity with no virtual DOM.
- **xterm.js 6** with the WebGL renderer.
- **weft-hook**: a tiny std-only Rust binary (a Tauri sidecar) that Claude Code hooks call. It starts in milliseconds.

## Develop

Prerequisites:
- Rust (MSVC toolchain)
- Node 20+
- Claude Code CLI (`claude`) on PATH

```powershell
npm install
npm run tauri dev
```

Build installers (NSIS and MSI):

```powershell
npm run tauri build
```

## Shortcuts

| Keys | Action |
|---|---|
| Ctrl+Shift+P | Command palette |
| Ctrl+Shift+T | New agent |
| Ctrl+Shift+B | Broadcast a prompt to agents |
| Ctrl+Shift+D | Toggle The Weft panel |
| Ctrl+Shift+M | Maximize / restore the focused pane |
| Ctrl+Shift+W | Close the focused agent |
| Alt+1…9 | Focus agent N |
| Shift+Enter | Newline in Claude's prompt |

## Layout

```
src/                  SolidJS UI (Titlebar, Sidebar, PaneGrid, TerminalPane, WeftDrawer, Modals)
src-tauri/src/
  pty.rs              ConPTY sessions + batched streaming
  hub.rs              Hub: MCP server, hook endpoints, board (notes/claims/handoffs)
  brief.rs            repo scan → project brief, file outlines
  handoff.rs          transcript → handoff summary
  launch.rs           per-pane settings.json / mcp.json / argv
crates/weft-hook/     the hook bridge binary
```
