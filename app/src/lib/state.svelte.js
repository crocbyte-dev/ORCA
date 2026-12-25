// App-wide state + all calls into the Rust side.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import * as L from './logic.js';
import * as C from './chatlogic.js';
import { wayOf } from './crews.js';
import { holdBack } from './phonelogic.js';
export { ago, bytes } from './logic.js';

export const app = $state({
  projects: [],
  share: { dir: null, connected: false, systems: [], report: null, busy: false }, // same chats on both systems
  history: [],
  versions: { into: {}, earlier: {} }, // which chats are older versions of another one
  live: [],
  tabs: [],
  activeTab: null, // termId
  scanning: true,
  toast: null,
  modal: null, // { kind, ...props, resolve }
  // ---- where you are
  page: 'projects', // 'projects' (home) | 'crews' | 'kit' | 'library' | 'project' | 'session' (an unlinked session in Focus) | 'settings' | 'split'
  settingsSection: 'appearance',
  sidebar: 'full', // 'full' | 'rail' (icons only, more room for the work)
  libFilter: 'all', // all | unlinked | archived
  mode: 'focus', // inside a project: 'focus' (one big session) | 'board' | 'talk' (what the sessions say to each other)
  tiles: 0, // Board: 0 = free board, 1 / 2 / 3 / 4 (2×2) = tiled in flow order
  tilePage: 0,
  selectedProject: null,
  selectedRole: null, // node id inside the selected project
  inspector: true,
  inspectorTab: 'role', // role | tokens | notes
  graph: null, // { projectId, positions, links, windows } of the selected project
  // ---- terminals
  slots: {}, // termId -> DOM element that shows that terminal right now (see termSlot)
  focusTerm: null, // termId that should have the keyboard
  asking: {}, // sessionId -> true while its screen shows a question / permission prompt
  // ---- handoffs & automation
  handoffs: {}, // projectId -> [{ id, from, to, path, size, delivered, unread }]
  teams: {}, // projectId -> [{ nodeId, path, size, read: { sessionId: offset } }] (team channels)
  conversation: null, // { projectId, items } for the Talk view
  homeGraphs: {}, // projectId -> graph, for the mini-maps on the home board
  memberView: {}, // nodeId -> member session shown in that team's window (default: the lead)
  replied: {}, // sessionId -> time it finished a reply you haven't looked at yet ("Needs you")
  chats: {}, // termId -> chat state (chatlogic.newChat) for sessions shown as Chat
  drafts: {}, // termId -> { text, files: [path] } the chat composer holds
  sessionView: 'chat', // how sessions open: 'chat' (Yeacrew's own view) | 'terminal'
  linkView: null, // { projectId, linkId } shown in the handoff panel
  sending: {}, // sessionId -> short label of what is waiting to be typed into that session
  autotalk: {}, // projectId -> { on, paused, rounds, maxRounds, tokenCap, tokenStart, reason }
  agentsEdit: null, // { project, node }
  switcher: null, // { mode: 'jump' | 'search', query }
  archived: new Set(), // session ids hidden from the Library and role lists (not deleted)
  templatePick: null, // project to apply a template to
  pollMs: 3000, // how often history / live status / handoffs are re-read
  termFont: 13,
  homeHero: true, // Home: the greeting + message box on top
  homeAnim: false, // Home: the crew at work under the message box
  homeView: 'cards', // Home: projects as 'cards' or on the 'map' you arrange yourself
  font: 'character', // logic.FONTS
  textSize: 1, // chat text, relative
  faces: 'chars', // how agents are shown: 'chars' | 'letters' | 'dots'
  motion: true, // animations anywhere in the app
  voiceTidy: true, // take "um" and repeated words out of spoken text
  talkView: 'time', // Talk: 'time' (a timeline) | 'lanes'
  theme: 'system', // system | soft | soft-light | midnight | graphite | abyss | nebula | daylight
  home: '', // user's home folder
  newChat: null, // the "New chat" sheet is open: { cwd? } (1.5)
  models: [], // last model list Claude Code reported (for pickers before a session runs)
  agentTypes: [], // Claude Code's built-in agent types (from its initialize answer)
  claudeInfo: null, // { version, at } of the last live-options refresh
  account: null, // claude auth status (shown in Settings; never stored)
  dark: true, // the theme on screen is a dark one
  looks: {}, // own colour / theme / character of chats, roles, projects: { 's:<session>' | 'r:<role>' | 'p:<project>': { accent, theme, face } }
  providers: [], // other AI servers: [{ id, name, kind, baseUrl, hasKey, models, defaultModel }]
  // ---- 2.7: crews, skills & rules (crew.svelte.js)
  crews: [], // your saved crews: [{ id, name, description, roles, links }]
  crewDraft: null, // the plan under the box on Home: { crew, way, daily }
  crewEdit: null, // the crew sheet: { crew, title, note, stage, save(crew), label }
  kit: null, // { skills, agents, synced, rules, folder, os }
  plugins: null,
  stage: null, // skills / agents from outside, waiting to be looked at: { id, source, items }
  scopeEdit: null, // skill whose "where is it used" sheet is open
  agentAdd: null, // agent being added to a crew
  found: [], // agents that appeared since you last looked
  // ---- 1.4
  split: { layout: 'one', panes: [], active: 0 }, // page 'split': up to 4 sessions side by side (panes hold sessionIds)
  rate: null, // { util5h, resetsAt, util7d, resets7d, at } newest plan-usage numbers any chat reported
  viewer: null, // { path } file shown in the file viewer
  permMode: 'default', // permission mode new sessions start in: default | acceptEdits | auto | plan | bypassPermissions
  dragTab: null, // termId of a tab being dragged from the tab strip
  remote: { enabled: false, running: false, error: '', port: 4747, online: 0, devices: [] }, // phone access (remote.rs)
  admin: { ready: false, locked: false, root: false, visit: null, log: [] }, // the admin password and the visit that is open
  phoneLock: { projects: {}, chats: {} }, // codes for chats followed in the Claude app (phonelock.rs)
  lockSetup: null, // { key, then } while a phone lock is being set up
  dropTarget: null, // what it is over: 'tab:<termId>:before|after' | 'zone:left|right|top|bottom|center' | 'pane:<i>'
});

// ---------- small persisted UI prefs (per machine, best effort) ----------
export function pref(key, fallback) {
  try {
    const v = localStorage.getItem(key);
    return v == null ? fallback : JSON.parse(v);
  } catch {
    return fallback;
  }
}
export function setPref(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {}
}

// ---------- terminal event routing ----------
const sinks = new Map(); // termId -> { data(str), exit(code) }
listen('pty-data', (e) => sinks.get(e.payload.id)?.data(e.payload.data));
listen('pty-exit', (e) => sinks.get(e.payload.id)?.exit(e.payload.code));

// chat sessions (stream-json): events go into that tab's chat state
listen('chat-event', (e) => {
  const { id, event } = e.payload;
  const chat = app.chats[id];
  if (!chat) return;
  const hint = C.applyEvent(chat, event);
  const tab = app.tabs.find((t) => t.termId === id);
  if (hint === 'init' && tab) begun.add(tab.sessionId);
  if (hint === 'done' && tab) {
    if (app.focusTerm !== id) app.replied = { ...app.replied, [tab.sessionId]: Date.now() };
    refreshHistory(); // tokens and handoffs right away
    ctl(id, C.ctxLine());
  }
  if (hint === 'init-done') {
    ctl(id, C.ctxLine());
    // a provider chat reports that provider's models: keep them out of Claude's own list
    if (!tab?.provider) takeClaudeOptions({ models: chat.models, agents: chat.agents });
  }
  if (hint === 'init' && tab?.fork && chat.sessionId && chat.sessionId !== tab.fork.from) adoptFork(tab, chat.sessionId);
  if (hint === 'rate' && chat.rate) {
    app.rate = { ...chat.rate, at: Date.now() };
    setPref('rate', app.rate);
  }
  if (hint === 'perm' && tab && app.focusTerm !== id) toast(`${tab.title}: asks permission — open it to answer.`);
});
listen('chat-exit', (e) => {
  const { id, code, stderr } = e.payload;
  const chat = app.chats[id];
  if (chat) {
    chat.busy = false;
    chat.perms = [];
    chat.items.push({ kind: 'note', key: `x${Date.now()}`, text: `Session ended${code ? ` (code ${code})` : ''}.${stderr?.trim() ? '\n' + stderr.trim().split('\n').slice(-3).join('\n') : ''}`, tone: code ? 'error' : 'muted' });
  }
  markExited(id, code);
});

const ctl = (termId, line) => invoke('chat_send', { id: termId, line }).catch(() => {});

export function attach(termId, handlers) {
  sinks.set(termId, handlers);
  return () => sinks.delete(termId);
}

// ---------- feedback ----------
let toastTimer;
export function toast(msg, isError = false) {
  app.toast = { msg: String(msg), isError };
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = null), isError ? 6000 : 2500);
}

/** Something a phone asked for needs a yes first: the phone shows the question and asks again with force. */
export class NeedsOk extends Error {}

/** Open a modal; resolves with the user's answer (or null on cancel). */
export function ask(props) {
  return new Promise((resolve) => {
    app.modal = { ...props, resolve: (v) => { app.modal = null; resolve(v); } };
  });
}

export async function call(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    toast(e, true);
    throw e;
  }
}

// ---------- data refresh ----------
export async function refreshProjects() {
  app.projects = await call('list_projects');
}

// ---------- same chats on both systems (share.rs) ----------
let sharing = null; // the sync that is running now
let shareTold = ''; // last problem shown, so it is not repeated on every sync
/** Chats with a tab running here: they are sent, but never written to. */
const openIds = () => app.tabs.filter((t) => t.started && !t.exited).map((t) => t.sessionId);
/** Never start a chat while its file may be being brought up to date. */
export const shareIdle = async () => {
  while (sharing) await sharing;
};

export async function loadShare() {
  Object.assign(app.share, await invoke('share_status'));
}

/** Called when skills, rules or crews arrived from the other system. */
export const onKit = new Set();

async function runShare(cmd, args) {
  await shareIdle();
  app.share.busy = true;
  const run = invoke(cmd, { ...args, open: openIds() });
  sharing = run.then(() => {}, () => {});
  try {
    const r = await run;
    app.share.connected = !!r;
    app.share.report = r;
    if (r?.kit?.received) onKit.forEach((f) => f());
    const told = r?.conflicts.length ? `${L.plural(r.conflicts.length, 'chat')} continued on both systems — pick a version in Settings › Both systems.` : r?.errors[0] ?? r?.kit?.notes[0] ?? '';
    if (told && told !== shareTold) toast(told, true);
    shareTold = told;
    return r;
  } catch (e) {
    app.share.connected = false;
    if (String(e) !== shareTold) toast(e, true);
    shareTold = String(e);
    return null;
  } finally {
    sharing = null;
    app.share.busy = false;
  }
}

/** Copy chats both ways (nothing happens while sharing is off). */
export async function syncShare() {
  if (!app.share.dir || sharing) return null;
  return runShare('share_sync', {});
}

export async function setShare(dir) {
  await shareIdle();
  Object.assign(app.share, await call('share_set', { dir }), { report: null });
  shareTold = '';
  await syncShare();
  await refreshProjects();
  await refreshHistory();
}

/** keep: 'mine' (this system's version) | 'shared' (the other one) */
export async function resolveShare(sessionId, keep) {
  const ok = await ask({
    kind: 'confirm',
    title: keep === 'mine' ? "Keep this system's version?" : "Use the other system's version?",
    message:
      keep === 'mine'
        ? "It becomes the shared version. The other system's version is moved to the \"replaced\" folder inside the shared folder."
        : "This system's version of the chat goes to the Trash and the other system's version takes its place.",
    confirm: keep === 'mine' ? 'Keep this one' : 'Use the other one',
  });
  if (!ok) return;
  await runShare('share_resolve', { sessionId, keep });
  await refreshHistory();
}

let polling = false;
export async function refreshHistory() {
  if (polling) return;
  polling = true;
  try {
    const [h, l, ho, tm] = await Promise.all([invoke('list_history'), invoke('list_live'), invoke('list_handoffs'), invoke('list_teams')]);
    app.history = h;
    app.versions = L.chatVersions(h);
    app.live = l;
    const teams = Object.fromEntries(tm.map((p) => [p.projectId, p.teams]));
    if (JSON.stringify(teams) !== JSON.stringify($state.snapshot(app.teams))) app.teams = teams;
    // only replace when changed, so the canvas doesn't rebuild every poll
    const next = Object.fromEntries(ho.map((p) => [p.projectId, p.links]));
    if (JSON.stringify(next) !== JSON.stringify($state.snapshot(app.handoffs))) app.handoffs = next;
    watchReplies();
    trackConversations();
    publishStatus();
    watchBudgets();
    watchTurns();
    autoDeliver();
    teamDeliver();
  } catch (e) {
    toast(e, true);
  } finally {
    app.scanning = false;
    polling = false;
  }
}

