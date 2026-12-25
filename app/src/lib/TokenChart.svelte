<script>
  // Last 7 days of a role's tokens: own work and subagents stacked, the daily limit as a dashed line.
  // Colours: --series-1 / --series-2, validated for contrast and colour-blindness on both themes.
  import { nodeWeek } from './state.svelte.js';
  import { fmtTokens, dayKey } from './logic.js';

  let { node } = $props();
  const week = $derived(nodeWeek(node));
  const H = 110;
  const max = $derived(Math.max(1, ...week.map((d) => d.main + d.sub), node.budget?.dailyTokens ?? 0));
  const y = (v) => (v / max) * H;
  const weekday = (day) => new Date(`${day}T12:00:00`).toLocaleDateString(undefined, { weekday: 'short' });
  const today = dayKey();
  let hover = $state(null);
</script>

<div class="head">
  <span class="cap">Last 7 days</span>
  <span class="legend"><i class="sw own"></i>own work <i class="sw sub"></i>subagents</span>
</div>
<div class="chart" style="height: {H + 34}px">
  {#if node.budget}
    <div class="limit" style="bottom: {y(node.budget.dailyTokens) + 18}px"><span>limit {fmtTokens(node.budget.dailyTokens)}</span></div>
  {/if}
  {#each week as d, i (d.day)}
    {@const total = d.main + d.sub}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="col" onmouseenter={() => (hover = i)} onmouseleave={() => (hover = null)}>
      <span class="val" style="bottom: {y(total) + 20}px">{total ? fmtTokens(total) : ''}</span>
      <div class="stack" style="height: {y(total)}px">
        {#if d.sub}<div class="seg sub" style="height: {y(d.sub)}px"></div>{/if}
        {#if d.main}<div class="seg own" style="height: {y(d.main)}px"></div>{/if}
      </div>
      <span class="day" class:now={d.day === today}>{d.day === today ? 'today' : weekday(d.day)}</span>
      {#if hover === i}
        <div class="tip">
          <b>{d.day}</b><br />own work {fmtTokens(d.main)}<br />subagents {fmtTokens(d.sub)}<br />total {fmtTokens(total)}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 4px 0 6px;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .sw {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    margin-left: 5px;
  }
  .sw.own,
  .seg.own {
    background: var(--series-1);
  }
  .sw.sub,
  .seg.sub {
    background: var(--series-2);
  }
  .chart {
    position: relative;
    display: flex;
    gap: 4px;
    align-items: flex-end;
    border-bottom: 1px solid var(--line-2);
  }
  .col {
    position: relative;
    flex: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
  }
  .col:hover {
    background: var(--hover);
    border-radius: var(--r-s);
  }
  .stack {
    width: 14px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-bottom: 18px;
  }
  .seg {
    width: 100%;
    min-height: 2px;
  }
  .stack > .seg:first-child {
    border-radius: var(--r-s) var(--r-s) 0 0;
  }
  .val {
    position: absolute;
    font: var(--t-xs) var(--mono);
    color: var(--fg-2);
  }
  .day {
    position: absolute;
    bottom: 1px;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .day.now {
    color: var(--fg);
    font-weight: 600;
  }
  .limit {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 1px dashed var(--muted);
    pointer-events: none;
  }
  .limit span {
    position: absolute;
    right: 2px;
    top: -14px;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .tip {
    position: absolute;
    bottom: calc(100% - 6px);
    z-index: 3;
    white-space: nowrap;
    font-size: var(--t-xs);
    line-height: 1.4;
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    border-radius: var(--r-s);
    padding: 5px 7px;
    box-shadow: var(--shadow);
  }
</style>
