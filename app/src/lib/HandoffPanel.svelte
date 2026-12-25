<script>
  // One link's handoffs: read them, write one, deliver, ask the sender for one, make it auto, or delete the link.
  import { invoke } from '@tauri-apps/api/core';
  import { projectLook,
    app, linksOf, addNote, markRead, deliverToNode, askForHandoff, toast, setLinkAuto, saveGraph, refreshHistory, ask,
  } from './state.svelte.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';

  const v = $derived(app.linkView);
  const project = $derived(v && app.projects.find((p) => p.id === v.projectId));
  const link = $derived(v && linksOf(v.projectId).find((l) => l.id === v.linkId));
  const from = $derived(project?.nodes.find((n) => n.id === link?.from));
  const to = $derived(project?.nodes.find((n) => n.id === link?.to));

  let text = $state(null); // { read, unread, size, path }
  let note = $state('');
  let showOld = $state(false);

  // Reload whenever the file grows/shrinks or delivery moves (polled every few seconds).
  $effect(() => {
    if (!v || !link) {
      text = null;
      return;
    }
    link.size;
    link.delivered;
    invoke('read_handoff', { projectId: v.projectId, linkId: v.linkId })
      .then((t) => (text = t))
      .catch((e) => toast(e, true));
  });

  const close = () => (app.linkView = null);

  async function add() {
    if (!note.trim()) return;
    try {
      await addNote(v.projectId, v.linkId, note);
      note = '';
    } catch {}
  }

  async function removeLink() {
    const ok = await ask({
      kind: 'confirm',
      title: `Delete the link ${from?.label} → ${to?.label}?`,
      message: 'The line disappears from the Board. Handoffs already written stay in their file.',
      confirm: 'Delete link',
    });
    if (!ok) return;
    const g = await invoke('get_graph', { projectId: v.projectId });
    await saveGraph(v.projectId, g.positions, g.links.filter((l) => l.id !== v.linkId), g.windows);
    close();
    await refreshHistory();
  }
</script>

{#if v && project}
  <aside class="panel" style="--accent: {projectLook(project).colour}" aria-label="Handoffs {from?.label} to {to?.label}">
    <header>
      <Face label={from?.label} id={from?.id} size={30} />
      <div class="title">{from?.label ?? link?.from} <span class="arrow">→</span> {to?.label ?? link?.to}</div>
      <Face label={to?.label} id={to?.id} size={30} />
      <button class="icon sm" title="Close" aria-label="Close" onclick={close}><Icon name="close" size={14} /></button>
    </header>

    {#if !link}
      <p class="muted">This link no longer exists.</p>
    {:else}
      <label class="auto">
        <input type="checkbox" checked={link.auto} onchange={(e) => setLinkAuto(v.projectId, v.linkId, e.currentTarget.checked)} />
        <span><b>Auto-talk</b> — deliver by itself when {to?.label} is free, and ask {from?.label} for a handoff after each turn.</span>
      </label>

      <div class="actions">
        <button class="btn primary" disabled={!link.unread} onclick={() => deliverToNode(project, to)}>
          Deliver to {to?.label}{link.unread ? ` (${link.unread})` : ''}
        </button>
        <button class="btn" onclick={() => askForHandoff(project, link.id)}>Ask {from?.label} for one</button>
        {#if link.unread}<button class="btn ghost" onclick={() => markRead(v.projectId, v.linkId)}>Mark read</button>{/if}
      </div>

      <div class="notes">
        {#if text}
          {#if text.unread.trim()}
            <div class="cap new">New — not delivered yet</div>
            <pre class="new">{text.unread.trim()}</pre>
          {:else}
            <p class="muted">Nothing new on this link.</p>
          {/if}
          {#if text.read.trim()}
            <button class="cap more" onclick={() => (showOld = !showOld)}>{showOld ? '▾' : '▸'} Delivered earlier</button>
            {#if showOld}<pre class="old">{text.read.trim()}</pre>{/if}
          {/if}
        {/if}
      </div>

      <div class="compose">
        <textarea bind:value={note} placeholder="Write a handoff for {to?.label}…"></textarea>
        <div class="row">
          <span class="muted path ellipsis" title={link.path}>{link.path.replace(/^\/home\/[^/]+/, '~')}</span>
          <button class="btn small" disabled={!note.trim()} onclick={add}>Add</button>
        </div>
      </div>
      <button class="btn small danger del" onclick={removeLink}><Icon name="trash" size={12} /> Delete link</button>
    {/if}
  </aside>
{/if}

<style>
  .panel {
    position: absolute;
    top: 10px;
    right: 10px;
    bottom: 10px;
    width: min(420px, calc(100% - 20px));
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    --behind: var(--surface-2);
    border: 1px solid var(--line-2);
    animation: rise 0.18s ease-out;
    box-shadow: var(--shadow);
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .title {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1;
    font-weight: 650;
    font-size: var(--t-l);
  }
  .arrow {
    color: var(--muted);
  }
  .auto {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: var(--t-s);
    line-height: 1.45;
    color: var(--fg-2);
    padding: 8px 10px;
    border-radius: var(--r-m);
    background: var(--surface-3);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .notes {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .cap.new {
    color: var(--attn);
    margin: 6px 0;
    display: block;
  }
  .more {
    margin: 10px 0 6px;
    display: block;
  }
  pre {
    white-space: pre-wrap;
    word-break: break-word;
    font: var(--t-s)/1.5 var(--mono);
    margin: 0;
    padding: 9px 11px;
    border-radius: var(--r-m);
    background: var(--surface);
    border: 1px solid var(--line);
  }
  pre.new {
    border-color: color-mix(in srgb, var(--attn) 50%, var(--line));
  }
  pre.old {
    opacity: 0.75;
  }
  .compose {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .compose textarea {
    height: 84px;
    resize: vertical;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .path {
    flex: 1;
    font: var(--t-xs) var(--mono);
  }
  .del {
    align-self: flex-start;
  }
</style>