// ---------- unread replies: a session finished a turn and you haven't looked at it since ----------
const wasBusy = {};
function watchReplies() {
  let next = null;
  for (const l of app.live) {
    const busy = l.status === 'busy';
    if (wasBusy[l.sessionId] && !busy) (next ??= { ...app.replied })[l.sessionId] = Date.now();
    if (busy && app.replied[l.sessionId]) delete (next ??= { ...app.replied })[l.sessionId];
    wasBusy[l.sessionId] = busy;
  }
  // a session that stopped running has nothing waiting
  for (const sid of Object.keys(app.replied)) if (!app.live.some((l) => l.sessionId === sid)) delete (next ??= { ...app.replied })[sid];
  if (next) app.replied = next;
}

/** You looked at a session (opened it in Focus or clicked into its terminal). */
export function markSeen(sessionId) {
  if (!sessionId || !app.replied[sessionId]) return;
  const next = { ...app.replied };
  delete next[sessionId];
  app.replied = next;
}

// ---------- navigation ----------
export async function selectProject(id) {
  if (app.selectedProject !== id) {
    app.selectedProject = id;
    app.selectedRole = null;
    app.tilePage = 0;
  }
  setPref('selectedProject', id);
  await loadGraph();
}

/** Show a project (Focus or Board, whatever was used last). */
export async function openProject(id, mode = null) {
  app.page = 'project';
  if (mode) setMode(mode);
  await selectProject(id);
  if (!app.selectedRole) app.selectedRole = currentProject()?.nodes[0]?.id ?? null;
  rememberPlace();
}

export function goProjects() {
  app.page = 'projects';
  rememberPlace();
}

export function openSettings(section = null) {
  if (section) app.settingsSection = section;
  app.page = 'settings';
  rememberPlace();
}

export function toggleSidebar() {
  app.sidebar = app.sidebar === 'rail' ? 'full' : 'rail';
  setPref('sidebar', app.sidebar);
}

export function goCrews() {
  app.page = 'crews';
  rememberPlace();
}

export function goKit() {
  app.page = 'kit';
  rememberPlace();
}

export function goLibrary(filter = 'all') {
  app.page = 'library';
  app.libFilter = filter;
  rememberPlace();
}

export function setMode(mode) {
  app.mode = mode;
  setPref('mode', mode);
}

export function setTiles(n) {
  app.tiles = n;
  app.tilePage = 0;
  setPref('tiles', n);
}

/** Select a role; in Focus its active session is opened (resumed) as well. */
export async function selectRole(project, node, { open = app.mode === 'focus' } = {}) {
  app.page = 'project';
  await selectProject(project.id);
  app.selectedRole = node.id;
  app.inspectorTab = app.inspectorTab === 'notes' ? 'notes' : app.inspectorTab;
  rememberPlace();
  if (open) {
    if (L.isTeam(node)) await startTeam(project, node);
    else {
      const s = activeSession(node);
      if (s) await openSession(s.id, s.cwd);
    }
  }
}

export const currentProject = () => app.projects.find((p) => p.id === app.selectedProject) ?? null;
export const currentRole = () => currentProject()?.nodes.find((n) => n.id === app.selectedRole) ?? null;

function rememberPlace() {
  if (app.page === 'split') return setPref('place', { page: 'split', project: app.selectedProject, role: app.selectedRole, libFilter: app.libFilter });
  setPref('place', { page: app.page, project: app.selectedProject, role: app.selectedRole, libFilter: app.libFilter });
}

/** Restore where the user was (page, project, role, Focus/Board, tiles). */
export async function restorePlace() {
  app.mode = pref('mode', 'focus');
  app.tiles = pref('tiles', 0);
  app.inspector = pref('inspector', true);
  app.sidebar = pref('sidebar', 'full');
  const p = pref('place', null);
  if (p?.project && app.projects.some((x) => x.id === p.project)) {
    await selectProject(p.project);
    app.selectedRole = p.role && currentProject()?.nodes.some((n) => n.id === p.role) ? p.role : currentProject()?.nodes[0]?.id ?? null;
  }
  app.libFilter = p?.libFilter ?? 'all';
  app.split = L.cleanSplit(pref('split', null));
  app.page = p?.page === 'session' ? (app.selectedProject ? 'project' : 'projects') : p?.page ?? 'projects';
  if (app.page === 'split' && app.split.layout === 'one') app.page = app.selectedProject ? 'project' : 'projects';
  if (app.page === 'project' && !app.selectedProject) app.page = 'projects';
}

export function toggleInspector() {
  app.inspector = !app.inspector;
  setPref('inspector', app.inspector);
}

/** Svelte action: show terminal `termId` inside this element (terminals are moved, never restarted). */
export function termSlot(node, termId) {
  let cur = termId;
  const reg = (id) => {
    if (id) app.slots = { ...app.slots, [id]: node };
  };
  const unreg = (id) => {
    if (id && app.slots[id] === node) {
      const next = { ...app.slots };
      delete next[id];
      app.slots = next;
    }
  };
  reg(cur);
  return {
    update(id) {
      if (id === cur) return;
      unreg(cur);
      cur = id;
      reg(cur);
    },
    destroy() {
      unreg(cur);
    },
  };
}

/** Called by a terminal when its screen starts / stops showing a question. */
export function setAsking(sessionId, on) {
  if (!!app.asking[sessionId] === on) return;
  const next = { ...app.asking };
  if (on) next[sessionId] = true;
  else delete next[sessionId];
  app.asking = next;
}

/** Is this session asking you something? Its screen shows a question, or Claude Code itself says it's waiting
 *  (permission prompts set "status": "waiting" in ~/.claude/sessions). Nothing is ever typed into it then. */
export function isAsking(sessionId) {
  return !!sessionId && (!!app.asking[sessionId] || liveOf(sessionId)?.status === 'waiting');
}

/** Board status of a role (= border colour): working · waiting · attention · off. */
export function roleStatus(node) {
  if (L.isTeam(node)) {
    // a team shows its most urgent member: stopped > needs you > working > ready > off
    const st = teamMemberIds(node).map((sid) => sessionStatus(node, sid));
    for (const k of ['attention', 'waiting', 'working', 'idle']) if (st.includes(k)) return k;
    return 'off';
  }
  const sid = activeSession(node)?.id;
  return sid ? sessionStatus(node, sid) : 'off';
}

/** Status of one session of a role (a team member, usually). */
export function sessionStatus(node, sid) {
  const live = sid ? liveOf(sid) : null;
  const tab = sid ? app.tabs.find((t) => t.sessionId === sid) : null;
  return L.boardStatus({
    live: live?.status === 'busy' ? 'busy' : live ? 'idle' : null,
    blocked: !!node.budget && sessionBudget(node, sid).blocked,
    asking: sid ? isAsking(sid) : false,
    crashed: !!tab?.exited && tab.code != null && tab.code !== 0,
    replied: !!(sid && app.replied[sid]),
  });
}

export const projectSummary = (project) => L.projectSummary(project, liveOf);

export async function loadGraph() {
  const id = app.selectedProject;
  if (!id || !app.projects.some((p) => p.id === id)) {
    app.graph = null;
    return;
  }
  try {
    const g = await invoke('get_graph', { projectId: id });
    if (app.selectedProject === id) app.graph = { projectId: id, ...g };
  } catch (e) {
    app.graph = null;
    toast(e, true);
  }
}

export async function saveGraph(projectId, positions, links, windows) {
  const keep = app.graph?.projectId === projectId ? app.graph.windows : {};
  const graph = { positions, links, windows: windows ?? keep ?? {} };
  if (app.selectedProject === projectId) app.graph = { projectId, ...graph };
  await call('save_graph', { projectId, graph });
}

/** 'busy' (Claude working) | 'idle' (waiting for you) | 'stopped' */
export const nodeStatus = (node) => L.nodeStatus(node, liveOf);

// ---------- lookups ----------
export function liveOf(sessionId) {
  // a session shown as Chat: Yeacrew knows its state exactly from the stream
  const tab = app.tabs.find((t) => t.sessionId === sessionId && t.view === 'chat' && t.started && !t.exited);
  const chat = tab && app.chats[tab.termId];
  if (chat) return { sessionId, pid: 0, status: chat.perms.length ? 'waiting' : chat.busy ? 'busy' : 'idle', chat: true };
  return app.live.find((l) => l.sessionId === sessionId) ?? null;
}

// ---------- chat sessions ----------
/** Type a message into a session, whichever view it is in. */
export async function typeInto(tab, text) {
  if (tab.view === 'chat') return chatSay(tab, text);
  await invoke('pty_write', { id: tab.termId, data: L.paste(text) });
  await new Promise((r) => setTimeout(r, 200));
  await invoke('pty_write', { id: tab.termId, data: '\r' });
}

/** Send a chat message (with image / file attachments). */
export async function chatSay(tab, text, files = []) {
  const chat = app.chats[tab.termId];
  if (!chat) throw new Error('chat not running');
  const images = [];
  const others = [];
  for (const f of files) {
    if (C.isImagePath(f)) {
      try {
        images.push({ ...(await invoke('read_image', { path: f })), path: f });
      } catch (e) {
        toast(`${f}: ${e}`, true);
      }
    } else others.push(f);
  }
  const full = (text ?? '') + C.filesNote(others);
  if (!full.trim() && !images.length) return;
  await invoke('chat_send', { id: tab.termId, line: C.userLine(full, images) });
  C.addOwnMessage(chat, full, images);
  markSeen(tab.sessionId);
}

/** Take a request off the list before answering it: here and on a phone, only the first answer is sent. */
function takePerm(chat, perm) {
  if (!chat?.perms.some((p) => p.requestId === perm.requestId)) return false;
  chat.perms = chat.perms.filter((p) => p.requestId !== perm.requestId);
  return true;
}

/** Answer the oldest permission request of a chat. decision: allow | always | deny */
export async function chatAnswer(tab, perm, decision, reason = '') {
  const chat = app.chats[tab.termId];
  if (!takePerm(chat, perm)) return false;
  await invoke('chat_send', { id: tab.termId, line: C.permLine(perm, decision, reason) }).catch((e) => toast(e, true));
  return true;
}

export async function chatAnswerQuestion(tab, perm, answers) {
  const chat = app.chats[tab.termId];
  if (!takePerm(chat, perm)) return false;
  await invoke('chat_send', { id: tab.termId, line: C.answerLine(perm, answers) }).catch((e) => toast(e, true));
  return true;
}

/** Stop the reply in progress (Esc in a terminal, an interrupt in a chat). */
export function interruptTab(tab) {
  if (!tab?.started || tab.exited) return;
  if (tab.view === 'chat') invoke('chat_send', { id: tab.termId, line: C.interruptLine(`int-${Date.now()}`) }).catch(() => {});
  else invoke('pty_write', { id: tab.termId, data: '\x1b' }).catch(() => {});
}

/** Switch a session between Chat and Terminal (one process at a time; same session and history). */
export async function setTabView(tab, view, { away = false, force = false } = {}) {
  if (!tab || tab.view === view) return;
  if (!force && tab.started && !tab.exited && liveOf(tab.sessionId)?.status === 'busy') {
    if (away) throw new NeedsOk('It is replying right now. Switching cuts this reply off; the conversation is kept.');
    const ok = await ask({ kind: 'confirm', title: `Switch to ${view === 'chat' ? 'Chat' : 'Terminal'} now?`, message: 'The session is replying right now. Switching restarts it in the other view, which cuts this reply off. The conversation itself is kept.', confirm: 'Switch' });
    if (!ok) return;
  }
  if (tab.follow) {
    tab.follow = false; // only the terminal can be followed
    toast('No longer followed on your phone.');
  }
  tab.view = view;
  if (tab.started) restartTab(tab);
}

export const refreshPhoneLock = async () => (app.phoneLock = await invoke('phone_lock_status').catch(() => app.phoneLock));

export function historyOf(sessionId) {
  return app.history.find((h) => h.id === sessionId) ?? null;
}

/** { project, node } this chat is linked to, or null. */
export const linkOf = (sessionId) => L.findLink(app.projects, sessionId);

/** Guess a project for an unlinked chat from its title (just a hint). */
export const suggestProject = (item) => L.suggestProject(app.projects, item);

export function sessionTitle(sessionId) {
  return historyOf(sessionId)?.title ?? 'New chat (no messages yet)';
}

// ---------- projects / nodes ----------
export async function addProject() {
  const root = await invoke('pick_folder');
  if (!root) return;
  const meta = await call('add_project', { root, name: null });
  await refreshProjects();
  await openProject(meta.id, 'board');
}

export async function removeProject(project) {
  const ok = await ask({
    kind: 'confirm',
    title: `Remove "${project.name}" from Yeacrew?`,
    message: 'Yeacrew forgets this project. Its folder, its .sandbox settings and all sessions stay on disk; adding the folder again restores it.',
    confirm: 'Remove',
  });
  if (!ok) return;
  await call('remove_project', { id: project.id });
  await refreshProjects();
  if (app.selectedProject === project.id) {
    app.selectedProject = null;
    app.selectedRole = null;
    goProjects();
  }
}

