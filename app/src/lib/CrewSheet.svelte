<script>
  // One crew, all of it: roles, characters, instructions, models, who hands over to whom, skills. For looking inside,
  // for changing a plan before it starts, and for reading a crew file before it is added.
  import { app, toast } from './state.svelte.js';
  import { renameRole, removeRole, addRole, toggleLink, crewProblem, lonely, flowOf, MAX_ROLES } from './crews.js';
  import { FACES, FACE_IDS, FACE_COLOURS } from './faces.js';
  import { modelChoices } from './logic.js';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import StageItems from './StageItems.svelte';

  const e = $derived(app.crewEdit);
  let crew = $state(null);
  let open = $state({});
  let faces = $state(-1);
  let picked = $state([]);
  let busy = $state(false);
  $effect(() => {
    if (!e) return void (crew = null);
    crew = structuredClone($state.snapshot(e.crew));
    // from a file: everything is open, so it is read
    open = Object.fromEntries(e.crew.roles.map((_, i) => [i, !!e.look || i === 0]));
    picked = e.stage?.items.map((i) => i.rel) ?? [];
    faces = -1;
  });
  const alone = $derived(crew ? lonely(crew) : []);
  const skills = $derived((app.kit?.skills ?? []).map((s) => s.name));

  async function save() {
    const bad = crewProblem(crew);
    if (bad) return toast(bad, true);
    busy = true;
    try {
      await e.save($state.snapshot(crew), $state.snapshot(picked));
      app.crewEdit = null;
    } catch (err) {
      if (err instanceof Error) toast(err.message, true);
    } finally {
      busy = false;
    }
  }
</script>

