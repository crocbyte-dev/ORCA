<script>
  let { diff } = $props();
</script>

<div class="diff">{#each diff.lines as l, i (i)}<div class={l.t === '+' ? 'add' : l.t === '-' ? 'del' : ''}>{l.t} {l.s}</div>{/each}{#if diff.more}<div class="more">… {diff.more} more lines</div>{/if}</div>

<style>
  .diff { max-height: 38vh; overflow: auto; padding: 6px 0; border-radius: 10px; background: var(--bg); border: 1px solid var(--line-2); font: 12px/1.55 var(--mono); }
  .diff div { white-space: pre; padding: 0 10px; width: max-content; min-width: 100%; color: var(--muted); }
  .diff .add { color: var(--t-add); background: color-mix(in srgb, var(--ok) 10%, transparent); }
  .diff .del { color: var(--t-del); background: color-mix(in srgb, var(--err) 10%, transparent); }
</style>
