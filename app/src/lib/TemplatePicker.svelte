<script>
  // Add a crew's roles to a project that is already there. Only the roles: nothing starts.
  import { app } from './state.svelte.js';
  import { addCrewTo, loadCrews } from './crew.svelte.js';
  import { STARTERS, flowOf } from './crews.js';
  import { FACE_COLOURS } from './faces.js';
  import Face from './Face.svelte';

  const project = $derived(app.templatePick);
  let busy = $state(false);
  $effect(() => {
    if (project) loadCrews();
  });
  async function add(c) {
    busy = true;
    const p = project;
    app.templatePick = null;
    try {
      await addCrewTo(p, c);
    } catch {
    } finally {
      busy = false;
    }
  }
</script>

{#if project}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && (app.templatePick = null)}>
    <div class="sheet" role="dialog" aria-label="Add a crew to {project.name}">
      <h3>Add a crew to {project.name}</h3>
      <p class="muted">Adds its roles with instructions and links. The roles you have stay as they are, and nothing starts by itself.</p>
      {#each [...app.crews, ...STARTERS] as c, i (i)}
        <div class="crew">
          <div class="faces">{#each c.roles.slice(0, 5) as r (r.label)}<Face colour={FACE_COLOURS[r.face]} show={r.face} size={28} />{/each}</div>
          <div class="grow"><b>{c.name}</b><p>{flowOf(c).join(' → ')}</p></div>
          <button class="btn small primary" disabled={busy} onclick={() => add(c)}>Add</button>
        </div>
      {/each}
      <div class="buttons"><button class="btn" onclick={() => (app.templatePick = null)}>Close</button></div>
    </div>
  </div>
{/if}

<style>
  .sheet {
    width: min(600px, calc(100vw - 40px));
  }
  p {
    margin: 0 0 12px;
  }
  .crew {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 11px 14px;
    margin-bottom: 7px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .crew p {
    margin: 1px 0 0;
    color: var(--muted);
    font-size: var(--t-s);
  }
  .faces {
    display: flex;
    gap: 3px;
    width: 130px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    margin-top: 12px;
  }
</style>
