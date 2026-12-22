<script>
  // Always-visible usage in the top bar: your plan's 5-hour window (+ reset time), today's total across ORCA,
  // and the budget of the session you're looking at (when its role has a limit).
  import { app, todayTotal, currentTab, linkOf, sessionBudget } from './state.svelte.js';
  import { fmtTokens, resetLabel, untilLabel, memberOf } from './logic.js';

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
  const fiveTitle = $derived(
    fiveOk
      ? `Your plan's 5-hour window: ${Math.round(five * 100)}% used · resets ${resetLabel(r.resetsAt, now)} (${untilLabel(r.resetsAt, now)})` +
          (weekOk ? `\nWeekly: ${Math.round(r.util7d * 100)}% used · resets ${resetLabel(r.resets7d, now)}` : '') +
          `\nUpdated by the last chat reply ${Math.max(0, Math.round((now - (r.at ?? now)) / 60000))} min ago.`
      : 'Your plan usage shows here after the next chat reply (chat view reports it; the terminal view does not).',
  );
</script>

<div class="usage" aria-label="Usage">
  <div class="u" title={fiveTitle}>
    <span class="k">5h</span>
    <span class="bar"><span class="fill {five != null ? lvl(five) : ''}" style="width: {five != null ? Math.min(100, five * 100) : 0}%"></span></span>
    <span class="v mono">{five != null ? `${Math.round(five * 100)}%` : '—'}</span>
    {#if fiveOk}<span class="rs mono">↻ {resetLabel(r.resetsAt, now)}</span>{/if}
    {#if weekOk}<span class="wk mono" class:warn={r.util7d >= 0.7}>wk {Math.round(r.util7d * 100)}%</span>{/if}
  </div>
  <div class="u" title="Tokens used today by all sessions (new input + cache writes + output + weighted cache reads)">
    <span class="k">today</span>
    <span class="v mono">{fmtTokens(total)}</span>
  </div>
  {#if bud?.limit}
    <div class="u" title="{who}: {fmtTokens(bud.used)} of {fmtTokens(bud.limit)} today">
      <span class="k ellipsis who">{who}</span>
      <span class="bar"><span class="fill {lvl(bud.pct)}" style="width: {Math.min(100, bud.pct * 100)}%"></span></span>
      <span class="v mono">{Math.round(bud.pct * 100)}%</span>
    </div>
  {/if}
</div>

<style>
  .usage {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    flex: 0 1 auto;
    overflow: hidden;
  }
  .u {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--muted);
    white-space: nowrap;
    flex: none;
  }
  .k {
    font-size: 10.5px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .who {
    max-width: 90px;
    text-transform: none;
    letter-spacing: 0;
    font-size: 11.5px;
  }
  .bar {
    width: 70px;
    height: 6px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.3s;
  }
  .fill.ok {
    background: var(--ok);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
  .v {
    color: var(--fg-2);
  }
  .rs,
  .wk {
    font-size: 10.5px;
  }
  .wk.warn {
    color: var(--warn);
  }
  @media (max-width: 1280px) {
    .wk {
      display: none;
    }
  }
  @media (max-width: 1100px) {
    .bar {
      width: 44px;
    }
  }
</style>
