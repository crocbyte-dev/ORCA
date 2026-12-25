// Pure UI logic: no Svelte, no Tauri, so it runs under `node --test`.

/** 'busy' (Claude working) | 'idle' (waiting for you) | 'stopped'. `liveOf(id)` → live entry or null. */
export function nodeStatus(node, liveOf) {
  let status = 'stopped';
  for (const s of node.sessions) {
    const l = liveOf(s.id);
    if (!l) continue;
    if (l.status === 'busy') return 'busy';
    status = 'idle';
  }
  return status;
}

/** { project, node } a chat is linked to, or null. */
export function findLink(projects, sessionId) {
  for (const project of projects)
    for (const node of project.nodes)
      if (node.sessions.some((s) => s.id === sessionId)) return { project, node };
  return null;
}

/** Guess a project for a chat from its title: any 4+ letter word of the project name. */
export function suggestProject(projects, item) {
  const t = (item.title || '').toLowerCase();
  return (
    projects.find((p) => {
      const words = p.name.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length >= 4);
      return words.some((w) => t.includes(w));
    }) ?? null
  );
}

/** CLI args to reopen a chat. One with no transcript yet can't be resumed, so start it under the same id. */
export function resumeArgs(sessionId, hasTranscript, extras = []) {
  return [...(hasTranscript ? ['--resume', sessionId] : ['--session-id', sessionId]), ...extras];
}

// ---------- per-node model & subagents ----------

/** Model choices for a node's main chat ('' = Claude Code's default) and for subagents. */
export const NODE_MODELS = [
  { value: '', label: 'Default' },
  { value: 'opus', label: 'Opus' },
  { value: 'sonnet', label: 'Sonnet' },
  { value: 'haiku', label: 'Haiku' },
  { value: 'fable', label: 'Fable' },
];
export const AGENT_MODELS = [{ value: 'inherit', label: 'Same as node' }, ...NODE_MODELS.slice(1)];
export const TOOLS = ['Read', 'Grep', 'Glob', 'Edit', 'Write', 'Bash', 'WebFetch', 'WebSearch'];

/** Ready-made subagents: cheap models for grunt work keep the node's own (expensive) context small. */
export const AGENT_PRESETS = [
  {
    name: 'searcher', model: 'haiku', tools: ['Read', 'Grep', 'Glob'],
    description: 'Use for finding files, symbols or text in the codebase and summarising what is where. Read-only.',
    prompt: 'You find things in the codebase quickly. Search with Glob/Grep, read only what you need, and answer with file paths, line numbers and a short summary. Never edit files.',
  },
  {
    name: 'log-reader', model: 'haiku', tools: ['Read', 'Grep', 'Bash'],
    description: 'Use for reading long logs, build output or test output and reporting only the errors that matter.',
    prompt: 'You read logs and command output. Report only the relevant errors/warnings with their location and a one-line likely cause. Keep it short. Do not change any files.',
  },
  {
    name: 'test-runner', model: 'haiku', tools: ['Read', 'Grep', 'Bash'],
    description: 'Use for running the test suite or a build and reporting which tests fail and why.',
    prompt: 'You run tests/builds with Bash and report: pass/fail counts, each failing test with the key error lines, nothing else. Never edit files.',
  },
  {
    name: 'reviewer', model: 'sonnet', tools: ['Read', 'Grep', 'Glob'],
    description: 'Use for reviewing a change or a file for bugs before it is considered done. Read-only.',
    prompt: 'You review code for real bugs: wrong logic, missed edge cases, crashes, data loss. List findings with file:line and why it is wrong. No style nitpicks. Never edit files.',
  },
];

export const validAgentName = (n) => /^[a-z][a-z0-9-]{1,39}$/.test(n);

/** Extra CLI args every chat of a node gets: its model and its own subagents. */
export function nodeLaunchArgs(node, seat = null) {
  const args = [];
  const model = seat === 0 && isTeam(node) && node?.leadModel ? node.leadModel : node?.model;
  if (model) args.push('--model', model);
  const agents = node?.agents ?? [];
  if (agents.length) {
    const obj = Object.fromEntries(
      agents.map((a) => [
        a.name,
        {
          description: a.description,
          prompt: a.prompt,
          ...(a.tools ? { tools: a.tools } : {}),
          ...(a.model && a.model !== 'inherit' ? { model: a.model } : {}),
        },
      ]),
    );
    args.push('--agents', JSON.stringify(obj));
  }
  return args;
}

/** A node's subagent usage on one day, per subagent type: [{ agent, model, tokens }] biggest first. */
export function agentUsage(node, historyOf, day) {
  const by = new Map();
  for (const s of node.sessions)
    for (const u of historyOf(s.id)?.usage ?? []) {
      if (!u.sub || u.day !== day) continue;
      const key = u.agent ?? 'subagent';
      const cur = by.get(key) ?? { agent: key, model: u.model ?? null, tokens: { input: 0, cacheCreate: 0, cacheRead: 0, output: 0 } };
      cur.tokens = addTokens(cur.tokens, u);
      cur.model ??= u.model ?? null;
      by.set(key, cur);
    }
  return [...by.values()].sort((a, b) => effective(b.tokens) - effective(a.tokens));
}

/** "claude-haiku-5-5" → "haiku" */
export function shortModel(m) {
  if (!m) return '';
  const hit = ['opus', 'sonnet', 'haiku', 'fable'].find((k) => m.includes(k));
  return hit ?? m;
}

/**
 * CLI args for a brand-new chat in a node. The role and the node's handoff files go into the
 * system prompt (Claude Code fixes a chat's system prompt at its first message).
 */
export function newChatArgs(sessionId, projectName, nodeLabel, role, handoffInfo = '', extras = []) {
  const args = ['--session-id', sessionId, '--name', `${projectName} · ${nodeLabel}`];
  const parts = [];
  const r = (role ?? '').trim();
  if (r) parts.push(`Your role in this project (node "${nodeLabel}"):\n\n${r}`);
  if (handoffInfo.trim()) parts.push(handoffInfo.trim());
  if (parts.length) args.push('--append-system-prompt', parts.join('\n\n'));
  return [...args, ...extras];
}

/** Text as one bracketed paste, so multi-line text arrives as a single message. */
export function paste(text) {
  // strip any paste-end marker inside the text so it can't end the paste early
  return `\x1b[200~${text.replaceAll('\x1b[201~', '')}\x1b[201~`;
}

export function roleMessage(nodeLabel, role) {
  return `Your role in this project (Yeacrew role "${nodeLabel}"):\n\n${role.trim()}\n\nFollow this role from now on. Reply with one short line to confirm.`;
}

/** Message typed into an existing chat to give it a role, wrapped as one bracketed paste. */
export function rolePaste(nodeLabel, role) {
  return paste(roleMessage(nodeLabel, role));
}

// ---------- handoffs ----------

/** System-prompt section telling a node where its handoffs go and come from. */
/** How to write ANY file: with the file tools. Shell heredocs, sed -i and scripts that write files stop at a
 *  permission prompt, and then the whole team waits for the owner. */
export const FILES_HOW =
  'Create and change files ONLY with your Write and Edit tools. Never write files from the shell (cat > f <<EOF, ' +
  'sed -i, tee, python or node scripts): those stop at a permission prompt and the whole team waits for the owner. ' +
  'Use the shell for building, testing and reading only.';

export const APPEND_HOW = 'Append with your file tools (Read the file, then Edit to add at the end; Write if it is empty), never with a shell heredoc (cat >> … <<EOF) — those stop at a permission prompt.';

/** How every note and post should look: short, pointing at files (tokens are limited on both ends). */
export const BRIEF_HOW =
  'Tokens are limited for you and for whoever reads your note, so keep notes short: about 10 lines, to the point. ' +
  'Put details (specs, designs, plans, test results) in a .md file in the project and point to it ("details: DESIGN.md") instead of pasting them.';

/** "You have about 18k tokens left today — be brief." (empty without a limit) */
export function budgetLeftLine(b) {
  if (!b?.limit) return '';
  const left = Math.max(0, b.limit - (b.used ?? 0));
  return `You have about ${fmtTokens(left)} tokens left today — be brief.`;
}

export function handoffInfo(nodeLabel, outgoing, incoming) {
  if (!outgoing.length && !incoming.length) return '';
  const lines = [`Handoffs (Yeacrew): you are the "${nodeLabel}" node; other Claude sessions in this project work alongside you.`];
  for (const o of outgoing)
    lines.push(`- When you finish work meant for "${o.toLabel}", append a short note to ${o.path} starting with a line "## <YYYY-MM-DD HH:MM UTC> · from ${nodeLabel}" (what you did, files changed, what they should do next). Never overwrite earlier notes.`);
  if (outgoing.length) lines.push(`- ${BRIEF_HOW}`, `- ${APPEND_HOW}`);
  lines.push(`- ${FILES_HOW}`);
  if (incoming.length)
    lines.push(`- Notes from ${incoming.map((i) => `"${i.fromLabel}"`).join(', ')} will be delivered to you as messages.`);
  return lines.join('\n');
}

/** One message delivering all unread notes to a node. items: [{ fromLabel, text }] */
export function deliveryMessage(nodeLabel, items) {
  const body = items.map((i) => `### From "${i.fromLabel}"\n\n${clipNote(i.text, i.path).text}`).join('\n\n');
  return `Handoff notes for you ("${nodeLabel}") from other nodes in this project:\n\n${body}\n\nRead them and continue in your role. Start with one line saying what you'll do first.`;
}

/** Message asking a node's chat to write a handoff note for the next node. */
export function askHandoffMessage(fromLabel, toLabel, path, left = '') {
  return [
    ...(left ? [left] : []),
    `Please write a handoff note for the "${toLabel}" node (another Claude session in this project that continues after you).`,
    `Append it to this file (create it if missing, never overwrite what's there): ${path}`,
    `Start it with a line: ## <YYYY-MM-DD HH:MM UTC> · from ${fromLabel}`,
    `Then: what you did, which files changed, what "${toLabel}" should do next, and any open questions.`,
    BRIEF_HOW,
    `If there is nothing new for "${toLabel}" to do, don't write a note — just say so in one line.`,
    APPEND_HOW,
  ].join('\n');
}

/** Unread notes waiting for a node (sum over its incoming links). */
export function unreadFor(links, nodeId) {
  return links.filter((l) => l.to === nodeId).reduce((a, l) => a + l.unread, 0);
}

/** Unread notes in a whole project. */
export function unreadTotal(links) {
  return links.reduce((a, l) => a + l.unread, 0);
}

