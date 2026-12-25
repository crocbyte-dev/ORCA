<script>
  // Always-visible usage in the top bar: your plan's 5-hour window as a bar with its reset time. Point at it (or
  // focus it) for the rest: the week, the pace, today's tokens and the budget of the session you're looking at.
  import { app, todayTotal, currentTab, linkOf, sessionBudget } from './state.svelte.js';
  import { fmtTokens, resetLabel, untilLabel, memberOf, paceOf, PACE_TEXT, FIVE_H, WEEK } from './logic.js';

  let now = $state(Date.now());
  $effect(() => {
    const iv = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(iv);
  });

  const r = $derived(app.rate);
  const fiveOk = $derived(r?.resetsAt && r.resetsAt * 1000 > now && r.util5h != null);
  const weekOk = $derived(r?.resets7d && r.resets7d * 1000 > now && r.util7d != null);
  const five = $derived(fiveOk ? r.util5h : null);
  const total = $derived((app.history, todayTotal()));
  const tab = $derived(currentTab());
  const link = $derived(tab ? linkOf(tab.sessionId) : null);
  const bud = $derived(link ? sessionBudget(link.node, tab.sessionId) : null);
  const who = $derived(link ? memberOf(link.node, tab.sessionId)?.name ?? link.node.label : '');
  const lvl = (p) => (p >= 0.9 ? 'over' : p >= 0.7 ? 'warn' : 'ok');
  const pc = (x) => Math.round(x * 100);
  const p5 = $derived(fiveOk ? paceOf(r.util5h, r.resetsAt, FIVE_H, now) : null);
  const p7 = $derived(weekOk ? paceOf(r.util7d, r.resets7d, WEEK, now) : null);
  const age = $derived(r?.at ? Math.max(0, Math.round((now - r.at) / 60000)) : null);
</script>

{#snippet meter(p, tick = null)}
  <span class="bar"><span class="fill {lvl(p)}" style="width: {Math.min(100, p * 100)}%"></span>{#if tick != null}<span class="tick" style="left: {tick * 100}%"></span>{/if}</span>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="usage" role="group" aria-label="Plan usage" tabindex="0">
  <span class="k">5 h</span>
  {@render meter(five ?? 0)}
  <b class="v">{five != null ? `${pc(five)}%` : '–'}</b>
  {#if fiveOk}<span class="rs">resets {resetLabel(r.resetsAt, now)}</span>{/if}
  {#if weekOk && r.util7d >= 0.7}<span class="rs warn">week {pc(r.util7d)}%</span>{/if}

  <div class="pop" role="tooltip">
    {#if fiveOk}
      <div><p><b>5 hours</b><span>{pc(five)}%</span></p>{@render meter(five, p5?.elapsed)}<p class="muted"><span>resets in {untilLabel(r.resetsAt, now).replace(/^in /, '')}</span>{#if p5}<span class={p5.tag}>{PACE_TEXT[p5.tag]}</span>{/if}</p></div>
    {:else}
      <p class="muted wrap">{r ? 'The last 5-hour window has ended. ' : ''}The bar fills in after the next chat reply; the terminal view does not report it.</p>
    {/if}
    {#if weekOk}
      <div><p><b>This week</b><span>{pc(r.util7d)}%</span></p>{@render meter(r.util7d, p7?.elapsed)}<p class="muted"><span>resets {resetLabel(r.resets7d, now)}</span>{#if p7}<span class={p7.tag}>{PACE_TEXT[p7.tag]}</span>{/if}</p></div>
    {/if}
    {#if bud?.limit}
      <div><p><b class="ellipsis">{who} today</b><span>{fmtTokens(bud.used)} / {fmtTokens(bud.limit)}</span></p>{@render meter(bud.pct)}</div>
    {/if}
    <p><span class="muted">All sessions today</span><span>{fmtTokens(total)} tokens</span></p>
    {#if fiveOk && age != null}<p class="muted">Updated {age ? `${age} min ago` : 'just now'}. The line marks how much of the time has passed.</p>{/if}
  </div>
</div>

<style>
  .usage {
    position: relative;
    display: flex;
    align-items: center;
    gap: 9px;
    flex: none;
    padding: 6px 10px;
    border-radius: 10px;
    white-space: nowrap;
    font-size: var(--t-m);
    font-variant-numeric: tabular-nums;
    cursor: default;
  }
  .usage:hover {
    background: var(--hover);
  }
  .k,
  .rs,
  .muted {
    font-size: var(--t-s);
    color: var(--muted);
  }
  .bar {
    position: relative;
    display: block;
    width: 120px;
    height: 7px;
    border-radius: var(--r-pill);
    background: var(--surface-3);
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--fg);
    transition: width 0.4s;
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
  .tick {
    position: absolute;
    top: -3px;
    width: 2px;
    height: 13px;
    margin-left: -1px;
    border-radius: 1px;
    background: var(--muted);
  }
  .v {
    font-weight: 650;
  }
  .warn,
  .ahead {
    color: var(--warn);
  }
  .pop {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 70;
    display: none;
    width: 300px;
    gap: 14px;
    padding: 16px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    animation: rise 0.16s ease-out;
  }
  .usage:hover .pop,
  .usage:focus-visible .pop {
    display: grid;
  }
  .pop .bar {
    width: 100%;
    margin: 7px 0 5px;
  }
  .pop p {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    margin: 0;
  }
  .pop p.wrap,
  .pop > p:last-child {
    white-space: normal;
  }
  @media (max-width: 1180px) {
    .usage > .bar {
      width: 80px;
    }
    .rs {
      display: none;
    }
  }
</style>
