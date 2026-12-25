<script>
  // A new chat: where, and what to do. Model, effort and permission are one line, as on the computer.
  import { s, act, openChat, toast } from './link.svelte.js';
  import { describeChat } from '../lib/logic.js';
  import ChatSettings from '../lib/ChatSettings.svelte';
  import Icon from '../lib/Icon.svelte';

  let { at, onclose } = $props();
  const h = $derived(s.home);
  const places = $derived([
    ...h.projects.filter((p) => !p.error).flatMap((p) => [{ v: `p:${p.id}`, label: p.name, cwd: p.root }, ...p.roles.map((r) => ({ v: `r:${p.id}/${r.id}`, label: `${p.name} › ${r.label}`, projectId: p.id, nodeId: r.id }))]),
    ...h.folders.filter((f) => !h.projects.some((p) => p.root === f.path)).map((f) => ({ v: `f:${f.path}`, label: f.label, cwd: f.path })),
  ]);
  let where = $state(at.nodeId ? `r:${at.projectId}/${at.nodeId}` : '');
  const place = $derived(places.find((p) => p.v === where) ?? places[0]);
  let text = $state('');
  let box = $state(null);
  $effect(() => box?.focus());
  let busy = $state(false);
  let o = $state({ model: s.home.start.model, effort: s.home.start.effort, mode: s.home.start.mode });
  const label = $derived(h.start.models.find((m) => m.value === o.model)?.label ?? 'Default');
  const segments = $derived(describeChat({ model: label === 'Default' ? 'Default model' : label, effort: o.effort, mode: o.mode || h.start.permMode }));
  const sections = $derived([['model', 'Model', h.start.models], ['effort', 'Effort', h.start.efforts], ['mode', 'Permissions', h.start.modes]].map(([key, l, items]) => ({ key, label: l, items, value: o[key], onpick: (v) => (o[key] = v) })));

  async function start() {
    busy = true;
    const r = await act('chat.new', { projectId: place.projectId, nodeId: place.nodeId, cwd: place.cwd, text: text.trim(), opts: $state.snapshot(o) });
    busy = false;
    if (!r.ok) return;
    onclose();
    setTimeout(() => openChat(r.value).catch(toast), 350); // after the sheet's own "back"
  }
</script>

<div class="sheet-bg" role="dialog" aria-label="New chat">
  <div class="sheet-in">
    <header><b>New chat</b><button class="icon big" aria-label="Close" onclick={onclose}><Icon name="close" size={18} /></button></header>
    <label>Where<select value={place?.v} onchange={(e) => (where = e.currentTarget.value)}>{#each places as p (p.v)}<option value={p.v}>{p.label}</option>{/each}</select></label>
    <textarea rows="4" bind:this={box} bind:value={text} placeholder="What do you want to work on?" aria-label="First message"></textarea>
    {#if place?.nodeId}<span class="quiet small">Uses this role’s own model, permissions and instructions.</span>{:else}<ChatSettings sheet {segments} {sections} />{/if}
    <button class="btn primary" disabled={busy || !place || (!text.trim() && !place.nodeId) || s.link !== 'on'} onclick={start}>{busy ? 'Starting…' : 'Start'}</button>
  </div>
</div>

<style>
  .sheet-bg { position: fixed; inset: 0; z-index: 60; background: rgb(3 5 9 / 0.6); display: flex; align-items: flex-end; }
  .sheet-in { width: 100%; max-height: 92dvh; overflow-y: auto; display: flex; flex-direction: column; gap: 12px; padding: 12px 14px calc(16px + env(safe-area-inset-bottom)); border-radius: 18px 18px 0 0; background: var(--surface); }
  header { display: flex; align-items: center; justify-content: space-between; font-size: 18px; }
  .big { width: 44px; height: 44px; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 13px; color: var(--muted); }
  select { height: 46px; font-size: 16px; }
  textarea { padding: 12px 14px; }
</style>
