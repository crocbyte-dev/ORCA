<script>
  // Where one skill is used: everywhere, or only in the projects and roles you tick; and on which system.
  import { app } from './state.svelte.js';
  import { setScope } from './crew.svelte.js';
  const s = $derived(app.scopeEdit);
  let some = $state(false);
  let projects = $state([]);
  let roles = $state([]);
  let system = $state('');
  $effect(() => {
    if (!s) return;
    projects = [...s.scope.projects];
    roles = [...s.scope.roles];
    some = !!(s.scope.projects.length || s.scope.roles.length); // not from `projects`: reading what is set here would loop
    system = s.scope.system ?? '';
  });
  const flip = (list, k) => (list.includes(k) ? list.filter((x) => x !== k) : [...list, k]);
  const known = $derived(app.projects.filter((p) => !p.error));
  // projects of the other system are kept as they are
  const strangers = $derived(projects.filter((p) => !known.some((k) => k.id === p)).length);
  async function save() {
    const name = s.name; // the sheet closes first, then there is no `s`
    const scope = { ...$state.snapshot(s.scope), projects: some ? $state.snapshot(projects) : [], roles: some ? roles.filter((r) => !projects.includes(r.split('/')[0])) : [], system: system || null };
    app.scopeEdit = null;
    await setScope(name, scope).catch(() => {});
  }
</script>

{#if s}
  <div class="backdrop" role="presentation">
    <div class="sheet" role="dialog" aria-label="Where {s.title} is used">
      <h3>Where is “{s.title}” used?</h3>
      <label class="opt"><input type="radio" bind:group={some} value={false} /><span><b>Everywhere</b><br /><span class="muted">Every Claude chat, also outside Yeacrew.</span></span></label>
      <label class="opt"><input type="radio" bind:group={some} value={true} /><span><b>Only here</b><br /><span class="muted">Only chats you start in Yeacrew, in the projects or roles you tick.</span></span></label>
      {#if some}
        <div class="tree">
          {#each known as p (p.id)}
            <label class="p"><input type="checkbox" checked={projects.includes(p.id)} onchange={() => (projects = flip(projects, p.id))} /> <b>{p.name}</b> <span class="muted">whole project</span></label>
            {#each p.nodes as n (n.id)}
              {@const k = `${p.id}/${n.id}`}
              <label class="r"><input type="checkbox" checked={projects.includes(p.id) || roles.includes(k)} disabled={projects.includes(p.id)} onchange={() => (roles = flip(roles, k))} /> only {n.label}</label>
            {/each}
          {:else}<p class="muted">You have no projects yet.</p>{/each}
          {#if strangers}<p class="muted">And {strangers} that this system does not know.</p>{/if}
        </div>
      {/if}
      <label class="sys">System
        <select bind:value={system}><option value="">On every system</option><option value="linux">Only on Linux</option><option value="windows">Only on Windows</option></select>
      </label>
      <div class="buttons">
        <button class="btn" onclick={() => (app.scopeEdit = null)}>Cancel</button>
        <button class="btn primary" disabled={some && !projects.length && !roles.length} onclick={save}>Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .sheet {
    width: min(480px, calc(100vw - 40px));
  }
  .opt {
    display: flex;
    gap: 11px;
    align-items: flex-start;
    padding: 8px 2px;
    cursor: pointer;
  }
  .opt input {
    margin-top: 3px;
  }
  .tree {
    max-height: 290px;
    overflow-y: auto;
    padding: 10px 13px;
    margin: 4px 0 6px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .tree label {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 0;
  }
  .r {
    margin-left: 26px;
    color: var(--fg-2);
  }
  .sys {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 10px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
