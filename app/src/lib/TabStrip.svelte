<script>
  // Every open session, from every project, in one strip (like browser tabs). Click = show it (in the active
  // pane when split), drag = reorder, or drag onto the work area to split it. Layout buttons on the right.
  import { app, openNewChat, activateTab, showInSplit, confirmCloseTab, currentTab, liveOf, isAsking, linkOf, setLayout, sessionTitle, dropDragged, sessionLook } from './state.svelte.js';
  import Icon from './Icon.svelte';

  let strip = $state(null);
  let canLeft = $state(false);
  let canRight = $state(false);
  let ghost = $state(null); // { x, y, title } while dragging
  let dragged = false; // the click after a drag is not a click

  const cur = $derived(currentTab());
  const inSplit = $derived(app.page === 'split' ? new Set(app.split.panes.filter(Boolean)) : new Set());

  function measure() {
    if (!strip) return;
    canLeft = strip.scrollLeft > 2;
    canRight = strip.scrollLeft + strip.clientWidth < strip.scrollWidth - 2;
  }
  $effect(() => {
    app.tabs.length;
    if (!strip) return;
    const ro = new ResizeObserver(measure);
    ro.observe(strip);
    measure();
    return () => ro.disconnect();
  });
  // keep the shown tab in view
  $effect(() => {
    const id = cur?.termId;
    if (!id || !strip) return;
    requestAnimationFrame(() => strip?.querySelector(`[data-tab="${id}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }));
  });
  const scrollBy = (d) => strip?.scrollBy({ left: d * Math.max(200, strip.clientWidth * 0.6), behavior: 'smooth' });

  function statusOf(t) {
    if (!t.started || t.exited) return 'off';
    if (isAsking(t.sessionId)) return 'waiting';
    const st = liveOf(t.sessionId)?.status;
    if (st === 'waiting') return 'waiting';
    if (st === 'busy') return 'busy';
    if (app.replied[t.sessionId]) return 'replied';
    return 'idle';
  }
  const STATUS_TEXT = { off: 'not running', waiting: 'needs your answer', busy: 'working', replied: 'replied — not seen yet', idle: 'idle' };

  function show(t) {
    if (app.page === 'split') showInSplit(t);
    else activateTab(t);
  }
  const ownColour = (sid) => (app.looks[`s:${sid}`] ? sessionLook(sid).colour : null);
  function parts(t) {
    const l = linkOf(t.sessionId);
    if (l) {
      const [role] = t.title.split(' · ');
      return { role, project: l.project.name, accent: sessionLook(t.sessionId).colour };
    }
    return { role: sessionTitle(t.sessionId), project: '', accent: ownColour(t.sessionId) ?? 'var(--muted)' };
  }

  // Drag with the pointer (WebKitGTK's own drag-and-drop is unreliable): past 6 px a drag starts; what is under
  // the pointer (a tab, an edge zone of the work area, a split pane) is found with elementFromPoint.
  function onDown(e, t) {
    if (e.button !== 0 || e.target.closest('.x')) return;
    const x0 = e.clientX;
    const y0 = e.clientY;
    dragged = false;
    const move = (ev) => {
      if (!app.dragTab) {
        if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
        app.dragTab = t.termId;
        dragged = true;
      }
      ghost = { x: ev.clientX, y: ev.clientY, title: t.title };
      app.dropTarget = targetAt(ev.clientX, ev.clientY);
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
      ghost = null;
      if (app.dragTab) dropDragged();
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }
  function targetAt(x, y) {
    const el = document.elementFromPoint(x, y)?.closest('[data-drop]');
    if (!el) return null;
    const d = el.dataset.drop;
    if (d.startsWith('tab:')) {
      const r = el.getBoundingClientRect();
      return d.split(':')[1] === app.dragTab ? null : `${d}:${x > r.left + r.width / 2 ? 'after' : 'before'}`;
    }
    return d;
  }
  const over = $derived.by(() => {
    const m = /^tab:([^:]+):(before|after)$/.exec(app.dropTarget ?? '');
    return m ? { termId: m[1], after: m[2] === 'after' } : null;
  });
  function onTabClick(t) {
    if (dragged) return (dragged = false);
    show(t);
  }
  const LAYOUT_BTNS = [
    ['one', 'One session', 'M3 3h18v18H3z'],
    ['cols', 'Two side by side', 'M3 3h18v18H3zM12 3v18'],
    ['rows', 'Two stacked', 'M3 3h18v18H3zM3 12h18'],
    ['grid', 'Four (2×2)', 'M3 3h18v18H3zM12 3v18M3 12h18'],
  ];
  const layoutNow = $derived(app.page === 'split' ? app.split.layout : 'one');
</script>

<div class="tabstrip" role="tablist" aria-label="Open sessions">
  {#if canLeft}<button class="nav" aria-label="Scroll tabs left" onclick={() => scrollBy(-1)}>‹</button>{/if}
  <div class="strip" bind:this={strip} onscroll={measure}>
    {#each app.tabs as t (t.termId)}
      {@const p = parts(t)}
      {@const st = statusOf(t)}
      <div
        class="tab"
        class:on={cur?.termId === t.termId}
        class:shown={inSplit.has(t.sessionId)}
        class:dragging={app.dragTab === t.termId}
        class:drop-before={over?.termId === t.termId && !over.after}
        class:drop-after={over?.termId === t.termId && over.after}
        data-tab={t.termId}
        data-ctx="tab:{t.termId}"
        style="--tab-accent: {p.accent}"
        data-drop="tab:{t.termId}"
        onpointerdown={(e) => onDown(e, t)}
        onauxclick={(e) => e.button === 1 && confirmCloseTab(t)}
        role="presentation"
      >
        <button role="tab" aria-selected={cur?.termId === t.termId} class="tb" title="{t.title} — {STATUS_TEXT[st]}{t.view === 'terminal' ? ' · terminal' : ''}" onclick={() => onTabClick(t)}>
          <span class="dot {st}" aria-hidden="true"></span>
          <span class="role ellipsis">{p.role}</span>
          {#if p.project}<span class="proj ellipsis">{p.project}</span>{/if}
          {#if t.view === 'terminal'}<span class="term mono" aria-hidden="true">&gt;_</span>{/if}
        </button>
        <button class="x" aria-label="Close {t.title}" title="Close (stops the session; the conversation is kept)" onclick={() => confirmCloseTab(t)}><Icon name="close" size={10} stroke={2} /></button>
      </div>
    {:else}
      <span class="none">Open sessions from any project show here as tabs — drag one onto the work area to split it.</span>
    {/each}
  </div>
  {#if canRight}<button class="nav" aria-label="Scroll tabs right" onclick={() => scrollBy(1)}>›</button>{/if}
  <button class="nav add" title="New chat — any folder, no project (Ctrl+Shift+N)" aria-label="New chat" onclick={() => openNewChat()}><Icon name="plus" size={13} /></button>
  {#if ghost}
    <div class="ghost" style="left: {ghost.x + 12}px; top: {ghost.y + 10}px">{ghost.title}<span class="muted">{app.dropTarget?.startsWith('zone:') ? ` → split ${app.dropTarget.slice(5)}` : app.dropTarget?.startsWith('pane:') ? ' → this pane' : ''}</span></div>
  {/if}
  <div class="layouts" role="group" aria-label="Layout">
    {#each LAYOUT_BTNS as [l, name, d] (l)}
      <button class="lb" class:on={layoutNow === l} title={name} aria-label={name} aria-pressed={layoutNow === l} disabled={!app.tabs.length && l !== 'one'} onclick={() => setLayout(l)}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d={d} /></svg>
      </button>
    {/each}
  </div>
</div>

<style>
  .tabstrip {
    grid-column: 1 / -1;
    display: flex;
    align-items: stretch;
    height: 34px;
    background: var(--surface-2, var(--surface));
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .strip {
    flex: 1;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    padding: 0 6px;
    overflow-x: auto;
    scrollbar-width: none;
    min-width: 0;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .nav {
    width: 24px;
    flex: none;
    font-size: 16px;
    color: var(--muted);
  }
  .nav:hover {
    color: var(--fg);
    background: var(--surface-3);
  }
  .none {
    align-self: center;
    font-size: 11.5px;
    color: var(--muted);
    white-space: nowrap;
    padding-left: 6px;
  }
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    flex: 0 0 auto;
    max-width: 230px;
    min-width: 110px;
    height: 29px;
    border-radius: 8px 8px 0 0;
    border: 1px solid transparent;
    border-bottom: none;
    color: var(--muted);
    cursor: grab;
    user-select: none;
    touch-action: none;
  }
  .tab::before {
    content: '';
    position: absolute;
    left: 8px;
    right: 8px;
    top: 0;
    height: 2px;
    border-radius: 2px;
    background: var(--tab-accent);
    opacity: 0.55;
  }
  .tab:hover {
    background: var(--surface-3);
    color: var(--fg-2);
  }
  .tab.on {
    background: var(--term-bg);
    border-color: var(--line-2);
    color: var(--fg);
  }
  .tab.on::before,
  .tab.shown::before {
    opacity: 1;
    box-shadow: 0 0 8px var(--tab-accent);
  }
  .tab.shown:not(.on) {
    color: var(--fg-2);
  }
  .tab.dragging {
    opacity: 0.4;
  }
  .tab.drop-before {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .tab.drop-after {
    box-shadow: inset -2px 0 0 var(--accent);
  }
  .tb {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 2px 0 10px;
    text-align: left;
    cursor: inherit;
  }
  .role {
    font-size: 12px;
    font-weight: 600;
    min-width: 0;
    flex: 0 1 auto;
  }
  .proj {
    font-size: 11px;
    color: var(--muted);
    min-width: 0;
    flex: 0 2 auto;
  }
  .term {
    font-size: 9.5px;
    color: var(--muted);
    flex: none;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
    background: var(--muted);
    opacity: 0.6;
  }
  .dot.off {
    background: transparent;
    border: 1.5px solid var(--muted);
    opacity: 0.6;
  }
  .dot.busy {
    background: var(--ok);
    opacity: 1;
    animation: pulse 1.4s infinite ease-in-out;
  }
  .dot.waiting {
    background: var(--warn);
    opacity: 1;
    box-shadow: 0 0 6px var(--warn);
  }
  .dot.replied {
    background: var(--accent);
    opacity: 1;
  }
  .x {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    margin: 0 5px 0 2px;
    border-radius: 5px;
    color: var(--muted);
    flex: none;
    opacity: 0;
  }
  .tab:hover .x,
  .tab.on .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x:hover {
    background: var(--line-2);
    color: var(--fg);
  }
  .ghost {
    position: fixed;
    z-index: 90;
    pointer-events: none;
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    background: var(--surface);
    border: 1px solid var(--accent);
    box-shadow: var(--shadow);
    white-space: nowrap;
  }
  .nav.add {
    color: var(--accent-fg);
  }
  .layouts {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 8px;
    border-left: 1px solid var(--line);
    flex: none;
  }
  .lb {
    display: grid;
    place-items: center;
    width: 26px;
    height: 24px;
    border-radius: 6px;
    color: var(--muted);
  }
  .lb:hover:not(:disabled) {
    color: var(--fg);
    background: var(--surface-3);
  }
  .lb.on {
    color: var(--accent-fg);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .lb:disabled {
    opacity: 0.35;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dot.busy {
      animation: none;
    }
  }
</style>
