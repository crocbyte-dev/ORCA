# Yeacrew — Testing

## 1. Automated tests

Run everything (from `app/`):

```
npm run test:all
```

or separately:

| Command (in `app/`) | What it covers | Count |
|---|---|---|
| `npm test` | UI logic (`src/lib/logic.js`) incl. Yeacrew: board status, flow order, tile pages, link geometry, question detection, auto-talk gate + ask rule, accents; node status, link lookup, project hints, launch args, role paste, canvas links/graph, chat sub-cards, overview, handoff messages/badges, tokens/budgets, node model + subagent launch args, presets, per-subagent usage, fuzzy switcher + shortcuts, auto links, templates, auto-deliver rules, budget-aware prompts/nudges, tab order, formatting | 74 |
| `cd src-tauri && cargo test` | Backend: storage (budgets, subagents/model, notes, archive, auto links, project + app settings), history + token counting, chat preview + full-text search, delete-to-Trash, live detection, handoffs, terminal decoding | 127 |
| `cd src-tauri && cargo test -- --ignored --nocapture` | Prints History + token rows, and times search/preview, on **your real** chats (read-only) | 3 |

Automated tests never touch your real data: each one uses its own temp folder, and the
storage tests point the registry at that folder instead of `~/.config/agentic-sandbox/`.

### What the backend tests check

- **Storage** (`src-tauri/src/tests/store_tests.rs`)
  - project add / re-add / trailing slash / missing folder / remove keeps data and re-add restores it
  - a broken node file or unmounted drive shows an error on that project only
  - node ids are unique (`dev`, `dev-2`, …), labels trimmed, order stays stable even for nodes made in the same millisecond
  - rename keeps id; delete removes the node, its role and its links; delete can't escape the nodes folder
  - linking: new node, append, re-link makes active, one chat = one node (moves across nodes/projects), unlink
  - graph save/load round-trip, empty/partial graph files
  - roles: empty by default, round-trip with unicode, whitespace-only isn't a role, unknown node rejected
  - no `.tmp` files left behind after writes
- **History scanner** (`src-tauri/src/tests/history_tests.rs`)
  - title priority: sidecar `custom-title.json` > `/rename` line > latest AI title > first real prompt > "(empty session)"
  - only real prompts counted (not slash commands, tool results, meta/sidechain/compact lines, interrupts)
  - cwd and first timestamp, broken lines skipped, only top-level `.jsonl` per project folder
  - incremental re-scan: appended lines, half-written last line, rewritten file, deleted file, never modifies transcripts
  - performance: ~20 MB transcript first scan < 3 s, re-scan < 50 ms
- **Token counting** (in `history_tests.rs`)
  - each reply counted once (Claude Code repeats it on several lines), bigger later numbers replace earlier ones
  - replies without an id, local-day split, only last 7 days reported, rewritten files reset
  - subagent transcripts (`<id>/subagents/*.jsonl`) reported separately and never add prompts
  - JSON *quoted inside a message* is never counted
  - cross-checked 2026-11-21 against an independent Python count of the real ~/.claude data: 0 mismatches
