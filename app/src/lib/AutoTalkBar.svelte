<script>
  // Auto-talk for one project: which ⚡ links run, rounds and tokens against their limits, Start / Pause / Stop.
  import { app, autoTalkOf, autoTalkUsed, startAutoTalk, pauseAutoTalk, stopAutoTalk, setAutoTalkLimits } from './state.svelte.js';
  import { fmtTokens, parseTokens, isTeam } from './logic.js';
  import Icon from './Icon.svelte';

  let { project } = $props();
  const at = $derived(autoTalkOf(project.id));
  const autoLinks = $derived((app.graph?.projectId === project.id ? app.graph.links : []).filter((l) => l.auto));
  const label = (id) => project.nodes.find((n) => n.id === id)?.label ?? id;
  const used = $derived(autoTalkUsed(project));
  const teams = $derived(project.nodes.filter(isTeam));
  let editing = $state(false);
  let rounds = $state('');
  let cap = $state('');

  function openLimits() {
    rounds = String(at.maxRounds);
    cap = String(at.tokenCap / 1000) + 'k';
    editing = true;
  }
  function saveLimits() {
    const r = Math.max(1, Math.min(100, parseInt(rounds, 10) || at.maxRounds));
    const c = parseTokens(cap) ?? at.tokenCap;
    setAutoTalkLimits(project.id, r, c);
    editing = false;
  }
  const why = { rounds: 'round limit reached', tokens: 'token cap reached', paused: 'paused' };
</script>

{#if autoLinks.length || at.on || teams.length}
  <div class="bar" class:on={at.on && !at.paused} role="status" aria-label="Auto-talk">
    <span class="dot" class:working={at.on && !at.paused}></span>
    <span class="cap strong">Auto-talk</span>
    <span class="pairs ellipsis">{[...autoLinks.map((l) => `${label(l.from)} → ${label(l.to)}`), ...teams.map((n) => `${n.label} team`)].join(' · ') || 'no ⚡ links yet'}</span>
    {#if at.on}
      <span class="mono stat">round {at.rounds}/{at.maxRounds}</span>
      <span class="mono stat meterwrap">
        <span class="meter"><span class="fill" style="width: {Math.min(100, (used / at.tokenCap) * 100)}%"></span></span>
        {fmtTokens(used)}/{fmtTokens(at.tokenCap)}
      </span>
      {#if at.paused}<span class="why">{why[at.reason] ?? 'paused'}</span>{/if}
    {/if}
    <span class="spacer"></span>
    <button class="icon sm" title="Limits" aria-label="Auto-talk limits" onclick={openLimits}><Icon name="gear" size={14} /></button>
    {#if !at.on}
      <button class="btn small primary" onclick={() => startAutoTalk(project.id)}><Icon name="play" size={12} /> Start</button>
    {:else if at.paused}
      <button class="btn small primary" onclick={() => (at.reason === 'rounds' || at.reason === 'tokens' ? startAutoTalk(project.id) : pauseAutoTalk(project.id, false))}><Icon name="play" size={12} /> Resume</button>
      <button class="btn small" onclick={() => stopAutoTalk(project.id)}><Icon name="stop" size={12} /> Stop</button>
    {:else}
      <button class="btn small" onclick={() => pauseAutoTalk(project.id)}><Icon name="pause" size={12} /> Pause</button>
      <button class="btn small danger" onclick={() => stopAutoTalk(project.id)}><Icon name="stop" size={12} /> Stop</button>
    {/if}

    {#if editing}
      <div class="limits">
        <label>Max rounds <input bind:value={rounds} inputmode="numeric" /></label>
        <label>Token cap <input bind:value={cap} placeholder="50k" /></label>
        <p class="muted">A round is one automatic delivery (a handoff or a team post). Auto-talk pauses at either limit, and never types into a session that is asking you something.</p>
        <div class="row"><button class="btn small" onclick={() => (editing = false)}>Cancel</button><button class="btn small primary" onclick={saveLimits}>Save</button></div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bar {
    position: absolute;
    left: 50%;
    bottom: 18px;
    transform: translateX(-50%);
    width: min(760px, calc(100% - 32px));
    display: flex;
    align-items: center;
    gap: 12px;
    height: 46px;
    padding: 0 8px 0 14px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--surface) 94%, transparent);
    backdrop-filter: blur(8px);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    z-index: 6;
  }
  .bar.on {
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
    box-shadow: var(--shadow), 0 0 24px color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .bar .dot.working {
    background: var(--accent);
    box-shadow: 0 0 10px var(--accent);
  }
  .strong {
    color: var(--accent-fg);
  }
  .pairs {
    flex: 1;
    color: var(--fg-2);
  }
  .stat {
    font-size: 11.5px;
    color: var(--fg-2);
    flex: none;
  }
  .meterwrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .meter {
    width: 70px;
    height: 5px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .why {
    font-size: 11.5px;
    color: var(--warn);
    flex: none;
  }
  .spacer {
    flex: 0;
  }
  .limits {
    position: absolute;
    right: 8px;
    bottom: 54px;
    width: 300px;
    padding: 12px;
    border-radius: 12px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .limits label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .limits input {
    width: 110px;
  }
  .limits p {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.45;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
</style>
