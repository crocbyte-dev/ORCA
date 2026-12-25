<script>
  // Small in-app dialogs: confirm, text input, and "link chat to node".
  import { app } from './state.svelte.js';

  const m = $derived(app.modal);
  let value = $state('');
  let projectId = $state('');
  let nodeChoice = $state('__new'); // node id or "__new"
  let newLabel = $state('');
  let inputEl = $state();
  let dialogEl = $state();

  $effect(() => {
    if (!m) return;
    value = m.value ?? '';
    if (m.kind === 'link') {
      projectId = m.projectId;
      nodeChoice = '__new';
      newLabel = (m.item.title || 'Role').slice(0, 40);
    }
    // a question without a text box takes the focus itself, so Enter / Escape never reach what is behind it
    queueMicrotask(() => (inputEl ?? dialogEl)?.focus());
  });

  const project = $derived(app.projects.find((p) => p.id === projectId));

  // When the project changes, default to its first node if it has any.
  $effect(() => {
    if (m?.kind === 'link' && project) nodeChoice = project.nodes[0]?.id ?? '__new';
  });

  function ok() {
    if (m.kind === 'confirm') return m.resolve(true);
    if (m.kind === 'input') return m.resolve(value.trim() || null);
    if (m.kind === 'colour') return /^#[0-9a-f]{6}$/i.test(value.trim()) && m.resolve(value.trim().toLowerCase());
    if (m.kind === 'link') {
      if (nodeChoice === '__new') {
        if (!newLabel.trim()) return;
        return m.resolve({ projectId, nodeId: null, newLabel: newLabel.trim() });
      }
      return m.resolve({ projectId, nodeId: nodeChoice });
    }
  }

  function key(e) {
    if (e.key === 'Escape') m.resolve(null);
    if (e.key === 'Enter' && !['SELECT', 'BUTTON'].includes(e.target.tagName)) ok();
  }
</script>

{#if m}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={() => m.resolve(null)}>
    <div class="dialog" bind:this={dialogEl} onclick={(e) => e.stopPropagation()} onkeydown={key} role="dialog" tabindex="-1">
      <h3>{m.kind === 'link' ? 'Link session to a role' : m.title}</h3>

      {#if m.kind === 'confirm'}
        <p class="msg">{m.message}</p>
      {:else if m.kind === 'input'}
        <input bind:this={inputEl} bind:value placeholder={m.placeholder ?? ''} />
      {:else if m.kind === 'colour'}
        <div class="colour">
          <input type="color" bind:value aria-label="Pick a colour" />
          <input bind:this={inputEl} bind:value placeholder="#a78bfa" spellcheck="false" aria-label="Colour code" />
        </div>
      {:else if m.kind === 'link'}
        <p class="chat">“{m.item.title}”</p>
        <label>Project
          <select bind:value={projectId}>
            {#each app.projects as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
          </select>
        </label>
        <div class="choices">
          {#each project?.nodes ?? [] as n (n.id)}
            <label class="choice"><input type="radio" bind:group={nodeChoice} value={n.id} /> {n.label} <span class="muted">({n.sessions.length})</span></label>
          {/each}
          <label class="choice"><input type="radio" bind:group={nodeChoice} value="__new" /> New role:</label>
          {#if nodeChoice === '__new'}
            <input bind:this={inputEl} bind:value={newLabel} placeholder="Role name" />
          {/if}
        </div>
      {/if}

      <div class="buttons">
        <button class="btn" onclick={() => m.resolve(null)}>Cancel</button>
        {#if m.alt}<button class="btn" onclick={() => m.resolve(false)}>{m.alt}</button>{/if}
        <button class="btn primary" onclick={ok}>{m.confirm ?? (m.kind === 'link' ? 'Link' : 'OK')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    display: grid;
    place-items: center;
    z-index: 50;
  }
  .dialog {
    outline: none;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--r-m);
    padding: 16px 18px;
    width: min(460px, calc(100vw - 32px));
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.4);
  }
  .msg {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  h3 {
    margin: 0 0 10px;
    font-size: var(--t-l);
  }
  p {
    color: var(--muted);
    line-height: 1.45;
    margin: 0 0 12px;
  }
  .chat {
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  label {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-bottom: 8px;
  }
  select,
  input:not([type]) {
    flex: 1;
    width: 100%;
  }
  .colour {
    display: flex;
    gap: 8px;
  }
  .colour input[type='color'] {
    width: 46px;
    height: 32px;
    padding: 2px;
    flex: none;
  }
  .choices {
    max-height: 220px;
    overflow-y: auto;
    margin-bottom: 4px;
  }
  .choice {
    margin-bottom: 4px;
  }
  .muted {
    color: var(--muted);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
  .buttons .btn {
    flex: none;
    overflow: visible;
  }
</style>
