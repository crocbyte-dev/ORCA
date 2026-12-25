// The phone's line to Yeacrew on the computer: one WebSocket that carries questions, answers and what changed.
import { mergeItems } from '../lib/phonelogic.js';

export const s = $state({
  link: 'connecting', // connecting | on | off (computer not reachable) | unpaired
  seen: 0, // when the computer last answered
  home: null,
  chat: null, // the open chat: everything chat.view gave, kept current
  admin: { ready: false, locked: false, root: false, visit: null },
  me: '', // this phone's id
  skew: 0, // computer's clock minus this phone's
  toast: null,
});

let ws = null;
let seq = 0;
let retry = 0;
let timer = null;
const waiting = new Map(); // id -> { resolve, reject, timer }
const listeners = new Map(); // event -> Set of functions
export function on(event, f) {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event).add(f);
  return () => listeners.get(event).delete(f);
}
const tell = (event, d) => listeners.get(event)?.forEach((f) => f(d));

let toastTimer;
export function toast(msg) {
  s.toast = String(msg?.message ?? msg);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (s.toast = null), 4500);
}

/** Ask the computer something. Nothing is queued while it is away: a tap never takes effect later by surprise. */
export function ask(m, a = {}) {
  return new Promise((resolve, reject) => {
    if (ws?.readyState !== 1) return reject(new Error('The computer is not reachable right now.'));
    const id = ++seq;
    waiting.set(id, { resolve, reject, timer: setTimeout(() => drop(id, 'The computer did not answer.'), 45_000) });
    ws.send(JSON.stringify({ id, m, a }));
  });
}
function drop(id, why) {
  const w = waiting.get(id);
  if (!w) return;
  waiting.delete(id);
  clearTimeout(w.timer);
  w.reject(new Error(why));
}

/** Like ask, but shows what went wrong, and asks you first where the computer wants a yes. */
export async function act(m, a = {}) {
  try {
    return { ok: true, value: await ask(m, a) };
  } catch (e) {
    const t = e.message;
    if (t.startsWith('CONFIRM:')) return confirm(t.slice(8)) ? act(m, { ...a, force: true }) : { ok: false };
    if (t !== 'admin' && t !== 'TERMINAL' && s.link !== 'unpaired') toast(t);
    return { ok: false, why: t };
  }
}

function setAdmin(v) {
  if (v?.visit) s.skew = v.visit.now - Date.now();
  if (v.me) s.me = v.me;
  s.admin = v;
}

export function connect() {
  clearTimeout(timer);
  if (ws && ws.readyState <= 1) return;
  const me = (ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`));
  const slow = setTimeout(() => me.close(), 8000);
  me.onopen = () => clearTimeout(slow);
  me.onmessage = (e) => {
    if (me !== ws) return;
    const d = JSON.parse(e.data);
    if (d.id) {
      const w = waiting.get(d.id);
      if (!w) return;
      waiting.delete(d.id);
      clearTimeout(w.timer);
      return 'err' in d ? w.reject(new Error(d.err)) : w.resolve(d.ok);
    }
    if (d.e === 'unpaired') {
      s.link = 'unpaired';
      s.home = s.chat = null;
    } else if (d.e === 'home') s.home = d.d;
    else if (d.e === 'admin') setAdmin(d.d);
    else if (d.e === 'resync') load();
    else if (d.e === 'chat') patch(d.d);
    tell(d.e, d.d);
  };
  me.onclose = () => {
    clearTimeout(slow);
    if (me !== ws) return;
    for (const id of [...waiting.keys()]) drop(id, 'The connection was lost. Check whether it went through.');
    if (s.link === 'unpaired') return;
    if (s.link === 'on') s.seen = Date.now();
    if (s.link !== 'connecting' || retry > 0) s.link = 'off';
    timer = setTimeout(connect, Math.min(10_000, 500 * 2 ** retry++));
  };
  // the first answer says whether this phone is known; only then is anything shown as connected
  me.addEventListener('open', async () => {
    try {
      setAdmin(await ask('admin.status'));
      s.link = 'on';
      retry = 0;
      load();
    } catch {
      // unpaired or cut off: handled above
    }
  });
}
export function reconnect() {
  retry = 0;
  s.link = 'connecting';
  connect();
}

async function load() {
  try {
    s.home = await ask('home');
    if (s.chat) await openChat(s.chat.id, s.chat.limit);
    tell('back');
  } catch (e) {
    toast(e);
  }
}

export async function openChat(id, limit = 120) {
  const v = await ask('chat.view', { id, limit });
  s.chat = { ...v, limit };
}
function patch({ id, top, change }) {
  if (s.chat?.id !== id) return;
  if (change) {
    const items = mergeItems(s.chat.items, change);
    if (!items) return openChat(id, s.chat.limit).catch(() => {});
    s.chat.items = items;
  }
  if (top) Object.assign(s.chat, top);
}

// while a chat is open: keep it coming (the computer stops sending after a minute without this)
setInterval(async () => {
  if (s.link !== 'on' || !s.chat || document.hidden) return;
  const id = s.chat.id;
  const live = await ask('chat.watch', { id }).catch(() => true);
  if (!live && s.chat?.id === id && s.chat.open) openChat(id, s.chat.limit).catch(() => {});
}, 25_000);
// a phone freezes pages in the background: check the line at once when you come back
document.addEventListener('visibilitychange', () => {
  if (document.hidden || s.link === 'unpaired') return;
  if (!ws || ws.readyState > 1) return reconnect();
  const me = ws;
  const t = setTimeout(() => me === ws && me.close(), 4000);
  ask('admin.status').then((v) => (clearTimeout(t), setAdmin(v), s.chat && openChat(s.chat.id, s.chat.limit).catch(() => {})), () => {});
});
addEventListener('online', () => s.link === 'off' && reconnect());

export async function pair(code) {
  const ua = navigator.userAgent;
  const name = /iPhone/.test(ua) ? 'iPhone' : /iPad/.test(ua) ? 'iPad' : (/Android [\d.]+; ([^;)]+)/.exec(ua)?.[1] ?? '').replace(/^K$/, '') || (/Android/.test(ua) ? 'Android phone' : 'Browser');
  const r = await fetch('/api/pair', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, name }) });
  if (!r.ok) throw new Error((await r.text()) || 'That did not work.');
  reconnect();
}
