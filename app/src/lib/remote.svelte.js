// The Yeacrew window's side of phone access. A phone never runs anything itself: it asks this window, which does it
// with the same functions its own buttons use, and tells the phones what changed. So both always show one state.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import {
  app, openSession, newChatInNode, startLooseChat, restartTab, setTabView, chatSay, chatAnswer, chatAnswerQuestion, interruptTab,
  chatSetModel, chatSetEffort, chatSetMode, closeTab, chatDot, markSeen, linkOf, historyOf, sessionTitle, sessionLook, projectLook,
  sessionBudget, providerById, recentFolders, roleStatus, visibleSessions, isEarlier, unreadTotal, newChatDefaults, NeedsOk,
} from './state.svelte.js';
import { providerModels, describeChat, setupItems, tildePath, baseName } from './logic.js';
import { newChat, fromHistory, chatSetup, suggestReplies, toolSummary } from './chatlogic.js';
import { slimItem, slimPerm, diffItems, lastWords } from './phonelogic.js';

const SHOW = 120; // messages a phone gets at first
const tabOf = (id) => app.tabs.find((t) => t.sessionId === id) ?? null;
const chatOf = (t) => (t?.view === 'chat' ? app.chats[t.termId] ?? null : null);
const since = {}; // session id -> when it began to wait for you

// ---------- home ----------
/** A chat that is too new to be in the history yet is called by its first message. */
function nameOf(id, chat, other) {
  const said = historyOf(id)?.title ?? chat?.items.find((i) => i.kind === 'user' && i.text)?.text ?? other ?? sessionTitle(id);
  return said.length > 90 ? said.slice(0, 89) + '…' : said;
}
function row(id, title, cwd, time) {
  const l = linkOf(id);
  const t = tabOf(id);
  const chat = chatOf(t);
  const state = chatDot(id) || 'off';
  if (state === 'waiting' || state === 'replied') since[id] ??= app.replied[id] || Date.now();
  else delete since[id];
  const p = chat?.perms[0];
  const what = state === 'waiting' ? (p ? (p.tool === 'AskUserQuestion' ? p.input?.questions?.[0]?.question : `${p.tool}: ${toolSummary(p.tool, p.input).slice(0, 300)}`) : 'Waiting for an answer in the terminal') : state === 'replied' && chat ? lastWords(chat.items) : '';
  return { id, title, cwd, time, state, what, since: since[id] ?? 0, open: !!t?.started && !t.exited, project: l?.project.name ?? '', role: l?.node.label ?? '', colour: sessionLook(id).colour };
}
function home() {
  const open = app.tabs.filter((t) => t.started && !t.exited);
  const seen = new Set(open.map((t) => t.sessionId));
  const recent = app.history.filter((h) => !seen.has(h.id) && !app.archived.has(h.id) && !isEarlier(h.id) && h.prompts > 0).slice(0, 60);
  const d = newChatDefaults();
  const s = setupItems(app.models, d.model ?? '');
  return {
    chats: [
      ...open.map((t) => row(t.sessionId, linkOf(t.sessionId) ? t.title : nameOf(t.sessionId, chatOf(t), t.title), t.cwd, historyOf(t.sessionId)?.lastAt ?? Date.now())),
      ...recent.map((h) => row(h.id, h.title, h.cwd, h.lastAt)),
    ],
    projects: app.projects.map((p) => ({
      id: p.id, name: p.name, root: p.root, colour: projectLook(p).colour, notes: unreadTotal(p.id), error: !!p.error,
      roles: p.nodes.map((n) => ({ id: n.id, label: n.label, state: roleStatus(n), chats: visibleSessions(n).map((x) => x.id) })),
    })),
    folders: recentFolders().map((f) => ({ path: f, label: f === app.home ? 'Home folder' : baseName(f) || f, hint: tildePath(f, app.home) })),
    start: { model: d.model ?? '', effort: d.effort ?? '', mode: d.mode ?? '', models: s.models, efforts: s.efforts, modes: s.modes, permMode: app.permMode },
    rate: app.rate ? $state.snapshot(app.rate) : null,
  };
}