{#if e && crew}
  <div class="backdrop" role="presentation">
    <div class="sheet crew" role="dialog" aria-label={e.title}>
      <h3>{e.title}</h3>
      {#if e.note}<p class="muted note">{e.note}</p>{/if}
      <div class="scroll">
        <div class="two">
          <label>Name <input bind:value={crew.name} maxlength="60" /></label>
          <label class="wide">What it is for <input bind:value={crew.description} maxlength="300" placeholder="One line" /></label>
        </div>

        {#each crew.roles as r, i (i)}
          <section class="role">
            <div class="head">
              <button class="facebtn" title="Change the character" aria-label="Character of {r.label}" onclick={() => (faces = faces === i ? -1 : i)}><Face colour={FACE_COLOURS[r.face]} show={r.face} size={42} /></button>
              <div class="names">
                <div class="r1">
                  <input class="nm" value={r.label} maxlength="40" aria-label="Name of the role" onchange={(ev) => renameRole(crew, i, ev.currentTarget.value.trim() || r.label)} />
                  <select bind:value={r.model} aria-label="Model of {r.label}">
                    {#each modelChoices(app.models, r.model) as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
                  </select>
                  {#if i === 0}<span class="chip">Starts first</span>{/if}
                  <span class="sp"></span>
                  {#if crew.roles.length > 1}<button class="icon sm" title="Take out {r.label}" aria-label="Take out {r.label}" onclick={() => removeRole(crew, i)}><Icon name="trash" size={15} /></button>{/if}
                </div>
                <input bind:value={r.does} maxlength="200" placeholder="What it does, in one line" aria-label="What {r.label} does" />
              </div>
            </div>
            {#if faces === i}
              <div class="faces" role="group" aria-label="Characters">
                {#each FACE_IDS as id (id)}
                  <button class:on={r.face === id} title={FACES[id].name} aria-label={FACES[id].name} onclick={() => ((r.face = id), (faces = -1))}><Face colour={FACE_COLOURS[id]} show={id} size={36} /></button>
                {/each}
              </div>
            {/if}
            <button class="fold" aria-expanded={!!open[i]} onclick={() => (open = { ...open, [i]: !open[i] })}><Icon name={open[i] ? 'down' : 'right'} size={13} /> Instructions{#if !r.instructions.trim()} <span class="miss">missing</span>{/if}</button>
            {#if open[i]}
              <textarea bind:value={r.instructions} rows={Math.min(14, Math.max(4, Math.ceil(r.instructions.length / 85) + 1))} aria-label="Instructions of {r.label}" placeholder="You … (its job, what it must not do, when to hand over and to whom)"></textarea>
              {#each r.agents as a, k (a.name)}
                <div class="extra"><span class="grow"><b>Helper: {a.name}</b> <span class="muted">{a.description}</span></span><button class="icon sm" aria-label="Take out {a.name}" title="Take out" onclick={() => r.agents.splice(k, 1)}><Icon name="close" size={13} /></button></div>
                {#if e.look}<pre>{a.prompt}</pre>{/if}
              {/each}
            {/if}
            {#if crew.roles.length > 1}
              <div class="line"><span class="cap">Hands work to</span>
                {#each crew.roles as o (o)}{#if o !== r}
                  {@const on = crew.links.some((l) => l.from === r.label && l.to === o.label)}
                  <button class="to" class:on aria-pressed={on} onclick={() => toggleLink(crew, r.label, o.label)}>{o.label}</button>
                {/if}{/each}
              </div>
            {/if}
            {#if r.skills.length || skills.length}
              <div class="line"><span class="cap">Skills</span>
                {#each r.skills as s (s)}<button class="to on" title="Take out" onclick={() => (r.skills = r.skills.filter((x) => x !== s))}>{s} <Icon name="close" size={10} /></button>{/each}
                {#if skills.some((s) => !r.skills.includes(s))}
                  <select class="mini" aria-label="Add a skill to {r.label}" onchange={(ev) => { if (ev.currentTarget.value) r.skills = [...r.skills, ev.currentTarget.value]; ev.currentTarget.selectedIndex = 0; }}>
                    <option value="" selected>Add a skill…</option>
                    {#each skills.filter((s) => !r.skills.includes(s)) as s (s)}<option>{s}</option>{/each}
                  </select>
                {/if}
              </div>
            {/if}
          </section>
        {/each}
        {#if crew.roles.length < MAX_ROLES}<button class="btn small" onclick={() => (addRole(crew), (open = { ...open, [crew.roles.length - 1]: true }))}><Icon name="plus" size={13} /> Add a role</button>{/if}

        {#if e.stage}
          <h4>Skills it brings</h4>
          <p class="muted note">They are switched on only for the roles of this crew, not for your other chats.</p>
          <StageItems items={e.stage.items} bind:picked />
        {/if}
      </div>
      <div class="buttons">
        <span class="way ellipsis">{#if alone.length}<span class="miss">Nobody hands work to {alone.join(', ')}.</span>{:else}{flowOf(crew).join(' → ')}{/if}</span>
        <button class="btn" onclick={() => (app.crewEdit = null)}>Cancel</button>
        <button class="btn primary" disabled={busy} onclick={save}>{e.label}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .crew {
    width: min(780px, calc(100vw - 40px));
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .note {
    margin: 0 0 12px;
  }
  .scroll {
    overflow-y: auto;
    min-height: 0;
    padding: 2px 6px 4px 2px;
  }
  .two {
    display: flex;
    gap: 12px;
    margin-bottom: 12px;
  }
  .two label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font: 600 var(--t-s) var(--sans);
    color: var(--muted);
    width: 220px;
  }
  .two input {
    font: var(--t-m) var(--sans);
    color: var(--fg);
  }
  .two .wide {
    flex: 1;
  }
  .role {
    padding: 14px;
    margin-bottom: 10px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .role :is(input, select, textarea) {
    background-color: var(--bg);
  }
  .head {
    display: flex;
    gap: 12px;
  }
  .facebtn {
    align-self: flex-start;
    padding: 5px;
    border-radius: var(--r-m);
  }
  .facebtn:hover,
  .faces button:hover {
    background: var(--hover);
  }
  .names {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-width: 0;
  }
  .r1 {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .nm {
    width: 190px;
    font-weight: 650;
  }
  .sp {
    flex: 1;
  }
  .faces {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 8px;
  }
  .faces button {
    padding: 6px;
    border-radius: var(--r-s);
  }
  .faces .on {
    background: var(--selected);
  }
  .fold {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 11px 0 0;
    font-weight: 600;
    color: var(--fg-2);
  }
  textarea {
    width: 100%;
    margin-top: 8px;
    resize: vertical;
    line-height: 1.5;
  }
  .extra {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin-top: 6px;
    font-size: var(--t-s);
  }
  .grow {
    flex: 1;
  }
  pre {
    margin: 4px 0 0;
    padding: 9px 11px;
    max-height: 180px;
    overflow: auto;
    border-radius: var(--r-s);
    background: var(--bg);
    font: var(--t-s)/1.5 var(--mono);
    white-space: pre-wrap;
  }
  .line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 11px;
  }
  .line .cap {
    width: 96px;
  }
  .to {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 27px;
    padding: 0 11px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line-2);
    color: var(--muted);
    font-size: var(--t-s);
  }
  .to:hover {
    color: var(--fg);
  }
  .to.on {
    background: var(--selected);
    border-color: transparent;
    color: var(--fg);
  }
  .mini {
    height: 27px;
    padding: 0 26px 0 10px;
    font-size: var(--t-s);
  }
  h4 {
    margin: 18px 0 4px;
    font-size: var(--t-l);
  }
  .miss {
    color: var(--warn);
    font-weight: 600;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 14px;
  }
  .way {
    flex: 1;
    color: var(--muted);
    font-size: var(--t-s);
  }
</style>
