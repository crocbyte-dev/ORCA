# ORCA — ORChestrated Agents

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/public/crocbyte-light.png">
    <img src="app/public/crocbyte-dark.png" alt="Crocbyte" width="180">
  </picture>
</p>

*A free, open-source app by **Crocbyte**.*

A desktop app for working with several Local AI Agents or [Claude Code](https://claude.com/claude-code) sessions at once.
Each project gets **roles** (one session per job — designer, reviewer, tester…), **teams**, **handoffs**
between roles, **token budgets** and **auto-talk**, on a board you can see at a glance. Everything runs
on your computer and uses your own Claude Code login.

Built with Tauri 2, Svelte 5 and Rust.

## What it does

- **Projects, roles and teams** — a role is a long-lived session with its own instructions, model and budget. A team is 2–4 sessions on one role with a lead.
- **Board** — roles as nodes, links as handoffs; drag to connect.
- **Handoffs & auto-talk** — a role writes a handoff note when it finishes; the next role picks it up. Auto-talk lets linked roles message each other within limits you set.
- **Budgets** — per-role daily token limits, with warnings sent to the session at 50 / 80 / 95 %.
- **Its own chat view** — formatted replies, tool cards with diffs, permission buttons, attachments, `/` commands and `@` files, edit-and-resend a prompt, Markdown / PDF viewer. Every session can switch to the plain Claude Code terminal.
- **Tabs and split view** — open chats from any project side by side (1, 2 or 4 panes).
- **Right-click menus** — on chats, tabs, projects, roles, text and the terminal: open in split, rename, copy, theme, delete.
- **New chat without a project** — pick any folder, model, effort and permission mode; or type into the box on the Home screen.
- **Sidebar** — every chat grouped by folder or date, filter, drag a chat to split or onto a role.
- **Usage bars** — 5-hour and weekly usage with reset time and pace.
- **Claude account** — see who is signed in; sign in / out (Claude Code's own `claude auth`; ORCA stores nothing).
- **Live model and agent lists** — taken from Claude Code itself, so new models appear without an ORCA update.
- **Other AI** — run a chat on a local model or another service (see below).
- **Themes** — six, including a light one, plus your own colour or theme for any project, role or chat.

## Requirements

- [Claude Code](https://claude.com/claude-code) installed and signed in (`claude` on your `PATH`, or set its path in Settings › Sessions).
- Linux is the tested platform; Windows builds exist but are untested (see Download). Live-session detection reads `/proc`, so on other systems the running-elsewhere warning and background agents list stay empty.
- To build: Node.js 20+, a Rust toolchain, and Tauri's [system dependencies](https://tauri.app/start/prerequisites/) (on Linux: WebKitGTK and friends).

## Download

Installers for **Linux** (`.deb`, `.AppImage`) and **Windows** (`.exe`) are attached to each [release](https://github.com/crocbyte-dev/ORCA/releases). They are built automatically by GitHub Actions when a version tag is pushed.

- Linux is the tested platform.
- **Windows support is new and untested.** The app, chat view, projects and providers are meant to work, but live-session detection (the "running elsewhere" warning, the background agents list) is Linux-only for now and shows nothing on Windows. Reports welcome.

## Build and run

```sh
git clone https://github.com/crocbyte-dev/ORCA.git
cd ORCA/app
npm install
npm run tauri dev                      # development
npm run tauri build -- --no-bundle     # release binary: src-tauri/target/release/orca
```

Tests: `npm run test:all` (JS logic tests + Rust tests).

## Other AI (local models and other services)

Settings › **Other AI** points Claude Code at any server that speaks the Anthropic Messages API, by setting
`ANTHROPIC_BASE_URL` and related variables on that session's process only. Presets: **Ollama**, **LM Studio**,
**OpenRouter**, **LiteLLM proxy**, and a custom address. "Find local servers" checks the usual local ports;
"Test connection" lists the server's models.

- Claude Code is still the tool that reads files and runs commands; only the model behind it changes. The model **must support tool use**, and quality depends on it — small local models are far weaker than Claude.
- OpenAI, Gemini and others work through a proxy such as LiteLLM.
- Your Claude account credentials are never sent to these servers.
- A provider's key is kept in `providers.json` in ORCA's config folder (readable by you only), or read from an environment variable you name. The interface never receives the key back.
- When providers exist, the New chat sheet and the Home box show a provider picker.

## Your data

- The project list: `~/.config/agentic-sandbox/projects.json`; providers in `providers.json` beside it.
- Each project keeps its roles, instructions, links, handoffs, team channels and notes in its own `.sandbox` folder — back it up with the project (and keep it out of public repos if the notes are private).
- Chats are Claude Code's own session files under `~/.claude/projects/`. Deleting a session in ORCA moves it to the system Trash.
- No telemetry. ORCA talks to nothing except what Claude Code itself talks to, and a provider server you configure.

## Safety notes

- Chat mode asks once before working in a folder that isn't a project or your home folder.
- Permission modes (Ask, Accept edits, Auto, Plan, Bypass) are Claude Code's. **Bypass** runs everything without asking — use it only where you accept that.

## Contributing

Issues and pull requests are welcome. Run `npm run test:all` before sending one. See `TESTING.md` for the manual checklist.

## How it was made

ORCA was built with [Claude](https://claude.ai) (Anthropic's AI, through Claude Code), with direction, design decisions, testing and review by Crocbyte. Read the code and the permission modes before you trust it with anything important, and please report bugs.

## About & licenses

ORCA is made by **Crocbyte** and released under the [MIT License](LICENSE) — © 2026 Crocbyte.
The same About text, with the licence list, is in the app under Settings › About.

ORCA is built on open-source software; every component and its license is listed in
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) (MIT, Apache-2.0, ISC, BSD, Unicode, Zlib, MPL-2.0, and the SIL Open Font License for the bundled fonts).

ORCA is an independent project and is **not affiliated with or endorsed by Anthropic**. "Claude" and "Claude Code" are Anthropic's trademarks, used here only to describe what ORCA works with. You need your own Claude Code installation and account.
