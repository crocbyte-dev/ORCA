<script>
  // A small dropdown for the chat box: a pill button that opens a menu (upwards by default).
  let { label, title = '', items = [], value = null, onpick, disabled = false, down = false, tone = '' } = $props();
  let open = $state(false);
  let root = $state(null);
  let cursor = $state(0);

  function toggle() {
    if (disabled) return;
    open = !open;
    cursor = Math.max(0, items.findIndex((i) => i.value === value));
  }
  function choose(it) {
    if (it.disabled) return;
    open = false;
    if (it.value !== value) onpick?.(it.value);
  }
  function onKey(e) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      open = false;
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      cursor = (cursor + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (items[cursor]) choose(items[cursor]);
    }
  }
  $effect(() => {
    if (!open) return;
    const away = (e) => root && !root.contains(e.target) && (open = false);
    addEventListener('pointerdown', away, true);
    return () => removeEventListener('pointerdown', away, true);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span class="pick" bind:this={root} onkeydown={onKey}>
  <button class="pill {tone}" class:on={open} {title} {disabled} aria-haspopup="listbox" aria-expanded={open} onclick={toggle}>
    {label}<span class="car" aria-hidden="true">▾</span>
  </button>
  {#if open}
    <div class="menu" class:down role="listbox" aria-label={title}>
      {#each items as it, i (it.value)}
        <button role="option" aria-selected={it.value === value} class="opt" class:cur={i === cursor} class:sel={it.value === value} class:dis={it.disabled} onpointerenter={() => (cursor = i)} onclick={() => choose(it)}>
          <span class="ol">{it.label}{#if it.value === value}<span class="tick">✓</span>{/if}</span>
          {#if it.hint}<span class="oh">{it.hint}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</span>

<style>
  .pick {
    position: relative;
    display: inline-flex;
    flex: none;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 24px;
    padding: 0 8px;
    border-radius: 7px;
    font: 11.5px var(--mono);
    color: var(--fg-2);
    background: var(--surface-3);
    border: 1px solid var(--line-2);
    white-space: nowrap;
  }
  .pill:hover,
  .pill.on {
    color: var(--fg);
    border-color: color-mix(in srgb, var(--accent) 55%, var(--line-2));
  }
  .pill.warn {
    color: var(--warn);
    border-color: color-mix(in srgb, var(--warn) 55%, var(--line-2));
  }
  .pill.bad {
    color: var(--err);
    border-color: color-mix(in srgb, var(--err) 60%, var(--line-2));
  }
  .pill.good {
    color: var(--ok);
    border-color: color-mix(in srgb, var(--ok) 50%, var(--line-2));
  }
  .car {
    font-size: 9px;
    opacity: 0.7;
  }
  .menu {
    position: absolute;
    left: 0;
    bottom: calc(100% + 6px);
    z-index: 30;
    min-width: 220px;
    max-width: 340px;
    max-height: 340px;
    overflow: auto;
    padding: 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    display: flex;
    flex-direction: column;
  }
  .menu.down {
    bottom: auto;
    top: calc(100% + 6px);
  }
  .opt {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    padding: 6px 9px;
    border-radius: 7px;
    text-align: left;
  }
  .opt.cur {
    background: var(--surface-3);
  }
  .opt.dis {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .ol {
    font-size: 12.5px;
    color: var(--fg);
    display: flex;
    gap: 6px;
  }
  .sel .ol {
    color: var(--accent-fg);
    font-weight: 600;
  }
  .tick {
    color: var(--accent-fg);
  }
  .oh {
    font-size: 11px;
    color: var(--muted);
    line-height: 1.35;
  }
</style>
