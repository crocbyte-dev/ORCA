<script>
  // How a chat runs: a button each for the model, the effort and the permissions, and a ring for how full the
  // conversation's memory is (full = 0–1). Each opens only its own choices. On the phone (sheet) it is one
  // sentence ("Opus · asks first") that opens a panel with every choice.
  // sections: [{ key, label, value, items: [{ value, label, hint }], onpick }]; extra = more rows (usage).
  import Icon from './Icon.svelte';

  let { segments = [], sections = [], down = false, sheet = false, extra = null, hasExtra = false, empty = 'Settings', full = null } = $props();
  let open = $state(false);
  let shown = $state(''); // the section whose choices are listed
  let root = $state(null);
  let left = $state(0); // the panel stands above the button that opened it
  const single = $derived(!sheet && sections.length > 0);
  const LOOK = { provider: 'disk', model: 'sparkle', effort: 'bolt', mode: 'shield' };
  /** what stands on a button */
  const says = (s) => (s.key === 'effort' && !s.value ? 'Default effort' : s.key === 'effort' ? `${now(s)} effort` : now(s).replace(/ \(.*\)$/, ''));
  const alerts = $derived(segments.filter((x) => x.key === 'usage'));
  const listed = $derived(single ? sections.filter((s) => s.key === shown) : sections);

  function openAt(e, key) {
    if (open && shown === key) return (open = false);
    const b = e.currentTarget.getBoundingClientRect();
    const box = root.getBoundingClientRect();
    const pane = (root.closest('.yeacrew-chat, .hero') ?? document.body).getBoundingClientRect();
    left = Math.min(b.left, pane.right - 12 - Math.min(330, innerWidth * 0.84)) - box.left;
    shown = key;
    open = true;
  }

  const now = (s) => s.items.find((i) => i.value === s.value)?.label ?? 'Default';
  function toggle(key = '') {
    if (open && (!key || shown === key)) return (open = false);
    open = true;
    shown = sections.some((s) => s.key === key) ? key : key === 'usage' ? '' : (sections[0]?.key ?? '');
  }
  function choose(s, it) {
    if (it.disabled) return;
    if (it.value !== s.value) s.onpick?.(it.value);
    open = false;
  }
  function onKey(e) {
    if (!open || e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    open = false;
    root?.querySelector('.line[aria-expanded="true"], .line')?.focus();
  }
  $effect(() => {
    if (!open) return;
    const away = (e) => root && !root.contains(e.target) && (open = false);
    addEventListener('pointerdown', away, true);
    return () => removeEventListener('pointerdown', away, true);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span class="cs" bind:this={root} onkeydown={onKey}>
  {#if single}
    {#each sections as s (s.key)}
      <button class="line one" class:on={open && shown === s.key} class:bad={s.value === 'bypassPermissions'} class:fold={s.key === 'effort' || s.key === 'mode'} aria-haspopup="dialog" aria-expanded={open && shown === s.key} title="{s.label}: {now(s)} — click to change" onclick={(e) => openAt(e, s.key)}>
        <Icon name={LOOK[s.key] ?? 'gear'} size={15} /><span class="lb ellipsis">{says(s)}</span><Icon name="down" size={11} />
      </button>
    {/each}
    {#each alerts as x (x.text)}<button class="line {x.tone}" onclick={(e) => openAt(e, 'usage')}>{x.text}</button>{/each}
    {#if full != null}
      <button class="line mem" class:on={open && shown === 'usage'} class:warn={full >= 0.85} aria-haspopup="dialog" aria-expanded={open && shown === 'usage'} title="Context: {Math.round(full * 100)}% of this conversation's memory is used" aria-label="Context, {Math.round(full * 100)}% used" onclick={(e) => openAt(e, 'usage')}>
        <span class="ring" style="--p: {Math.min(100, full * 100)}%"></span>{Math.round(full * 100)}%
      </button>
    {:else if hasExtra}
      <button class="line" class:on={open && shown === 'usage'} aria-haspopup="dialog" aria-expanded={open && shown === 'usage'} title="More options" aria-label="More options" onclick={(e) => openAt(e, 'usage')}><Icon name="more" size={16} /></button>
    {/if}
  {:else}
  <button class="line" class:on={open} aria-haspopup="dialog" aria-expanded={open} title="How this chat runs — click to change" onclick={(e) => toggle(e.target.closest('[data-seg]')?.dataset.seg ?? '')}>
    {#each segments as s, i (s.key + s.text)}{#if i}<span class="sep" aria-hidden="true">·</span>{/if}<span class="seg-t {s.tone}" data-seg={s.key}>{s.text}</span>{:else}<span class="seg-t">{empty}</span>{/each}
    <Icon name="down" size={12} stroke={2} />
  </button>
  {/if}
  {#if open}
    {#if sheet}<div class="shade" aria-hidden="true" onpointerdown={() => (open = false)}></div>{/if}
    <div class="panel" class:down class:sheet-p={sheet} style={single ? `left: ${left}px` : null} role="dialog" aria-label={single ? (listed[0]?.label ?? 'Context') : 'How this chat runs'}>
      {#each listed as s (s.key)}
        <div class="sec">
          {#if single}<div class="hd">{s.label}</div>{:else}<button class="sh" aria-expanded={shown === s.key} onclick={() => (shown = shown === s.key ? '' : s.key)}>
            <span class="sl">{s.label}</span>
            <span class="sv ellipsis">{now(s)}</span>
            <Icon name={shown === s.key ? 'down' : 'right'} size={11} stroke={2} />
          </button>{/if}
          {#if shown === s.key}
            <div class="opts" role="radiogroup" aria-label={s.label}>
              {#each s.items as it (it.value)}
                <button role="radio" aria-checked={it.value === s.value} class="opt" class:sel={it.value === s.value} disabled={it.disabled} onclick={() => choose(s, it)}>
                  <span class="ol" class:risky={it.value === 'bypassPermissions'}>{it.label}</span>
                  {#if it.hint}<span class="oh">{it.hint}</span>{/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
      {#if hasExtra && (!single || shown === 'usage')}<div class="extra">{@render extra?.()}</div>{/if}
    </div>
  {/if}
</span>

<style>
  .cs {
    position: relative;
    display: inline-flex;
    min-width: 0;
    flex: 0 1 auto;
  }
  .line {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    column-gap: 5px;
    min-width: 0;
    min-height: 32px;
    padding: 3px 9px;
    border-radius: 10px;
    font-size: var(--t-m);
    color: var(--muted);
    text-align: left;
  }
  .line:hover,
  .line.on {
    background: var(--hover);
    color: var(--fg-2);
  }
  .one {
    flex-wrap: nowrap;
    flex: 0 1 auto;
  }
  .one.bad {
    color: var(--err);
    font-weight: 600;
  }
  .lb {
    min-width: 0;
  }
  /* a narrow pane: effort and permissions are only their icon (the name is in the tooltip) */
  @container (max-width: 640px) {
    .fold .lb {
      display: none;
    }
  }
  .hd {
    padding: 7px 10px 6px;
    font: var(--head-w) var(--t-m) var(--head);
  }
  .hd ~ .opts .opt {
    padding-left: 10px;
  }
  .extra:first-child {
    border-top: none;
  }
  .mem {
    column-gap: 7px;
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  .mem.warn {
    color: var(--warn);
  }
  .ring {
    width: 17px;
    height: 17px;
    border-radius: 50%;
    background: conic-gradient(currentColor var(--p), var(--line-2) 0);
    mask: radial-gradient(circle, #0000 5px, #000 5.5px);
    -webkit-mask: radial-gradient(circle, #0000 5px, #000 5.5px);
  }
  .sep {
    opacity: 0.6;
  }
  .seg-t.accent {
    color: var(--accent-fg);
  }
  .seg-t.warn {
    color: var(--warn);
  }
  .seg-t.bad {
    color: var(--err);
    font-weight: 600;
  }
  .panel {
    position: absolute;
    left: 0;
    bottom: calc(100% + 6px);
    z-index: 30;
    width: min(330px, 84vw);
    max-height: min(460px, 62vh);
    overflow-y: auto;
    padding: 5px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    animation: rise 0.16s ease-out;
  }
  .panel.down {
    bottom: auto;
    top: calc(100% + 6px);
  }
  .shade {
    position: fixed;
    inset: 0;
    z-index: 69;
    background: rgb(3 5 9 / 0.55);
  }
  .panel.sheet-p {
    position: fixed;
    left: 0;
    right: 0;
    top: auto;
    bottom: 0;
    z-index: 70;
    width: auto;
    max-height: 78vh;
    padding: 10px 10px calc(14px + env(safe-area-inset-bottom));
    border-radius: var(--r-l) var(--r-l) 0 0;
  }
  .sec + .sec {
    border-top: 1px solid var(--line);
  }
  .sh {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 34px;
    padding: 0 9px;
    border-radius: var(--r-m);
    text-align: left;
    color: var(--muted);
  }
  .sh:hover {
    background: var(--hover);
  }
  .sl {
    flex: 1;
    color: var(--fg);
  }
  .sv {
    font-size: var(--t-s);
  }
  .opts {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 0 0 6px;
  }
  .opt {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 6px 9px 6px 18px;
    border-radius: var(--r-m);
    text-align: left;
  }
  .opt:hover {
    background: var(--hover);
  }
  .opt.sel {
    background: var(--selected);
  }
  .ol {
    font-weight: 500;
  }
  .risky {
    color: var(--err);
  }
  .oh {
    font-size: var(--t-xs);
    color: var(--muted);
    line-height: 1.35;
  }
  .extra {
    border-top: 1px solid var(--line);
    padding: 8px 9px 5px;
    font-size: var(--t-s);
    color: var(--fg-2);
  }
  .sheet-p .sh,
  .sheet-p .opt {
    min-height: 46px;
    justify-content: center;
  }
  .sheet-p .sh {
    font-size: var(--t-l);
  }
</style>