/** Card sizes on the project canvas (px). Chat cards stack under their node card. */
export const NODE_W = 220;
export const NODE_H = 138;
export const CHAT_H = 50;
export const CHATS_SHOWN = 4; // newest N chats; the rest behind a "+N older" card

const isChatId = (id) => typeof id === 'string' && (id.startsWith('chat:') || id.startsWith('more:'));

/** A new canvas link (node → node only), or false if it's a self-link, duplicate or touches a chat card. */
export function connectEdge(edges, c, extra = {}) {
  if (!c.source || !c.target || c.source === c.target) return false;
  if (isChatId(c.source) || isChatId(c.target)) return false;
  const id = `${c.source}->${c.target}`;
  if (edges.some((e) => e.id === id)) return false;
  return { id, source: c.source, target: c.target, ...extra };
}

/** Canvas state → what gets saved in graph.json (role nodes only; chat cards are laid out automatically). */
export function graphFromFlow(nodes, edges) {
  const roles = nodes.filter((n) => n.type === 'agent');
  return {
    positions: Object.fromEntries(roles.map((n) => [n.id, { x: Math.round(n.position.x), y: Math.round(n.position.y) }])),
    links: edges.map((e) => ({ id: e.id, from: e.source, to: e.target, auto: !!e.data?.auto })),
  };
}

/**
 * Saved graph → canvas nodes/edges. Each role node is followed by its chats as child cards
 * (newest first, active on top) that move with it. Links to nodes that no longer exist are dropped.
 * `expanded` = Set of node ids whose older chats are all shown.
 */
export function flowFromGraph(project, graph, extraEdge = {}, expanded = new Set(), unread = {}) {
  const ids = new Set(project.nodes.map((n) => n.id));
  const nodes = [];
  project.nodes.forEach((n, i) => {
    nodes.push({
      id: n.id,
      type: 'agent',
      position: graph.positions?.[n.id] ? { ...graph.positions[n.id] } : autoPos(i),
      data: { projectId: project.id, nodeId: n.id },
      deletable: false,
    });
    const chats = [...n.sessions].reverse(); // newest (active) first
    const showAll = expanded.has(n.id) || chats.length <= CHATS_SHOWN + 1;
    const shown = showAll ? chats : chats.slice(0, CHATS_SHOWN);
    shown.forEach((s, j) => {
      nodes.push({
        id: `chat:${n.id}:${s.id}`,
        type: 'chat',
        parentId: n.id, // moves together with its node
        position: { x: 14, y: NODE_H + 6 + j * CHAT_H },
        data: { projectId: project.id, nodeId: n.id, sessionId: s.id, cwd: s.cwd, active: j === 0 },
        draggable: false,
        selectable: false,
        deletable: false,
        connectable: false,
      });
    });
    if (chats.length > shown.length || (showAll && chats.length > CHATS_SHOWN + 1)) {
      nodes.push({
        id: `more:${n.id}`,
        type: 'more',
        parentId: n.id,
        position: { x: 14, y: NODE_H + 6 + shown.length * CHAT_H },
        data: { nodeId: n.id, hidden: chats.length - shown.length },
        draggable: false,
        selectable: false,
        deletable: false,
        connectable: false,
      });
    }
  });
  const edges = (graph.links ?? [])
    .filter((l) => ids.has(l.from) && ids.has(l.to))
    .map((l) => {
      const n = unread[l.id] ?? 0;
      const base = { id: l.id, source: l.from, target: l.to, ...extraEdge, data: { auto: !!l.auto } };
      const tag = l.auto ? ' ⚡' : '';
      return n
        ? { ...base, label: `✉ ${n}${tag}`, animated: true, class: 'has-mail', style: '' }
        : l.auto
          ? { ...base, label: '⚡ auto', class: 'auto' }
          : base;
    });
  return { nodes, edges };
}

/** Default spot for a node that has never been dragged: 3 per row, rows tall enough for its chats. */
export function autoPos(i) {
  return { x: 40 + (i % 3) * 300, y: 60 + Math.floor(i / 3) * (NODE_H + 30 + (CHATS_SHOWN + 1) * CHAT_H) };
}

/** Overview card for each project: counts + per-status totals. */
export function projectSummary(project, liveOf) {
  const nodes = project.nodes.map((n) => ({ id: n.id, label: n.label, status: nodeStatus(n, liveOf) }));
  return {
    nodes,
    chats: project.nodes.reduce((a, n) => a + n.sessions.length, 0),
    busy: nodes.filter((n) => n.status === 'busy').length,
    idle: nodes.filter((n) => n.status === 'idle').length,
  };
}

/** Default spot for a project card on the overview: 4 per row. */
export function overviewPos(i) {
  return { x: 40 + (i % 4) * 290, y: 60 + Math.floor(i / 4) * 220 };
}

// ---------- tokens & budgets ----------

/** Default weight of cache reads: re-reading cached context is far cheaper than new tokens. */
export const CACHE_READ_WEIGHT = 0.1;

const ZERO = () => ({ input: 0, cacheCreate: 0, cacheRead: 0, output: 0 });

export function addTokens(a, b) {
  return { input: a.input + b.input, cacheCreate: a.cacheCreate + b.cacheCreate, cacheRead: a.cacheRead + b.cacheRead, output: a.output + b.output };
}

/** One number for budgets: new input + cache writes + output + weighted cache reads. */
export function effective(t, weight = CACHE_READ_WEIGHT) {
  return t.input + t.cacheCreate + t.output + Math.round(t.cacheRead * weight);
}

/** Local date as "YYYY-MM-DD" (same format the backend uses). */
export function dayKey(d = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** The last n local days, oldest first. */
export function lastDays(n, now = new Date()) {
  return Array.from({ length: n }, (_, i) => {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (n - 1 - i));
    return dayKey(d);
  });
}

/** A chat's tokens on one day: { main, sub } (sub = its subagents). `info` = history entry. */
export function chatUsage(info, day) {
  const r = { main: ZERO(), sub: ZERO() };
  for (const u of info?.usage ?? []) if (u.day === day) r[u.sub ? 'sub' : 'main'] = addTokens(r[u.sub ? 'sub' : 'main'], u);
  return r;
}

/** A node's tokens on one day across all its chats. `historyOf(id)` → history entry. */
export function nodeUsage(node, historyOf, day) {
  const r = { main: ZERO(), sub: ZERO() };
  for (const s of node.sessions) {
    const u = chatUsage(historyOf(s.id), day);
    r.main = addTokens(r.main, u.main);
    r.sub = addTokens(r.sub, u.sub);
  }
  return r;
}

/**
 * Where a node stands against its budget today.
 * level: 'none' (no budget) | 'ok' | 'warn' (>= 80%) | 'over' (>= 100%)
 * blocked: over, in block mode, and not overridden for today.
 */
export function budgetState(node, used, today) {
  const b = node.budget;
  if (!b) return { level: 'none', pct: 0, blocked: false, overridden: false, limit: 0 };
  const pct = used / b.dailyTokens;
  const level = pct >= 1 ? 'over' : pct >= 0.8 ? 'warn' : 'ok';
  // override only matters for block mode, and only on the day it was given
  const overridden = b.mode === 'block' && node.overrideDay === today;
  const blocked = level === 'over' && b.mode === 'block' && !overridden;
  return { level, pct, blocked, overridden, limit: b.dailyTokens };
}

