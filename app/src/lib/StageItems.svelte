<script>
  // Skills and agents from outside, before they are added: what they say, and what they can do by themselves.
  import { cautions } from './crews.js';
  import Icon from './Icon.svelte';
  let { items, picked = $bindable([]) } = $props();
  let open = $state({});
  const toggle = (rel) => (picked = picked.includes(rel) ? picked.filter((r) => r !== rel) : [...picked, rel]);
</script>

<div class="items">
  {#each items as i (i.kind + i.rel)}
    {@const c = cautions(i)}
    <div class="item">
      <input type="checkbox" checked={picked.includes(i.rel)} onchange={() => toggle(i.rel)} aria-label="Add {i.title}" />
      <div class="grow">
        <div class="t"><b>{i.title}</b><span class="chip">{i.kind === 'skill' ? 'Skill' : 'Agent'}</span>{#if i.exists}<span class="chip warn">Replaces the one you have</span>{/if}</div>
        <p>{i.description || 'No description.'}</p>
        {#each c as x (x.text)}
          <p class="can" class:bad={x.bad}><Icon name={x.bad ? 'bolt' : 'terminal'} size={13} /><span>{x.text}{#if x.list.length}: <span class="mono">{x.list.slice(0, 4).join(', ')}{x.list.length > 4 ? ` and ${x.list.length - 4} more` : ''}</span>{/if}</span></p>
        {/each}
        {#if !c.length}<p class="can"><Icon name="note" size={13} /><span>Only text that Claude reads.</span></p>{/if}
        <button class="read" aria-expanded={!!open[i.rel]} onclick={() => (open = { ...open, [i.rel]: !open[i.rel] })}>{open[i.rel] ? 'Hide the text' : 'Read all of it'}</button>
        {#if open[i.rel]}<pre>{i.text}</pre>{/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .items {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .item {
    display: flex;
    gap: 14px;
    padding: 13px 15px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .t {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .warn {
    background: color-mix(in srgb, var(--warn) 22%, transparent);
    color: var(--fg);
  }
  p {
    margin: 4px 0 0;
    color: var(--fg-2);
    overflow-wrap: anywhere;
  }
  .can {
    display: flex;
    gap: 7px;
    align-items: baseline;
    font-size: var(--t-s);
    color: var(--muted);
  }
  .can.bad {
    color: var(--warn);
  }
  .can :global(svg) {
    flex: none;
    position: relative;
    top: 2px;
  }
  .read {
    margin-top: 7px;
    font-size: var(--t-s);
    color: var(--accent-fg);
  }
  .read:hover {
    text-decoration: underline;
  }
  pre {
    margin: 8px 0 0;
    padding: 11px 13px;
    max-height: 300px;
    overflow: auto;
    border-radius: var(--r-s);
    background: var(--surface);
    font: var(--t-s)/1.55 var(--mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
