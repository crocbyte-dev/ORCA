// What each right-click menu offers. Every builder returns a function that makes the items, so a menu that stays
// open (theme, colour) redraws with the new state. Where: elements carry data-ctx="chat:<session id>",
// "tab:<term id>", "project:<id>" or "role:<project id>/<role id>"; chats, terminals and text boxes are recognised.
import { saveProjectAsCrew } from './crew.svelte.js';
import { followOnPhone, stopFollowing } from './follow.svelte.js';
import { invoke } from '@tauri-apps/api/core';
import {
  app, openChat, openInSplit, historyOf, linkOf, chooseLink, unlinkSession, archiveChat, deleteChat, renameChat, sessionTitle,
  confirmCloseTab, openProject, openNewChat, currentTab, addNode, renameProject, removeProject, openNode, newChatInNode,
  activeSession, renameNode, deleteNode, setLook, ownLook, ask, toast, copyText, attachPaths, openSettings, addProject,
  openSwitcher, setTabView, inheritedLook, openFile,
} from './state.svelte.js';
import { ACCENTS, THEMES, uriListToPaths } from './logic.js';
import { FACES, FACE_IDS, faceFor, resolveFace } from './faces.js';

const SEP = { sep: true };
const ZONES = [['right', 'Right'], ['left', 'Left'], ['top', 'Top'], ['bottom', 'Bottom']];
const splitMenu = (run) => () => ZONES.map(([z, label]) => ({ label, run: () => run(z) }));

/** kind: 'chat' | 'role' | 'project' */
function themeMenu(kind, id) {
  return () => {
    const own = ownLook(kind, id);
    const up = inheritedLook(kind, id);
    const custom = own.accent && !ACCENTS.includes(own.accent);
    return [
      { head: 'Colour' },
      {
        colours: [
          { none: true, on: !own.accent, title: 'No own colour', run: () => setLook(kind, id, { accent: null }) },
          ...ACCENTS.map((c, i) => ({ value: c, css: c, on: own.accent === c, title: `Colour ${i + 1}`, run: () => setLook(kind, id, { accent: c }) })),
        ],
      },
      {
        label: 'Custom colour…', icon: 'palette', checked: !!custom, hint: custom ? own.accent : '',
        run: async () => {
          const c = await ask({ kind: 'colour', title: 'Custom colour', value: own.accent ?? ACCENTS[0], confirm: 'Use it' });
          if (c) setLook(kind, id, { accent: c });
        },
      },
      SEP,
      { head: 'Theme' },
      { label: up.from ? `Same as the ${up.from}` : 'Same as the app', checked: !own.theme, keep: true, run: () => setLook(kind, id, { theme: null }) },
      ...THEMES.map((t) => ({ label: t.name, preview: t.swatch, checked: own.theme === t.id, keep: true, run: () => setLook(kind, id, { theme: t.id }) })),
    ];
  };
}

/** A role's character: automatic (from its name) or one you pick. Own pictures are set in the details panel. */
const faceMenu = (n) => () => {
  const saved = app.looks[`r:${n.id}`]?.face;
  const own = !!saved && !!resolveFace(saved).src;
  return [
    { label: `Automatic (${FACES[faceFor(n.label)].name})`, checked: !saved, keep: true, run: () => setLook('role', n.id, { face: null }) },
    own && { label: 'Your picture', checked: true, keep: true, run: () => {} },
    SEP,
    ...FACE_IDS.map((id) => ({ label: FACES[id].name, checked: saved === id, keep: true, run: () => setLook('role', n.id, { face: id }) })),
  ].filter(Boolean);
};

const openFolder = (path) => invoke('open_external', { path }).catch((e) => toast(e, true));

function chatItems(sessionId, { inside = false } = {}) {
  const h = historyOf(sessionId);
  const tab = app.tabs.find((t) => t.sessionId === sessionId);
  const link = linkOf(sessionId);
  const cwd = h?.cwd ?? tab?.cwd ?? link?.project.root ?? app.home;
  const archived = app.archived.has(sessionId);
  return [
    { head: h?.title ?? tab?.title ?? sessionTitle(sessionId) },
    !inside && { label: 'Open', icon: 'chat', run: () => openChat(sessionId, cwd) },
    { label: 'Open in split', icon: 'tiles', sub: splitMenu((z) => openInSplit(sessionId, cwd, z)) },
    { label: 'Theme', icon: 'palette', sub: themeMenu('chat', sessionId) },
    SEP,
    { label: 'Rename…', icon: 'edit', disabled: !h, title: h ? '' : 'Send a first message, then it can be renamed', run: () => renameChat(sessionId) },
    { label: link ? 'Move to another role…' : 'Link to a role…', icon: 'link', disabled: !h, run: () => chooseLink(h, link?.project.id) },
    link && { label: `Unlink from ${link.node.label}`, run: () => unlinkSession(link.project, link.node, sessionId) },
    { label: 'Copy folder path', icon: 'copy', run: () => copyText(cwd) },
    { label: 'Open folder', icon: 'folder', run: () => openFolder(cwd) },
    { label: 'View a file…', icon: 'note', title: 'Markdown, PDF, images and text', run: async () => { const f = await invoke('pick_files').catch((e) => toast(e, true)); if (f?.[0]) openFile(f[0]); } },
    SEP,
    { label: archived ? 'Unarchive' : 'Archive', icon: 'archive', disabled: !h, run: () => archiveChat(sessionId, !archived) },
    { label: 'Delete…', icon: 'trash', danger: true, disabled: !h, run: () => deleteChat(sessionId) },
  ];
}

