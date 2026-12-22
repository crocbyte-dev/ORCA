<script>
  // Pick a ready-made node setup for a project. Everything it adds can be edited afterwards.
  import { app, applyTemplate } from './state.svelte.js';
  import { TEMPLATES } from './logic.js';

  const project = $derived(app.templatePick);
  let busy = $state(false);

  async function apply(t) {
    busy = true;
    const p = project;
    app.templatePick = null;
    try {
      await applyTemplate(p, t);
    } finally {
      busy = false;
    }
  }
</script>

{#if project}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={() => (app.templatePick = null)}>
    <div class="dialog" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === 'Escape' && (app.templatePick = null)} role="dialog" tabindex="-1">
      <h3>Add a template to {project.name}</h3>
      <p class="note">
        Suggestions to start from: each adds roles with instructions, recommended subagents and links. Existing roles
        are kept; rename or change anything afterwards.
      </p>
      {#each TEMPLATES as t (t.id)}
        <div class="tpl">
          <div class="head">
            <b>{t.name}</b>
            <button class="btn small primary" disabled={busy} onclick={() => apply(t)}>Add</button>
          </div>
          <div class="desc">{t.description}</div>
          <div class="flow">
            {#each t.links as [a, b], i (i)}<span class="link">{a} → {b}</span>{/each}
          </div>
          <div class="agents">
            {#each t.nodes as n (n.label)}
              <span><b>{n.label}</b>{n.agents.length ? `: ${n.agents.join(', ')}` : ''}</span>
            {/each}
          </div>
        </div>
      {/each}
      <div class="buttons"><button class="btn" onclick={() => (app.templatePick = null)}>Close</button></div>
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
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 16px 18px;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 40px);
    overflow-y: auto;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 15px;
  }
  .note {
    font-size: 12px;
    color: var(--muted);
    margin: 0 0 12px;
    line-height: 1.45;
  }
  .tpl {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px 10px;
    margin-bottom: 8px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .desc {
    font-size: 12.5px;
    margin: 4px 0;
  }
  .flow,
  .agents {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    font-size: 11.5px;
    color: var(--muted);
  }
  .link {
    border: 1px dashed var(--line);
    border-radius: 4px;
    padding: 0 5px;
  }
  .agents {
    margin-top: 4px;
  }
  .btn.small {
    padding: 2px 10px;
    font-size: 12px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
  }
</style>
