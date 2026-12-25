<script>
  // Crews: yours (saved from a project or a plan) and ones to start from. Use, look inside, share as one file.
  import { app, setPref, goProjects } from './state.svelte.js';
  import { STARTERS } from './crews.js';
  import { plural } from './logic.js';
  import { loadCrews, loadKit, useCrew, editCrew, newCrew, deleteCrew, shareCrew, openCrewFile, saveProjectAsCrew, saveCrew } from './crew.svelte.js';
  import { FACE_COLOURS } from './faces.js';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import Pick from './Pick.svelte';

  loadCrews();
  if (!app.kit) loadKit();
  const withRoles = $derived(app.projects.filter((p) => p.nodes.length && !p.error));
  function describe() {
    setPref('homeKind', 'crew');
    app.crewDraft = null;
    goProjects();
  }
  const lookStarter = (c) => (app.crewEdit = { crew: { ...c, id: undefined }, title: `Look inside: ${c.name}`, note: 'Saving puts your version under "Yours". The original stays.', label: 'Save as mine', save: (x) => saveCrew(x) });
</script>

{#snippet card(c, mine)}
  <article class="crew">
    <div class="faces">{#each c.roles as r (r.label)}<span title={r.label}><Face colour={FACE_COLOURS[r.face]} show={r.face} size={36} /></span>{/each}</div>
    <b>{c.name}</b>
    <p>{c.description || c.roles.map((r) => r.label).join(', ')}</p>
    <div class="row">
      <span class="tag">{plural(c.roles.length, 'role')}</span>
      <span class="sp"></span>
      {#if mine}<button class="icon sm" title="Delete" aria-label="Delete {c.name}" onclick={() => deleteCrew(c)}><Icon name="trash" size={15} /></button>{/if}
      <button class="btn small" onclick={() => (mine ? editCrew(c) : lookStarter(c))}>Look inside</button>
      <button class="btn small" onclick={() => shareCrew(c)}>Share</button>
      <button class="btn small primary" onclick={() => useCrew(c)}>Use</button>
    </div>
  </article>
{/snippet}

<div class="page">
  <div class="in">
    <div class="row top">
      <h2>Yours</h2>
      <span class="sp"></span>
      <button class="btn" onclick={openCrewFile}>Open a crew file</button>
      <button class="btn" onclick={newCrew}>New crew</button>
      {#if withRoles.length}<span class="big"><Pick down label="Save a project as a crew" title="Save a project as a crew" items={withRoles.map((p) => ({ value: p.id, label: p.name, hint: plural(p.nodes.length, 'role') }))} onpick={(id) => saveProjectAsCrew(app.projects.find((p) => p.id === id))} /></span>{/if}
    </div>
    <div class="grid">
      {#each app.crews as c (c.id)}{@render card(c, true)}{/each}
      <article class="crew say">
        <b>Describe it, and get a crew</b>
        <p>Say what you want to get done. Claude suggests who should be in the crew, and you look it over before it starts.</p>
        <div class="row"><span class="sp"></span><button class="btn small primary" onclick={describe}>Describe it</button></div>
      </article>
    </div>
    <h2>To start from</h2>
    <div class="grid">{#each STARTERS as c (c.id)}{@render card(c, false)}{/each}</div>
  </div>
</div>

<style>
  .page {
    height: 100%;
    overflow-y: auto;
    background: var(--bg);
  }
  .in {
    max-width: 1180px;
    margin: 0 auto;
    padding: 28px 32px 48px;
  }
  h2 {
    margin: 0;
    font-size: var(--t-xl);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .top {
    flex-wrap: wrap;
  }
  .sp {
    flex: 1;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
    gap: 12px;
    margin: 14px 0 30px;
  }
  .crew {
    display: flex;
    flex-direction: column;
    padding: 16px;
    border-radius: var(--r-l);
    background: var(--surface-2);
  }
  .crew b {
    font: var(--head-w) var(--t-l)/1.3 var(--head);
  }
  .faces {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }
  p {
    flex: 1;
    margin: 4px 0 14px;
    color: var(--fg-2);
  }
  .say {
    background: none;
    border: 1.5px dashed var(--line-2);
  }
  .tag {
    color: var(--muted);
    font-size: var(--t-s);
  }
  .big :global(.pill) {
    height: 34px;
    padding: 0 14px;
    font-weight: 600;
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .big :global(.menu) {
    right: 0;
    left: auto;
  }
</style>
