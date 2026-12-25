// Follow on phone: a chat runs in its terminal with Claude Code's Remote Control, so the Claude app shows it, and the
// phone lock (phonelock.rs) asks for a code before it takes a message. Here: starting, stopping and watching that.
import { invoke } from '@tauri-apps/api/core';
import { app, ask, toast, linkOf, liveOf, sessionTitle, restartTab, activateTab, refreshPhoneLock } from './state.svelte.js';
import { lockKey, chatLock } from './phonelogic.js';

export const keyOf = (tab) => lockKey(linkOf(tab.sessionId));
export const lockName = (key) => (key === '_' ? 'Chats without a project' : app.projects.find((p) => p.id === key)?.name ?? 'Removed project');
/** 'off' | 'starting' | 'locked' | 'open' */
export const followState = (tab) => chatLock(tab, app.phoneLock);

export async function followOnPhone(tab) {
  if (!tab || tab.follow) return;
  if (tab.provider) return toast('Only chats that run on Claude itself can be followed in the Claude app.', true);
  const key = keyOf(tab);
  await refreshPhoneLock();
  if (!app.phoneLock.projects[key]) {
    app.lockSetup = { key, then: () => followOnPhone(tab) };
    return;
  }
  if (!tab.started) await activateTab(tab);
  if (!tab.started) return;
  if (!tab.exited && liveOf(tab.sessionId)?.status === 'busy') {
    const ok = await ask({ kind: 'confirm', title: 'Follow on phone now?', message: 'This chat is replying right now. Following restarts it in its terminal, which cuts this reply off. The conversation is kept.', confirm: 'Follow' });
    if (!ok) return;
  }
  tab.before = tab.view;
  tab.view = 'terminal';
  tab.follow = true;
  restartTab(tab);
  watch();
}

export async function stopFollowing(tab, { force = false } = {}) {
  if (!tab?.follow) return;
  if (!force && !tab.exited && liveOf(tab.sessionId)?.status === 'busy') {
    const ok = await ask({ kind: 'confirm', title: 'Stop following now?', message: 'This chat is working right now. Stopping restarts it without the phone, which cuts this reply off and ends jobs it started. The conversation is kept.', confirm: 'Stop following' });
    if (!ok) return;
  }
  tab.follow = false;
  tab.view = tab.before ?? tab.view;
  restartTab(tab);
}

export async function setLocked(tab, locked) {
  await invoke('phone_lock_set', { project: keyOf(tab), chat: tab.sessionId, open: !locked }).catch((e) => toast(e, true));
  await refreshPhoneLock();
}

/** What Term.svelte hands to Rust: every terminal chat of a locked project gets the check, a followed one also Remote Control. */
export function phoneArgs(tab) {
  if (tab.provider) return null;
  return { project: keyOf(tab), chat: tab.sessionId, on: !!tab.follow, name: sessionTitle(tab.sessionId).startsWith('New chat (') ? tab.title : sessionTitle(tab.sessionId) };
}

// While a chat is followed: keep its lock sign right, and make sure the check really runs in it.
let timer = null;
const since = {}; // termId -> when its terminal started
function watch() {
  timer ??= setInterval(async () => {
    const tabs = app.tabs.filter((t) => t.follow && t.started && !t.exited);
    if (!app.tabs.some((t) => t.follow)) {
      clearInterval(timer);
      timer = null;
      return;
    }
    await refreshPhoneLock();
    for (const t of tabs) {
      since[t.termId] ??= Date.now();
      if (app.phoneLock.chats[t.sessionId]?.alive) continue;
      if (app.asking[t.sessionId]) since[t.termId] = Date.now(); // "do you trust this folder?" is still open
      else if (Date.now() - since[t.termId] > 45_000) {
        stopFollowing(t, { force: true });
        toast('Stopped following: the phone lock did not start in this chat, so it would not have been protected. Update Claude Code (Settings › Claude & models) and try again.', true);
      }
    }
  }, 1500);
}
