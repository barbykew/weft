# Weft

Weft is a Windows desktop app for running several Claude Code sessions side by side in one window. The sessions share what they know about the project, so a new one doesn't spend its first few thousand tokens reading the repo again.

![Two agents working in Weft](docs/screenshots/agents.png)

## What it does

- Runs each agent as a normal `claude` CLI session in its own terminal pane. Panes can be resized, maximized, restarted and closed.
- Gives every new session a short project brief: file layout, stack, scripts and a README excerpt. It is built from the file tree, cached in `.weft/brief.md`, and rebuilt when files are added or removed. You can edit it by hand.
- Keeps a shared board. Agents post findings with a `post_note` tool, and the other agents get new notes along with their next prompt. You can post notes too.
- Tracks which files each agent is editing. If a second agent tries to edit a file another one holds, Claude Code asks you before it goes ahead.
- Writes a handoff when an agent exits: what it was asked, which files it changed and where it stopped. You can start a new agent from a handoff instead of resuming the old transcript.
- Shows what each agent is doing right now (reading a file, running a command, waiting for approval) and sends a Windows notification when one needs you.
- Lets you pick the model and approval mode per agent, and start a preset team, for example an Opus lead with two Sonnet agents and a Haiku tester.

## Screenshots

| | |
|---|---|
| ![Start screen](docs/screenshots/welcome.png) | ![Team presets and session restore](docs/screenshots/teams.png) |
| ![New agent dialog](docs/screenshots/new-agent.png) | ![Handoffs panel](docs/screenshots/handoffs.png) |

The screenshots use a sample project and scripted terminal sessions. To see the same screens, run `npm run vite` and open `http://localhost:1420/?demo=agents`. The other scenes are `welcome`, `teams`, `new-agent` and `handoffs`.

## Requirements

- Windows 10 or 11
- [Claude Code](https://docs.claude.com/en/docs/claude-code) installed and signed in, with `claude` on your PATH

To build from source you also need Rust (MSVC toolchain) and Node 20 or newer.

## Build and run

```powershell
git clone https://github.com/barbykew/weft
cd weft
npm install
npm run tauri dev
```

To build an installer:

```powershell
npm run tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis/`.

## How it works

Weft starts each pane like this:

```
claude --settings .weft/panes/<id>/settings.json \
       --mcp-config .weft/panes/<id>/mcp.json \
       --append-system-prompt "<agent name, role and how to use the board>" \
       --session-id <uuid>
```

- `settings.json` registers Claude Code hooks that call `weft-hook.exe`, a small Rust program that forwards each hook event to Weft over localhost.
  - `SessionStart` returns the brief, recent board notes and any handoff as extra context.
  - `UserPromptSubmit` adds notes posted since the agent's last prompt.
  - `PreToolUse` and `PostToolUse` update the agent's activity and record file claims.
  - `Notification`, `Stop` and `SessionEnd` drive the status shown in the sidebar and write handoffs.
- `mcp.json` points at an MCP server Weft runs on `127.0.0.1`, on a random port with a token that changes every launch. Its tools are `get_brief`, `search_notes`, `post_note`, `file_summary`, `claim_files`, `release_files`, `who_is_editing`, `list_agents` and `get_handoff`.
- Your global Claude Code settings are not touched. Per-project state lives in `.weft/` inside the project, and Weft adds that folder to `.git/info/exclude` so it stays out of git.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+Shift+P | Command palette |
| Ctrl+Shift+T | New agent |
| Ctrl+Shift+B | Send one prompt to several agents |
| Ctrl+Shift+D | Show or hide the side panel |
| Ctrl+Shift+M | Maximize or restore the focused pane |
| Ctrl+Shift+W | Close the focused agent |
| Alt+1 to Alt+9 | Focus agent 1 to 9 |
| Shift+Enter | New line in Claude's prompt |

## Project layout

```
src/                     Interface (SolidJS, Tailwind, xterm.js)
src-tauri/src/
  pty.rs                 Terminal sessions (ConPTY) and output streaming
  hub.rs                 MCP server, hook endpoints, board, claims, handoffs
  brief.rs               Builds the project brief and file outlines
  handoff.rs             Turns a transcript into a handoff
  launch.rs              Per-pane settings, MCP config and arguments
crates/weft-hook/        The hook program Claude Code calls
src/demo/mock.ts         Sample data for the ?demo= screens (never loaded by the app)
```

## Notes

- Only Windows is supported so far.
- Token counts in the app are estimates, at about four characters per token.
- "Add summary" on the brief and "Condense" on a handoff each make one small Haiku request through your Claude Code account. Nothing else in Weft calls a model on its own.

## License

Weft is released under the [Apache License 2.0](LICENSE). You can use, change and share it, including in commercial work, as long as you credit the original:

- keep the [NOTICE](NOTICE) file, which credits barbykew, with any copy or derived work you distribute
- keep the license and copyright notices
- say which files you changed

Copyright 2026 barbykew.