function tabItems(termId, opts) {
  const tab = app.tabs.find((t) => t.termId === termId);
  if (!tab) return [];
  const others = app.tabs.filter((t) => t.termId !== termId);
  return [
    ...chatItems(tab.sessionId, opts),
    SEP,
    { label: tab.view === 'chat' ? 'Switch to Terminal' : 'Switch to Chat', icon: 'terminal', run: () => setTabView(tab, tab.view === 'chat' ? 'terminal' : 'chat') },
    !tab.provider && { label: tab.follow ? 'Stop following on phone' : 'Follow on phone…', icon: 'phone', title: 'See this chat in the Claude app', run: () => (tab.follow ? stopFollowing(tab) : followOnPhone(tab)) },
    { label: 'Close', icon: 'close', title: 'Stops the session; the conversation is kept', run: () => confirmCloseTab(tab) },
    { label: 'Close others', disabled: !others.length, run: async () => { for (const t of others) await confirmCloseTab(t); } },
  ];
}

function projectItems(id) {
  const p = app.projects.find((x) => x.id === id);
  if (!p) return [];
  return [
    { head: p.name },
    { label: 'Open', icon: 'home', run: () => openProject(id) },
    { label: 'Open board', icon: 'board', run: () => openProject(id, 'board') },
    { label: 'New chat…', icon: 'chat', run: () => openNewChat(p.root, { projectId: id, where: 'tab' }) },
    { label: 'New chat in split…', icon: 'tiles', disabled: !currentTab(), title: currentTab() ? '' : 'Open a chat first, then a new one can go beside it', run: () => openNewChat(p.root, { projectId: id, where: 'beside' }) },
    { label: 'Add a crew…', icon: 'team', disabled: !!p.error, run: () => (app.templatePick = p) },
    { label: 'Save as a crew…', icon: 'archive', disabled: !!p.error || !p.nodes.length, run: () => saveProjectAsCrew(p) },
    { label: 'Add a role…', icon: 'plus', disabled: !!p.error, run: () => addNode(p) },
    SEP,
    { label: 'Theme', icon: 'palette', sub: themeMenu('project', id) },
    { label: 'Rename…', icon: 'edit', run: () => renameProject(p) },
    { label: 'Copy folder path', icon: 'copy', run: () => copyText(p.root) },
    { label: 'Open folder', icon: 'folder', disabled: !!p.error, run: () => openFolder(p.root) },
    SEP,
    { label: 'Remove from Yeacrew…', icon: 'close', danger: true, run: () => removeProject(p) },
  ];
}

function roleItems(projectId, nodeId) {
  const p = app.projects.find((x) => x.id === projectId);
  const n = p?.nodes.find((x) => x.id === nodeId);
  if (!n) return [];
  const s = activeSession(n);
  return [
    { head: `${n.label} · ${p.name}` },
    { label: s ? 'Open' : 'Start a session', icon: 'chat', run: () => openNode(p, n) },
    {
      label: 'Open in split', icon: 'tiles',
      sub: splitMenu(async (z) => {
        const id = s?.id ?? (await newChatInNode(p, n, { navigate: false }));
        if (id) openInSplit(id, s?.cwd ?? n.launchCwd, z);
      }),
    },
    { label: 'New session', icon: 'plus', run: () => newChatInNode(p, n) },
    SEP,
    { label: 'Character', icon: 'sparkle', sub: faceMenu(n) },
    { label: 'Theme', icon: 'palette', sub: themeMenu('role', nodeId) },
    { label: 'Rename…', icon: 'edit', run: () => renameNode(p, n) },
    SEP,
    { label: 'Delete role…', icon: 'trash', danger: true, title: 'Its sessions are kept (unlinked)', run: () => deleteNode(p, n) },
  ];
}

const appItems = () => [
  { label: 'New chat…', icon: 'chat', hint: 'Ctrl ⇧ N', run: () => openNewChat() },
  { label: 'New project…', icon: 'folder', run: () => addProject() },
  { label: 'Jump to…', icon: 'search', hint: 'Ctrl ⇧ K', run: () => openSwitcher('jump') },
  SEP,
  { label: 'Settings', icon: 'gear', run: () => openSettings() },
];