// ---------- one chat ----------
function top(id) {
  const t = tabOf(id);
  const open = !!t?.started && !t.exited;
  const chat = chatOf(t);
  const l = linkOf(id);
  const prov = t?.provider ? providerById(t.provider) : null;
  const setup = open && chat ? chatSetup(t, chat, prov, prov ? providerModels(prov) : []) : { segments: [], sections: [] };
  const live = chat?.live ? Object.values(chat.live.blocks) : [];
  const last = chat?.items.at(-1);
  const text = last?.kind === 'assistant' ? last.blocks.filter((b) => b.type === 'text').map((b) => b.text).join('\n\n') : '';
  return {
    id,
    title: l ? `${l.node.label} · ${l.project.name}` : nameOf(id, chat),
    cwd: t?.cwd ?? historyOf(id)?.cwd ?? '',
    colour: sessionLook(id).colour,
    open,
    view: t && open ? t.view : 'chat',
    blocked: !!t?.blocked,
    busy: !!chat?.busy,
    thinking: live.some((b) => b.type === 'thinking'),
    live: live.filter((b) => b.type === 'text').map((b) => b.text).join(''),
    perms: (chat?.perms ?? []).map(slimPerm),
    todos: (chat?.todos ?? []).map((x) => ({ text: x.status === 'in_progress' ? x.activeForm ?? x.content : x.content, status: x.status })),
    replies: chat && !chat.busy && !chat.perms.length ? suggestReplies(text, chat.suggestion).slice(0, 4) : [],
    segments: [...setup.segments, ...describeChat({ budget: l ? sessionBudget(l.node, id) : null })],
    sections: setup.sections,
  };
}

const watched = new Map(); // session id -> { until, seen: Map, top: string, limit }
const items = (chat, limit) => chat.items.slice(-limit).map(slimItem);

async function view({ id, limit = SHOW }) {
  limit = Math.min(400, Math.max(20, limit | 0));
  const chat = chatOf(tabOf(id));
  const t = top(id);
  let list;
  if (chat) {
    list = items(chat, limit);
    const w = { until: Date.now() + 60_000, seen: new Map(), top: JSON.stringify(t), limit };
    diffItems(w.seen, list);
    watched.set(id, w);
    markSeen(id);
  } else list = items(fromHistory(newChat(), await invoke('chat_history', { sessionId: id, limit, until: null })), limit);
  return { ...t, items: list, more: list.length >= limit && limit < 400 };
}

function flush() {
  const now = Date.now();
  for (const [id, w] of watched) {
    if (now > w.until) {
      watched.delete(id);
      continue;
    }
    const chat = chatOf(tabOf(id));
    const t = top(id);
    const tj = JSON.stringify(t);
    const change = chat ? diffItems(w.seen, items(chat, w.limit)) : null;
    if (change || tj !== w.top) invoke('remote_push', { event: 'chat', data: { id, top: tj !== w.top ? t : null, change } }).catch(() => {});
    w.top = tj;
    if (app.replied[id]) markSeen(id); // you are reading it on the phone
  }
}

// ---------- what a phone can ask for ----------
const need = (id) => {
  const t = tabOf(id);
  if (!t?.started || t.exited) throw new Error('This chat is not running.');
  return t;
};
const permOf = (t, requestId) => {
  const p = chatOf(t)?.perms.find((x) => x.requestId === requestId);
  if (!p) throw new Error('Already answered.');
  return p;
};
const said = (ok) => {
  if (!ok) throw new Error('Already answered.');
};

