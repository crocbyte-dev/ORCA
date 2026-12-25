<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/public/yeacrew-on-dark.svg">
    <img src="app/public/yeacrew-on-light.svg" alt="Yeacrew" width="420">
  </picture>
</p>

**Build your own AI crew for the way you work.** And if you use both Windows and Linux, it's the same crew on both.

Say it "yeah, crew". (Called ORCA up to version 1.9.)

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

- **Crews** — describe what you want done and get a crew: who is in it, what each one does, how work passes between them. Change what you like, press Start, and it works alone until it needs you or reaches your daily limit. Claude makes the plan; nothing starts before you say so.
- **Your crews, ready to use again** — save any project as a crew, start from one of six, or share one as a single file. A crew file holds roles and instructions only: no chats, and it can never bring permissions. Yeacrew warns you if an email address or a folder of yours is in it.
- **Skills & rules** — rules every chat follows, and all your Claude Code skills, agents and plugins on one page. Switch a skill off, or use it only in some projects or for one role (this part works for chats started in Yeacrew). Add skills from a GitHub link, a folder or a file: you see what is inside first.
- **New agents are asked about** — when a plugin, a skill or Claude adds an agent, Yeacrew asks if it should join a crew. Nothing joins by itself.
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
- **Claude account** — see who is signed in; sign in / out (Claude Code's own `claude auth`; Yeacrew stores nothing).
- **Live model and agent lists** — taken from Claude Code itself, so new models appear without a Yeacrew update.
- **Other AI** — run a chat on a local model or another service (see below).
- **Same chats on Windows and Linux** — on a dual-boot computer, pick a drive both systems can open (Settings › Both systems) and every chat can be continued on either side. Your crews, skills, agents and rules come along too.
- **On your phone** — the same running chats, with an answer button for every permission question; project files; and, with a separate admin password, system files and a root terminal (see below).
- **Your look** — seven themes (two light), seven fonts, chat text size, and your own colour or theme for any project, role or chat.
- **Follow on phone** — see a chat in the Claude app and answer its permission requests there. Sending a message needs a code from your authenticator app, checked on your computer before Claude reads it.
- **Voice input** — press the microphone, talk, and the text appears in the message box, with "um" and repeated words taken out. Runs on your computer in 25 European languages; one 672 MB download, then no internet needed.
- **Agent characters** — each role gets a small character that shows whether it is working, needs you or is asleep. Pick another, use your own picture, or switch to letters or dots.

## Requirements

- [Claude Code](https://claude.com/claude-code) installed and signed in (`claude` on your `PATH`, or set its path in Settings › Sessions).
- Linux or Windows 10 / 11. Linux is used daily; Windows is newer and less tested. On macOS (no builds) live-session detection stays empty.
- To build: Node.js 20+, a Rust toolchain, and Tauri's [system dependencies](https://tauri.app/start/prerequisites/) (on Linux: WebKitGTK and friends).

## Download

Installers for **Linux** (`.deb`, `.AppImage`) and **Windows** (`.exe`) are attached to each [release](https://github.com/crocbyte-dev/yeacrew/releases). They are built automatically by GitHub Actions when a version tag is pushed.

- Linux is the tested platform.
- **Windows support is new.** It needs the Claude Code command-line program (the Claude desktop app alone is not enough). Reports welcome.

## Build and run

```sh
git clone https://github.com/crocbyte-dev/yeacrew.git
cd yeacrew/app
npm install
npm run tauri dev                      # development
npm run tauri build -- --no-bundle     # release binary: src-tauri/target/release/yeacrew
npm run tauri build                    # installer: .deb on Linux, setup .exe on Windows (target/release/bundle)
```

If Linux and Windows share this folder, run `npm ci` after switching systems: `node_modules` holds programs for one system only.

Tests: `npm run test:all` (JS logic tests + Rust tests).

## Other AI (local models and other services)

Settings › **Other AI** points Claude Code at any server that speaks the Anthropic Messages API, by setting
`ANTHROPIC_BASE_URL` and related variables on that session's process only. Presets: **Ollama**, **LM Studio**,
**OpenRouter**, **LiteLLM proxy**, and a custom address. "Find local servers" checks the usual local ports;
"Test connection" lists the server's models.

- Claude Code is still the tool that reads files and runs commands; only the model behind it changes. The model **must support tool use**, and quality depends on it — small local models are far weaker than Claude.
- OpenAI, Gemini and others work through a proxy such as LiteLLM.
- Your Claude account credentials are never sent to these servers.
- A provider's key is kept in `providers.json` in Yeacrew's config folder (readable by you only), or read from an environment variable you name. The interface never receives the key back.
- When providers exist, the New chat sheet and the Home box show a provider picker.

## On your phone

Settings › **Phone & admin**. The computer must be awake with Yeacrew open; the phone shows the same chats as the Yeacrew window.

1. Install [Tailscale](https://tailscale.com/download) on the computer and the phone and sign in to the same account on both. It is a private, encrypted network between your own devices.
2. In Yeacrew switch **Use Yeacrew on my phone** on and press **Connect**. If Tailscale wants something switched on first (HTTPS certificates, or `sudo tailscale set --operator=$USER` on Linux), Yeacrew shows its message.
3. Press **Add a phone** and scan the code. It works once, for ten minutes. Then use "Add to Home screen". (If an iPhone's home-screen app asks for a code again, make a new one: it keeps its own sign-in.)

Yeacrew listens on `127.0.0.1:4747` only, never on your Wi-Fi or the internet. There are no notifications while the page is closed.

**Admin password** (optional). Without it, a paired phone reaches your chats and the files inside your projects. With it, you open a ten-minute visit from the phone: all files, a terminal, and on Linux a root terminal.

- On Linux you type your sudo password once at the computer. It is stored only encrypted with a key made from the admin password (Argon2id + XChaCha20-Poly1305). No sudo rule is changed.
- A visit belongs to one phone, and ends after ten minutes, when you press End, or a minute after the phone is gone. The Yeacrew window shows a banner meanwhile.
- After three wrong passwords there is a growing wait; after ten it locks until you allow it at the computer.
- Files are copied before they are replaced: yours to `backups` in Yeacrew's config folder, system files to `/var/backups/yeacrew`. What was done is written to `admin.log`.
- Windows cannot approve its administrator prompt from afar: a visit there has the same rights as Yeacrew itself.

## Your data

- The project list: `~/.config/agentic-sandbox/projects.json`; providers in `providers.json`, paired phones and the locked admin password in `remote.json` beside it.
- Each project keeps its roles, instructions, links, handoffs, team channels and notes in its own `.sandbox` folder — back it up with the project (and keep it out of public repos if the notes are private).
- Chats are Claude Code's own session files under `~/.claude/projects/` (or where `CLAUDE_CONFIG_DIR` points). Deleting a session in Yeacrew moves it to the system Trash.
- Your crews are files in `~/.config/agentic-sandbox/crews`. Skills, agents and rules stay where Claude Code keeps them (`~/.claude`); a skill you limit or switch off is only marked so in Claude Code's settings.
- With Settings › Both systems on, a copy of every chat, and of your crews, skills, agents and rules, is also kept in the `Yeacrew-chats` folder on the drive you picked. Anyone who can read that drive can read them. Yeacrew never deletes from it: chats you delete move to its `deleted` folder.
- No telemetry. Yeacrew talks to nothing except what Claude Code itself talks to, and a provider server you configure.

## Safety notes

- Chat mode asks once before working in a folder that isn't a project or your home folder.
- A paired phone can start chats and answer permission questions, so it can run commands as you. Remove a lost phone at once in Settings › Phone & admin, and in your Tailscale account.
- Claude's chats run as your own user, the same user Yeacrew runs as. The admin password keeps them from getting root by accident, but it is not a wall against hostile code running under your account.
- Skills and crew files are instructions that Claude follows, and a skill can bring programs. Yeacrew shows you what is inside, but cannot tell whether it is safe: add only what comes from someone you trust.
- Permission modes (Ask, Accept edits, Auto, Plan, Bypass) are Claude Code's. **Bypass** runs everything without asking — use it only where you accept that.

## Contributing

Issues and pull requests are welcome. Run `npm run test:all` before sending one. See `TESTING.md` for the manual checklist.

## How it was made

Yeacrew was built with [Claude](https://claude.ai) (Anthropic's AI, through Claude Code), with direction, design decisions, testing and review by Crocbyte. Read the code and the permission modes before you trust it with anything important, and please report bugs.

## About & licenses

Yeacrew is made by **Crocbyte** and released under the [MIT License](LICENSE) — © 2026 Crocbyte.
The same About text, with the licence list, is in the app under Settings › About.

Yeacrew is built on open-source software; every component and its license is listed in
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) (MIT, Apache-2.0, ISC, BSD, Unicode, Zlib, MPL-2.0, and the SIL Open Font License for the bundled fonts).

Yeacrew is an independent project and is **not affiliated with or endorsed by Anthropic**. "Claude" and "Claude Code" are Anthropic's trademarks, used here only to describe what Yeacrew works with. You need your own Claude Code installation and account.
