<script>
  // The plan under the box on Home: who is in the crew, how work goes round, how freely it works. One look, one yes.
  import { app } from './state.svelte.js';
  import { flowOf, lonely, WAYS, wayOf, DAILY } from './crews.js';
  import { fmtTokens, shortModel, plural } from './logic.js';
  import { FACE_COLOURS } from './faces.js';
  import Face from './Face.svelte';
  import Pick from './Pick.svelte';

  let { note = '', canStart = true, why = '', busy = false, onstart } = $props();
  const d = $derived(app.crewDraft);
  const alone = $derived(lonely(d.crew));
  const nice = (m) => (m ? shortModel(m).replace(/^./, (c) => c.toUpperCase()) : 'Default model');
  function change() {
    app.crewEdit = { crew: $state.snapshot(d.crew), title: 'Change the crew', label: 'Done', save: async (c) => void (app.crewDraft = { ...d, crew: c }) };
  }
  const limit = (n) => (n ? `Daily limit: ${fmtTokens(n)} tokens` : 'No daily limit');
</script>

<section class="plan" aria-label="Suggested crew">
  <div class="row">
    <h3 class="ellipsis">{d.from === 'plan' ? 'Suggested crew: ' : ''}{d.crew.name}</h3>
    <span class="sp"></span>
    <small>{d.from === 'plan' ? 'made from your description' : plural(d.crew.roles.length, 'role')}</small>
    <button class="btn small ghost" onclick={() => (app.crewDraft = null)}>Close</button>
  </div>
  <div class="roles">
    {#each d.crew.roles as r, i (r.label)}
      <div class="role">
        <Face colour={FACE_COLOURS[r.face]} show={r.face} size={44} />
        <div class="txt"><b>{r.label}</b><p>{r.does}</p><small>{nice(r.model)}{i === 0 ? ' · starts first' : ''}{r.skills.length ? ` · ${r.skills.join(', ')}` : ''}</small></div>
      </div>
    {/each}
  </div>
  <p class="flow">
    {#each flowOf(d.crew) as l, i (l)}{#if i}<span class="ar" aria-label="then">→</span>{/if}<b>{l}</b>{/each}<span class="ar" aria-hidden="true">→</span><span class="stop">{wayOf(d.way).auto ? 'stops and asks you' : 'you pass it on'}</span>
  </p>
  {#if alone.length}<p class="miss">Nobody hands work to {alone.join(', ')}. Use “Change” to connect it.</p>{/if}
  {#if note}<p class="muted">{note}</p>{/if}
  <div class="row foot">
    <Pick label={wayOf(d.way).label} title="How freely it works" items={WAYS} value={d.way} onpick={(way) => (app.crewDraft = { ...d, way })} />
    {#if wayOf(d.way).auto}
      <Pick label={limit(d.daily)} title="Daily limit for the whole project" items={DAILY.map((n) => ({ value: n, label: limit(n), hint: n ? 'At the limit the roles stop passing work on. A reply that is being written is finished.' : 'Only your Claude plan’s own limits.' }))} value={d.daily} onpick={(daily) => (app.crewDraft = { ...d, daily })} />
    {/if}
    <span class="sp"></span>
    <button class="btn" onclick={change}>Change</button>
    <button class="btn primary" disabled={!canStart || busy} title={why} onclick={onstart}>{busy ? 'Starting…' : 'Start the crew'}</button>
  </div>
  {#if why}<p class="muted why">{why}</p>{/if}
</section>

<style>
  .plan {
    width: 100%;
    box-sizing: border-box;
    padding: 17px 18px;
    border-radius: var(--r-l);
    border: 1px solid var(--line-2);
    background: var(--surface);
    animation: rise 0.25s ease-out;
  }
  .row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 9px;
  }
  .sp {
    flex: 1;
  }
  h3 {
    margin: 0;
    font-size: var(--t-l);
  }
  small {
    font-size: var(--t-s);
    color: var(--muted);
  }
  .roles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(270px, 1fr));
    gap: 9px;
    margin: 13px 0;
  }
  .role {
    display: flex;
    gap: 13px;
    padding: 13px 15px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .txt {
    min-width: 0;
  }
  p {
    margin: 2px 0 3px;
    color: var(--fg-2);
  }
  .flow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 0 0 13px;
  }
  .flow b {
    color: var(--fg);
  }
  .ar {
    color: var(--muted);
  }
  .stop,
  .miss {
    color: var(--warn);
    font-weight: 600;
  }
  .foot :global(.pill) {
    height: 32px;
    padding: 0 13px;
    border-radius: var(--r-pill);
  }
  .why {
    margin: 9px 0 0;
    text-align: right;
    font-size: var(--t-s);
  }
</style>