/** 950 → "950", 41_200 → "41k", 4_150 → "4.2k", 1_234_567 → "1.2M" */
export function fmtTokens(n) {
  if (n < 1000) return String(n);
  if (n < 10_000) return `${(n / 1000).toFixed(1)}k`;
  if (n < 1_000_000) return `${Math.round(n / 1000)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/** Parse what the user typed as a budget: "200k", "1.5M", "250000" → tokens (or null). */
export function parseTokens(text) {
  const m = String(text).trim().toLowerCase().replace(/[,_\s]/g, '').match(/^(\d+(?:\.\d+)?)([km]?)$/);
  if (!m) return null;
  const n = Math.round(parseFloat(m[1]) * (m[2] === 'k' ? 1e3 : m[2] === 'm' ? 1e6 : 1));
  return n > 0 ? n : null;
}

// ---------- quick switcher & shortcuts ----------

/**
 * Fuzzy match: every query character must appear in order. Higher score = better
 * (consecutive runs, word starts and an early first hit count most). null = no match.
 */
export function fuzzyScore(query, text) {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const t = (text ?? '').toLowerCase();
  const isStart = (i) => i === 0 || /[^a-z0-9]/.test(t[i - 1]);
  // 1) the query as a substring: best at a word start, weaker mid-word
  const direct = t.indexOf(q);
  if (direct >= 0 && isStart(direct)) return 1200 - direct;
  // 2) initials: every letter starts a word ("zl" → "Zonedim Logo")
  let ti = 0;
  let initials = true;
  for (const ch of q.replace(/ /g, '')) {
    let found = -1;
    for (let i = ti; i < t.length; i++) if (t[i] === ch && isStart(i)) { found = i; break; }
    if (found < 0) { initials = false; break; }
    ti = found + 1;
  }
  if (initials) return 900;
  if (direct >= 0) return 600 - direct;
  // 3) loose: letters in order anywhere
  let score = 0;
  let run = 0;
  ti = 0;
  for (const ch of q) {
    if (ch === ' ') continue;
    const found = t.indexOf(ch, ti);
    if (found < 0) return null;
    run = found === ti ? run + 1 : 0;
    score += 10 + run * 5 + (isStart(found) ? 15 : 0) - Math.min(found - ti, 10);
    ti = found + 1;
  }
  return Math.min(score, 500);
}

/** Best matches first; items are { key, text, ... }. Empty query keeps the given order. */
export function rankItems(items, query, limit = 50) {
  if (!query.trim()) return items.slice(0, limit);
  return items
    .map((it, i) => ({ it, i, s: fuzzyScore(query, it.text) }))
    .filter((x) => x.s !== null)
    .sort((a, b) => b.s - a.s || a.i - b.i)
    .slice(0, limit)
    .map((x) => x.it);
}

/**
 * App shortcut for a key event, or null. App shortcuts use Ctrl+Shift (or Ctrl+Tab / Alt+digit) so plain
 * Ctrl+letter keys keep working inside Claude Code's input.
 */
export function shortcutFor(e) {
  if (!e.ctrlKey || !e.shiftKey || e.altKey) return null;
  return APP_KEYS[e.code] ?? null;
}

/**
 * App-wide shortcuts. Kept minimal on purpose (user, 2026-11-26; Ctrl+Shift+N added 2026-12-20 for New chat): every other key goes to Claude Code
 * (e.g. Shift+Tab switches its mode). More can be mapped here one by one later.
 */
const APP_KEYS = { KeyK: 'switcher', KeyN: 'newchat' };

export const SHORTCUTS = [
  ['Ctrl+Shift+K', 'Quick switcher: jump to any project, role or session — press Tab in it to search inside sessions'],
  ['Ctrl+Shift+N', 'New chat: start a session in any folder, no project needed'],
];

// ---------- auto-deliver ----------

/**
 * Links whose notes should be delivered now: auto on, unread notes, and the receiving node's
 * active chat is open in a tab, idle, not already being sent to, and not budget-blocked.
 * ctx: { nodes: Map(nodeId → node), tabOf(sessionId), liveOf(sessionId), sending: {sessionId}, blocked(node), inFlight: Set(linkId) }
 */
export function autoDeliverLinks(links, ctx) {
  return links.filter((l) => {
    if (!l.auto || !l.unread || ctx.inFlight.has(l.id)) return false;
    const node = ctx.nodes.get(l.to);
    const sid = node && (ctx.activeOf ? ctx.activeOf(node) : node.sessions.at(-1)?.id);
    if (!sid || ctx.sending[sid] || ctx.blocked(node)) return false;
    const tab = ctx.tabOf(sid);
    const live = ctx.liveOf(sid);
    return !!(tab && tab.started && !tab.exited && live && live.status !== 'busy' && live.status !== 'waiting');
  });
}

// ---------- budget-aware nodes (opt-in per project) ----------

/** System-prompt section for a node with a budget in a budget-aware project. */
export function budgetPrompt(nodeLabel, budget, weight, hasSubagents, hasOutgoing) {
  if (!budget) return '';
  const lines = [
    `Token budget (Yeacrew): the "${nodeLabel}" node has a daily budget of about ${fmtTokens(budget.dailyTokens)} tokens ` +
      `(new input + cache writes + output, plus cache reads counted at ${Math.round(weight * 100)}%). ` +
      (budget.mode === 'block' ? 'At 100% you will be stopped.' : 'Going over is allowed but should be rare.'),
    '- Work to fit it: keep replies short, read only the parts of files you need, avoid repeating large outputs.',
  ];
  if (hasSubagents) lines.push('- Hand searching, log reading and test runs to your cheaper subagents instead of doing them yourself.');
  lines.push(
    hasOutgoing
      ? '- You will get budget check messages. When told the budget is nearly used, finish the current step and write a handoff note so another session can continue.'
      : '- You will get budget check messages. When told the budget is nearly used, finish the current step and summarise where things stand.',
  );
  return lines.join('\n');
}

/** Budget check points (share of the daily budget) at which a running chat gets a nudge. */
export const NUDGE_AT = [0.5, 0.8, 0.95];

/** Highest check point reached (0 = none yet). */
export function nudgeLevel(pct) {
  return NUDGE_AT.filter((t) => pct >= t).at(-1) ?? 0;
}

/** The message typed into a budget-aware chat when it passes a check point. */
export function budgetNudge(level, used, limit, hasOutgoing) {
  const head = `Budget check: ${Math.round((used / limit) * 100)}% of today's budget used (${fmtTokens(used)} of ${fmtTokens(limit)}).`;
  if (level >= 0.95)
    return `${head} You're nearly out. Finish only the current step, then ${hasOutgoing ? 'write a handoff note for the next node with what is done and what remains' : 'summarise what is done and what remains'} and stop. Reply in one line.`;
  if (level >= 0.8) return `${head} Start wrapping up: skip nice-to-haves, keep replies short, delegate grunt work to subagents. Reply in one line.`;
  return `${head} Keep it efficient. No need to reply beyond one line.`;
}

// ---------- home-folder trust prompt ----------