export async function addNode(project) {
  const label = await ask({ kind: 'input', title: `New role in ${project.name}`, placeholder: 'e.g. Main, Dev, Test', confirm: 'Add role' });
  if (!label) return;
  const node = await call('add_node', { projectId: project.id, label, launchCwd: null });
  await refreshProjects();
  if (app.selectedProject === project.id) app.selectedRole = node.id;
}

export async function renameNode(project, node) {
  const label = await ask({ kind: 'input', title: 'Rename role', value: node.label, confirm: 'Rename' });
  if (!label || label === node.label) return;
  await call('rename_node', { projectId: project.id, nodeId: node.id, label });
  await refreshProjects();
}

export async function deleteNode(project, node) {
  const ok = await ask({
    kind: 'confirm',
    title: `Delete the role "${node.label}"?`,
    message: `Its ${node.sessions.length} session(s) are not deleted — they move to the Library as unlinked.`,
    confirm: 'Delete role',
  });
  if (!ok) return;
  await call('delete_node', { projectId: project.id, nodeId: node.id });
  await refreshProjects();
  if (app.selectedRole === node.id) app.selectedRole = currentProject()?.nodes[0]?.id ?? null;
  await loadGraph();
}

export async function linkSession({ projectId, nodeId, newLabel, sessionId, cwd }) {
  await call('link_session', { projectId, nodeId: nodeId ?? null, newLabel: newLabel ?? null, sessionId, cwd });
  await refreshProjects();
}

export async function unlinkSession(project, node, sessionId) {
  await call('unlink_session', { projectId: project.id, nodeId: node.id, sessionId });
  await refreshProjects();
}

/** Ask where to link a history chat (optionally with a project preselected). */
export async function chooseLink(item, projectId = null) {
  if (!app.projects.length) {
    toast('Add a project first (＋ New Project in the sidebar).', true);
    return;
  }
  const res = await ask({ kind: 'link', item, projectId: projectId ?? linkOf(item.id)?.project.id ?? suggestProject(item)?.id ?? app.projects[0].id });
  if (!res) return;
  // chats with no messages have no recorded folder; fall back to the project root
  const root = app.projects.find((p) => p.id === res.projectId)?.root;
  await linkSession({ ...res, sessionId: item.id, cwd: item.cwd ?? root });
}

// ---------- tabs ----------
let termSeq = 0;
const newTermId = () => `t${Date.now().toString(36)}${termSeq++}`;

function tabTitle(sessionId, fallback) {
  const l = linkOf(sessionId);
  return l ? `${l.node.label} · ${l.project.name}` : fallback ?? sessionTitle(sessionId);
}

/**
 * Open (resume) a session, or show it if it's already open. navigate=false starts it where it is
 * (Board windows, background deliveries) without switching what you're looking at.
 */
export async function openSession(sessionId, cwd, title, { navigate = true, away = false, force = false, view = undefined, first = null } = {}) {
  const existing = app.tabs.find((t) => t.sessionId === sessionId);
  if (existing) return activateTab(existing, { navigate });
  const link = linkOf(sessionId);
  if (link && !(await allowedByBudget(link.project, link.node, away))) return;
  const live = liveOf(sessionId);
  if (live && away && !force) throw new NeedsOk('This chat is running in another terminal on the computer. Opening it here too can mix it up.');
  if (live && !force) {
    const ok = await ask({
      kind: 'confirm',
      title: 'This session is running elsewhere',
      message: `It is open in another terminal (pid ${live.pid}). Opening it here too means two programs write the same session, which can mix it up. Close it there first, or open anyway.`,
      confirm: 'Open anyway',
    });
    if (!ok) return;
  }
  await shareIdle();
  const tab = makeTab(sessionId, cwd, title ?? tabTitle(sessionId), view);
  tab.started = true;
  tab.first = first;
  app.tabs.push(tab);
  place(tab.termId, navigate);
}

/** Every chat of a node launches with the node's model and subagents. */
const nodeExtras = (sessionId) => {
  const node = linkOf(sessionId)?.node;
  return L.nodeLaunchArgs(node, node ? L.memberOf(node, sessionId)?.index ?? null : null);
};
const begun = new Set(); // conversations that began in this window: known here before the history notices their file
/** Resume args of a tab: the role's model / subagents, then what was picked in the chat box (model, effort, mode). */
const resumeArgs = (sessionId, opts = null) => L.resumeArgs(sessionId, begun.has(sessionId) || !!historyOf(sessionId), [...nodeExtras(sessionId), ...L.optArgs(opts, app.permMode)]);
const argsOf = (tab) => resumeArgs(tab.sessionId, tab.opts);

// ---- a crew's way of working belongs to the roles it was started with (kept on this computer, never in a crew file)
/** { way, nodes: [role ids] } of a project that has a crew, or null. */
export const crewOf = (projectId) => pref(`crew:${projectId}`, null);
const wayOpts = (projectId, nodeId) => {
  const c = projectId && crewOf(projectId);
  return c?.nodes.includes(nodeId) ? { mode: wayOf(c.way).mode } : {};
};

function makeTab(sessionId, cwd, title, view = app.sessionView, opts = null) {
  if (!opts) {
    const l = linkOf(sessionId);
    opts = wayOpts(l?.project.id, l?.node.id);
  }
  return { termId: newTermId(), sessionId, cwd, args: resumeArgs(sessionId, opts), title, view, opts, exited: false, code: null, started: false, provider: pref('sessionProvider', {})[sessionId] ?? null };
}

/** Start a fresh session in a role; its instructions become part of the session's system prompt. */
export async function newChatInNode(project, node, { navigate = true, member = null, away = false, first = null, view = away ? 'chat' : app.sessionView } = {}) {
  if (!(await allowedByBudget(project, node, away))) return;
  const sessionId = crypto.randomUUID();
  const role = (await call('get_role', { projectId: project.id, nodeId: node.id })).trim();
  const before = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? node;
  // in a team, a new session takes the given seat, or the first free one
  let seat = null;
  if (L.isTeam(before)) {
    const taken = teamMemberIds(before);
    seat = member ?? (taken.length < L.teamSize(before) ? taken.length : null);
  }
  const info = seat === null || seat === 0 ? await handoffInfoFor(project, node) : '';
  await linkSession({ projectId: project.id, nodeId: node.id, sessionId, cwd: node.launchCwd });
  let teamInfo = '';
  let name = node.label;
  if (seat !== null) {
    const members = [...teamMemberIds(before)];
    members[seat] = sessionId;
    await call('set_members', { projectId: project.id, nodeId: node.id, members: members.filter(Boolean) });
    await refreshProjects();
    const chan = await call('team_path', { projectId: project.id, nodeId: node.id });
    teamInfo = L.teamPrompt(before, seat, chan);
    name = L.memberName(before, seat);
  }
  const fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? node;
  const proj = app.projects.find((p) => p.id === project.id) ?? project;
  const outgoing = (seat === null || seat === 0) && linksOf(project.id).some((l) => l.from === node.id);
  const budgetInfo = proj.budgetAware ? L.budgetPrompt(seat === null ? node.label : `${name} (your own budget)`, fresh.budget, cacheWeight(), !!fresh.agents?.length, outgoing) : '';
  const opts = wayOpts(project.id, node.id);
  const args = L.newChatArgs(sessionId, project.name, name, role, [teamInfo, info, budgetInfo].filter(Boolean).join('\n\n'), [...L.nodeLaunchArgs(fresh, seat), ...L.optArgs(opts, app.permMode)]);
  const tab = { termId: newTermId(), sessionId, cwd: node.launchCwd, args, title: `${name} · ${project.name}`, view, opts, exited: false, code: null, started: true, first };
  app.tabs.push(tab);
  place(tab.termId, navigate);
  return sessionId;
}

/** Show a tab; tabs restored at startup only spawn claude when first shown. */
export async function activateTab(tab, { navigate = true } = {}) {
  if (!tab.started) {
    const live = liveOf(tab.sessionId);
    if (live) {
      const ok = await ask({
        kind: 'confirm',
        title: 'This session is running elsewhere',
        message: `It is open in another terminal (pid ${live.pid}). Opening it here too can mix up the session.`,
        confirm: 'Open anyway',
      });
      if (!ok) return;
    }
    await shareIdle();
    tab.args = argsOf(tab);
    tab.started = true;
  }
  place(tab.termId, navigate);
}

// ---------- open tabs survive an app restart ----------
export function persistTabs() {
  const active = app.tabs.find((t) => t.termId === app.activeTab);
  setPref('tabs', {
    tabs: app.tabs.map((t) => ({ sessionId: t.sessionId, cwd: t.cwd, title: t.title, view: t.view, opts: $state.snapshot(t.opts ?? {}) })),
    active: active?.sessionId ?? null,
  });
}

export function restoreTabs() {
  const saved = pref('tabs', null);
  if (!saved?.tabs?.length) return;
  app.tabs = saved.tabs.map((t) => makeTab(t.sessionId, t.cwd, t.title, t.view ?? app.sessionView, t.opts ?? {}));
  // nothing is started until it's shown; remember which one Focus showed last
  const active = app.tabs.find((t) => t.sessionId === saved.active);
  if (active) app.activeTab = active.termId;
}

// ---------- roles ----------
/** Type the instructions into the role's session as a message (for sessions that already existed). */
export async function sendRoleToChat(project, node, role) {
  const sessionId = await ensureNodeChat(project, node);
  if (!sessionId) return false;
  toast(`The instructions will be typed into ${node.label}'s session once it's ready.`);
  sendWhenReady(sessionId, L.roleMessage(node.label, role), 'role').catch(() => {});
  return true;
}

// ---------- typing into a chat once it's ready ----------
// Claude Code reports "idle" (waiting for input) in ~/.claude/sessions/<pid>.json; text is only
// typed in once the chat is open in one of our tabs and idle, so nothing gets lost while it loads.
const outbox = []; // { sessionId, text, resolve, reject, deadline, idleSince }
let pumpTimer = null;

export function sendWhenReady(sessionId, text, label = 'message') {
  return new Promise((resolve, reject) => {
    outbox.push({ sessionId, text, resolve, reject, deadline: Date.now() + 120_000, idleSince: 0 });
    app.sending = { ...app.sending, [sessionId]: label };
    if (!pumpTimer) pumpTimer = setInterval(pump, 1000);
    pump();
  });
}

async function pump() {
  await refreshHistory(); // fresh live status
  if (app.tabs.some((t) => t.follow)) await refreshPhoneLock();
  const now = Date.now();
  for (const item of [...outbox]) {
    const tab = app.tabs.find((t) => t.sessionId === item.sessionId && t.started && !t.exited);
    if (tab && holdBack(tab, app.phoneLock)) {
      // the phone lock would refuse it: keep it until you unlock
      item.deadline = now + 120_000;
      item.idleSince = 0;
      if (!item.held) toast(`${tab.title.split(' · ')[0]} is locked for your phone. The ${app.sending[item.sessionId] ?? 'message'} waits until you unlock it.`);
      item.held = true;
      continue;
    }
    const live = liveOf(item.sessionId);
    const idle = tab && !tab.blocked && live && live.status !== 'busy' && !isAsking(item.sessionId);
    if (idle) {
      item.idleSince ||= now;
      if (now - item.idleSince < 1200) continue; // let the input box finish appearing
      outbox.splice(outbox.indexOf(item), 1);
      try {
        await typeInto(tab, item.text);
        item.resolve();
      } catch (e) {
        item.reject(e);
        toast(e, true);
      }
    } else {
      item.idleSince = 0;
      if (now > item.deadline) {
        outbox.splice(outbox.indexOf(item), 1);
        item.reject(new Error('timeout'));
        toast(`Couldn't send to that session: it wasn't open and free within 2 minutes.`, true);
      }
    }
  }
  const waiting = Object.fromEntries(outbox.map((i) => [i.sessionId, app.sending[i.sessionId] ?? 'message']));
  app.sending = waiting;
  if (!outbox.length && pumpTimer) {
    clearInterval(pumpTimer);
    pumpTimer = null;
  }
}

/** Make sure the node's active chat is open in a tab (starting one if it has none). Returns its id or null. */
async function ensureNodeChat(project, node, away = false) {
  const fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? node;
  let sessionId;
  // background work (deliver, ask, send instructions) never switches what you're looking at
  if (L.isTeam(fresh)) sessionId = await startTeam(project, fresh, { navigate: false });
  else {
    const last = activeSession(fresh);
    sessionId = last?.id;
    if (sessionId) await openSession(sessionId, last.cwd, `${fresh.label} · ${project.name}`, { navigate: false, away });
    else sessionId = await newChatInNode(project, fresh, { navigate: false, away });
  }
  if (!sessionId) return null;
  const tab = app.tabs.find((t) => t.sessionId === sessionId && t.started);
  if (!tab) return null; // user declined (e.g. chat running in another terminal)
  if (tab.exited) restartTab(tab);
  return sessionId;
}

