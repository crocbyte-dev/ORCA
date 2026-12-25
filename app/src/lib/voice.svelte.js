// Voice input: one microphone for the whole window. The Rust side (voice.rs) records and turns speech into text on
// this computer; here is who asked for it, how loud it is, and the one-time download of the speech model.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { cleanSpeech } from './speech.js';
import { app } from './state.svelte.js';

export const voice = $state({
  ready: null, // speech model on this computer? null = not asked yet
  size: 0,
  phase: 'off', // off | starting | on | writing
  owner: null, // the message box that is listening
  levels: [0, 0, 0, 0, 0], // the last loudness values, for the bars
  secs: 0,
  down: null, // { done, total } while downloading
  error: '',
});

let give = null; // gets the text
listen('voice-level', (e) => {
  if (voice.phase !== 'on') return;
  voice.levels = [...voice.levels.slice(1), e.payload.level];
  voice.secs = e.payload.secs;
  if (e.payload.broke || e.payload.secs >= e.payload.max) finishVoice();
}).catch(() => {});
listen('voice-progress', (e) => voice.down && (voice.down = e.payload)).catch(() => {});

export async function checkVoice() {
  try {
    const st = await invoke('voice_status');
    voice.ready = st.ready;
    voice.size = st.size;
    if (st.downloading) voice.down ??= { done: 0, total: st.size };
  } catch {}
  return voice.ready;
}

export async function downloadVoice() {
  if (voice.down) return;
  voice.error = '';
  voice.down = { done: 0, total: voice.size };
  try {
    await invoke('voice_download');
  } catch (e) {
    if (String(e) !== 'stopped') voice.error = String(e);
  }
  voice.down = null;
  await checkVoice();
}
export const stopVoiceDownload = () => invoke('voice_download_stop');
export async function removeVoice() {
  await invoke('voice_remove');
  await checkVoice();
}

export async function startVoice(owner, onText) {
  if (voice.phase !== 'off') return;
  Object.assign(voice, { phase: 'starting', owner, error: '', secs: 0, levels: [0, 0, 0, 0, 0] });
  give = onText;
  try {
    await invoke('voice_start');
    if (voice.phase === 'starting') voice.phase = 'on';
    else await invoke('voice_cancel'); // cancelled while the microphone was still opening
  } catch (e) {
    Object.assign(voice, { phase: 'off', error: String(e) });
  }
}

/** Stop and write it down. Returns whether any words came out. */
export async function finishVoice() {
  if (voice.phase !== 'on') return false;
  voice.phase = 'writing';
  const to = give;
  let text = '';
  try {
    text = cleanSpeech(await invoke('voice_stop'), app.voiceTidy);
    if (text) to?.(text);
    else voice.error = 'No words were heard. Try again a bit closer to the microphone.';
  } catch (e) {
    voice.error = String(e);
  }
  voice.phase = 'off';
  return !!text;
}

export async function cancelVoice() {
  const was = voice.phase;
  if (was !== 'on' && was !== 'starting') return;
  voice.phase = 'off';
  give = null;
  if (was === 'on') await invoke('voice_cancel').catch(() => {});
}