const methods = {
  home: async () => home(),
  'chat.view': view,
  'chat.watch': async ({ id }) => {
    const w = watched.get(id);
    if (w) w.until = Date.now() + 60_000;
    return !!w;
  },
  // send = open it if needed, then say it
  'chat.send': async ({ id, text, files = [], force }) => {
    const t = tabOf(id);
    const first = { text, files };
    if (t?.started && !t.exited) {
      if (t.view !== 'chat') throw new Error('TERMINAL');
      if (t.blocked) throw new Error('Today’s budget for this chat is used up. Allow more in Yeacrew on the computer.');
      return void (await chatSay(t, text, files));
    }
    if (t) {
      t.view = 'chat';
      restartTab(t);
      t.first = first;
      return;
    }
    const h = historyOf(id);
    await openSession(id, h?.cwd ?? linkOf(id)?.project.root ?? app.home, undefined, { navigate: false, away: true, force, view: 'chat', first });
  },
  'chat.toChat': async ({ id, force }) => setTabView(need(id), 'chat', { away: true, force }),
  'chat.answer': async ({ id, requestId, decision, reason }) => {
    if (!['allow', 'always', 'deny'].includes(decision)) throw new Error('unknown answer');
    const t = need(id);
    said(await chatAnswer(t, permOf(t, requestId), decision, reason ?? ''));
  },
  'chat.answers': async ({ id, requestId, answers }) => {
    const t = need(id);
    said(await chatAnswerQuestion(t, permOf(t, requestId), answers));
  },
  'chat.stop': async ({ id }) => interruptTab(need(id)),
  'chat.seen': async ({ id }) => markSeen(id),
  'chat.set': async ({ id, key, value, force }) => {
    const t = need(id);
    if (key === 'model') chatSetModel(t, value);
    else if (key === 'effort') chatSetEffort(t, value);
    else if (key === 'mode') await chatSetMode(t, value, { away: true, force });
  },
  'chat.close': async ({ id, force }) => {
    const t = need(id);
    if (!force && ['working', 'waiting'].includes(chatDot(id))) throw new NeedsOk('It is busy or waiting for your answer. Stop it anyway? The conversation is kept.');
    closeTab(t);
  },
  'chat.new': async ({ projectId, nodeId, cwd, text, files = [], opts = {}, force }) => {
    const first = text?.trim() || files.length ? { text: text ?? '', files } : null;
    if (nodeId) {
      const p = app.projects.find((x) => x.id === projectId);
      const n = p?.nodes.find((x) => x.id === nodeId);
      if (!n) throw new Error('That role is gone.');
      return newChatInNode(p, n, { navigate: false, away: true, first });
    }
    if (opts.mode === 'bypassPermissions' && !force) throw new NeedsOk('Claude will run every command and edit without asking, also deleting files.');
    const id = await startLooseChat({ cwd, first: text, files, view: 'chat', opts, provider: '', away: true, force });
    if (!id) throw new Error('That folder does not exist on this computer.');
    return id;
  },
};

let lastHome = '';
let ticks = 0;
function tick() {
  flush();
  if (++ticks % 4) return;
  const h = JSON.stringify(home());
  if (h === lastHome) return;
  lastHome = h;
  invoke('remote_push', { event: 'home', data: JSON.parse(h) }).catch(() => {});
}

export async function loadRemote() {
  Object.assign(app.remote, await invoke('remote_status'));
  Object.assign(app.admin, await invoke('admin_status'));
  if (!app.remote.online) watched.clear();
}

listen('remote-call', async (e) => {
  const { id, method, args } = e.payload;
  let ok = true;
  let value = null;
  try {
    if (!methods[method]) throw new Error('unknown request');
    value = (await methods[method](args ?? {})) ?? null;
  } catch (x) {
    ok = false;
    value = `${x instanceof NeedsOk ? 'CONFIRM:' : ''}${x?.message ?? x}`;
  }
  invoke('remote_reply', { id, ok, value }).catch(() => {});
});
listen('remote-tick', tick); // comes from Rust while a phone is connected (a minimised window slows its own timers)
listen('remote-changed', () => loadRemote().catch(() => {}));
listen('admin-changed', () => loadRemote().catch(() => {}));