// ---------- handoffs ----------
export const linksOf = (projectId) => app.handoffs[projectId] ?? [];
export const unreadFor = (projectId, nodeId) => L.unreadFor(linksOf(projectId), nodeId);
export const unreadTotal = (projectId) => L.unreadTotal(linksOf(projectId));

async function handoffInfoFor(project, node) {
  // asked fresh: the list on screen is a few seconds old, and a crew's first chat starts right after its links were made
  const all = await invoke('list_handoffs').catch(() => null);
  const links = all?.find((p) => p.projectId === project.id)?.links ?? linksOf(project.id);
  const label = (id) => project.nodes.find((n) => n.id === id)?.label ?? id;
  const outgoing = [];
  for (const l of links.filter((l) => l.from === node.id)) {
    const path = await call('handoff_path', { projectId: project.id, linkId: l.id });
    outgoing.push({ toLabel: label(l.to), path });
  }
  const incoming = links.filter((l) => l.to === node.id).map((l) => ({ fromLabel: label(l.from) }));
  return L.handoffInfo(node.label, outgoing, incoming);
}

/** Type every unread note for this node into its chat; mark them delivered once sent. */
/**
 * opts.only: deliver just these link ids (auto-deliver); opts.sessionId: the receiving chat is already
 * open — type into it without opening/focusing anything (auto-deliver runs in the background).
 * opts.quiet: open the role's chat in the background first, without any question (crews that work alone).
 */
