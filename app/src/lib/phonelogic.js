// What a phone is sent about a chat, and how it puts the pieces together (pure, tested).
// The Yeacrew window owns every chat; phones get a slimmed copy and then only what changed.
import { toolSummary, toolDiff, alwaysLabel } from './chatlogic.js';

const cap = (s, n) => (s && s.length > n ? `${s.slice(0, n)}\n… (${s.length - n} more characters)` : s ?? '');
const diffOf = (name, input, max) => {
  const d = toolDiff(name, input, max);
  return d && { lines: d.lines.map((l) => ({ t: l.t, s: l.s.slice(0, 400) })), more: d.more, added: d.added, removed: d.removed };
};

/** A chat item as the phone shows it: no image data, long output cut. */
export function slimItem(it) {
  if (it.kind === 'user') return { key: it.key, kind: 'user', text: cap(it.text, 20000), yeacrew: it.yeacrew ? { title: it.yeacrew.title, body: cap(it.yeacrew.body, 6000) } : null, images: it.images?.length ?? 0, queued: !!it.queued };
  if (it.kind === 'note') return { key: it.key, kind: 'note', text: it.text, tone: it.tone };
  return {
    key: it.key,
    kind: 'assistant',
    blocks: it.blocks
      .filter((b) => b.type !== 'thinking')
      .map((b) =>
        b.type === 'text'
          ? { type: 'text', text: b.text }
          : { type: 'tool', id: b.id, name: b.name, sum: cap(toolSummary(b.name, b.input), 2000), diff: diffOf(b.name, b.input, 40), result: b.result == null ? null : cap(b.result, 1500), isError: b.isError, done: b.done },
      ),
  };
}

/** A permission request. The command itself is never shortened: you approve what you read. */
export function slimPerm(p) {
  const plan = p.tool === 'ExitPlanMode' ? p.input?.plan ?? '' : null;
  return {
    requestId: p.requestId,
    tool: p.tool,
    what: plan === null && p.tool !== 'AskUserQuestion' ? toolSummary(p.tool, p.input) || JSON.stringify(p.input) : '',
    diff: diffOf(p.tool, p.input, 400),
    plan,
    questions: p.tool === 'AskUserQuestion' ? (p.input?.questions ?? []).map((q) => ({ question: q.question, multi: !!q.multiSelect, options: (q.options ?? []).map((o) => ({ label: o.label, hint: o.description ?? '' })) })) : null,
    always: alwaysLabel(p),
    note: p.description ?? '',
  };
}

/** Changes since the last time: `seen` (key → JSON, updated here) → { order, items }, or null when nothing changed. */
export function diffItems(seen, items) {
  const order = items.map((i) => i.key);
  const changed = [];
  for (const it of items) {
    const j = JSON.stringify(it);
    if (seen.get(it.key) === j) continue;
    seen.set(it.key, j);
    changed.push(it);
  }
  const keep = new Set(order);
  let gone = false;
  for (const k of [...seen.keys()]) if (!keep.has(k)) gone = seen.delete(k);
  return changed.length || gone ? { order, items: changed } : null;
}

/** The phone's side: put changes into the list it has. Returns null if it misses something (then it asks for all). */
export function mergeItems(have, change) {
  const by = new Map(have.map((i) => [i.key, i]));
  for (const i of change.items) by.set(i.key, i);
  const out = change.order.map((k) => by.get(k));
  return out.includes(undefined) ? null : out;
}

/** Home: what waits for you first (questions before unread replies, longest waiting first), then the rest by time. */
export function splitHome(chats) {
  const rank = { waiting: 0, replied: 1 };
  const needs = chats.filter((c) => c.state in rank).sort((a, b) => rank[a.state] - rank[b.state] || (a.since ?? 0) - (b.since ?? 0));
  const rest = chats.filter((c) => !(c.state in rank)).sort((a, b) => (b.state === 'working') - (a.state === 'working') || (b.time ?? 0) - (a.time ?? 0));
  return { needs, rest };
}

/** The last thing Claude said, for a card. */
export function lastWords(items, max = 220) {
  for (let i = items.length - 1; i >= 0; i--) {
    const it = items[i];
    if (it.kind !== 'assistant') continue;
    const t = it.blocks.filter((b) => b.type === 'text').at(-1)?.text;
    if (t) {
      const plain = t.replace(/```[\s\S]*?```/g, ' ').replace(/[*_`#>]/g, '').replace(/\s+/g, ' ').trim();
      return plain.length > max ? plain.slice(0, max - 1) + '…' : plain;
    }
  }
  return '';
}

// ---------- phone lock (chats followed in the Claude app) ----------
export const KEEP = [
  { value: 'manual', label: 'Until I lock it', long: 'until you lock it' },
  { value: 'hour', label: 'Until 1 hour without messages', long: 'until an hour passes without messages' },
  { value: 'ten', label: 'For 10 minutes', long: 'for ten minutes after the code' },
];
/** Which lock a chat belongs to: its project's, or the shared one for chats without a project. */
export const lockKey = (link) => link?.project.id ?? '_';
/** 'off' | 'starting' | 'locked' | 'open'. A chat whose check has not answered yet is never shown as safe. */
export function chatLock(tab, lock) {
  if (!tab?.follow || !tab.started || tab.exited) return 'off';
  const c = lock.chats[tab.sessionId];
  if (!c?.alive) return 'starting';
  return c.open ? 'open' : 'locked';
}
/** Messages from Yeacrew itself (handoffs …) wait while a followed chat is locked: the check would refuse them. */
export const holdBack = (tab, lock) => ['starting', 'locked'].includes(chatLock(tab, lock));