- **Budgets** (in `store_tests.rs`): set/clear, invalid values rejected, override day, survives link/rename, old node files still load
- **Subagents & model** (in `store_tests.rs` / `history_tests.rs`): round-trip, per node only (project's `.claude/agents` untouched),
  name/description/prompt/model/tools validation, broken agents.json = none; usage rows per subagent type with model from its meta file
- End-to-end check 2026-11-21 (headless, Haiku): `--agents` subagent "searcher" was delegated to, ran on claude-haiku-5-5,
  meta file recorded `agentType: "searcher"`
- **Chat preview & search** (`chats_tests.rs`): preview order (prompts, replies, tool calls; no thinking/tool output/noise),
  newest-N limit, backwards chunked read of a big file (<500 ms), subagent lines skipped; search is case-insensitive,
  ignores tool output/thinking, ranks by matches, max 3 snippets, unicode-safe highlight positions.
  Real data 2026-11-21: search over all 409 MB ≈ 0.1–0.2 s, preview of the 154 MB chat ≈ 2 ms.
- **Delete to Trash** (`chats_tests.rs`): moves transcript + its folder + file-history + session-env with .trashinfo
  (restorable), never while running, bad ids refused, name clashes in Trash get a new name, paths percent-encoded
- **Notes / archive / auto links / settings** (`store_tests.rs`): round-trips, validation, defaults off
- **Live detection** (`src-tauri/src/tests/live_tests.rs`)
  - running session listed with status; recycled pid / dead pid not live; `.key` files and junk ignored
- **Handoffs** (`src-tauri/src/tests/handoff_tests.rs`)
  - notes appended with a dated heading, kept separate, counted per link; empty notes rejected; author can't inject headings
  - delivering marks up to what was *read*, so a note arriving meanwhile stays unread; links independent
  - hand-edited/shrunk files, offsets inside a multi-byte character, notes Claude writes straight into the file
  - unknown links / links to missing nodes / path tricks rejected; deleting a node keeps its note files
  - UTC date stamps correct incl. leap days
- **Terminal decoding** (`src-tauri/src/pty.rs`)
  - multi-byte characters split across reads are held back, never mangled; invalid bytes don't stall output

## 2. Manual checklist (UI)

### Yeacrew 2.7.1
- [ ] Edit a sent message: one chat stays in the list, with "1 earlier version" under it; opening an old one shows "Open the newest"
- [ ] Opening a chat does not change its time in the lists

### Yeacrew 2.7 (crews, skills & rules)
- [ ] Home › Crew: describe a job, Plan my crew, Change something, Start; it works alone, hands over, stops at the end
- [ ] Pause and Go on in the top bar; the daily limit stops the crew
- [ ] Crews: save a project as a crew, use it in another folder, share it, open the file again (also on the other system)
- [ ] Skills & rules: add a rule, switch a skill off, limit one to a role (only that role's new chats have it), add from a GitHub link, delete
- [ ] Windows and Linux: a rule, a skill and a crew made on one side are there on the other after opening Yeacrew
- [ ] A new agent file brings the question "Add it to a crew?"; as a role and as a helper

### Yeacrew 2.5 (was 1.14: follow on phone, phone lock)
- [ ] Phone button in a chat's bar: set up the lock (scan, type a code), the chat reopens in Terminal and shows in the Claude app as Locked
- [ ] From the phone: a message without a code is refused; with a code it works; `lock` locks; a used code is refused
- [ ] Locked: Allow / Deny still work, a finished job and "tell me every 10 minutes" still report
- [ ] Lock / Unlock / Stop following in Yeacrew; Terminal > Chat stops following; closing Yeacrew locks everything
- [ ] A handoff to a locked chat waits and goes out after unlocking
- [ ] Windows: all of it (never tried yet; notes from live progress may wait until unlocked there)

### Yeacrew 1.13.1 (stay awake for the phone)
- [ ] Settings › Phone & admin › Stay awake for my phone: plugged in and idle, the computer does not go to sleep; on battery it does as usual; closing Yeacrew ends it
- [ ] Windows: same (never tried yet)

### Yeacrew 1.13 (voice, separate chat buttons)
- [ ] Microphone beside the message box: talk, Done, the text appears at the cursor and is not sent by itself; Esc throws it away
- [ ] Say "um", "hmm" and repeat a word: they are gone (Settings › General › Voice turns this off)
- [ ] Muted microphone: a message says so
- [ ] Model, effort, permissions and context each have their own button; in a narrow pane effort and permissions are icons
- [ ] Windows: builds with the speech library, microphone works (never tried yet)

### Yeacrew 1.12 (Soft redesign)
- [ ] First start after the update: Soft theme, all projects, chats and tabs still there
- [ ] Settings › General: each theme, font, chat text size and "Show agents as" applies at once and survives a restart
- [ ] Animations off: nothing moves; on: switches slide, the character of a working chat looks around
- [ ] Details panel › Role: another character and an own picture show everywhere the role does
- [ ] Home: Cards / Map; what needs you comes first under Continue
- [ ] Talk: Timeline / Lanes

### Yeacrew 1.9 (right-click menus, own themes)
- [ ] Right-click a chat (sidebar, tab, Home recent, All sessions), a project, a role (sidebar + board), chat text, a text box, the terminal: a fitting menu opens; Escape or a click elsewhere closes it
- [ ] Theme: a colour, a custom colour and a full theme apply at once and are still there after a restart; "Same as the app" clears it
- [ ] A chat without its own theme takes its role's, then its project's; split panes can each have a different one
- [ ] Open in split: left, right, top, bottom
- [ ] Rename and Delete (asks first, goes to the Trash; an open chat must be closed first)
- [ ] Copy button: inside a one-line code block, and rides down a long one without leaving it

### Yeacrew 1.0 (2026-12-18) — the redesign
- [ ] `yeacrew` / Yeacrew in the app menu opens on Projects (cards in project colours, live status, tokens today)
- [ ] Sidebar: Library (All / Unlinked / Archived), Projects → roles with status dots and ✉ badges; drag a Library session onto a role links it
- [ ] Toolbar: Focus | Board; on Board: Free / 1 / 2 / 3 / 2×2; Jump to anything (Ctrl+Shift+K); inspector toggle
- [ ] Focus: role header + status, the role's sessions as tabs (✕ stops one), ＋ new session, handoff banner (Read / Deliver), usage footer
- [ ] Board: bars ↔ windows (⤢ / –), drag title to move, corner to resize, ››› drag onto another role to link, click a link for its handoffs, Center / Tidy, pan by dragging empty space or wheel
- [ ] Border colours: green working · orange waiting for you (or asking a question) · red over budget / crashed · grey not running
- [ ] A session open in a Board window keeps running and keeps its history when you switch to Focus or Tiles (no restart)
- [ ] Tiles: roles in flow order, "››› next" chips, Next › pages through; Resume / Start a session buttons in empty tiles
- [ ] Inspector: Role (instructions Save / Send to session, model, subagents Edit…, handoffs ⚡ / Deliver / Ask, daily budget) · Tokens (table, 7-day chart) · Notes · Project (name, colour, budget-aware, template, remove)
- [ ] Auto-talk: ⚡ a link → bar at the bottom (round x/10, tokens x/50k, Pause / Stop, limits ⚙); it never types into a session that shows a question
- [ ] Escape closes Settings / subagent editor / template picker / link panel from anywhere
- [ ] Restart: same project, view and role come back; sessions only start when you press Resume

Run before calling a phase done. Mark ✅ / ❌ and note what happened.

### Startup
- [ ] App opens from the menu and from `yeacrew` in a terminal
- [ ] History shows all chats with titles, "N chats · M unlinked"
- [ ] With the drive holding a project unmounted: app still opens; affected project shows "Can't read folder"

### Projects & nodes (sidebar)
- [ ] ＋ next to Projects → folder picker → project appears and is selected
- [ ] ＋ on a project → name a node → node appears in sidebar and on canvas
- [ ] Hover a node → ＋ (new chat), ✦ (role), ✎ (rename), ✕ (delete) all work
- [ ] Delete node: chats go back to History as unlinked (not deleted)
- [ ] ✕ on project: project disappears; re-adding the same folder restores its nodes

### History & linking
- [ ] Search by title, folder and id works; "unlinked" filter works
- [ ] Click a chat → opens in a tab, conversation continues where it left off
- [ ] Drag a chat onto a project → link dialog; onto a node → linked directly
- [ ] "link…" button and "→ Project?" hint both open the dialog with the right project
- [ ] Linked chat shows green "Project · Node" tag; clicking it lets you move it
- [ ] Linking a chat to a second node removes it from the first

### Terminal
- [ ] Typing, colours, Claude's UI render correctly; resizing the window re-flows the text
- [ ] Select-to-copy, Ctrl+V, Ctrl+Shift+V work
- [ ] Ctrl+C interrupts Claude (doesn't copy)
- [ ] Several tabs at once; switching keeps each one's state
- [ ] `/exit` in a chat → "Reopen chat" bar; Reopen resumes the same chat
- [ ] Closing a tab stops that claude (it disappears from `ps`, node dot goes grey)
- [ ] Opening a chat that is running in another terminal shows the "running elsewhere" warning

### Trust question (fix 2026-11-26)
- [ ] First time Claude asks "trust this folder?" in a project or home-folder chat → app asks once: "Yes, trust project & home folders" / "Ask me every time"
- [ ] With "Yes": old chats from ~ and chats in project folders start without stopping at the question (app presses ↓ + Enter)
- [ ] A folder that is NOT one of your projects still shows the question to you
- [ ] Settings → "When Claude asks 'trust this folder?'" switches between the two; "Ask me every time" leaves every question to you

### Overview (all projects)
- [ ] App opens on "All projects": one card per project with path, node/chat counts, node names + status dots
- [ ] Card top edge/pills: orange "N working", green "N waiting" match reality
- [ ] Click a card → its project canvas; drag cards → positions kept after restart
- [ ] "Projects" header in the sidebar returns to the overview

### Canvas
- [ ] Clicking a project (overview card or sidebar name) shows its canvas; "← All projects" goes back
- [ ] Every chat appears as a small card under its node, newest (active) on top, with status dot, age, prompts
- [ ] Clicking a chat card opens it; the open one is outlined orange
- [ ] Node with 6+ chats shows 4 + "+N older chats"; clicking it shows all / "show fewer"
- [ ] Dragging a node moves its chat cards with it
- [ ] ▴ hides/shows the canvas; divider resizes it
- [ ] Drag nodes → close and reopen app → positions kept
- [ ] Drag right dot → left dot creates a dashed arrow; same link twice, to itself, or to a chat card is refused
- [ ] Click a link + Delete removes it; Delete on a node does **not** delete it
- [ ] Node card shows correct status: grey not running · green waiting · pulsing orange working
- [ ] A chat running in a normal terminal also shows its status on its node
- [ ] Open / ＋ Chat / Role buttons on cards work

### Roles
- [ ] Role editor loads existing text; Save writes `.sandbox/nodes/<id>/ROLE.md`; "role" tag appears on the card
- [ ] ＋ Chat in a node with a role → ask "what is your role?" → it knows
- [ ] "Send to chat" on an existing chat types the role in as one message and sends it
- [ ] "Send to chat" when the chat isn't open → opens it and asks you to press again

### Handoffs
- [ ] Link Dev → Test, click the link → panel shows "Dev → Test", file path, no notes
- [ ] "Add note" → link turns solid orange with "✉ 1"; Test's card, sidebar row and overview card show ✉ 1
- [ ] "Deliver to Test" → Test's chat opens (or starts), tab shows ⏳, then the notes are typed in once Claude is idle; ✉ badges clear
- [ ] Add a note while Test's chat is busy → it waits (⏳) and sends after Claude finishes
- [ ] "Ask Dev to write one" → Dev's chat receives the request, writes into the file; ✉ 1 appears on the link within a few seconds
- [ ] "Mark read" clears the badge without sending; "Delivered earlier" shows old notes
- [ ] ＋ Chat on Dev (with an outgoing link) → ask "where do your handoffs go?" → it knows the file path
- [ ] Role "Send to chat" on a closed chat → opens it and types the role in once ready (no second click)

### Tokens & budgets
- [ ] Node card shows "N today" under the status; chat cards show their own "N today"; overview card shows project tokens today
- [ ] Footer under the terminal shows the node's tokens today (own out / cache-write / cache-read, subagents)
- [ ] Click the usage line (card or footer) or ◔ in the sidebar → editor: today table + 7-day chart (hover a day → tooltip)
- [ ] Set a budget (e.g. "50k", warn) → bar + "x / 50k" on the card, "%" in the sidebar; toast at 80% and at 100%
- [ ] Block mode with a tiny budget (e.g. "1k") → over: reply in progress is interrupted, tab shows red "Typing is paused" bar, keys ignored
- [ ] While blocked: opening/starting that node's chats, Deliver, Ask, Send role all ask "Override for today?"
- [ ] "Override for today" unlocks until tomorrow; raising the budget or switching to warn also unlocks
- [ ] Cache-read weight 10% / 25% / 100% changes the numbers

### Model & subagents
- [ ] "Agents" on a node card (or ⚙ in the sidebar) opens the editor; presets add searcher / log-reader / test-runner (Haiku) / reviewer (Sonnet)
- [ ] Bad input (name with spaces, no description, no tools) is flagged in red and blocks Save
- [ ] Save with the node's chat open → "Restart them now" → chat comes back where it was
- [ ] Ask that chat "which subagents can you use?" → lists this node's subagents (and another node's chat does NOT)
- [ ] Ask it to use the searcher for something → card shows the work; budget editor lists "↳ searcher haiku" with its tokens
- [ ] Node model (e.g. Sonnet) shows as a tag on the card; `/model` inside the chat confirms it

### Navigation (Phase 6)
- [ ] Ctrl+Shift+K opens the switcher; typing "brd" finds BrainRoot · Dev; ↑↓ + Enter opens; Shift+Enter previews
- [ ] Tab in the switcher flips to "Search inside chats"; typing a word lists chats with highlighted snippets (keeps the text)
- [ ] Ctrl+Shift+F opens search directly; right side shows a preview of the highlighted chat
- [ ] Ctrl+Tab / Ctrl+Shift+Tab / Alt+1..9 switch tabs, Ctrl+Shift+W closes, Ctrl+Shift+/ shows shortcuts
- [ ] Plain Ctrl+K, Ctrl+W, Ctrl+R etc. still work inside Claude Code (not taken by the app)
- [ ] "preview" in History / right-click a chat card / Ctrl+Shift+E → drawer with the last messages; "Open chat" opens it
- [ ] Ctrl+Shift+S (or ◫) splits: two chats side by side; click a pane (or its title) to focus it; tabs fill the focused pane
- [ ] Closing a tab shown in a pane fills the pane with another tab or closes the split

### Organising (Phase 7)
- [ ] Canvas "Template…" → Build & test adds Main/Dev/Test with roles, recommended subagents and links (below existing nodes)
- [ ] Link panel "Deliver automatically…" → link shows ⚡; a new note is typed into the receiver's open idle chat by itself
- [ ] Auto-deliver never opens a closed chat and never switches your tabs
- [ ] "Notes" opens the project notes panel; typing saves (".sandbox/NOTES.md"); survives restart
- [ ] History "archive" hides a chat from History, sidebar and canvas; the "archived" filter shows it; "unarchive" brings it back
- [ ] History "delete" → confirm → chat gone from History and `claude --resume`; its files are in the Trash and Restore works
- [ ] Delete refuses an open tab or a chat running in another terminal

### Smarter nodes & settings (Phase 8)
- [ ] ⚙ next to the app name opens Settings: claude path, theme (system/dark/light), terminal text size, refresh speed, cache-read weight, budget-aware per project, shortcuts
- [ ] Theme switch applies at once (canvas too); text size changes open terminals
- [ ] Canvas "budget-aware" checkbox (or Settings) → overview card shows ⚖
- [ ] Budget-aware + a node with a budget: ＋ Chat → ask "what is your token budget?" → it knows
- [ ] With the chat open, passing 50 / 80 / 95 % types one "Budget check" message each (once per day per step)

### Restart
- [ ] Open tabs come back after restarting the app (italic until clicked)
- [ ] Clicking a restored tab resumes that chat; unclicked ones don't start claude

## 3. Results log

| Date | Version / phase | Automated | Manual | Notes |
|---|---|---|---|---|
| 2026-11-20 | Phase 2 | 27 JS + 68 Rust pass | Phase 1 items OK (user) | Tests found + fixed: node order could flip for nodes created in the same ms |
| 2026-11-21 | Phase 2 + overview/chat cards | 37 JS + 68 Rust pass | user: "looks clearer" | |
| 2026-11-21 | Phase 3 handoffs | 44 JS + 85 Rust pass | user: 3 handoff tests passed | |
| 2026-11-21 | Phase 4 tokens & budgets | 52 JS + 99 Rust pass | user: works (blocks after running reply) | added Re-apply limit, bigger link hit area |
| 2026-11-21 | Phase 5 model & subagents | 59 JS + 107 Rust pass | user: tests working | headless Haiku delegation check OK; fixed sidebar clipping + agents editor resetting edits; presets relabelled "Recommended starters" |
| 2026-11-21 | Phases 6–8 (navigation, organising, budget-aware + settings) | 74 JS + 127 Rust pass | pending | search/preview timed on real data |
| 2026-11-26 | Fix: trust question (project + home folders) + session markers | 82 JS + 128 Rust pass | pending | probed real claude: default choice is "No, exit" in both kinds → app sends ↓ then Enter |
| 2026-11-26 | Phases 6–8 user test + changes | 84 JS + 128 Rust pass | user: all working except preview (removed) and too many shortcuts (cut to Ctrl+Shift+K) | tabs now browser-style |
| 2026-12-18 | Yeacrew 1.0 redesign | 94 JS + 132 Rust pass | self-tested in the real app (xdotool + screenshots); user test pending | found + fixed: auto-delivery never received the ⚡ flag |
| 2026-12-18 | Yeacrew 1.1 (home board, settings page, themes, teams, Talk) | 107 JS + 141 Rust pass | self-tested in isolated window + live Android team run (Product→Creative done, paused at cap) | found + fixed: stale "asking" after trust prompt, heredoc permission prompts, Talk ordering, overlapping reverse links, rail blanked the centre |
| 2026-12-19 | Yeacrew 1.2 (attachments, one-line labels, Talk lanes+chat, brief notes) | 115 JS + 144 Rust pass | self-tested: paste text/image, Attach, Talk sync | found + fixed: plain Ctrl+V went to Claude (needs xclip), webview readText empty, lane widths, agents' wrong heading times; drop-from-file-manager untested |
| 2026-12-19 | Yeacrew 1.3 (chat UI default + Chat/Terminal switch, right-angle links) | 128 JS + 147 Rust pass | self-tested live with a Haiku session: permission, tools, markdown, image paste, view switching, Board window, routed links | fixed: chat opened mid-history, long composer hint, pasted-image chip names |
| 2026-12-19 | Yeacrew 1.3.1 (7 fixes from the Android run) | 132 JS + 147 Rust pass | checked in app: old-message cards, hover ✕, status.json | permission-wait title not triggered live |
| 2026-12-20 | Yeacrew 1.4 (tab strip, split view, model/effort/mode pickers, usage bars, suggestions, edit prompt, file viewer, auto-scroll) | 147 JS + 150 Rust pass | self-tested live (Haiku): / and @ menus, suggestions, edit→fork, drag tab→split right, 2×2, Auto mode write, effort high, MD + PDF viewer | fixed: blank model label, scroll lost after moving a chat, HTML5 drag didn't work (now pointer drag), layout ‘one’ stayed in split, single ~ strikethrough, pdf.js destroy |
| 2026-12-23 | Yeacrew 1.9.0 (right-click menus, own themes, open in split, Copy button) | 164 JS + 155 Rust pass | self-tested in the isolated window | fixed: terminal right-click pasted at once, Enter in a confirm dialog, cut-off dialog buttons, empty page after closing a tab |
| 2026-12-25 | Yeacrew 1.11.0 (calmer UI, phone access, admin visits) | 175 JS + 186 Rust pass | self-tested on Windows: pairing, permission from the phone with the window minimised, double answer, folder limits, admin visit, terminal, file edit, photo, offline | fixed: Yeacrew stayed running when closed with a starting terminal; restart of a just-begun chat; not tested: real phone + Tailscale, everything on Linux |
| 2026-12-25 | Yeacrew 1.11.0 on Linux | 175 JS + 186 Rust pass | self-tested: chat, menus, sharing both ways, delete, phone server refuses unknown phones | not tested: admin password / root terminal, real phone + Tailscale |
| 2026-12-25 | Yeacrew 2.7.2 (tokens counted once after an edit) | 203 JS + 232 Rust pass | totals of six real days equal an independent count; 416 replies were counted twice before | team member limit after an edit only by reading the code; Windows |
| 2026-12-25 | Yeacrew 2.7.1 (versions of an edited chat, real times) | 203 JS + 231 Rust pass | in a separate window with a copy of the real chats: 12 files = 7 in the list + 5 folded; times stay after opening | Windows |
| 2026-12-25 | Yeacrew 2.7.0 (crews, skills & rules) | 202 JS + 229 Rust pass | self-tested on Linux in a separate window: planner, three real crew runs alone, save / share / open a crew, skill for one role, GitHub link (20 skills), rules, new agent question, delete, dark + light | fixed: the first role of a new crew did not know its handoff file; two sheets that did not open or save; Trash on another disk. Not tested: Windows, both systems for real |
| 2026-12-25 | Yeacrew 1.14.0 (follow on phone, phone lock) | 187 JS + 204 Rust pass | in the app with real Remote Control: setup by QR, codes, live progress, finished and failed job, timer while locked, held handoff, split. 82 real notes replayed: 0 tampered copies let through | the user's phone with this build, Windows |
| 2026-12-25 | Yeacrew 1.13.1 (stay awake) | 186 JS + 190 Rust pass | Cinnamon registers and drops the request: on, off, restart, crash | a real idle period and Windows not tried |
| 2026-12-25 | Yeacrew 1.13.0 (voice input, separate chat buttons) | 186 JS + 188 Rust pass | self-tested on Linux with a virtual microphone and recorded speech: real download, recording, text, Esc, silent microphone, memory given back (944 → 47 MB) | not tried on Windows; no real voice yet |
| 2026-12-25 | Yeacrew 1.12.0 (Soft redesign, characters, fonts, animations) | 182 JS + 186 Rust pass | self-tested on Linux (Xvfb): all screens dark + light, 960 px wide, live chat with a permission, animations on/off; phone page with a stand-in connection only | fixed: a chat set to Ask opened its Terminal in auto mode (the mode is now always passed); loops use stepped animation: a working chat went from 47% to 18% of one core with software drawing |

## Phone & admin (1.11)

- [ ] Settings › Phone & admin › On, Connect (Tailscale) → the address is shown; Add a phone → scan → the phone shows your chats.
- [ ] Phone on mobile data (Wi-Fi off): send a message, it appears in the Yeacrew window at once, and the reply on both.
- [ ] Claude asks for permission → card under "Needs you" with the full command; Allow on the phone removes it in the window too, and the other way round.
- [ ] Minimise the Yeacrew window for ten minutes → the phone still updates.
- [ ] Laptop asleep → the phone says "Computer not reachable", buttons are off, and it reconnects by itself later.
- [ ] Remove the phone in Settings → it asks for a code at once.
- [ ] Linux: set the admin password (wrong sudo password is refused) → on the phone open a visit, read `/etc/shadow`, edit a test file in `/etc` (owner and mode stay the same, copy in `/var/backups/yeacrew`), root terminal shows `#`.
- [ ] Linux: press End while a root terminal runs `sleep 999` → the terminal closes and `ps` shows no leftover root shell.
- [ ] Ten wrong passwords → locked; "Allow again" in the window lifts it.

## Both systems (1.10)

- [ ] Windows: Settings › Both systems › choose the shared drive → "On", number of chats, `Yeacrew-chats` appears on the drive.
- [ ] Linux: choose the same drive → chats from Windows appear in the sidebar under the right folder.
- [ ] Continue a Windows chat on Linux, quit Yeacrew, boot Windows → the new messages are there and the chat goes on.
- [ ] A role made on Linux opens on Windows (project on the shared drive), and back.
- [ ] Start Yeacrew with the drive not mounted → one message, everything else works.
- [ ] Delete a shared chat → it does not come back after Sync now.