/** Terminal output → plain text (escape sequences removed). */
export function stripAnsi(s) {
  return s.replace(/\x1b\[[0-9;?<>=]*[ -\/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Za-z0-9]|\x1b[=>78]/g, '');
}

/**
 * Is this Claude Code's "trust this folder?" question for the HOME folder? Claude Code never saves trust
 * for the home folder, so it asks on every start. Matched without spaces because the screen is drawn
 * with cursor moves instead of spaces.
 */
export function isHomeTrustPrompt(screen) {
  const flat = stripAnsi(screen).replace(/\s+/g, '').toLowerCase();
  return flat.includes('yes,itrustthisfolder') && flat.includes('thisisyourhomefolder');
}

/** 'home' (asked on every start), 'folder' (asked once, then Claude remembers) or null. */
export function trustPromptKind(screen) {
  const flat = stripAnsi(screen).replace(/\s+/g, '').toLowerCase();
  if (!flat.includes('yes,itrustthisfolder')) return null;
  return flat.includes('thisisyourhomefolder') ? 'home' : 'folder';
}

// ---------- paths (Linux "/a/b", Windows "E:\a\b") ----------
export const isWinPath = (p) => /^[A-Za-z]:([\\/]|$)/.test(p ?? '');
export const isAbsPath = (p) => !!p && (p.startsWith('/') || isWinPath(p));
/** Without slashes at the end; a drive's top folder keeps its one ("E:\"). */
export function trimFolder(p) {
  if (!isWinPath(p)) return (p ?? '').replace(/\/+$/, '');
  const t = p.replace(/[\\/]+$/, '');
  return t.length === 2 ? t + '\\' : t;
}
/** Last part of a path: "app" for "/x/app/" and "E:\x\app". */
export const baseName = (p) => (p ?? '').split(isWinPath(p) ? /[\\/]/ : '/').filter(Boolean).pop() ?? '';
/** For comparing: Windows ignores case and takes both slashes. */
const pathKey = (p) => (isWinPath(p) ? trimFolder(p).replaceAll('\\', '/').replace(/\/$/, '').toLowerCase() : trimFolder(p));
const norm = trimFolder;

/** Is `cwd` one of the project folders (or inside one)? */
export function inProject(cwd, roots) {
  const c = pathKey(cwd);
  return roots.some((r) => c === pathKey(r) || c.startsWith(pathKey(r) + '/'));
}

/**
 * What to do with a trust question. mode: 'auto' (answer Yes for project folders + home folder),
 * 'ask' (always leave it to the user), null (not decided yet → ask the user once, if it would apply).
 * Returns 'yes' | 'leave' | 'decide'. Folders outside the user's projects are always left to the user.
 */
export function trustDecision(mode, kind, cwd, projectRoots) {
  if (!kind) return 'leave';
  const covered = kind === 'home' || inProject(cwd, projectRoots);
  if (!covered || mode === 'ask') return 'leave';
  return mode === 'auto' ? 'yes' : 'decide';
}

/** Old setting (home folder only) → new trust mode. */
export function migrateTrustMode(trustMode, autoTrustHome) {
  if (trustMode === 'auto' || trustMode === 'ask') return trustMode;
  if (autoTrustHome === true) return 'auto';
  if (autoTrustHome === false) return 'ask';
  return null;
}

/** Keys that answer it with "Yes": the default choice there is "No, exit", so move down first. */
export const TRUST_YES_KEYS = ['\x1b[B', '\r'];
export const TRUST_DOWN = '\x1b[B';
export const TRUST_ENTER = '\r';

/**
 * After pressing Down: does the redraw show the arrow on "Yes"? Enter is only pressed when it does —
 * keys sent while the question is still being drawn are lost, and Enter would then pick "No, exit".
 */
export function yesSelected(redraw) {
  return stripAnsi(redraw).replace(/\s+/g, '').toLowerCase().includes('❯yes,itrustthisfolder');
}

// ---------- Yeacrew: colours, status, board, tiles, auto-talk ----------

/**
 * Colours for projects, roles and chats: [shown on dark, shown on light]. They keep clear of the three colours that
 * mean something: orange (needs you), green (working) and red (error). The dark one is what gets saved.
 */
export const COLOURS = [
  ['#ab98f5', '#6246c9'], // violet
  ['#7da9fb', '#2a5fc4'], // blue
  ['#5fc3e0', '#0b7191'], // cyan
  ['#b9c46e', '#5f6a16'], // moss
  ['#d3c3a1', '#75603a'], // sand
  ['#e6a08f', '#9c4a35'], // clay
  ['#f08db8', '#b02c6a'], // pink
  ['#d68cf0', '#8c33ac'], // magenta
];
export const ACCENTS = COLOURS.map((c) => c[0]);
// colours saved before 1.12, same order as COLOURS
const OLD_ACCENTS = ['#a78bfa', '#60a5fa', '#2dd4bf', '#4ade80', '#facc15', '#fb923c', '#f472b6', '#e879f9'];
/** A saved colour as one of today's choices (older ones move to their neighbour); own colours stay as they are. */
export function modernAccent(c) {
  const i = OLD_ACCENTS.indexOf(c?.toLowerCase?.());
  return i < 0 ? c : ACCENTS[i];
}
const lum = (hex) => {
  const v = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((x) => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
  return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
};
/** Contrast between two #rrggbb colours (1–21). */
export const contrast = (a, b) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05);
/** The shade of a saved colour that is readable in a dark / light theme. */
export function accentShade(c, dark = true) {
  if (!/^#[0-9a-f]{6}$/i.test(c ?? '')) return c;
  const m = modernAccent(c);
  const pair = COLOURS.find((x) => x[0] === m);
  if (pair) return pair[dark ? 0 : 1];
  // an own colour: move it towards white / black until text and dots in it can be read
  let v = [1, 3, 5].map((i) => parseInt(m.slice(i, i + 2), 16));
  const hex = () => '#' + v.map((x) => Math.round(x).toString(16).padStart(2, '0')).join('');
  for (let k = 0; k < 30 && contrast(hex(), dark ? '#26232b' : '#ffffff') < 4.5; k++) v = v.map((x) => x + ((dark ? 255 : 0) - x) * 0.08);
  return hex();
}
/** No colour chosen = the theme's own accent. */
export const THEME_ACCENT = 'var(--theme-accent)';
export const accentOf = (project) => project?.accent || THEME_ACCENT;

// ---------- themes ----------
export const THEMES = [
  { id: 'soft', name: 'Soft dark', note: 'warm grey, easy on the eyes', dark: true, swatch: ['#26232b', '#1b191f', '#ab98f5'] },
  { id: 'soft-light', name: 'Soft light', note: 'for bright rooms', dark: false, swatch: ['#ffffff', '#eceaf0', '#6246c9'] },
  { id: 'midnight', name: 'Midnight', note: 'deep navy', dark: true, swatch: ['#07090d', '#0d1117', '#a78bfa'] },
  { id: 'graphite', name: 'Graphite', note: 'neutral grey', dark: true, swatch: ['#0b0b0d', '#151518', '#7aa2ff'] },
  { id: 'abyss', name: 'Abyss', note: 'deep sea teal', dark: true, swatch: ['#02100f', '#061b1d', '#2dd4bf'] },
  { id: 'nebula', name: 'Nebula', note: 'dark purple', dark: true, swatch: ['#0c0714', '#150d22', '#e879f9'] },
  { id: 'daylight', name: 'Daylight', note: 'cool white', dark: false, swatch: ['#eef0f4', '#f7f7f9', '#7c5cf0'] },
];
export const isDark = (theme) => THEMES.find((t) => t.id === theme)?.dark ?? true;

// ---------- fonts ----------
/** The font choices: head = titles, body = everything else. Code always uses JetBrains Mono. */
export const FONTS = [
  { id: 'character', name: 'Characterful', head: "'Bricolage Grotesque Variable'", body: "'Figtree Variable'", weight: 650, note: 'Bricolage Grotesque + Figtree' },
  { id: 'rounded', name: 'Rounded', head: "'Nunito Variable'", body: "'Nunito Variable'", weight: 750, note: 'Nunito' },
  { id: 'reading', name: 'Easy reading', head: "'Atkinson Hyperlegible Next Variable'", body: "'Atkinson Hyperlegible Next Variable'", weight: 680, note: 'Atkinson Hyperlegible' },
  { id: 'clean', name: 'Clean', head: "'Funnel Display Variable'", body: "'Hanken Grotesk Variable'", weight: 620, note: 'Funnel Display + Hanken Grotesk' },
  { id: 'technical', name: 'Technical', head: "'Saira Semi Condensed'", body: "'IBM Plex Sans Variable'", weight: 600, note: 'Saira + IBM Plex Sans' },
  { id: 'inter', name: 'Classic', head: "'Inter Variable'", body: "'Inter Variable'", weight: 650, note: 'Inter, as before 1.12' },
  { id: 'system', name: 'System', head: 'system-ui', body: 'system-ui', weight: 650, note: 'same as your computer' },
];
export const fontOf = (id) => FONTS.find((f) => f.id === id) ?? FONTS[0];
/** Chat text sizes: [scale, name] */
export const TEXT_SIZES = [[0.92, 'Small'], [1, 'Normal'], [1.14, 'Large'], [1.3, 'Extra large']];

/**
 * How something looks, from its own setting outwards: chat → role → project → (app). levels = [{ accent, theme }],
 * most specific first. The nearest theme wins and the nearest colour wins — but a theme brings its own colour, so a
 * colour set further out than the theme is not used. → { theme: id | null, accent: '#rrggbb' | null }
 */
export function resolveLook(levels) {
  let theme = null;
  let accent = null;
  for (const l of levels) {
    if (!l) continue;
    accent ??= l.accent || null;
    if (l.theme && THEMES.some((t) => t.id === l.theme)) {
      theme = l.theme;
      break;
    }
  }
  return { theme, accent };
}
/** The colour of a look outside its own themed area (tab, sidebar): its colour, else its theme's, else the app's. */
export const lookColour = (look) => look.accent || THEMES.find((t) => t.id === look.theme)?.swatch[2] || THEME_ACCENT;
/** looks with one entry changed; settings that are empty again are dropped. */
export function patchLook(looks, key, patch) {
  const next = Object.fromEntries(Object.entries({ ...(looks[key] ?? {}), ...patch }).filter(([, v]) => v));
  const { [key]: _, ...rest } = looks;
  return Object.keys(next).length ? { ...rest, [key]: next } : rest;
}

/** Saved theme → a known theme id or 'system' (older versions saved 'dark' / 'light'). */
export function migrateTheme(t) {
  if (t === 'dark') return 'midnight';
  if (t === 'light') return 'daylight';
  return THEMES.some((x) => x.id === t) ? t : 'system';
}

/** The theme actually shown: 'system' follows the OS (Soft light when it's light, else Soft dark). */
export function resolveTheme(t, osLight) {
  const m = migrateTheme(t);
  return m === 'system' ? (osLight ? 'soft-light' : 'soft') : m;
}

/**
 * Board status of a role — its border and its character. 'working' (green) · 'waiting' (orange: it needs you — it asks
 * something or replied and you have not looked yet) · 'attention' (red: blocked by its budget, or its session ended
 * with an error) · 'idle' (open, nothing to do) · 'off' (not running).
 * s: { live: 'busy'|'idle'|null, blocked, asking, crashed, replied }
 */
export function boardStatus(s) {
  if (s.blocked || s.crashed) return 'attention';
  if (s.asking) return 'waiting';
  if (s.live === 'busy') return 'working';
  if (s.live) return s.replied ? 'waiting' : 'idle';
  return 'off';
}
export const STATUS_COLOR = { working: 'var(--ok)', waiting: 'var(--attn)', attention: 'var(--err)', idle: 'var(--line-2)', off: 'var(--line-2)' };
export const STATUS_LABEL = { working: 'Working', waiting: 'Needs you', attention: 'Stopped', idle: 'Ready', off: 'Not running' };

/**
 * Roles in flow order: start from roles nobody hands off to (in creation order), follow links breadth-first;
 * roles in a pure loop or unlinked come after, in creation order. Every role appears exactly once.
 */
export function flowOrder(nodeIds, links) {
  const ids = new Set(nodeIds);
  const ls = links.filter((l) => ids.has(l.from) && ids.has(l.to) && l.from !== l.to);
  const hasIn = new Set(ls.map((l) => l.to));
  const out = [];
  const seen = new Set();
  const walk = (start) => {
    const q = [start];
    while (q.length) {
      const id = q.shift();
      if (seen.has(id)) continue;
      seen.add(id);
      out.push(id);
      for (const l of ls) if (l.from === id && !seen.has(l.to)) q.push(l.to);
    }
  };
  for (const id of nodeIds) if (!hasIn.has(id)) walk(id);
  for (const id of nodeIds) walk(id); // loops / leftovers
  return out;
}

/** One page of tiles: { ids, page, pages } (page clamped). */
export function tilePage(order, size, page) {
  const pages = Math.max(1, Math.ceil(order.length / size));
  const p = Math.min(Math.max(0, page), pages - 1);
  return { ids: order.slice(p * size, p * size + size), page: p, pages };
}

/** Where the line from a rect's centre towards (tx, ty) leaves the rect. rect: { x, y, w, h } */
export function exitPoint(rect, tx, ty) {
  const cx = rect.x + rect.w / 2;
  const cy = rect.y + rect.h / 2;
  const dx = tx - cx;
  const dy = ty - cy;
  if (dx === 0 && dy === 0) return { x: cx, y: cy };
  const sx = dx ? rect.w / 2 / Math.abs(dx) : Infinity;
  const sy = dy ? rect.h / 2 / Math.abs(dy) : Infinity;
  const t = Math.min(sx, sy);
  return { x: cx + dx * t, y: cy + dy * t };
}

/** A link between two panels: a straight line from edge to edge, plus its midpoint. */
export function linkGeometry(a, b, gap = 6, side = 0) {
  let p1 = exitPoint(a, b.x + b.w / 2, b.y + b.h / 2);
  let p2 = exitPoint(b, a.x + a.w / 2, a.y + a.h / 2);
  const len = Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1;
  const ux = (p2.x - p1.x) / len;
  const uy = (p2.y - p1.y) / len;
  if (side) {
    // two links between the same pair (A→B and B→A): shift each to its own side so both stay visible
    const nx = -uy * side, ny = ux * side;
    p1 = { x: p1.x + nx, y: p1.y + ny };
    p2 = { x: p2.x + nx, y: p2.y + ny };
  }
  const s = { x: p1.x + ux * gap, y: p1.y + uy * gap };
  const e = { x: p2.x - ux * gap, y: p2.y - uy * gap };
  const r = (n) => Math.round(n * 10) / 10;
  return {
    d: `M${r(s.x)} ${r(s.y)} L${r(e.x)} ${r(e.y)}`,
    start: s,
    end: e,
    mid: { x: (s.x + e.x) / 2, y: (s.y + e.y) / 2 },
    angle: (Math.atan2(uy, ux) * 180) / Math.PI,
  };
}

export const BAR = { w: 260, h: 48 };
export const WIN = { w: 540, h: 380 };

/** Default spot for a role that was never placed on the Board: a loose grid. */
export function boardPos(i) {
  return { x: 60 + (i % 3) * 600, y: 60 + Math.floor(i / 3) * 460 };
}

/**
 * Is the session showing a question right now (permission prompt, a choice, y/n)? Yeacrew then never types
 * into it — keys would answer the question. `screen` = recent terminal output.
 */
export function looksLikeQuestion(screen) {
  const t = stripAnsi(screen).slice(-2500).toLowerCase();
  const flat = t.replace(/\s+/g, ' ');
  return (
    /❯ ?1\. /.test(flat) ||
    flat.includes('esc to cancel') ||
    flat.includes('enter to confirm') ||
    flat.includes('do you want to ') ||
    /\(y\/n\)/.test(flat)
  );
}

/** Auto-talk defaults and the gate every automatic action passes. A round = one automatic delivery (handoff or team post). */
export const AUTOTALK = { maxRounds: 30, tokenCap: 100_000 };

/** at: { on, paused, rounds, maxRounds, tokenCap, tokenStart, daily }; used = the project's tokens today.
 *  daily (crews) takes the place of tokenCap: the limit is for the whole day, however often it is started. */
export function autoTalkGate(at, used) {
  if (!at?.on) return { ok: false, reason: 'off' };
  if (at.paused) return { ok: false, reason: 'paused' };
  if (at.rounds >= at.maxRounds) return { ok: false, reason: 'rounds' };
  if (at.daily) return used >= at.daily ? { ok: false, reason: 'day' } : { ok: true, reason: '' };
  if (used - at.tokenStart >= at.tokenCap) return { ok: false, reason: 'tokens' };
  return { ok: true, reason: '' };
}

/**
 * A sender just finished a turn (busy → idle). Ask it for a handoff when it has auto links out, wrote no new
 * note during the turn, isn't showing a question, and wasn't already asked for this turn.
 */
export function shouldAskForHandoff({ wasBusy, idleNow, autoOut, sizesAtStart, sizesNow, asking, alreadyAsked, afterAsk = false }) {
  // afterAsk: this turn was the answer to our own request — never ask twice in a row (no nagging loops)
  if (!wasBusy || !idleNow || asking || alreadyAsked || afterAsk || !autoOut.length) return false;
  return autoOut.every((id) => (sizesNow[id] ?? 0) <= (sizesAtStart[id] ?? 0));
}

/** "1 role", "3 roles" */
export const plural = (n, word) => `${n} ${word}${n === 1 ? '' : 's'}`;

/** Index of the tab to show after closing tab `i` (or -1 when none left). */
export function nextTabIndex(i, remaining) {
  return remaining === 0 ? -1 : Math.min(i, remaining - 1);
}

export function ago(ms, now = Date.now()) {
  const s = (now - ms) / 1000;
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}d ago`;
  return new Date(ms).toLocaleDateString();
}

export function bytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

// ---------- teams: several sessions in one role ----------
export const MAX_TEAM = 4;
export const isTeam = (node) => (node?.team ?? 0) > 1;
export const teamSize = (node) => Math.max(1, node?.team ?? 1);

/** "Creative 1" (lead) … "Creative 4". */
export function memberName(node, i) {
  return `${node.label} ${i + 1}`;
}

/** Member ids still in the role (archived/unlinked ones dropped), lead first. */
export function teamMembers(node, visibleIds) {
  if (!isTeam(node)) return [];
  const ok = new Set(visibleIds);
  return (node.members ?? []).filter((m) => ok.has(m));
}

/** The session that speaks for the role (gets handoffs, shows on the bar): the lead, or the newest session. */
export function activeSessionId(node, visibleIds) {
  if (isTeam(node)) {
    const m = teamMembers(node, visibleIds);
    if (m.length) return m[0];
  }
  return visibleIds.at(-1) ?? null;
}

/** Which member a session is: { index, name, lead } or null. */
export function memberOf(node, sessionId) {
  const i = isTeam(node) ? (node.members ?? []).indexOf(sessionId) : -1;
  return i < 0 ? null : { index: i, name: memberName(node, i), lead: i === 0 };
}

/** System-prompt section for one team member. */
export function teamPrompt(node, index, channelPath) {
  const size = teamSize(node);
  const me = memberName(node, index);
  const names = Array.from({ length: size }, (_, i) => memberName(node, i));
  const lead = names[0];
  const post = `append to ${channelPath} (never overwrite it) an entry that starts with a line "## <YYYY-MM-DD HH:MM UTC> · from ${me}", then your message (use ### or smaller for headings inside it)`;
  const lines = [`Team (Yeacrew): the "${node.label}" role is a team of ${size} Claude sessions: ${names.join(', ')}. You are ${me}${index === 0 ? ', the team lead' : `; ${lead} leads`}.`];
  if (index === 0)
    lines.push(
      `- Split the role's work between yourself and your teammates. To give them tasks or reply, ${post}. Address teammates by name.`,
      '- Teammates post their results to the same file; new posts are delivered to you as messages.',
      `- Only you talk to other roles: when the team's work is done, you write the handoff (see "Handoffs" below).`,
      '- Keep the team small and focused: few, clear posts. Stop discussing once the work is good enough.',
    );
  else
    lines.push(
      `- ${lead} posts tasks in the team channel; they are delivered to you as messages. Do your part.`,
      `- When you finish a task (or need something), ${post}. Keep posts short: result, files changed, open questions.`,
      `- Do not write handoffs to other roles and do not start work nobody asked for — ${lead} coordinates.`,
    );
  lines.push(`- ${BRIEF_HOW}`, `- ${APPEND_HOW}`, `- ${FILES_HOW}`);
  return lines.join('\n');
}

/** Split a handoff file or team channel into entries at "## " heading lines. */
export function parseEntries(text) {
  const out = [];
  if (!text) return out;
  const enc = new TextEncoder();
  let offset = 0;
  let cur = null;
  const lines = text.split(/(?<=\n)/);
  // entries start at "## … · from …" headings; plain "## " lines inside a post are just text,
  // unless the file has no such headings at all (older notes)
  const FROM = /^## .*·\s*from\s+\S/i;
  const strict = lines.some((l) => FROM.test(l));
  for (const line of lines) {
    if (strict ? FROM.test(line) : line.startsWith('## ')) {
      if (cur) out.push(cur);
      const head = line.slice(3).trim();
      const m = head.match(/^(.*?)\s*·\s*from\s+(.+)$/i);
      cur = { offset, head, time: (m ? m[1] : head).trim(), author: m ? m[2].trim() : '', body: '' };
    } else if (cur) cur.body += line;
    else if (line.trim()) cur = { offset, head: '', time: '', author: '', body: line };
    offset += enc.encode(line).length;
  }
  if (cur) out.push(cur);
  for (let i = 0; i < out.length; i++) {
    out[i].end = i + 1 < out.length ? out[i + 1].offset : offset;
    out[i].body = out[i].body.trim();
  }
  return out;
}

/** Best-effort timestamp of an entry heading ("2026-12-18 21:04 UTC", ISO, …) → ms or null. */
export function parseStamp(time) {
  if (!time) return null;
  const m = time.match(/(\d{4}-\d{2}-\d{2})[ T](\d{1,2}:\d{2}(?::\d{2})?)\s*(UTC|Z|[+-]\d{2}:?\d{2})?/i);
  if (!m) return null;
  // no zone written: agents take the time from `date -u`, so read it as UTC (Yeacrew's own notes say UTC too)
  const tz = !m[3] || /utc|z/i.test(m[3]) ? 'Z' : m[3].length === 5 ? `${m[3].slice(0, 3)}:${m[3].slice(3)}` : m[3];
  const ms = Date.parse(`${m[1]}T${m[2].length === 4 ? '0' + m[2] : m[2]}${tz}`);
  return Number.isNaN(ms) ? null : ms;
}

/** Is this entry written by that member? (matches "Creative 2", case and spacing aside) */
const sameName = (a, b) => a.toLowerCase().replace(/\s+/g, ' ').trim() === b.toLowerCase().replace(/\s+/g, ' ').trim();

/**
 * What a member should get from the channel now. Members are woken only by the lead (or you); the lead by
 * anyone. Unread posts by others ride along as context. → { due: bool, entries: [...] }
 */
export function teamDue(entries, readOffset, node, index) {
  const me = memberName(node, index);
  const lead = memberName(node, 0);
  const fresh = entries.filter((e) => e.offset >= readOffset && !sameName(e.author, me));
  const wake = index === 0 ? fresh.length > 0 : fresh.some((e) => sameName(e.author, lead) || /^you\b/i.test(e.author));
  return { due: wake, entries: fresh };
}

/**
 * Team posts that may still be auto-delivered: agents' posts written since auto-talk started (base = channel size
 * then), plus anything you wrote. Older agent posts belong to finished work — reopening a team must not wake it.
 */
export function deliverableEntries(entries, base = 0) {
  return entries.filter((e) => e.offset >= base || /^you\b/i.test(e.author ?? ''));
}

/** One message delivering new team posts to a member. */
export function teamDeliveryMessage(me, entries, channelPath = '') {
  const body = entries.map((e) => `### ${e.author || 'someone'}${e.time ? ` (${e.time})` : ''}\n\n${clipNote(e.body, channelPath).text}`).join('\n\n');
  return `New posts in your team channel, ${me}:\n\n${body}\n\nContinue in your role. Post your result to the team channel when you're done.`;
}

/** Asked when a member finished a turn without posting. */
export function askTeamPostMessage(me, channelPath, left = '') {
  return `${left ? left + ' ' : ''}${me}: please post a short update to your team channel now — append to ${channelPath} an entry starting "## <YYYY-MM-DD HH:MM UTC> · from ${me}" with your result, files changed and open questions. If you have nothing new, don't post — just say so here in one line. ${BRIEF_HOW} ${APPEND_HOW}`;
}

/** Asked when the lead finished a turn without posting to the team or writing a handoff. */
export function askLeadMessage(me, channelPath, outgoing, left = '') {
  const next = outgoing.length
    ? `If the team's work is done, write the handoff for ${outgoing.map((o) => `"${o.toLabel}" (append to ${o.path})`).join(' and ')} starting "## <YYYY-MM-DD HH:MM UTC> · from ${me}".`
    : `If the team's work is done, summarise the result in the team channel and say it's finished.`;
  return `${left ? left + ' ' : ''}${me}: what's next for your team? Either post the next tasks to the team channel (append to ${channelPath}, starting "## <YYYY-MM-DD HH:MM UTC> · from ${me}"), or — ${next} ${BRIEF_HOW} ${APPEND_HOW}`;
}

// ---------- conversation: everything the sessions said to each other ----------
/**
 * conv: { links: [{ id, from, to, text, delivered }], teams: [{ nodeId, text }] } → items sorted by time.
 * seen(key) gives the time Yeacrew first saw an entry (for headings without a readable time).
 */
export function conversationItems(conv, labelOf, seen = () => null, isLive = () => false) {
  // Order: when Yeacrew first saw an entry (agents write their own heading times, often without a time zone);
  // entries first seen in the same read keep heading-time order, then file order.
  const items = [];
  // files are append-only, so inside one file time never goes backwards (a wrong heading can't jump ahead)
  const stamps = (entries) => {
    let last = -Infinity;
    return entries.map((e) => {
      const t = parseStamp(e.time);
      if (t == null) return null;
      last = Math.max(last, t);
      return last;
    });
  };
  for (const l of conv?.links ?? []) {
    const es = parseEntries(l.text);
    const st = stamps(es);
    es.forEach((e, i) => {
      const key = `l:${l.id}:${e.offset}`;
      items.push({ key, kind: 'handoff', from: l.from, to: l.to, fromLabel: labelOf(l.from), toLabel: labelOf(l.to), author: e.author || labelOf(l.from), time: e.time, body: e.body, stamp: st[i], at: seen(key), live: isLive(key), delivered: e.end <= l.delivered, linkId: l.id });
    });
  }
  for (const t of conv?.teams ?? []) {
    const es = parseEntries(t.text);
    const st = stamps(es);
    es.forEach((e, i) => {
      const key = `t:${t.nodeId}:${e.offset}`;
      items.push({ key, kind: 'team', role: t.nodeId, roleLabel: labelOf(t.nodeId), author: e.author || 'someone', time: e.time, body: e.body, stamp: st[i], at: seen(key), live: isLive(key) });
    });
  }
  const k = (v) => (v == null ? Infinity : v);
  return items
    .map((x, i) => ({ x, i }))
    .sort((a, b) => k(a.x.at) - k(b.x.at) || k(a.x.stamp) - k(b.x.stamp) || a.i - b.i)
    .map(({ x }) => ({ ...x, at: x.at ?? x.stamp }));
}

/** Minimal, safe markdown for chat bubbles: escapes HTML, then **bold**, `code`, # headings, - bullets. */
export function miniMarkdown(text) {
  const esc = (t) => t.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
  const inline = (t) =>
    esc(t)
      .replace(/`([^`\n]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
  return (text ?? '')
    .split('\n')
    .map((line) => {
      const h = line.match(/^#{1,6}\s+(.*)$/);
      if (h) return `<b class="h">${inline(h[1])}</b>`;
      const li = line.match(/^(\s*)[-*]\s+(.*)$/);
      if (li) return `${li[1]}• ${inline(li[2])}`;
      return inline(line);
    })
    .join('\n');
}

// ---------- long notes are clipped on delivery ----------
export const NOTE_MAX_LINES = 40;

/** A note over NOTE_MAX_LINES is delivered as its first part plus where to read the rest. */
export function clipNote(text, path = '', max = NOTE_MAX_LINES) {
  const t = (text ?? '').trim();
  const lines = t.split('\n');
  if (lines.length <= max) return { text: t, clipped: false };
  const head = lines.slice(0, max).join('\n');
  return { text: `${head}\n\n[… ${lines.length - max} more lines${path ? ` — the full note is in ${path}` : ''}. Read it only if you need it.]`, clipped: true };
}

export const isLongNote = (text) => (text ?? '').trim().split('\n').length > NOTE_MAX_LINES;

// ---------- attachments ----------
/** "file:///a/b%20c.png\nfile:///d" (copied or dropped files) → ['/a/b c.png', '/d']; null if not only file URIs. */
export function uriListToPaths(text) {
  const lines = (text ?? '').split(/\r?\n/).map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
  if (!lines.length || !lines.every((l) => l.startsWith('file://'))) return null;
  return lines.map((l) => {
    try {
      return decodeURIComponent(new URL(l).pathname).replace(/^\/(?=[A-Za-z]:\/)/, '');
    } catch {
      return decodeURIComponent(l.replace(/^file:\/\//, ''));
    }
  });
}

/** Paths as typed text for Claude Code: plain when safe, otherwise single-quoted; space-separated, trailing space. */
export function attachText(paths) {
  const q = (p) => isWinPath(p) ? (/\s|'/.test(p) ? `"${p}"` : p) : (/^[\w./~+@%:,=-]+$/.test(p) ? p : `'${p.replaceAll("'", "'\\''")}'`);
  return paths.length ? paths.map(q).join(' ') + ' ' : '';
}

// ---------- swimlanes ----------
/** One-line title for a lane card: the first real line of the body, markdown stripped. */
export function cardTitle(body, max = 90) {
  const line = (body ?? '').split('\n').map((l) => l.replace(/^#+\s*|^[-*•]\s+|\*\*|`/g, '').trim()).find(Boolean) ?? '';
  return line.length > max ? line.slice(0, max - 1) + '…' : line;
}

/** Lane order: the project's flow order, then roles that only appear in the conversation. */
export function laneOrder(flowIds, items) {
  const seen = new Set(flowIds);
  const extra = [];
  for (const it of items) for (const id of [it.from, it.to, it.role]) if (id && !seen.has(id)) seen.add(id), extra.push(id);
  return [...flowIds, ...extra];
}

/** "2026-12-19 00:12 UTC" — the time agents should write in their headings. */
export function utcStamp(d = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getUTCFullYear()}-${p(d.getUTCMonth() + 1)}-${p(d.getUTCDate())} ${p(d.getUTCHours())}:${p(d.getUTCMinutes())} UTC`;
}

/** Agents can't see the clock: every protocol message Yeacrew types ends with the current time. */
export function withNow(text, d = new Date()) {
  return `${text}\n\n(Time now: ${utcStamp(d)} — use it in "## …" headings.)`;
}

// ---------- Board links: right angles only, around windows, each on its own track ----------
const SIDES = ['left', 'right', 'top', 'bottom'];

function sidePort(r, side, m) {
  const cx = r.x + r.w / 2, cy = r.y + r.h / 2;
  if (side === 'left') return { s: { x: r.x, y: cy }, o: { x: r.x - m, y: cy }, dir: 'h' };
  if (side === 'right') return { s: { x: r.x + r.w, y: cy }, o: { x: r.x + r.w + m, y: cy }, dir: 'h' };
  if (side === 'top') return { s: { x: cx, y: r.y }, o: { x: cx, y: r.y - m }, dir: 'v' };
  return { s: { x: cx, y: r.y + r.h }, o: { x: cx, y: r.y + r.h + m }, dir: 'v' };
}

/** Does the axis-aligned segment pass through the inside of the box? (touching its edge is fine) */
function cutsBox(a, b, box) {
  if (a.y === b.y) {
    const y = a.y, x1 = Math.min(a.x, b.x), x2 = Math.max(a.x, b.x);
    return y > box.y && y < box.y + box.h && x2 > box.x && x1 < box.x + box.w;
  }
  const x = a.x, y1 = Math.min(a.y, b.y), y2 = Math.max(a.y, b.y);
  return x > box.x && x < box.x + box.w && y2 > box.y && y1 < box.y + box.h;
}

/** Tiny binary heap for A*. */
function heap() {
  const a = [];
  const up = (i) => {
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (a[p].f <= a[i].f) break;
      [a[p], a[i]] = [a[i], a[p]];
      i = p;
    }
  };
  const down = (i) => {
    for (;;) {
      const l = 2 * i + 1, r = l + 1;
      let m = i;
      if (l < a.length && a[l].f < a[m].f) m = l;
      if (r < a.length && a[r].f < a[m].f) m = r;
      if (m === i) break;
      [a[m], a[i]] = [a[i], a[m]];
      i = m;
    }
  };
  return {
    push(n) {
      a.push(n);
      up(a.length - 1);
    },
    pop() {
      const top = a[0];
      const last = a.pop();
      if (a.length) {
        a[0] = last;
        down(0);
      }
      return top;
    },
    get size() {
      return a.length;
    },
  };
}

/**
 * Shortest right-angled path from point p (leaving in direction pd) to q (arriving in direction qd), avoiding
 * boxes, on a sparse grid of box edges and corridor middles. Cost = length + bend penalty per turn.
 */
function orthoPath(p, pd, q, qd, boxes, bend) {
  const xsSet = new Set([p.x, q.x]), ysSet = new Set([p.y, q.y]);
  for (const b of boxes) {
    xsSet.add(b.x), xsSet.add(b.x + b.w), ysSet.add(b.y), ysSet.add(b.y + b.h);
  }
  const xs0 = [...xsSet].sort((a, b) => a - b), ys0 = [...ysSet].sort((a, b) => a - b);
  // corridor middles make lines run down the middle of gaps instead of hugging windows
  const mids = (v) => v.slice(1).map((x, i) => (x + v[i]) / 2);
  const xs = [...new Set([...xs0, ...mids(xs0)])].sort((a, b) => a - b);
  const ys = [...new Set([...ys0, ...mids(ys0)])].sort((a, b) => a - b);
  const inside = (x, y) => boxes.some((b) => x > b.x && x < b.x + b.w && y > b.y && y < b.y + b.h);
  const xi = new Map(xs.map((x, i) => [x, i])), yi = new Map(ys.map((y, i) => [y, i]));
  const W = xs.length;
  const id = (i, j, d) => (j * W + i) * 2 + (d === 'h' ? 0 : 1);
  const best = new Map();
  const h = heap();
  const si = xi.get(p.x), sj = yi.get(p.y), ti = xi.get(q.x), tj = yi.get(q.y);
  const H = (i, j) => Math.abs(xs[i] - q.x) + Math.abs(ys[j] - q.y);
  h.push({ i: si, j: sj, d: pd, g: 0, f: H(si, sj), prev: null });
  best.set(id(si, sj, pd), 0);
  while (h.size) {
    const n = h.pop();
    if (n.g > (best.get(id(n.i, n.j, n.d)) ?? Infinity)) continue;
    if (n.i === ti && n.j === tj) {
      const end = n.d === qd ? n : null;
      if (end || h.size === 0) {
        const pts = [];
        for (let c = n; c; c = c.prev) pts.push({ x: xs[c.i], y: ys[c.j] });
        return pts.reverse();
      }
      // arriving the wrong way: allowed, but costs a bend
      const g = n.g + bend;
      const k = id(n.i, n.j, qd);
      if (g < (best.get(k) ?? Infinity)) {
        best.set(k, g);
        h.push({ ...n, d: qd, g, f: g, prev: n.prev });
      }
      continue;
    }
    for (const [di, dj, d] of [[1, 0, 'h'], [-1, 0, 'h'], [0, 1, 'v'], [0, -1, 'v']]) {
      const i2 = n.i + di, j2 = n.j + dj;
      if (i2 < 0 || j2 < 0 || i2 >= W || j2 >= ys.length) continue;
      const a = { x: xs[n.i], y: ys[n.j] }, b = { x: xs[i2], y: ys[j2] };
      if ((inside(b.x, b.y) && !(i2 === ti && j2 === tj)) || boxes.some((bx) => cutsBox(a, b, bx))) continue;
      const g = n.g + Math.abs(b.x - a.x) + Math.abs(b.y - a.y) + (n.d && n.d !== d ? bend : 0);
      const k = id(i2, j2, d);
      if (g < (best.get(k) ?? Infinity)) {
        best.set(k, g);
        h.push({ i: i2, j: j2, d, g, f: g + H(i2, j2), prev: n });
      }
    }
  }
  return null;
}

/** Drop repeated and collinear points. */
export function simplifyPath(pts) {
  const out = [];
  for (const p of pts) {
    if (out.length && out.at(-1).x === p.x && out.at(-1).y === p.y) continue;
    if (out.length >= 2) {
      const a = out.at(-2), b = out.at(-1);
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y)) out.pop();
    }
    out.push(p);
  }
  return out;
}

/** SVG path with rounded corners through right-angled points. */
export function roundedPath(pts, radius = 10) {
  if (pts.length < 2) return '';
  const r1 = (n) => Math.round(n * 10) / 10;
  let d = `M${r1(pts[0].x)} ${r1(pts[0].y)}`;
  for (let i = 1; i < pts.length - 1; i++) {
    const a = pts[i - 1], b = pts[i], c = pts[i + 1];
    const lin = Math.hypot(b.x - a.x, b.y - a.y), lout = Math.hypot(c.x - b.x, c.y - b.y);
    const r = Math.min(radius, lin / 2, lout / 2);
    const p1 = { x: b.x - ((b.x - a.x) / (lin || 1)) * r, y: b.y - ((b.y - a.y) / (lin || 1)) * r };
    const p2 = { x: b.x + ((c.x - b.x) / (lout || 1)) * r, y: b.y + ((c.y - b.y) / (lout || 1)) * r };
    d += ` L${r1(p1.x)} ${r1(p1.y)} Q${r1(b.x)} ${r1(b.y)} ${r1(p2.x)} ${r1(p2.y)}`;
  }
  const e = pts.at(-1);
  return d + ` L${r1(e.x)} ${r1(e.y)}`;
}

/** The point halfway along a polyline (for the ⚡ tag and click target). */
export function midOfPath(pts) {
  const lens = pts.slice(1).map((p, i) => Math.hypot(p.x - pts[i].x, p.y - pts[i].y));
  let half = lens.reduce((a, b) => a + b, 0) / 2;
  for (let i = 0; i < lens.length; i++) {
    if (half <= lens[i]) {
      const t = lens[i] ? half / lens[i] : 0;
      return { x: pts[i].x + (pts[i + 1].x - pts[i].x) * t, y: pts[i].y + (pts[i + 1].y - pts[i].y) * t };
    }
    half -= lens[i];
  }
  return pts.at(-1);
}

/** Move overlapping parallel segments of different links apart, so every link keeps its own track. */
export function separateTracks(routes, gap = 9) {
  const segs = [];
  routes.forEach((pts, li) => {
    for (let k = 0; k < pts.length - 1; k++) {
      const a = pts[k], b = pts[k + 1];
      const hzt = a.y === b.y;
      segs.push({ li, k, hzt, c: hzt ? a.y : a.x, lo: hzt ? Math.min(a.x, b.x) : Math.min(a.y, b.y), hi: hzt ? Math.max(a.x, b.x) : Math.max(a.y, b.y) });
    }
  });
  const shifted = new Set();
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i];
    let n = 0;
    for (let j = 0; j < i; j++) {
      const t = segs[j];
      if (t.li === s.li || t.hzt !== s.hzt || Math.abs(t.c - s.c) > 1) continue;
      if (Math.min(t.hi, s.hi) - Math.max(t.lo, s.lo) > 4) n++;
    }
    if (!n || shifted.has(`${s.li}:${s.k}`)) continue;
    const off = gap * Math.ceil(n / 2) * (n % 2 ? 1 : -1);
    const pts = routes[s.li];
    // move the whole segment sideways; its neighbours are perpendicular, so they just stretch. A first or last
    // segment's outer point slides along its window's edge, so the line still touches the window.
    for (const idx of [s.k, s.k + 1]) {
      if (s.hzt) pts[idx].y += off;
      else pts[idx].x += off;
    }
    shifted.add(`${s.li}:${s.k}`);
  }
  return routes;
}

/**
 * Route every link around the windows. rects: { id: {x,y,w,h} }, links: [{ id, from, to }].
 * → { linkId: { pts, d, mid, end, angle } } (same shape the Board drew before, plus pts).
 */
export function routeLinks(rects, links, { margin = 18, bend = 60, gap = 9 } = {}) {
  const ids = Object.keys(rects);
  const boxes = Object.fromEntries(ids.map((id) => [id, { x: rects[id].x - margin, y: rects[id].y - margin, w: rects[id].w + 2 * margin, h: rects[id].h + 2 * margin }]));
  const raw = [];
  for (const l of links) {
    const a = rects[l.from], b = rects[l.to];
    if (!a || !b) continue;
    const others = ids.filter((id) => id !== l.from && id !== l.to).map((id) => boxes[id]);
    let best = null;
    for (const sa of SIDES)
      for (const sb of SIDES) {
        const pa = sidePort(a, sa, margin), pb = sidePort(b, sb, margin);
        // the stub leaves its own window outward; its own (and the target's) box only block the inside
        const own = [
          { x: a.x, y: a.y, w: a.w, h: a.h },
          { x: b.x, y: b.y, w: b.w, h: b.h },
        ];
        const mid = orthoPath(pa.o, pa.dir, pb.o, pb.dir, [...others, ...own], bend);
        if (!mid) continue;
        const pts = simplifyPath([pa.s, ...mid, pb.s]);
        let cost = 0;
        for (let i = 1; i < pts.length; i++) cost += Math.abs(pts[i].x - pts[i - 1].x) + Math.abs(pts[i].y - pts[i - 1].y);
        cost += (pts.length - 2) * bend;
        if (!best || cost < best.cost) best = { cost, pts };
      }
    if (!best) {
      // nothing found (windows overlap): an L-shape from centre to centre
      const ca = { x: a.x + a.w / 2, y: a.y + a.h / 2 }, cb = { x: b.x + b.w / 2, y: b.y + b.h / 2 };
      best = { pts: simplifyPath([ca, { x: cb.x, y: ca.y }, cb]) };
    }
    raw.push({ id: l.id, pts: best.pts.map((p) => ({ ...p })) });
  }
  separateTracks(raw.map((r) => r.pts), gap);
  const out = {};
  for (const r of raw) {
    const pts = simplifyPath(r.pts);
    const e = pts.at(-1), pe = pts.at(-2) ?? e;
    out[r.id] = { pts, d: roundedPath(pts), mid: midOfPath(pts), end: e, angle: (Math.atan2(e.y - pe.y, e.x - pe.x) * 180) / Math.PI };
  }
  return out;
}

// ---------- 1.4: chat box options → CLI args ----------
export const PERM_MODES = [
  { value: 'default', label: 'Ask', hint: 'Asks before edits and commands' },
  { value: 'acceptEdits', label: 'Accept edits', hint: 'Reads and edits files without asking; asks before other commands' },
  { value: 'auto', label: 'Auto', hint: 'A safety check approves routine actions; asks only for risky ones' },
  { value: 'plan', label: 'Plan', hint: 'Only reads and plans; changes nothing until you approve the plan' },
  { value: 'bypassPermissions', label: 'Bypass', hint: 'Never asks — runs everything. Risky' },
];
export const permLabel = (m) => PERM_MODES.find((x) => x.value === (m || 'default'))?.label ?? m;

/** Args for what was picked in the chat box (model / effort / mode); `defMode` = Settings' default mode. */
export function optArgs(opts, defMode = 'default') {
  const a = [];
  const o = opts ?? {};
  if (o.model) a.push('--model', o.model);
  if (o.effort) a.push('--effort', o.effort);
  const mode = o.mode || defMode;
  // always said out loud: without it Claude Code's terminal picks its own default, which can be 'auto'
  a.push('--permission-mode', mode || 'default');
  for (const d of o.addDirs ?? []) if (d) a.push('--add-dir', d);
  return a;
}

// ---------- 1.5: chats without a project ("New chat") ----------
/** CLI args for a brand-new chat outside any project. setup: { name, system, opts } */
export function looseChatArgs(sessionId, setup = {}, defMode = 'default') {
  const a = ['--session-id', sessionId];
  const name = (setup.name ?? '').trim();
  if (name) a.push('--name', name);
  const sys = (setup.system ?? '').trim();
  if (sys) a.push('--append-system-prompt', sys);
  return [...a, ...optArgs(setup.opts, defMode)];
}

/** Folders offered in "New chat": ones you used here first, then where recent sessions ran, then home. */
export function recentFolders(saved = [], history = [], home = '', max = 6) {
  const out = [];
  const add = (f) => {
    const n = norm(f ?? '');
    if (n && !out.includes(n)) out.push(n);
  };
  saved.forEach(add);
  [...history].sort((a, b) => (b.lastAt ?? 0) - (a.lastAt ?? 0)).forEach((h) => add(h.cwd));
  add(home);
  return out.slice(0, max);
}

/** Chat mode never shows Claude Code's own "trust this folder?" question, so Yeacrew asks once for folders
 *  that are neither home nor inside a project (and not okayed before). */
export function folderNeedsOk(cwd, home, roots = [], okayed = []) {
  const c = norm(cwd ?? '');
  if (!c) return false;
  if (c === norm(home ?? '') || inProject(c, roots)) return false;
  return !okayed.map(norm).includes(c);
}

/** "~/x/y" for display. */
export const tildePath = (p, home) => (home && p && (p === home || p.startsWith(home + '/') || (isWinPath(home) && p.startsWith(home + '\\'))) ? '~' + p.slice(home.length) : p ?? '');

// ---------- 1.4: split view ----------
export const LAYOUTS = ['one', 'cols', 'rows', 'grid'];
export const paneCount = (layout) => ({ one: 1, cols: 2, rows: 2, grid: 4 })[layout] ?? 1;

/** Saved split → valid split. */
export function cleanSplit(s) {
  const layout = LAYOUTS.includes(s?.layout) ? s.layout : 'one';
  const n = paneCount(layout);
  const panes = Array.from({ length: n }, (_, i) => (typeof s?.panes?.[i] === 'string' ? s.panes[i] : null));
  return { layout, panes, active: Math.min(Math.max(0, s?.active | 0), n - 1) };
}

/** Panes for a layout of n: keep what was shown, put `first` in front, fill the rest with other open sessions. */
export function fillPanes(prev, n, first, open) {
  const out = [];
  const add = (sid) => sid && !out.includes(sid) && out.length < n && out.push(sid);
  add(first);
  for (const s of prev ?? []) add(s);
  for (const s of open ?? []) add(s);
  while (out.length < n) out.push(null);
  return out;
}

/**
 * A tab dropped on an edge of the work area. Not split yet: the current session + the dropped one side by
 * side (left/right) or stacked (top/bottom). Split already: two panes grow to 2×2, a 2×2 replaces the pane
 * on that side.
 */
export function splitForDrop(split, current, dropped, zone) {
  const before = zone === 'left' || zone === 'top';
  const stacked = zone === 'top' || zone === 'bottom';
  if (!split || split.layout === 'one') {
    const pair = before ? [dropped, current] : [current, dropped];
    const panes = pair.filter((x, i, a) => x && a.indexOf(x) === i);
    while (panes.length < 2) panes.push(null);
    return { layout: stacked ? 'rows' : 'cols', panes, active: before ? 0 : 1 };
  }
  const panes = split.panes.map((p) => (p === dropped ? null : p));
  if (split.layout !== 'grid') {
    // grid order: 0 1 / 2 3. cols [a b] → a b / . . ; rows [a b] → a . / b .
    const g = split.layout === 'cols' ? [panes[0], panes[1], null, null] : [panes[0], null, panes[1], null];
    const pref = { left: [0, 2], right: [1, 3], top: [0, 1], bottom: [2, 3] }[zone] ?? [0, 1, 2, 3];
    const slot = pref.find((i) => !g[i]) ?? g.indexOf(null);
    g[slot < 0 ? pref[0] : slot] = dropped;
    return { layout: 'grid', panes: g, active: g.indexOf(dropped) };
  }
  const slot = { left: 0, top: 0, right: 1, bottom: 2 }[zone] ?? 0;
  panes[slot] = dropped;
  return { layout: 'grid', panes, active: slot };
}

/** "resets 14:00" / "resets Mon 09:00" for an epoch-seconds time. */
export function resetLabel(epochSec, now = Date.now()) {
  if (!epochSec) return '';
  const d = new Date(epochSec * 1000);
  const hm = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  const sameDay = new Date(now).toDateString() === d.toDateString();
  return sameDay ? hm : `${d.toLocaleDateString(undefined, { weekday: 'short' })} ${hm}`;
}
/** "in 2h 10m" */
export function untilLabel(epochSec, now = Date.now()) {
  const m = Math.max(0, Math.round((epochSec * 1000 - now) / 60000));
  return m >= 60 ? `in ${Math.floor(m / 60)}h ${m % 60}m` : `in ${m}m`;
}

// ---------- 1.6: Home "start a chat" ----------
/** "Morning thoughts" … by the hour (0–23). */
export function greeting(hour) {
  if (hour >= 5 && hour < 12) return 'Morning thoughts';
  if (hour >= 12 && hour < 18) return 'Afternoon thoughts';
  if (hour >= 18 && hour < 23) return 'Evening thoughts';
  return 'Late-night thoughts';
}

/**
 * Where you are in a plan-usage window: elapsed = share of the window that has passed (the tick on the bar),
 * tag = 'under' (below the pace) | 'on' (about on it) | 'ahead' (burning faster than time passes).
 */
export function paceOf(util, resetsAtSec, windowMs, now = Date.now()) {
  if (util == null || !resetsAtSec) return null;
  const left = resetsAtSec * 1000 - now;
  if (left <= 0) return null;
  const elapsed = Math.min(1, Math.max(0, 1 - left / windowMs));
  const d = util - elapsed;
  return { elapsed, tag: d > 0.08 ? 'ahead' : d < -0.08 ? 'under' : 'on' };
}
export const PACE_TEXT = { under: 'under pace', on: 'on track', ahead: 'ahead of pace' };
export const FIVE_H = 5 * 3600_000;
export const WEEK = 7 * 24 * 3600_000;

/** Items for the model / effort / permission pickers (New chat sheet and Home). models = Claude's list (may be empty). */
export function setupItems(models, model = '') {
  const items = models?.length
    ? models.map((m) => ({ value: m.value === 'default' ? '' : m.value, label: m.displayName ?? m.value, hint: m.description }))
    : NODE_MODELS.map((m) => ({ value: m.value, label: m.label }));
  const info = (models ?? []).find((m) => m.value === (model || 'default')) ?? null;
  const levels = info?.supportedEffortLevels ?? ['low', 'medium', 'high', 'xhigh', 'max'];
  return {
    models: items,
    modelLabel: items.find((m) => m.value === model)?.label ?? (model || 'Default'),
    efforts: [{ value: '', label: 'Default', hint: "The model's own default" }, ...levels.map((l) => ({ value: l, label: l[0].toUpperCase() + l.slice(1) }))],
    modes: PERM_MODES.filter((m) => m.value !== 'auto' || info?.supportsAutoMode !== false).map((m) => ({ ...m, value: m.value === 'default' ? '' : m.value })),
  };
}

// ---------- 1.8: live options, background agents, providers ----------
/** Role/subagent model choices from Claude Code's own live list (value 'default' → ''), keeping a saved value that is no longer listed. */
export function modelChoices(models, current = '', { withDefault = true } = {}) {
  const out = models?.length
    ? models.map((m) => ({ value: m.value === 'default' ? '' : m.value, label: m.displayName ?? m.value }))
    : NODE_MODELS.map((m) => ({ value: m.value, label: m.label }));
  if (!withDefault) return out.filter((m) => m.value !== '');
  if (!out.some((m) => m.value === '')) out.unshift({ value: '', label: 'Default' });
  if (current && !out.some((m) => m.value === current)) out.push({ value: current, label: current });
  return out;
}

/** Sessions Claude Code runs in the background (its newer background agents), newest first. */
export function backgroundAgents(live) {
  return (live ?? []).filter((l) => l.kind === 'background').sort((a, b) => (b.startedAt ?? 0) - (a.startedAt ?? 0));
}

/** Ready-made provider forms. Only addresses and key hints: nothing is sent anywhere until you test or use one. */
export const PROVIDER_PRESETS = [
  { kind: 'ollama', name: 'Ollama (local)', baseUrl: 'http://localhost:11434', keyHint: '', note: 'Runs models on this computer. Install Ollama, then `ollama pull` a model that can use tools.' },
  { kind: 'lmstudio', name: 'LM Studio (local)', baseUrl: 'http://localhost:1234', keyHint: '', note: 'Start the local server in LM Studio and load a model.' },
  { kind: 'openrouter', name: 'OpenRouter', baseUrl: 'https://openrouter.ai/api', keyHint: 'OPENROUTER_API_KEY', note: 'Many hosted models behind one key. Pick models that support tool use.' },
  { kind: 'litellm', name: 'LiteLLM proxy', baseUrl: 'http://localhost:4000', keyHint: 'LITELLM_API_KEY', note: 'A proxy that turns OpenAI, Gemini and others into the Anthropic format.' },
  { kind: 'custom', name: 'Custom (Anthropic-compatible)', baseUrl: '', keyHint: '', note: 'Any server that speaks the Anthropic Messages API.' },
];

/** A provider's models in the shape the pickers expect (no auto mode, no effort levels). */
export function providerModels(p) {
  return (p?.models ?? []).map((m) => ({ value: m, displayName: m, supportsAutoMode: false }));
}

/** "2.1.355 (Claude Code)" → "2.1.355" ('' if none). */
export const versionOf = (s) => String(s ?? '').match(/\d+(?:\.\d+)+/)?.[0] ?? '';
/** Is version a newer than b? (numeric, part by part; unknown → false) */
export function isNewer(a, b) {
  const x = versionOf(a).split('.').map(Number);
  const y = versionOf(b).split('.').map(Number);
  if (!versionOf(a) || !versionOf(b)) return false;
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
}

// ---------- 2.7.1: versions of one chat ----------
/**
 * Editing a sent message continues in a copy; the old chat stays as it was (h.replacedBy names the copy).
 * → { into: { oldId: newest id }, earlier: { newest id: [old ids, latest first] } }
 */
export function chatVersions(history) {
  const by = new Map(history.map((h) => [h.id, h]));
  const into = {};
  const earlier = {};
  for (const h of history) {
    const seen = new Set([h.id]);
    let at = h;
    while (at.replacedBy && by.has(at.replacedBy) && !seen.has(at.replacedBy)) seen.add((at = by.get(at.replacedBy)).id);
    if (at !== h) (into[h.id] = at.id), (earlier[at.id] ??= []).push(h);
  }
  for (const id in earlier) earlier[id] = earlier[id].sort((a, b) => (b.lastAt ?? 0) - (a.lastAt ?? 0)).map((h) => h.id);
  return { into, earlier };
}

// ---------- 1.7: sidebar chat groups ----------
/**
 * Chats (newest first) → groups for the sidebar: by 'folder' (where the chat ran) or by 'date'
 * (Today / Yesterday / This week / Older). query filters on title and folder. Groups are ordered by their newest chat.
 */
export function groupChats(chats, mode = 'folder', { home = '', now = Date.now(), query = '' } = {}) {
  const q = query.trim().toLowerCase();
  const list = [...chats]
    .filter((h) => !q || (h.title ?? '').toLowerCase().includes(q) || (h.cwd ?? '').toLowerCase().includes(q))
    .sort((a, b) => (b.lastAt ?? 0) - (a.lastAt ?? 0));
  const groups = new Map();
  const add = (key, label, hint, h) => {
    if (!groups.has(key)) groups.set(key, { key, label, hint, items: [] });
    groups.get(key).items.push(h);
  };
  const startOfDay = (t) => {
    const d = new Date(t);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  };
  const today = startOfDay(now);
  for (const h of list) {
    if (mode === 'date') {
      const t = h.lastAt ?? 0;
      if (t >= today) add('today', 'Today', '', h);
      else if (t >= today - 86400_000) add('yesterday', 'Yesterday', '', h);
      else if (t >= today - 6 * 86400_000) add('week', 'This week', '', h);
      else add('older', 'Older', '', h);
    } else {
      const c = norm(h.cwd ?? '');
      if (!c) add('', 'No folder', '', h);
      else if (c === norm(home)) add(c, '~ (home)', c, h);
      else add(c, baseName(c) || c, tildePath(c, home), h);
    }
  }
  return [...groups.values()];
}

/** First n of a group's items, unless it is expanded (or a filter is on). */
export const shownChats = (items, expanded, n = 8) => (expanded ? items : items.slice(0, n));

// ---------- 1.11: one readable line instead of a row of pills ----------
/** What a permission mode means, as you would say it. */
export const MODE_SAYS = {
  default: 'asks first',
  acceptEdits: 'edits without asking',
  auto: 'approves safe steps itself',
  plan: 'plans only',
  bypassPermissions: 'Runs everything without asking',
};

/**
 * A chat's settings as a short sentence: [{ key, text, tone }]. Model and permission are always said; everything
 * else only when it differs from normal or needs attention. "Runs everything" is always first and always marked.
 * `mode` is null while Claude Code has not said yet: then nothing is claimed about it.
 */
export function describeChat({ model = '', provider = '', effort = '', mode = null, ctx = null, budget = null } = {}) {
  const out = [];
  if (provider) out.push({ key: 'provider', text: provider, tone: 'accent' });
  if (model) out.push({ key: 'model', text: model, tone: '' });
  if (effort) out.push({ key: 'effort', text: `${effort} effort`, tone: '' });
  if (mode !== null) {
    const m = mode || 'default';
    const seg = { key: 'mode', text: MODE_SAYS[m] ?? permLabel(m), tone: m === 'bypassPermissions' ? 'bad' : '' };
    if (m === 'bypassPermissions') out.unshift(seg);
    else out.push(seg);
  }
  if (ctx?.max && ctx.pct >= 0.7) out.push({ key: 'usage', text: `memory ${Math.round(ctx.pct * 100)}% full`, tone: ctx.pct >= 0.85 ? 'warn' : '' });
  if (budget?.limit && budget.pct >= 0.7) out.push({ key: 'usage', text: `${Math.round(budget.pct * 100)}% of today's budget`, tone: budget.pct >= 1 ? 'bad' : 'warn' });
  return out;
}
