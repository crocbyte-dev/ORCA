<script>
  // "Add to a crew": an agent becomes a role with a character, or a helper of a role that is already there.
  import { app, toast } from './state.svelte.js';
  import { addAgentTo, addAgentAsHelper, facesIn } from './crew.svelte.js';
  import { roleFromAgent, freeFace, cautions } from './crews.js';
  import { FACE_COLOURS } from './faces.js';
  import Face from './Face.svelte';
  const a = $derived(app.agentAdd);
  const list = $derived(app.projects.filter((p) => !p.error));
  let pid = $state('');
  let label = $state('');
  let withId = $state('');
  let as = $state('role');
  let busy = $state(false);
  const project = $derived(list.find((p) => p.id === pid));
  const role = $derived(a && roleFromAgent(a));
  const face = $derived(role && freeFace(role.face, facesIn(project)));
  $effect(() => {
    if (!a) return;
    pid = app.selectedProject && list.some((p) => p.id === app.selectedProject) ? app.selectedProject : list[0]?.id ?? '';
    label = roleFromAgent(a).label;
    as = 'role';
  });
  $effect(() => {
    withId = project?.nodes[0]?.id ?? '';
  });
  async function add() {
    busy = true;
    const agent = a;
    try {
      if (as === 'role') await addAgentTo(project, agent, { label, withId });
      else await addAgentAsHelper(project, project.nodes.find((n) => n.id === withId), agent);
      app.agentAdd = null;
    } catch (e) {
      if (e instanceof Error) toast(e.message, true);
    } finally {
      busy = false;
    }
  }
</script>

{#if a}
  <div class="backdrop" role="presentation">
    <div class="sheet" role="dialog" aria-label="Add {a.title} to a crew">
      <h3>Add “{role.label}” to a crew</h3>
      <div class="who"><Face colour={FACE_COLOURS[face]} show={face} size={48} /><p>{a.description}</p></div>
      {#each cautions(a) as c (c.text)}<p class="warn">{c.text}{c.list.length ? `: ${c.list.join(', ')}` : ''}. This is not carried over; the role follows your own permissions.</p>{/each}
      {#if !list.length}
        <p class="muted">You have no projects yet. Start one with a crew from Home first.</p>
      {:else}
        <label>Project <select bind:value={pid}>{#each list as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
        <label class="opt"><input type="radio" bind:group={as} value="role" /><span><b>As a role of its own</b><br /><span class="muted">It gets its own chat and character.</span></span></label>
        <label class="opt" class:dim={!project?.nodes.length}><input type="radio" bind:group={as} value="helper" disabled={!project?.nodes.length} /><span><b>As a helper of a role</b><br /><span class="muted">The role calls it for small jobs, inside its own chat.</span></span></label>
        {#if as === 'role'}<label>Name <input bind:value={label} maxlength="40" /></label>{/if}
        {#if project?.nodes.length}
          <label>{as === 'role' ? 'Works with' : 'Helper of'}
            <select bind:value={withId}>{#if as === 'role'}<option value="">Nobody yet</option>{/if}{#each project.nodes as n (n.id)}<option value={n.id}>{n.label}</option>{/each}</select>
          </label>
        {/if}
      {/if}
      <div class="buttons">
        <button class="btn" onclick={() => (app.agentAdd = null)}>Cancel</button>
        <button class="btn primary" disabled={busy || !project || (as === 'role' ? !label.trim() : !withId)} onclick={add}>Add</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .sheet {
    width: min(480px, calc(100vw - 40px));
  }
  .who {
    display: flex;
    gap: 13px;
    align-items: center;
    margin-bottom: 10px;
    color: var(--fg-2);
  }
  .who p {
    margin: 0;
  }
  .warn {
    color: var(--warn);
    font-size: var(--t-s);
  }
  label:not(.opt) {
    display: grid;
    grid-template-columns: 110px 1fr;
    align-items: center;
    margin: 9px 0;
  }
  .opt {
    display: flex;
    gap: 11px;
    align-items: flex-start;
    padding: 6px 2px;
    cursor: pointer;
  }
  .opt.dim {
    opacity: 0.5;
  }
  .opt input {
    margin-top: 3px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