export async function deliverToNode(project, node, opts = {}) {
  const incoming = linksOf(project.id).filter((l) => l.to === node.id && l.unread > 0 && (!opts.only || opts.only.includes(l.id)));
  if (!incoming.length) return opts.sessionId ? undefined : toast('No new handoffs for this role.');
  const label = (id) => project.nodes.find((n) => n.id === id)?.label ?? id;
  const parts = [];
  for (const l of incoming) {
    const t = await call('read_handoff', { projectId: project.id, linkId: l.id });
    if (t.unread.trim()) parts.push({ link: l, size: t.size, fromLabel: label(l.from), text: t.unread, path: t.path });
  }
  if (!parts.length) return;
  const sessionId = opts.sessionId ?? (await ensureNodeChat(project, node, !!opts.quiet));
  if (!sessionId) return;
  if (app.sending[sessionId]) return opts.sessionId ? undefined : toast(`Already waiting to go to ${node.label}.`);
  toast(`${opts.sessionId || opts.quiet ? 'Auto-delivering' : 'Delivering'} ${parts.length > 1 ? `${parts.length} links' notes` : 'notes'} to ${node.label}…`);
  try {
    await sendWhenReady(sessionId, L.withNow(L.deliveryMessage(node.label, parts)), 'handoff');
  } catch {
    return; // not sent, so nothing is marked delivered
  }
  for (const p of parts) await call('mark_delivered', { projectId: project.id, linkId: p.link.id, upto: p.size });
  if (opts.sessionId || opts.quiet) countRound(project.id);
  await refreshHistory();
}

/** "You have about 18k tokens left today" for budget-aware projects (else empty). */
function leftFor(project, node, sid) {
  const p = app.projects.find((x) => x.id === project.id) ?? project;
  return p.budgetAware && node.budget ? L.budgetLeftLine(sessionBudget(node, sid)) : '';
}

// ---------- attachments ----------
/** Type file paths into a session (Claude Code turns image paths into [Image #n]). */
export async function attachPaths(tab, paths) {
  if (!tab?.started || tab.exited || !paths?.length) return;
  if (tab.view === 'chat') {
    const d = (app.drafts[tab.termId] ??= { text: '', files: [] });
    d.files = [...new Set([...d.files, ...paths])];
    app.focusTerm = tab.termId;
    return;
  }
  await invoke('pty_write', { id: tab.termId, data: L.paste(L.attachText(paths)) }).catch((e) => toast(e, true));
  app.focusTerm = tab.termId;
}

/** 📎 — pick files and attach them to the session. */
export async function pickAndAttach(tab) {
  if (!tab?.started || tab.exited) return toast('Start the session first.', true);
  const paths = await call('pick_files');
  await attachPaths(tab, paths);
}

/** Ask the sending node's chat to write a handoff note into the link's file. */
export async function askForHandoff(project, linkId) {
  const l = linksOf(project.id).find((x) => x.id === linkId);
  const from = project.nodes.find((n) => n.id === l?.from);
  const to = project.nodes.find((n) => n.id === l?.to);
  if (!from || !to) return;
  const path = await call('handoff_path', { projectId: project.id, linkId });
  const sessionId = await ensureNodeChat(project, from);
  if (!sessionId) return;
  toast(`Asking ${from.label} to write a handoff for ${to.label}…`);
  sendWhenReady(sessionId, L.withNow(L.askHandoffMessage(from.label, to.label, path, leftFor(project, from, sessionId))), 'handoff request').catch(() => {});
}

export async function addNote(projectId, linkId, text) {
  await call('append_handoff', { projectId, linkId, author: 'you (written in the app)', text });
  await refreshHistory();
}

export async function markRead(projectId, linkId) {
  const t = await call('read_handoff', { projectId, linkId });
  await call('mark_delivered', { projectId, linkId, upto: t.size });
  await refreshHistory();
}

/** Resume a role's active (last) session, or start its first one. */
export function openNode(project, node, opts = {}) {
  if (L.isTeam(node)) return startTeam(project, node, opts);
  const s = activeSession(node);
  if (s) return openSession(s.id, s.cwd, `${node.label} · ${project.name}`, opts);
  return newChatInNode(project, node, opts);
}

/** The open tab of a role's active session, if any. */
export function roleTab(node) {
  const sid = activeSession(node)?.id;
  return sid ? app.tabs.find((t) => t.sessionId === sid) ?? null : null;
}

export function markExited(termId, code) {
  const t = app.tabs.find((t) => t.termId === termId);
  if (t) {
    t.exited = true;
    t.code = code;
  }
}

export function restartTab(tab) {
  tab.fork = null;
  tab.args = argsOf(tab);
  tab.exited = false;
  tab.code = null;
  tab.started = true;
  const old = tab.termId;
  tab.termId = newTermId(); // new id => terminal remounts and spawns again
  if (app.activeTab === old) app.activeTab = tab.termId;
  if (app.focusTerm === old) app.focusTerm = tab.termId;
}

/** ✕ / Stop: asks first when the session is working or waiting for an answer (a stray click must not cut it off). */
export async function confirmCloseTab(tab) {
  if (!tab) return;
  const st = tab.started && !tab.exited ? liveOf(tab.sessionId)?.status : null;
  if (st === 'busy' || st === 'waiting' || isAsking(tab.sessionId)) {
    const ok = await ask({
      kind: 'confirm',
      title: `Stop ${tab.title.split(' · ')[0]}?`,
      message: st === 'busy' ? 'It is working right now — stopping cuts this reply off. The conversation is kept and can be reopened.' : 'It is waiting for your answer (a permission or a question). The conversation is kept and can be reopened.',
      confirm: 'Stop session',
    });
    if (!ok) return;
  }
  closeTab(tab);
}

/** Stop a session's claude and forget its tab. */
export function closeTab(tab) {
  const i = app.tabs.findIndex((t) => t.termId === tab.termId);
  if (i < 0) return;
  app.tabs.splice(i, 1);
  if (app.activeTab !== tab.termId) return;
  app.activeTab = null;
  if (app.page !== 'session') return;
  // never leave an empty page behind: the nearest tab that is already running, else Home
  const next = [...app.tabs.slice(i), ...app.tabs.slice(0, i).reverse()].find((t) => t.started && !t.exited);
  if (next) place(next.termId);
  else app.page = 'projects';
}

/** Show a tab; navigate=true also switches the view to that session in Focus. */
function place(termId, navigate = true) {
  if (!navigate) return;
  if (app.page === 'split') {
    const tab = app.tabs.find((t) => t.termId === termId);
    if (tab) showInSplit(tab);
    return;
  }
  app.activeTab = termId;
  app.focusTerm = termId;
  const tab = app.tabs.find((t) => t.termId === termId);
  markSeen(tab?.sessionId);
  const l = tab && linkOf(tab.sessionId);
  if (l) {
    app.page = 'project';
    if (app.selectedProject !== l.project.id) selectProject(l.project.id);
    app.selectedRole = l.node.id;
    if (app.mode !== 'focus') setMode('focus');
  } else {
    app.page = 'session';
  }
  rememberPlace();
}

/** The tab shown in Focus. */
export function focusedTab() {
  return app.tabs.find((t) => t.termId === app.activeTab) ?? null;
}

export function openSwitcher(mode = 'jump') {
  app.switcher = { mode };
}

// ---------- tokens & budgets ----------
export const cacheWeight = () => pref('cacheReadWeight', L.CACHE_READ_WEIGHT);

/** A node's usage today: { main, sub, eff } (eff = effective tokens incl. subagents). */
export function nodeToday(node) {
  const u = L.nodeUsage(node, historyOf, L.dayKey());
  return { ...u, eff: L.effective(L.addTokens(u.main, u.sub), cacheWeight()) };
}

/** Budget standing of a node today + its usage. */
export function nodeBudget(node) {
  const u = nodeToday(node);
  // a team's role total is measured against one budget per seat
  const n = L.isTeam(node) && node.budget ? { ...node, budget: { ...node.budget, dailyTokens: node.budget.dailyTokens * L.teamSize(node) } } : node;
  return { ...L.budgetState(n, u.eff, L.dayKey()), used: u.eff, usage: u };
}

/** Budget standing of one session: in a team every member has the role's daily budget for itself. */
export function sessionBudget(node, sessionId) {
  if (!L.isTeam(node) || !sessionId) return nodeBudget(node);
  // editing a message moves the member to a new copy: what was used before the edit still counts
  const used = [sessionId, ...(app.versions.earlier[sessionId] ?? [])].reduce((a, id) => a + chatToday(id), 0);
  return { ...L.budgetState(node, used, L.dayKey()), used };
}

export function chatToday(sessionId) {
  const u = L.chatUsage(historyOf(sessionId), L.dayKey());
  return L.effective(L.addTokens(u.main, u.sub), cacheWeight());
}

export function projectToday(project) {
  return project.nodes.reduce((a, n) => a + nodeToday(n).eff, 0);
}

/** Effective tokens per day for the last 7 days: [{ day, main, sub }] */
export function nodeWeek(node) {
  const w = cacheWeight();
  return L.lastDays(7).map((day) => {
    const u = L.nodeUsage(node, historyOf, day);
    return { day, main: L.effective(u.main, w), sub: L.effective(u.sub, w) };
  });
}

/** Budget lives in the inspector's Tokens tab now. */
export function editBudget(project, node) {
  selectRole(project, node, { open: false });
  app.inspector = true;
  app.inspectorTab = 'tokens';
}

/** In block mode over budget: ask to override for today. Returns true if the node may run. */
export async function allowedByBudget(project, node, away = false) {
  const fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? node;
  const b = nodeBudget(fresh);
  if (!b.blocked) return true;
  if (away) throw new Error(`${fresh.label} reached its daily budget. Allow more in Yeacrew on the computer.`);
  const ok = await ask({
    kind: 'confirm',
    title: `${fresh.label} reached its daily budget`,
    message: `Used ${L.fmtTokens(b.used)} of ${L.fmtTokens(b.limit)} today (block mode). Let it run anyway for the rest of today?`,
    confirm: 'Override for today',
  });
  if (!ok) return false;
  await overrideToday(project, fresh);
  return true;
}

export async function overrideToday(project, node) {
  await call('set_budget_override', { projectId: project.id, nodeId: node.id, day: L.dayKey() });
  await refreshProjects();
  watchBudgets();
}

/** Undo "Override for today": the limit applies again (and blocks right away if already over). */
export async function reapplyLimit(project, node) {
  await call('set_budget_override', { projectId: project.id, nodeId: node.id, day: null });
  await refreshProjects();
  watchBudgets();
}

export async function saveBudget(project, node, budget) {
  await call('set_budget', { projectId: project.id, nodeId: node.id, budget });
  await refreshProjects();
  watchBudgets();
}

// Toast once per node (team: per member) per day when it crosses 80% / 100%; block its open tabs in block mode.
const budgetSeen = {}; // `${projectId}/${nodeId}/${sessionId?}/${day}` -> level
function watchBudgets() {
  const day = L.dayKey();
  for (const project of app.projects) {
    for (const node of project.nodes) {
      const team = L.isTeam(node);
      // one budget "unit" per role, or per member in a team
      const units = team ? teamMemberIds(node).map((sid, i) => ({ sid, name: L.memberName(node, i) })) : [{ sid: null, name: node.label }];
      for (const u of units) {
        const b = team ? sessionBudget(node, u.sid) : nodeBudget(node);
        const key = `${project.id}/${node.id}/${u.sid ?? ''}/${day}`;
        const prev = budgetSeen[key];
        if (b.level !== prev && (b.level === 'warn' || b.level === 'over') && prev !== 'over') {
          toast(
            b.level === 'over'
              ? `${u.name} is over today's budget (${L.fmtTokens(b.used)} / ${L.fmtTokens(b.limit)})${b.blocked ? ' — blocked' : ''}.`
              : `${u.name} has used ${Math.round(b.pct * 100)}% of today's budget.`,
            b.level === 'over',
          );
        }
        budgetSeen[key] = b.level;
        if (project.budgetAware) nudge(project, node, b, day, u.sid);
        for (const tab of app.tabs) {
          if (team ? tab.sessionId !== u.sid : !node.sessions.some((s) => s.id === tab.sessionId)) continue;
          if (b.blocked && !tab.blocked) {
            tab.blocked = true;
            // stop the reply in progress (Esc interrupts Claude Code without quitting)
            if (tab.started && !tab.exited && liveOf(tab.sessionId)?.status === 'busy') interruptTab(tab);
          } else if (!b.blocked && tab.blocked) {
            tab.blocked = false;
          }
        }
      }
    }
  }
}

// ---------- per-node model & subagents ----------
export function editAgents(project, node) {
  app.agentsEdit = { project, node };
}

/** Save a node's model + subagents; offer to restart its open chats so they pick them up. */
export async function saveAgents(project, node, model, agents) {
  await call('set_agents', { projectId: project.id, nodeId: node.id, agents });
  await call('set_node_model', { projectId: project.id, nodeId: node.id, model: model || null });
  await refreshProjects();
  const running = app.tabs.filter((t) => t.started && !t.exited && node.sessions.some((s) => s.id === t.sessionId));
  if (!running.length) return toast(`Saved. ${node.label}'s chats use it from their next start.`);
  const busy = running.some((t) => liveOf(t.sessionId)?.status === 'busy');
  const ok = await ask({
    kind: 'confirm',
    title: 'Apply to open chats?',
    message: `${running.length} chat(s) of ${node.label} are open. Subagents and model are set when a chat starts, so they need a quick restart (the conversation continues where it was).${busy ? ' One is replying right now — restarting cuts that reply off.' : ''}`,
    confirm: 'Restart them now',
  });
  if (ok) for (const t of running) restartTab(t);
  else toast('Saved. Open chats keep the old setup until they restart.');
}

/** Today's subagent usage of a node, per subagent type. */
export const nodeAgentUsage = (node) => L.agentUsage(node, historyOf, L.dayKey());

// ---------- archive / delete ----------
export async function loadArchived() {
  try {
    app.archived = new Set(await invoke('get_archived'));
  } catch {}
}

export const isArchived = (id) => app.archived.has(id);

/** A node's chats without the archived ones and older versions (the last one is the active chat). */
export const visibleSessions = (node) => node.sessions.filter((s) => !app.archived.has(s.id) && (!isEarlier(s.id) || (node.members ?? []).includes(s.id)));

/** An older version whose newest one is in the same place (same role, or no role): lists show only the newest. */
export function isEarlier(id) {
  const newest = app.versions.into[id];
  return !!newest && linkOf(newest)?.node.id === linkOf(id)?.node.id;
}
export const newestOf = (id) => historyOf(app.versions.into[id] ?? id);
export const earlierOf = (id) => (app.versions.earlier[id] ?? []).filter(isEarlier).map(historyOf).filter(Boolean);

/** The session that speaks for a role: a team's lead, else the newest session. */
export function activeSession(node) {
  const vis = visibleSessions(node);
  const id = L.activeSessionId(node, vis.map((s) => s.id));
  return vis.find((s) => s.id === id) ?? null;
}

/** A team's member session ids, lead first (seats not started yet are missing). */
export const teamMemberIds = (node) => L.teamMembers(node, visibleSessions(node).map((s) => s.id));

// ---------- teams ----------
/** Make the role a team of `size` sessions (1 = back to a single session; running members keep running). */
export async function setTeamSize(project, node, size) {
  await call('set_team', { projectId: project.id, nodeId: node.id, size });
  if (size > 1 && !(node.members ?? []).length) {
    // the role's current session (if any) becomes the lead
    const cur = activeSession(node);
    if (cur) await call('set_members', { projectId: project.id, nodeId: node.id, members: [cur.id] });
  }
  await refreshProjects();
  await refreshHistory();
}

/** The team lead's own model (null = the role's model). Applies from the lead's next start. */
export async function setLeadModel(project, node, model) {
  await call('set_lead_model', { projectId: project.id, nodeId: node.id, model: model || null });
  await refreshProjects();
  toast(`Saved. ${L.memberName(node, 0)} uses it from its next start.`);
}

/** Open every seat of a team (resume members, start missing ones). Returns the lead's session id. */
export async function startTeam(project, node, { navigate = true } = {}) {
  let fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? node;
  for (let i = 0; i < L.teamSize(fresh); i++) {
    fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? fresh;
    const sid = teamMemberIds(fresh)[i];
    const nav = navigate && i === 0;
    if (sid) {
      const s = fresh.sessions.find((x) => x.id === sid);
      await openSession(sid, s?.cwd ?? fresh.launchCwd, `${L.memberName(fresh, i)} · ${project.name}`, { navigate: nav });
    } else {
      const made = await newChatInNode(project, fresh, { navigate: nav, member: i });
      if (!made) break;
    }
  }
  fresh = app.projects.find((p) => p.id === project.id)?.nodes.find((n) => n.id === node.id) ?? fresh;
  const lead = teamMemberIds(fresh)[0];
  return lead && app.tabs.some((t) => t.sessionId === lead && t.started) ? lead : null;
}

export const teamsOf = (projectId) => app.teams[projectId] ?? [];

/** The session a role's window shows: the picked team member, else the role's active session. */
export function shownSession(node) {
  if (L.isTeam(node)) {
    const ids = teamMemberIds(node);
    const pick = app.memberView[node.id];
    const sid = pick && ids.includes(pick) ? pick : ids[0];
    if (sid) return node.sessions.find((s) => s.id === sid) ?? null;
  }
  return activeSession(node);
}
export const shownTab = (node) => {
  const s = shownSession(node);
  return s ? app.tabs.find((t) => t.sessionId === s.id) ?? null : null;
};
export function showMember(node, sid) {
  app.memberView = { ...app.memberView, [node.id]: sid };
}

/** You write to a team's channel (wakes every member). */
export async function postToTeam(projectId, nodeId, text) {
  await call('append_team', { projectId, nodeId, author: 'you (written in Yeacrew)', text });
  await refreshHistory();
}

/** Deliver team posts: the lead gets everyone's, members are woken by the lead (or you). Needs auto-talk on. */
const teamInFlight = new Set();
async function teamDeliver() {
  for (const project of app.projects) {
    const teams = teamsOf(project.id);
    if (!teams.length || !autoTalkOf(project.id).on) continue;
    for (const t of teams) {
      const node = project.nodes.find((n) => n.id === t.nodeId);
      if (!node || !L.isTeam(node)) continue;
      const ids = teamMemberIds(node);
      const pending = ids.filter((sid) => (t.read[sid] ?? 0) < t.size && !teamInFlight.has(sid));
      if (!pending.length || !autoTalkOk(project)) continue;
      let text;
      try {
        text = await invoke('read_team', { projectId: project.id, nodeId: node.id });
      } catch {
        continue;
      }
      const base = autoTalkOf(project.id).teamBase?.[node.id] ?? 0;
      const entries = L.deliverableEntries(L.parseEntries(text.text), base);
      for (const sid of pending) {
        const i = (node.members ?? []).indexOf(sid);
        const { due, entries: news } = L.teamDue(entries, t.read[sid] ?? 0, node, i);
        if (!due) {
          // only old posts unread: count them as read, so they never wake this member later
          if (!news.length) call('mark_team_read', { projectId: project.id, nodeId: node.id, member: sid, upto: text.size }).catch(() => {});
          continue;
        }
        const tab = app.tabs.find((x) => x.sessionId === sid && x.started && !x.exited);
        const live = liveOf(sid);
        if (!tab || tab.blocked || !live || live.status === 'busy' || isAsking(sid) || app.sending[sid]) continue;
        if (!autoTalkOk(project)) break;
        teamInFlight.add(sid);
        sendWhenReady(sid, L.withNow(L.teamDeliveryMessage(L.memberName(node, i), news, text.path)), 'team post')
          .then(async () => {
            await call('mark_team_read', { projectId: project.id, nodeId: node.id, member: sid, upto: text.size });
            countRound(project.id);
          })
          .catch(() => {})
          .finally(() => teamInFlight.delete(sid));
      }
    }
  }
}

// ---------- "needs you" outside Yeacrew: window title + a status file ----------
let lastStatus = '';
/** Sessions waiting for an answer (permission / question) and sessions working, for the title and status.json. */
export function sessionStates() {
  const waiting = [];
  const working = [];
  for (const tab of app.tabs) {
    if (!tab.started || tab.exited) continue;
    const l = linkOf(tab.sessionId);
    const who = { session: tab.sessionId, title: tab.title, project: l?.project.name ?? null, role: l?.node.label ?? null };
    const chat = tab.view === 'chat' ? app.chats[tab.termId] : null;
    if (isAsking(tab.sessionId)) {
      const p = chat?.perms[0];
      waiting.push({ ...who, tool: p?.tool ?? null, summary: p ? C.toolSummary(p.tool, p.input).slice(0, 300) : null });
    } else if (liveOf(tab.sessionId)?.status === 'busy') working.push(who);
  }
  return { waiting, working };
}
function publishStatus() {
  const s = sessionStates();
  const sig = JSON.stringify(s);
  if (sig === lastStatus) return;
  lastStatus = sig;
  const n = s.waiting.length;
  const title = n ? `(${n}) Yeacrew — needs you` : 'Yeacrew';
  document.title = title;
  import('@tauri-apps/api/window').then((w) => w.getCurrentWindow().setTitle(title)).catch(() => {});
  invoke('write_status', { json: JSON.stringify({ updatedAt: new Date().toISOString(), ...s }) }).catch(() => {});
}

// ---------- conversation (Talk view) ----------
// Yeacrew notes when it first sees each handoff / team post (agents' own heading times are unreliable). Posts it
// sees arrive one or a few at a time are "live": their seen time is the real time. A big first read is history.
const seenAt = new Map(Object.entries(pref('convSeen', {})));
const liveKeys = new Set(pref('convLive', []));
function registerSeen(conv) {
  const now = Date.now();
  const fresh = [];
  for (const l of conv?.links ?? []) for (const e of L.parseEntries(l.text)) fresh.push(`l:${l.id}:${e.offset}`);
  for (const t of conv?.teams ?? []) for (const e of L.parseEntries(t.text)) fresh.push(`t:${t.nodeId}:${e.offset}`);
  const added = fresh.filter((k) => !seenAt.has(k));
  if (!added.length) return;
  const knewProject = fresh.length > added.length;
  for (const k of added) {
    seenAt.set(k, now);
    if (knewProject && added.length <= 3) liveKeys.add(k);
  }
  setPref('convSeen', Object.fromEntries([...seenAt].slice(-3000)));
  setPref('convLive', [...liveKeys].slice(-3000));
}

/** Re-read everything the project's sessions wrote to each other. */
export async function loadConversation(projectId) {
  const project = app.projects.find((p) => p.id === projectId);
  if (!project) return;
  try {
    const conv = await invoke('conversation', { projectId });
    registerSeen(conv);
    const label = (id) => project.nodes.find((n) => n.id === id)?.label ?? id;
    const items = L.conversationItems(conv, label, (k) => seenAt.get(k) ?? null, (k) => liveKeys.has(k));
    if (JSON.stringify(items) !== JSON.stringify($state.snapshot(app.conversation?.items ?? null)) || app.conversation?.projectId !== projectId)
      app.conversation = { projectId, items };
  } catch (e) {
    toast(e, true);
  }
}

// Even with Talk closed: when a project's handoff or team files change, note the new entries right away.
const convSig = {};
function trackConversations() {
  for (const p of app.projects) {
    const sig = JSON.stringify([linksOf(p.id).map((l) => l.size), teamsOf(p.id).map((t) => t.size)]);
    if (convSig[p.id] === sig) continue;
    const first = convSig[p.id] === undefined;
    convSig[p.id] = sig;
    if (first && !autoTalkOf(p.id).on) continue; // nothing new to time yet
    invoke('conversation', { projectId: p.id }).then(registerSeen).catch(() => {});
  }
}

/** Home board: every project's graph, for the mini-maps. */
export async function loadHomeGraphs() {
  const out = {};
  for (const p of app.projects) {
    try {
      out[p.id] = await invoke('get_graph', { projectId: p.id });
    } catch {}
  }
  app.homeGraphs = out;
}

export async function archiveChat(sessionId, on = true) {
  app.archived = new Set(await call('set_archived', { sessionIds: [sessionId], archived: on }));
  toast(on ? 'Archived — hidden from the Library and role lists. Library › Archived shows it again.' : 'Unarchived.');
}

/** Delete a chat from Claude Code: its files go to the system Trash (restorable from there). */
export async function deleteChat(sessionId) {
  const tab = app.tabs.find((t) => t.sessionId === sessionId);
  if (tab && tab.started && !tab.exited) return toast('This session is open in Yeacrew — stop it first (✕ on its tab).', true);
  const live = liveOf(sessionId);
  if (live) return toast(`This session is running in another terminal (pid ${live.pid}) — close it there first.`, true);
  const ok = await ask({
    kind: 'confirm',
    title: `Delete "${sessionTitle(sessionId)}"?`,
    message:
      "Moves the session's files to the Trash. It disappears from Claude Code (claude --resume) and from Yeacrew. " +
      'You can still restore it from the Trash in your file manager.',
    confirm: 'Move to Trash',
  });
  if (!ok) return;
  await call('delete_chat', { sessionId });
  begun.delete(sessionId);
  saveLooks(L.patchLook(app.looks, `s:${sessionId}`, { accent: null, theme: null }));
  if (tab) closeTab(tab);
  const l = linkOf(sessionId);
  if (l) await call('unlink_session', { projectId: l.project.id, nodeId: l.node.id, sessionId });
  if (app.archived.has(sessionId)) app.archived = new Set(await call('set_archived', { sessionIds: [sessionId], archived: false }));
  await refreshProjects();
  await refreshHistory();
  toast('Moved to Trash.');
}

// ---------- auto-deliver ----------
const autoInFlight = new Set();

/** Deliver notes on auto links once the receiving chat is open and idle (never opens or focuses anything). */
function autoDeliver() {
  for (const project of app.projects) {
    if (!autoTalkOk(project)) continue;
    const due = L.autoDeliverLinks(linksOf(project.id), {
      nodes: new Map(project.nodes.map((n) => [n.id, n])),
      activeOf: (n) => activeSession(n)?.id,
      tabOf: (sid) => app.tabs.find((t) => t.sessionId === sid),
      liveOf,
      sending: app.sending,
      blocked: (n) => sessionBudget(n, activeSession(n)?.id).blocked,
      inFlight: autoInFlight,
    });
    const byNode = new Map();
    for (const l of due) byNode.set(l.to, [...(byNode.get(l.to) ?? []), l.id]);
    for (const [nodeId, ids] of byNode) {
      const node = project.nodes.find((n) => n.id === nodeId);
      const sessionId = activeSession(node)?.id;
      ids.forEach((id) => autoInFlight.add(id));
      deliverToNode(project, node, { only: ids, sessionId })
        .catch(() => {})
        .finally(() => ids.forEach((id) => autoInFlight.delete(id)));
    }
    wakeRoles(project);
  }
}

/** In a crew that passes work on by itself, a role's chat opens when the first note for it arrives. */
const wakeAt = {}; // role -> when it may be tried again
function wakeRoles(project) {
  const crew = crewOf(project.id);
  if (!crew || !wayOf(crew.way).auto) return;
  for (const id of crew.nodes) {
    const node = project.nodes.find((n) => n.id === id);
    const due = linksOf(project.id).filter((l) => l.to === id && l.auto && l.unread && !autoInFlight.has(l.id));
    const key = `${project.id}/${id}`;
    if (!node || L.isTeam(node) || !due.length || (wakeAt[key] ?? 0) > Date.now()) continue;
    const sid = activeSession(node)?.id;
    // open somewhere: the usual delivery does it. Stopped by you or by an error: it stays stopped
    if (sid && (liveOf(sid) || app.tabs.some((t) => t.sessionId === sid && t.started))) continue;
    if (nodeBudget(node).blocked) continue;
    wakeAt[key] = Date.now() + 60_000;
    due.forEach((l) => autoInFlight.add(l.id));
    deliverToNode(project, node, { only: due.map((l) => l.id), quiet: true })
      .catch(() => {})
      .finally(() => due.forEach((l) => autoInFlight.delete(l.id)));
  }
}

export async function setLinkAuto(projectId, linkId, on) {
  const g = await call('get_graph', { projectId });
  const l = g.links.find((x) => x.id === linkId);
  if (!l) return;
  l.auto = on;
  await saveGraph(projectId, g.positions, g.links, g.windows);
  if (app.selectedProject === projectId) await loadGraph();
  await refreshHistory(); // the handoff list carries the flag that auto-delivery reads
  // turning a link to auto starts auto-talk for the project (with its guardrails)
  if (on && !autoTalkOf(projectId).on) startAutoTalk(projectId);
}

// ---------- budget-aware nodes ----------
/** Tell a running budget-aware chat when it passes 50 / 80 / 95 % (once per check point per day). */
function nudge(project, node, b, day, member = null) {
  if (!b.limit || b.blocked) return;
  const level = L.nudgeLevel(b.pct);
  if (!level) return;
  const all = pref('budgetNudges', {});
  const key = `${project.id}/${node.id}${member ? '/' + member : ''}/${day}`;
  if ((all[key] ?? 0) >= level) return;
  const sid = member ?? activeSession(node)?.id;
  const tab = sid && app.tabs.find((t) => t.sessionId === sid && t.started && !t.exited);
  if (!tab) return; // not open: it gets the nudge once it is
  // remember first (today's keys only), so a slow send never causes a second nudge
  const fresh = Object.fromEntries(Object.entries(all).filter(([k]) => k.endsWith(day)));
  setPref('budgetNudges', { ...fresh, [key]: level });
  const lead = !member || teamMemberIds(node)[0] === member;
  const outgoing = lead && linksOf(project.id).some((l) => l.from === node.id);
  sendWhenReady(sid, L.budgetNudge(level, b.used, b.limit, outgoing), 'budget check').catch(() => {});
}

export async function setBudgetAware(project, on) {
  await call('set_budget_aware', { projectId: project.id, on });
  await refreshProjects();
  toast(
    on
      ? `${project.name}: budget-aware on. New chats of nodes with a budget are told about it; open ones get check messages at 50/80/95%.`
      : `${project.name}: budget-aware off.`,
  );
}

// ---------- settings ----------
export function loadPrefs() {
  app.pollMs = pref('pollMs', 3000);
  app.termFont = pref('termFont', 13);
  app.homeHero = pref('homeHero', true);
  if (pref('lookVersion', 1) < 2) {
    // 1.12: everyone starts on the new look once; the older themes stay in the list
    const was = pref('theme', 'system');
    if (was !== 'system') setPref('theme', ['daylight', 'light'].includes(was) ? 'soft-light' : 'soft');
    setPref('homeAnim', false);
    setPref('lookVersion', 2);
  }
  app.homeAnim = pref('homeAnim', false);
  app.homeView = pref('homeView', 'cards');
  app.font = pref('font', 'character');
  app.textSize = pref('textSize', 1);
  app.faces = pref('faces', 'chars');
  app.motion = pref('motion', true);
  app.talkView = pref('talkView', 'time');
  app.voiceTidy = pref('voiceTidy', true);
  app.theme = L.migrateTheme(pref('theme', 'system'));
  app.looks = pref('looks', {});
  app.sessionView = pref('sessionView', 'chat');
  app.permMode = pref('permMode', 'default');
  app.models = pref('models', []);
  app.agentTypes = pref('agentTypes', []);
  app.claudeInfo = pref('claudeInfo', null);
  app.rate = pref('rate', null);
  applyTheme();
  try {
    matchMedia('(prefers-color-scheme: light)').addEventListener('change', applyTheme);
  } catch {}
}

const osLight = () => {
  try {
    return matchMedia('(prefers-color-scheme: light)').matches;
  } catch {
    return false;
  }
};

/** The theme on screen right now (system resolved). */
export const shownTheme = () => L.resolveTheme(app.theme, osLight());

export function applyTheme() {
  const root = document.documentElement;
  const f = L.fontOf(app.font);
  app.dark = L.isDark(shownTheme());
  root.dataset.theme = shownTheme();
  root.dataset.motion = app.motion ? 'on' : 'off';
  root.style.setProperty('--sans', `${f.body}, system-ui, 'Segoe UI', Ubuntu, sans-serif`);
  root.style.setProperty('--head', `${f.head}, ${f.body}, system-ui, sans-serif`);
  root.style.setProperty('--head-w', f.weight);
  root.style.setProperty('--chat-scale', app.textSize);
}

export function setSetting(key, value) {
  app[key] = value;
  setPref(key, value);
  if (['theme', 'font', 'textSize', 'motion'].includes(key)) applyTheme();
}

// ---------- trust question ("Is this a project you created or one you trust?") ----------
/**
 * Claude Code asks this once per new folder (then remembers), and on EVERY start in the home folder
 * (home trust is never saved). Setting trustMode: 'auto' = the app answers Yes for the user's project
 * folders and the home folder; 'ask' = always leave it to the user; unset = ask the user once.
 * Folders outside the user's projects are always left to the user.
 */
export const trustMode = () => L.migrateTrustMode(pref('trustMode', null), pref('autoTrustHome', null));

let askingTrust = null;
/** Should the app answer Yes to this trust question? (The terminal then presses the keys carefully.) */
export async function onTrustPrompt(tab, kind) {
  const roots = app.projects.map((p) => p.root);
  let decision = L.trustDecision(trustMode(), kind, tab.cwd, roots);
  if (decision === 'decide') {
    askingTrust ??= ask({
      kind: 'confirm',
      title: 'Answer "trust this folder" for you?',
      message:
        'Claude Code asks whether to trust a folder before it starts there. For your home folder it asks every ' +
        'time (it never remembers that one), and most of your older chats were started there. ' +
        'Should the app answer "Yes, I trust this folder" for you in your project folders and your home folder? ' +
        'Folders that are not one of your projects will still ask you. You can change this in Settings.',
      confirm: 'Yes, trust project & home folders',
      alt: 'Ask me every time',
    }).finally(() => (askingTrust = null));
    const answer = await askingTrust;
    if (answer === null) return false; // closed without choosing: answer it yourself, ask again next time
    setPref('trustMode', answer === true ? 'auto' : 'ask');
    decision = answer === true ? 'yes' : 'leave';
  }
  return decision === 'yes' && !tab.exited;
}

export async function loadHome() {
  try {
    app.home = await invoke('home_dir');
  } catch {}
}

// ---------- auto-talk: sessions working with each other ----------
/**
 * Per project. When on, notes on auto links are delivered by themselves, and a sender that finishes a turn
 * without writing a handoff is asked for one. Guardrails: round limit, token cap, Pause/Stop, and nothing is
 * ever typed into a session that is asking you something.
 */
export function autoTalkOf(projectId) {
  return app.autotalk[projectId] ?? { on: false, paused: false, rounds: 0, ...autoTalkDefaults(), ...pref(`autotalk:${projectId}`, {}), tokenStart: 0, reason: '' };
}

/** Limits a project starts with (Settings › Auto-talk). */
export const autoTalkDefaults = () => ({ ...L.AUTOTALK, ...pref('autotalkDefaults', {}) });
export function setAutoTalkDefaults(maxRounds, tokenCap) {
  setPref('autotalkDefaults', { maxRounds, tokenCap });
}

function setAutoTalk(projectId, patch) {
  app.autotalk = { ...app.autotalk, [projectId]: { ...autoTalkOf(projectId), ...patch } };
}

export function startAutoTalk(projectId) {
  const p = app.projects.find((x) => x.id === projectId);
  // remember how far each team channel was: older agent posts are history, not work to deliver
  // (resuming after a limit keeps the old mark: posts written while paused are still work to deliver)
  const prev = autoTalkOf(projectId);
  const more = p && prev.reason === 'day' ? { day: L.dayKey(), from: autoTalkUsed(p) + (prev.more?.day === L.dayKey() ? prev.more.from : 0) } : prev.more;
  const teamBase = prev.on && prev.teamBase ? prev.teamBase : Object.fromEntries(teamsOf(projectId).map((t) => [t.nodeId, t.size]));
  setAutoTalk(projectId, { on: true, paused: false, rounds: 0, tokenStart: p ? projectToday(p) : 0, reason: '', teamBase, more });
  toast('Auto-talk on: sessions on ⚡ links pass work to each other. Pause or Stop any time.');
}

export function pauseAutoTalk(projectId, paused = true) {
  setAutoTalk(projectId, { paused, reason: paused ? 'paused' : '' });
}

export function stopAutoTalk(projectId) {
  setAutoTalk(projectId, { on: false, paused: false, reason: '' });
}

/** Change the guardrails (kept per project). */
export function setAutoTalkLimits(projectId, maxRounds, tokenCap, daily = 0) {
  const limits = { maxRounds, tokenCap, daily };
  setPref(`autotalk:${projectId}`, limits);
  setAutoTalk(projectId, limits);
}

export function autoTalkUsed(project) {
  const at = autoTalkOf(project.id);
  if (!at.daily) return Math.max(0, projectToday(project) - at.tokenStart);
  // a crew's daily limit counts its own roles only; "Resume" at the limit allows the same amount once more
  const own = crewOf(project.id)?.nodes;
  const used = project.nodes.filter((n) => !own || own.includes(n.id)).reduce((a, n) => a + nodeToday(n).eff, 0);
  return Math.max(0, used - (at.more?.day === L.dayKey() ? at.more.from : 0));
}

/** Gate for automatic work; pauses auto-talk (once) when a guardrail is hit. */
function autoTalkOk(project) {
  const at = autoTalkOf(project.id);
  const g = L.autoTalkGate(at, at.daily ? autoTalkUsed(project) : projectToday(project));
  if (!g.ok && at.on && !at.paused && ['rounds', 'tokens', 'day'].includes(g.reason)) {
    setAutoTalk(project.id, { paused: true, reason: g.reason });
    toast(
      g.reason === 'rounds'
        ? `Auto-talk in ${project.name} paused: ${at.maxRounds} rounds done. Resume to allow more.`
        : g.reason === 'day'
          ? `${project.name}: today's limit of ${L.fmtTokens(at.daily)} tokens is reached. The crew stops passing work on. Resume allows as much again.`
          : `Auto-talk in ${project.name} paused: it used its ${L.fmtTokens(at.tokenCap)} token cap.`,
      true,
    );
  }
  return g.ok;
}

function countRound(projectId) {
  const at = autoTalkOf(projectId);
  if (at.on) setAutoTalk(projectId, { rounds: at.rounds + 1 });
}

// After a turn, nudge whoever should have said something (never twice in a row, never into a question):
// - a single-session role with ⚡ links out that wrote no handoff → asked for one
// - a team lead that neither posted to its team nor wrote a handoff → asked what's next
// - a team member that didn't post to its team → asked to post its result
const turns = {}; // sessionId -> { busy, sizesAtStart, chanAtStart, asked, pendingAsk, afterAsk }
function watchTurns() {
  for (const project of app.projects) {
    const at = autoTalkOf(project.id);
    if (!at.on) continue;
    const links = linksOf(project.id);
    for (const node of project.nodes) {
      const autoOut = links.filter((l) => l.from === node.id && l.auto);
      const team = L.isTeam(node);
      const members = team ? teamMemberIds(node) : [];
      const chan = team ? teamsOf(project.id).find((t) => t.nodeId === node.id) : null;
      const seats = team ? members.map((sid, i) => ({ sid, i })) : [{ sid: activeSession(node)?.id, i: null }];
      for (const { sid, i } of seats) {
        if (!sid) continue;
        if (!team && !autoOut.length) continue;
        const tab = app.tabs.find((t) => t.sessionId === sid && t.started && !t.exited);
        if (!tab) continue;
        const busy = liveOf(sid)?.status === 'busy';
        const t = (turns[sid] ??= { busy: false, sizesAtStart: {}, chanAtStart: 0, asked: false, pendingAsk: false, afterAsk: false });
        const out = team && i !== 0 ? [] : autoOut; // members never hand off
        const sizes = Object.fromEntries(out.map((l) => [l.id, l.size]));
        const chanSize = chan?.size ?? 0;
        if (busy && !t.busy) Object.assign(t, { sizesAtStart: sizes, chanAtStart: chanSize, asked: false, afterAsk: t.pendingAsk, pendingAsk: false });
        const common = { wasBusy: t.busy, idleNow: !busy && !!liveOf(sid), asking: isAsking(sid), alreadyAsked: t.asked, afterAsk: t.afterAsk };
        // "wrote something" = a handoff grew, or (in a team) the channel grew
        const ids = team ? [...out.map((l) => l.id), '__team'] : out.map((l) => l.id);
        const startS = team ? { ...t.sizesAtStart, __team: t.chanAtStart } : t.sizesAtStart;
        const nowS = team ? { ...sizes, __team: chanSize } : sizes;
        // a crew's lead that has handed out work and now writes nothing has finished: that is how a crew stops
        const done = !team && crewOf(project.id)?.nodes[0] === node.id && out.some((l) => l.size > 0);
        const ask = !done && L.shouldAskForHandoff({ ...common, autoOut: ids, sizesAtStart: startS, sizesNow: nowS });
        t.busy = busy;
        if (!ask || !autoTalkOk(project)) continue;
        t.asked = true;
        t.pendingAsk = true;
        (async () => {
          if (!team) {
            for (const l of out) {
              const to = project.nodes.find((n) => n.id === l.to);
              const path = await invoke('handoff_path', { projectId: project.id, linkId: l.id });
              await sendWhenReady(sid, L.withNow(L.askHandoffMessage(node.label, to?.label ?? l.to, path, leftFor(project, node, sid))), 'handoff request');
            }
            return;
          }
          const chanPath = await invoke('team_path', { projectId: project.id, nodeId: node.id });
          const me = L.memberName(node, i);
          if (i === 0) {
            const outgoing = [];
            for (const l of out) outgoing.push({ toLabel: project.nodes.find((n) => n.id === l.to)?.label ?? l.to, path: await invoke('handoff_path', { projectId: project.id, linkId: l.id }) });
            await sendWhenReady(sid, L.withNow(L.askLeadMessage(me, chanPath, outgoing, leftFor(project, node, sid))), 'team check');
          } else await sendWhenReady(sid, L.withNow(L.askTeamPostMessage(me, chanPath, leftFor(project, node, sid))), 'team check');
        })().catch(() => {});
      }
    }
  }
}

// ---------- 1.4: tab strip, split view ----------
/** Move a tab in the strip before (or after) another one. */
export function moveTab(termId, beforeTermId, after = false) {
  if (termId === beforeTermId) return;
  const from = app.tabs.findIndex((t) => t.termId === termId);
  if (from < 0) return;
  const [t] = app.tabs.splice(from, 1);
  let to = app.tabs.findIndex((x) => x.termId === beforeTermId);
  if (to < 0) to = app.tabs.length;
  else if (after) to++;
  app.tabs.splice(to, 0, t);
  persistTabs();
}

function saveSplit() {
  setPref('split', $state.snapshot(app.split));
}

/** The tab shown in the active pane (split) or in Focus. */
export function currentTab() {
  if (app.page === 'split') {
    const sid = app.split.panes[app.split.active];
    return sid ? app.tabs.find((t) => t.sessionId === sid) ?? null : null;
  }
  return focusedTab();
}

/** Choose a layout. 'one' goes back to Focus with the active pane's session. */
export function setLayout(layout) {
  if (layout === 'one') {
    const t = currentTab();
    app.split = { ...app.split, layout };
    saveSplit();
    if (app.page === 'split') app.page = 'project'; // place() below picks the right page for the session
    if (t) activateTab(t);
    else if (app.page === 'split') app.page = app.selectedProject ? 'project' : 'projects';
    return;
  }
  const n = L.paneCount(layout);
  const first = currentTab() ?? focusedTab();
  const open = app.tabs.map((t) => t.sessionId);
  app.split = { layout, panes: L.fillPanes(app.split.panes, n, first?.sessionId ?? null, open), active: 0 };
  saveSplit();
  app.page = 'split';
  rememberPlace();
}

/** Show a tab in the split: where it already is, else in the active pane. */
export function showInSplit(tab, pane = null) {
  const panes = [...app.split.panes];
  const at = panes.indexOf(tab.sessionId);
  let i = pane ?? (at >= 0 ? at : app.split.active);
  if (pane != null && at >= 0 && at !== pane) panes[at] = panes[pane] ?? null; // swap
  panes[i] = tab.sessionId;
  app.split = { ...app.split, panes, active: i };
  saveSplit();
  if (!tab.started) activateTab(tab, { navigate: false });
  app.focusTerm = tab.termId;
  markSeen(tab.sessionId);
}

/** A tab dropped on the work area: zone = left | right | top | bottom | center, or a pane index. */
export function dropTab(termId, zone) {
  const tab = app.tabs.find((t) => t.termId === termId);
  if (!tab) return;
  if (typeof zone === 'number') return showInSplit(tab, zone);
  if (zone === 'center') return app.page === 'split' ? showInSplit(tab) : activateTab(tab);
  const cur = currentTab() ?? focusedTab();
  const res = L.splitForDrop(app.page === 'split' ? $state.snapshot(app.split) : null, cur?.sessionId ?? null, tab.sessionId, zone);
  app.split = res;
  saveSplit();
  app.page = 'split';
  rememberPlace();
  if (!tab.started) activateTab(tab, { navigate: false });
  for (const sid of res.panes) {
    const t = sid && app.tabs.find((x) => x.sessionId === sid);
    if (t && !t.started) activateTab(t, { navigate: false });
  }
}

/** Empty a pane (the session keeps running in its tab). */
export function clearPane(i) {
  const panes = [...app.split.panes];
  panes[i] = null;
  app.split = { ...app.split, panes };
  saveSplit();
}

export function setActivePane(i) {
  if (app.split.active === i) return;
  app.split = { ...app.split, active: i };
  saveSplit();
}

// ---------- 1.4: chat box controls (model, effort, permission mode) ----------
function setOpt(tab, k, v) {
  tab.opts = { ...(tab.opts ?? {}), [k]: v };
  persistTabs();
}
export function chatSetModel(tab, value) {
  setOpt(tab, 'model', value);
  ctl(tab.termId, C.modelLine(value));
}
export function chatSetEffort(tab, level) {
  setOpt(tab, 'effort', level);
  ctl(tab.termId, C.effortLine(level));
}
export async function chatSetMode(tab, mode, { away = false, force = false } = {}) {
  if (mode === 'bypassPermissions') {
    if (away && !force) throw new NeedsOk('Claude will run every command and edit without asking, also deleting files. The chat restarts to switch; the conversation is kept.');
    const ok = force || await ask({
      kind: 'confirm',
      title: 'Bypass all permission checks?',
      message: 'Claude then runs every command and edit without asking — including deleting files. Only for folders you can afford to lose or have backed up. The session restarts to switch (the conversation is kept).',
      confirm: 'Bypass permissions',
    });
    if (!ok) return;
    setOpt(tab, 'mode', mode);
    return restartTab(tab);
  }
  const was = tab.opts?.mode;
  setOpt(tab, 'mode', mode);
  if (was === 'bypassPermissions') return restartTab(tab); // leaving bypass also needs a fresh start
  if (tab.view === 'chat') ctl(tab.termId, C.modeLine(mode));
  else restartTab(tab);
}

// ---------- 1.4: edit a sent prompt (forks the session just before it; the original stays as it was) ----------
export async function editAndResend(tab, item, text) {
  const at = C.editPoint(item);
  if (!at) return toast('This message cannot be edited (it starts the conversation).', true);
  const chat = app.chats[tab.termId];
  if (chat?.busy) {
    interruptTab(tab);
    await new Promise((r) => setTimeout(r, 600));
  }
  tab.fork = { at, from: tab.sessionId, text: text.trim() };
  tab.args = [...argsOf(tab), '--resume-session-at', at, '--fork-session'];
  tab.exited = false;
  tab.code = null;
  tab.started = true;
  const old = tab.termId;
  tab.termId = newTermId();
  if (app.activeTab === old) app.activeTab = tab.termId;
  if (app.focusTerm === old) app.focusTerm = tab.termId;
}

/** The forked session got its own id: it takes the old one's place in the role (or team seat), tab and split. */
async function adoptFork(tab, newId) {
  const oldId = tab.fork.from;
  tab.fork = null;
  tab.sessionId = newId;
  if (app.looks[`s:${oldId}`]) saveLooks(L.patchLook(app.looks, `s:${newId}`, app.looks[`s:${oldId}`])); // same look
  app.split = { ...app.split, panes: app.split.panes.map((s) => (s === oldId ? newId : s)) };
  saveSplit();
  persistTabs();
  const l = linkOf(oldId);
  if (!l) return;
  try {
    await call('link_session', { projectId: l.project.id, nodeId: l.node.id, newLabel: null, sessionId: newId, cwd: tab.cwd });
    if (L.isTeam(l.node) && (l.node.members ?? []).includes(oldId))
      await call('set_members', { projectId: l.project.id, nodeId: l.node.id, members: l.node.members.map((m) => (m === oldId ? newId : m)) });
    await refreshProjects();
    tab.title = tabTitle(newId, tab.title);
  } catch {}
}

// ---------- 1.4: usage on top ----------
/** Effective tokens used today by every session Yeacrew knows about. */
export function todayTotal() {
  const day = L.dayKey();
  const w = cacheWeight();
  let n = 0;
  for (const h of app.history) {
    const u = L.chatUsage(h, day);
    n += L.effective(L.addTokens(u.main, u.sub), w);
  }
  return n;
}

// ---------- 1.4: file viewer ----------
export function openFile(path) {
  if (!path) return;
  const p = /^~[\\/]/.test(path) && app.home ? app.home + path.slice(1) : path;
  app.viewer = { path: p };
}

/**
 * Drop the dragged tab (id = termId) or sidebar chat (id = "sess:<sessionId>") on what app.dropTarget names:
 * a tab, an edge of the work area / a split pane (show it there), a role or project in the sidebar (link it).
 */
export async function dropDragged() {
  const id = app.dragTab;
  const t = app.dropTarget;
  app.dragTab = null;
  app.dropTarget = null;
  if (!id || !t) return;
  const [kind, a, b] = t.split(':');
  const fromSidebar = id.startsWith('sess:');
  const sessionId = fromSidebar ? id.slice(5) : app.tabs.find((x) => x.termId === id)?.sessionId;
  if (kind === 'role' || kind === 'proj') {
    const item = sessionId && historyOf(sessionId);
    if (!item) return;
    const [pid, nid] = a.split('/');
    const project = app.projects.find((p) => p.id === pid);
    if (!project) return;
    if (kind === 'role') await linkSession({ projectId: pid, nodeId: nid, sessionId, cwd: item.cwd ?? project.root });
    else await chooseLink(item, pid);
    return;
  }
  if (kind === 'tab') return fromSidebar ? undefined : moveTab(id, a, b === 'after');
  if (kind !== 'zone' && kind !== 'pane') return;
  const termId = fromSidebar ? (await tabForSession(sessionId, historyOf(sessionId)?.cwd))?.termId : id;
  if (!termId) return;
  dropTab(termId, kind === 'zone' ? a : Number(a));
}

/** The tab of a session, opening it (without switching to it) if it has none. */
export async function tabForSession(sessionId, cwd) {
  if (!app.tabs.some((x) => x.sessionId === sessionId)) await openSession(sessionId, cwd ?? historyOf(sessionId)?.cwd ?? app.home, undefined, { navigate: false });
  return app.tabs.find((x) => x.sessionId === sessionId) ?? null;
}

/** Click on a chat in the sidebar: show it (in the active pane when split). */
export async function openChat(sessionId, cwd) {
  if (app.page !== 'split') return openSession(sessionId, cwd);
  const t = await tabForSession(sessionId, cwd);
  if (t) showInSplit(t);
}

/** "Split" button on a sidebar chat: open it next to what you are looking at. */
export const splitChat = (sessionId, cwd) => openInSplit(sessionId, cwd, 'right');

/** Open a session on one side of what you are looking at: zone = left | right | top | bottom. */
export async function openInSplit(sessionId, cwd, zone) {
  const t = await tabForSession(sessionId, cwd);
  if (t) dropTab(t.termId, zone);
}

/** A chat's dot in the sidebar: working | waiting | replied | idle (open) | '' (not open). */
export function chatDot(sessionId) {
  const t = app.tabs.find((x) => x.sessionId === sessionId);
  if (!t?.started || t.exited) return '';
  if (isAsking(sessionId)) return 'waiting';
  const st = liveOf(sessionId)?.status;
  if (st === 'waiting') return 'waiting';
  if (st === 'busy') return 'working';
  return app.replied[sessionId] ? 'replied' : 'idle';
}


// ---------- 1.5: chats without a project ----------
/** Open the "New chat" sheet (optionally with a folder filled in). */
export function openNewChat(cwd = null, { projectId = null, first = '', files = [], opts = null, where = null } = {}) {
  app.newChat = { cwd, projectId, first, files, opts, where };
}

/** Show a just-opened tab next to the one you are looking at (a split), or in a free pane when already split. */
function openBeside(tab) {
  const cur = currentTab();
  const res = L.splitForDrop(app.page === 'split' ? $state.snapshot(app.split) : null, cur?.sessionId ?? null, tab.sessionId, 'right');
  app.split = res;
  saveSplit();
  app.page = 'split';
  app.focusTerm = tab.termId;
  rememberPlace();
}

/** Last choices in the sheet: { cwd, model, effort, mode, view } */
export const newChatDefaults = () => pref('newChatDefaults', {});
export const recentFolders = () => L.recentFolders(pref('recentFolders', []), app.history, app.home);

/** The terminal asks Claude Code's own trust question; chat mode never does, so Yeacrew asks once per folder. */
export async function folderOk(cwd, { away = false, force = false } = {}) {
  const okayed = pref('okayedFolders', []);
  if (!L.folderNeedsOk(cwd, app.home, app.projects.map((p) => p.root), okayed)) return true;
  if (away && !force) throw new NeedsOk(`${L.tildePath(cwd, app.home)} is not one of your projects. Claude will be able to read, and as its permissions allow change, the files in it. Do you trust this folder?`);
  const ok = force || await ask({
    kind: 'confirm',
    title: 'Work in this folder?',
    message: `${L.tildePath(cwd, app.home)} is not one of your projects. Claude can read the files in it and — as your permission mode allows — change them and run commands there. Only continue if you trust this folder.`,
    confirm: 'Yes, I trust this folder',
  });
  if (ok) setPref('okayedFolders', [...okayed, cwd]);
  return !!ok;
}

/**
 * Start a session in any folder, linked to no project (it shows as "unlinked" and can be linked to a role later).
 * setup: { cwd, name, system, first, files, view, opts: { model, effort, mode, addDirs } }
 */
export async function startLooseChat(setup) {
  const cwd = L.trimFolder((setup.cwd ?? '').trim()) || app.home;
  const info = await invoke('file_info', { path: cwd });
  if (!info.exists || !info.isDir) {
    toast(`Not a folder: ${cwd}`, true);
    return false;
  }
  const view = setup.view ?? app.sessionView;
  if (view === 'chat' && !(await folderOk(cwd, setup))) return false;
  const opts = Object.fromEntries(Object.entries(setup.opts ?? {}).filter(([, v]) => (Array.isArray(v) ? v.length : v)));
  const name = (setup.name ?? '').trim();
  // started inside one of a project's roles: the role's own setup (instructions, model, handoffs) applies
  if (setup.role) {
    const project = app.projects.find((p) => p.id === setup.role.projectId);
    const node = project?.nodes.find((n) => n.id === setup.role.nodeId);
    if (!project || !node) return false;
    app.newChat = null;
    const sid = await newChatInNode(project, node);
    const t = sid && app.tabs.find((x) => x.sessionId === sid);
    if (t && (setup.first?.trim() || setup.files?.length)) t.first = { text: setup.first.trim(), files: setup.files ?? [] };
    return !!t;
  }
  const sessionId = crypto.randomUUID();
  const tab = {
    termId: newTermId(),
    sessionId,
    cwd,
    args: L.looseChatArgs(sessionId, { name, system: setup.system, opts }, app.permMode),
    title: name || L.baseName(cwd) || 'New chat',
    view,
    opts,
    exited: false,
    code: null,
    started: true,
    provider: setup.provider || null,
  };
  if (tab.provider) setPref('sessionProvider', { ...pref('sessionProvider', {}), [sessionId]: tab.provider });
  const first = (setup.first ?? '').trim();
  if (first || setup.files?.length) {
    if (view === 'chat') tab.first = { text: first, files: setup.files ?? [] };
    else sendWhenReady(sessionId, first, 'first message').catch(() => {});
  }
  setPref('recentFolders', [cwd, ...pref('recentFolders', []).filter((f) => f !== cwd)].slice(0, 8));
  setPref('newChatDefaults', { cwd, model: opts.model ?? '', effort: opts.effort ?? '', mode: opts.mode ?? '', provider: setup.provider || '', view, where: setup.where ?? newChatDefaults().where ?? 'tab' });
  const hadCurrent = !!currentTab();
  app.tabs.push(tab);
  if (setup.away) return sessionId;
  if (setup.where === 'beside' && hadCurrent) openBeside(tab);
  else if (app.page === 'split') {
    // "new tab" while split: use a free pane if there is one, else leave the split and show it
    const free = app.split.panes.slice(0, L.paneCount(app.split.layout)).findIndex((x) => !x);
    if (free >= 0) showInSplit(tab, free);
    else place(tab.termId, true);
  } else place(tab.termId, true);
  app.newChat = null;
  return true;
}

// ---------- 1.8: live options, account, providers ----------
/** Keep Claude's own lists (models, built-in agent types) for the pickers; saved so they show before any session runs. */
export function takeClaudeOptions({ models, agents }) {
  if (models?.length && JSON.stringify(models) !== JSON.stringify($state.snapshot(app.models))) {
    app.models = models;
    setPref('models', $state.snapshot(app.models));
  }
  if (agents?.length && JSON.stringify(agents) !== JSON.stringify($state.snapshot(app.agentTypes))) {
    app.agentTypes = agents;
    setPref('agentTypes', $state.snapshot(app.agentTypes));
  }
}

/** Ask Claude Code for its current models, agents and version (no tokens). Automatic at most every 6 h; force = Refresh button. */
export async function refreshClaudeInfo(force = false) {
  const last = app.claudeInfo;
  if (!force && last && Date.now() - last.at < 6 * 3600_000) return true;
  try {
    const info = await invoke('claude_info', { cwd: null });
    takeClaudeOptions({ models: info.models, agents: info.agents });
    const latest = await invoke('claude_latest').catch(() => '');
    app.claudeInfo = { version: info.version ?? '', latest: latest || last?.latest || '', at: Date.now() };
    setPref('claudeInfo', app.claudeInfo);
    return true;
  } catch (e) {
    if (force) toast(`Could not refresh: ${e}`, true);
    return false;
  }
}

/** A newer Claude Code than the installed one exists (version string) or ''. */
export const claudeUpdateAvailable = () => (app.claudeInfo && L.isNewer(app.claudeInfo.latest, app.claudeInfo.version) ? L.versionOf(app.claudeInfo.latest) : '');

export async function refreshAccount() {
  try {
    app.account = await invoke('auth_status');
  } catch {
    app.account = { loggedIn: false };
  }
}

export async function refreshProviders() {
  try {
    app.providers = await invoke('providers_list');
  } catch {}
}

/** The provider (other AI server) with this id, if any. */
export const providerById = (id) => app.providers.find((p) => p.id === id) ?? null;

// ---------- 1.9: right-click menus, own colour / theme per chat, role and project ----------
const saveLooks = (looks) => {
  if (looks === app.looks) return;
  app.looks = looks;
  setPref('looks', $state.snapshot(app.looks));
};
const LOOK_KEY = { chat: 's', role: 'r', project: 'p' };
// a project's colour lives in its project file (as before 1.9); everything else in the looks pref
const projectOwn = (p) => (p ? { theme: app.looks[`p:${p.id}`]?.theme ?? null, accent: p.accent ?? null } : null);

/** What is set on this very chat / role / project: { accent, theme } (null = nothing). */
export function ownLook(kind, id) {
  if (kind === 'project') return projectOwn(app.projects.find((p) => p.id === id)) ?? { accent: null, theme: null };
  const l = app.looks[`${LOOK_KEY[kind]}:${id}`];
  return { accent: l?.accent ?? null, theme: l?.theme ?? null };
}

/** Where a chat's / role's theme comes from when it has none of its own: { from: 'role' | 'project' | null } */
export function inheritedLook(kind, id) {
  const link = kind === 'chat' ? linkOf(id) : null;
  const project = link?.project ?? (kind === 'role' ? app.projects.find((p) => p.nodes.some((n) => n.id === id)) : null);
  if (link && ownLook('role', link.node.id).theme) return { from: 'role' };
  return { from: project && projectOwn(project).theme ? 'project' : null };
}

export async function setLook(kind, id, patch) {
  if (kind === 'project' && 'accent' in patch) {
    await call('set_project_accent', { projectId: id, accent: patch.accent });
    return refreshProjects();
  }
  saveLooks(L.patchLook(app.looks, `${LOOK_KEY[kind]}:${id}`, patch));
}

/** The look on screen: { theme (null = the app's), accent (css), colour (for tabs and the sidebar) }. */
const finish = (levels) => {
  const l = L.resolveLook(levels);
  // accent is used inside the look's own theme, colour on the app's: each in the shade readable there
  return {
    theme: l.theme ?? undefined,
    accent: L.accentShade(l.accent, l.theme ? L.isDark(l.theme) : app.dark) || L.THEME_ACCENT,
    colour: L.accentShade(L.lookColour(l), app.dark),
  };
};
export const projectLook = (project) => finish([projectOwn(project)]);
export const roleLook = (project, node) => finish([node && ownLook('role', node.id), projectOwn(project)]);
export function sessionLook(sessionId) {
  const l = linkOf(sessionId);
  return finish([ownLook('chat', sessionId), l && ownLook('role', l.node.id), projectOwn(l?.project)]);
}

export async function copyText(text, say = true) {
  try {
    await invoke('clipboard_copy', { text });
    if (say) toast('Copied.');
    return true;
  } catch (e) {
    toast(e, true);
    return false;
  }
}

export async function renameChat(sessionId) {
  const was = historyOf(sessionId)?.title ?? '';
  const title = await ask({ kind: 'input', title: 'Rename chat', value: was, confirm: 'Rename' });
  if (!title || title === was) return;
  await call('rename_chat', { sessionId, title });
  await refreshHistory();
  const tab = app.tabs.find((t) => t.sessionId === sessionId);
  if (tab && !linkOf(sessionId)) tab.title = title;
}

export async function renameProject(project) {
  const name = await ask({ kind: 'input', title: 'Rename project', value: project.name, confirm: 'Rename' });
  if (!name || name === project.name) return;
  await call('rename_project', { projectId: project.id, name });
  await refreshProjects();
}
