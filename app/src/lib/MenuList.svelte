<script>
  // One level of a right-click menu. Items come from menus.js; `build` is called again whenever something it
  // reads changes, so ticks and colours update while the menu stays open.
  import Self from './MenuList.svelte';
  import Icon from './Icon.svelte';

  // at: { x, y } (pointer) or { left, right, top } (the parent item's box, for a submenu)
  let { build, at, close, back = null, focus = false } = $props();
  const items = $derived((build() ?? []).filter(Boolean));
  let root = $state(null);
  let pos = $state(null);
  let sub = $state(null); // { i, box, key }

  $effect(() => {
    if (!root) return;
    items.length;
    const w = root.offsetWidth;
    const h = root.offsetHeight;
    const W = innerWidth;
    const H = innerHeight;
    let x = at.x ?? at.right - 3;
    if (x + w > W - 6) x = at.x != null ? Math.max(6, at.x - w) : Math.max(6, at.left - w + 3);
    const y = Math.max(6, Math.min(at.y ?? at.top - 5, H - h - 6));
    pos = { x, y };
  });
  $effect(() => {
    if (root && focus) requestAnimationFrame(() => buttons()[0]?.focus());
  });

  const buttons = () => [...root.querySelectorAll(':scope > .mi:not(:disabled), :scope > .colours > button')];
  function openSub(i, el, key = false) {
    const r = el.getBoundingClientRect();
    sub = { i, box: { left: r.left, right: r.right, top: r.top }, key };
  }
  function enter(it, i, e) {
    if (it.sub && !it.disabled) {
      if (sub?.i !== i) openSub(i, e.currentTarget);
    } else sub = null;
  }
  function pick(it, i, e) {
    if (it.sub) return openSub(i, e.currentTarget, e.detail === 0);
    if (!it.keep) close();
    it.run?.();
  }
  function onKey(e) {
    const list = buttons();
    const at = list.indexOf(document.activeElement);
    const k = e.key;
    if (!['ArrowDown', 'ArrowUp', 'ArrowRight', 'ArrowLeft', 'Escape', 'Tab', 'Home', 'End'].includes(k)) return;
    e.preventDefault();
    e.stopPropagation();
    const swatch = document.activeElement?.classList.contains('sw');
    if (k === 'Escape' || k === 'Tab') return back && k === 'Escape' ? back() : close();
    if (k === 'ArrowLeft' && !swatch) return back?.();
    if (k === 'ArrowRight' && !swatch) {
      const i = Number(document.activeElement?.dataset.i);
      if (items[i]?.sub) openSub(i, document.activeElement, true);
      return;
    }
    const step = k === 'ArrowDown' || k === 'ArrowRight' ? 1 : -1;
    const next = k === 'Home' ? 0 : k === 'End' ? list.length - 1 : at < 0 ? (step > 0 ? 0 : list.length - 1) : (at + step + list.length) % list.length;
    list[next]?.focus();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="menu" role="menu" bind:this={root} onkeydown={onKey} style="left: {pos?.x ?? 0}px; top: {pos?.y ?? 0}px; visibility: {pos ? 'visible' : 'hidden'}">
  {#each items as it, i (i)}
    {#if it.sep}
      <div class="sep" role="separator"></div>
    {:else if it.head}
      <div class="mhead ellipsis">{it.head}</div>
    {:else if it.colours}
      <div class="colours" role="group" aria-label="Colour">
        {#each it.colours as c (c.value ?? 'none')}
          <button
            class="sw"
            role="menuitemradio"
            aria-checked={c.on}
            class:on={c.on}
            class:none={c.none}
            title={c.title}
            aria-label={c.title}
            style={c.css ? `background: ${c.css}` : ''}
            onpointerenter={() => (sub = null)}
            onclick={() => c.run()}
          ></button>
        {/each}
      </div>
    {:else}
      <button
        class="mi"
        class:danger={it.danger}
        class:on={sub?.i === i}
        role={it.checked != null ? 'menuitemradio' : 'menuitem'}
        aria-checked={it.checked ?? undefined}
        aria-haspopup={it.sub ? 'menu' : undefined}
        disabled={it.disabled}
        title={it.title ?? ''}
        data-i={i}
        onpointerenter={(e) => enter(it, i, e)}
        onclick={(e) => pick(it, i, e)}
      >
        <span class="ic">
          {#if it.preview}<span class="prev" style="background: {it.preview[1]}; border-color: {it.preview[2]}"><i style="background: {it.preview[2]}"></i></span>
          {:else if it.icon}<Icon name={it.icon} size={13} />{/if}
        </span>
        <span class="lb">{it.label}</span>
        {#if it.checked}<span class="tick" aria-hidden="true">✓</span>{/if}
        {#if it.hint}<span class="hint">{it.hint}</span>{/if}
        {#if it.sub}<Icon name="right" size={11} stroke={2} />{/if}
      </button>
    {/if}
  {/each}
</div>
{#if sub && items[sub.i]?.sub}
  {#key sub.i}
    <Self build={items[sub.i].sub} at={sub.box} {close} focus={sub.key} back={() => { const i = sub.i; sub = null; root?.querySelector(`[data-i="${i}"]`)?.focus(); }} />
  {/key}
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 121;
    min-width: 196px;
    max-width: 320px;
    max-height: calc(100vh - 12px);
    overflow-y: auto;
    padding: 5px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    user-select: none;
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--r-m);
    font-size: var(--t-m);
    color: var(--fg-2);
    text-align: left;
    outline: none;
  }
  .mi:hover:not(:disabled),
  .mi:focus-visible,
  .mi.on {
    background: var(--hover);
    color: var(--fg);
  }
  .mi.danger {
    color: var(--err);
  }
  .mi.danger:hover {
    background: color-mix(in srgb, var(--err) 16%, transparent);
    color: var(--err);
  }
  .ic {
    width: 16px;
    display: inline-grid;
    place-items: center;
    flex: none;
    color: var(--muted);
  }
  .danger .ic {
    color: inherit;
  }
  .lb {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hint {
    font-size: var(--t-xs);
    color: var(--muted);
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tick {
    color: var(--accent-fg);
    font-weight: 700;
  }
  .sep {
    height: 1px;
    margin: 5px 6px;
    background: var(--line);
  }
  .mhead {
    padding: 4px 8px 5px;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .prev {
    width: 16px;
    height: 12px;
    border-radius: 3px;
    border: 1px solid;
    display: grid;
    place-items: center;
  }
  .prev i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
  }
  .colours {
    display: flex;
    gap: 7px;
    padding: 5px 9px 7px;
  }
  .sw {
    width: 17px;
    height: 17px;
    border-radius: 50%;
    border: 1px solid rgb(128 128 128 / 0.4);
    flex: none;
  }
  .sw:hover {
    transform: scale(1.15);
  }
  .sw.on {
    outline: 2px solid var(--fg);
    outline-offset: 2px;
  }
  .sw.none {
    background: linear-gradient(135deg, transparent 45%, var(--err) 46%, var(--err) 54%, transparent 55%);
  }
</style>