// ---------- text ----------
/** Type into a text box as if from the keyboard (keeps undo, tells Svelte). */
function typeInto(el, sel, text) {
  el.focus();
  try {
    el.setSelectionRange(...sel);
  } catch {}
  if (document.execCommand(text ? 'insertText' : 'delete', false, text)) return;
  el.setRangeText(text, sel[0], sel[1], 'end');
  el.dispatchEvent(new Event('input', { bubbles: true }));
}
const TEXTY = /^(text|search|url|email|tel|password|)$/;

function inputItems(el) {
  const sel = [el.selectionStart ?? 0, el.selectionEnd ?? 0];
  const picked = el.type === 'password' ? '' : el.value.slice(...sel);
  const fixed = el.readOnly || el.disabled;
  return () => [
    { label: 'Cut', disabled: !picked || fixed, run: async () => (await copyText(picked, false)) && typeInto(el, sel, '') },
    { label: 'Copy', disabled: !picked, run: () => copyText(picked, false) },
    {
      label: 'Paste', disabled: fixed,
      run: async () => {
        try {
          const c = await invoke('clipboard_paste');
          const tab = app.tabs.find((t) => t.termId === el.closest('[data-term]')?.dataset.term);
          const composer = tab && el.matches('.composer-input');
          const files = c.kind === 'image' ? [c.path] : uriListToPaths(c.text ?? '');
          if (files && composer) return attachPaths(tab, files);
          if (c.kind === 'image') return toast('The clipboard holds an image, not text.');
          if (!c.text) return toast('Nothing to paste.');
          typeInto(el, sel, c.text);
        } catch (e) {
          toast(`Couldn't read the clipboard: ${e}`, true);
        }
      },
    },
    SEP,
    { label: 'Select all', disabled: !el.value, run: () => { el.focus(); el.select(); } },
  ];
}

const chatTextOf = (it) => (it?.kind === 'assistant' ? it.blocks.filter((b) => b.type === 'text').map((b) => b.text).join('\n\n') : it?.text ?? '');

/** Right-click in a conversation: copy things, plus everything about the chat itself. */
function messageItems(target, termId) {
  const picked = getSelection()?.toString() ?? '';
  const key = target.closest('[data-key]')?.dataset.key;
  const item = app.chats[termId]?.items.find((i) => String(i.key) === key);
  const whole = chatTextOf(item);
  const code = target.closest('.codeblk')?.querySelector('pre')?.textContent.replace(/\n$/, '');
  const href = target.closest('a')?.getAttribute('href');
  return () => [
    { label: 'Copy', icon: 'copy', disabled: !picked, run: () => copyText(picked) },
    code && { label: 'Copy this block', run: () => copyText(code) },
    href && { label: 'Copy link', run: () => copyText(href) },
    whole && { label: item.kind === 'assistant' ? 'Copy whole reply' : 'Copy message', run: () => copyText(whole) },
    SEP,
    ...tabItems(termId, { inside: true }).slice(1),
  ];
}

/** A real terminal: its own selection, and paste as typed text. */
function terminalItems(el) {
  const t = el.yeacrew;
  const picked = t.selection();
  return () => [
    { label: 'Copy', icon: 'copy', disabled: !picked, run: () => copyText(picked) },
    { label: 'Paste', run: () => t.paste() },
    SEP,
    ...tabItems(t.termId(), { inside: true }).slice(1),
  ];
}

/** The list row, tab or card that was clicked, to keep it marked while its menu is open (null for big areas). */
export function rowOf(target) {
  if (target.closest('input, textarea, .yeacrew-term, .yeacrew-chat')) return null;
  const el = target.closest('.row') ?? target.closest('[data-ctx]');
  return el && !/^(HEADER|SECTION|ARTICLE)$/.test(el.tagName) && el.offsetHeight <= 200 ? el : null;
}

/** The menu for what was clicked (a function that makes its items), or null for none. */
export function menuFor(target) {
  const term = target.closest('.yeacrew-term');
  if (term?.yeacrew) return terminalItems(term);
  const box = target.closest('input, textarea');
  if (box && (box.tagName === 'TEXTAREA' || TEXTY.test(box.type))) return inputItems(box);
  const chat = target.closest('.yeacrew-chat');
  if (chat) return messageItems(target, chat.dataset.term);
  const picked = getSelection()?.toString() ?? '';
  const [, kind, id] = /^(\w+):(.*)$/.exec(target.closest('[data-ctx]')?.dataset.ctx ?? '') ?? [];
  if (kind === 'chat') return () => chatItems(id);
  if (kind === 'tab') return () => tabItems(id);
  if (kind === 'project') return () => projectItems(id);
  if (kind === 'role') return () => roleItems(...id.split('/'));
  if (app.modal || app.newChat || app.switcher || app.viewer || picked) return picked ? () => [{ label: 'Copy', icon: 'copy', run: () => copyText(picked) }] : null;
  return appItems;
}
