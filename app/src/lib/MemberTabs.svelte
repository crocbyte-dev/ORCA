<script>
  // A team role's seats as small tabs (status dot + name). Picks which member the window shows.
  import { app, teamMemberIds, sessionStatus, shownSession, showMember, sessionBudget } from './state.svelte.js';
  import { memberName, teamSize, STATUS_LABEL, fmtTokens } from './logic.js';

  let { node, compact = false } = $props();
  const ids = $derived(teamMemberIds(node));
  const shown = $derived(shownSession(node)?.id);
</script>

<div class="seats" role="tablist" aria-label="{node.label} team">
  {#each Array.from({ length: teamSize(node) }) as _, i (i)}
    {@const sid = ids[i]}
    {@const st = sid ? sessionStatus(node, sid) : 'off'}
    {@const b = sid ? sessionBudget(node, sid) : null}
    <button
      role="tab"
      class="seat"
      class:on={sid && sid === shown}
      disabled={!sid}
      aria-selected={sid === shown}
      title="{memberName(node, i)}{i === 0 ? ' (lead)' : ''} — {sid ? STATUS_LABEL[st] : 'not started'}{b?.limit ? ` · ${fmtTokens(b.used)} / ${fmtTokens(b.limit)} today` : ''}{app.sending[sid] ? ` · sending ${app.sending[sid]}` : ''}"
      onclick={(e) => { e.stopPropagation(); showMember(node, sid); }}
      onpointerdown={(e) => e.stopPropagation()}
    >
      <span class="dot {st}"></span>{compact ? i + 1 : memberName(node, i).replace(node.label + ' ', '#')}{#if i === 0}<span class="lead">★</span>{/if}
      {#if b?.limit}<span class="bar"><span class="fill {b.level}" style="width: {Math.min(100, b.pct * 100)}%"></span></span>{/if}
    </button>
  {/each}
</div>

<style>
  .seats {
    display: flex;
    gap: 3px;
    min-width: 0;
    flex: none;
  }
  .seat {
    white-space: nowrap;
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 7px;
    border-radius: 6px;
    font: 600 10.5px var(--mono);
    color: var(--fg-2);
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    overflow: hidden;
  }
  .seat.on {
    color: var(--fg);
    border-color: color-mix(in srgb, var(--accent) 70%, transparent);
    background: color-mix(in srgb, var(--accent) 16%, var(--surface-2));
  }
  .seat .dot {
    width: 7px;
    height: 7px;
  }
  .lead {
    color: var(--accent-fg);
    font-size: 9px;
  }
  .bar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--line);
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
</style>
