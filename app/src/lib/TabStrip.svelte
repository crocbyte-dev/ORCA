<script>
  // Every open session, from every project, in one strip (like browser tabs). Click = show it (in the active
  // pane when split), drag = reorder, or drag onto the work area to split it. Layout buttons on the right.
  import { app, openNewChat, activateTab, showInSplit, confirmCloseTab, currentTab, liveOf, isAsking, linkOf, setLayout, sessionTitle, dropDragged, sessionLook } from './state.svelte.js';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';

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
    ['one', 'One session', 'lay-1'],
    ['cols', 'Two side by side', 'lay-2'],
    ['rows', 'Two stacked', 'lay-rows'],
    ['grid', 'Four (2×2)', 'lay-4'],
  ];
  const layoutNow = $derived(app.page === 'split' ? app.split.layout : 'one');
</script>

<div class="tabstrip" role="tablist" aria-label="Open sessions">
  {#if canLeft}<button class="nav" aria-label="Scroll tabs left" onclick={() => scrollBy(-1)}><Icon name="left" size={14} /></button>{/if}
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
    {/each}
  </div>
  {#if canRight}<button class="nav" aria-label="Scroll tabs right" onclick={() => scrollBy(1)}><Icon name="right" size={14} /></button>{/if}
  <button class="nav add" title="New chat — any folder, no project (Ctrl+Shift+N)" aria-label="New chat" onclick={() => openNewChat()}><Icon name="plus" size={13} /></button>
  {#if ghost}
    <div class="ghost" style="left: {ghost.x + 12}px; top: {ghost.y + 10}px">{ghost.title}<span class="muted">{app.dropTarget?.startsWith('zone:') ? ` → split ${app.dropTarget.slice(5)}` : app.dropTarget?.startsWith('pane:') ? ' → this pane' : ''}</span></div>
  {/if}
  {#if app.tabs.length > 1 || layoutNow !== 'one'}<div class="seg quiet layouts" use:slide role="group" aria-label="Split the view">
    {#each LAYOUT_BTNS as [l, name, icon] (l)}
      <button class:on={layoutNow === l} title={name} aria-label={name} aria-pressed={layoutNow === l} onclick={() => setLayout(l)}><Icon name={icon} size={16} stroke={1.8} /></button>
    {/each}
  </div>{/if}
</div>

<style>
  .tabstrip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 48px;
    padding: 0 8px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .strip {
    flex: 0 1 auto;
    display: flex;
    align-items: center;
    gap: 2px;
    overflow-x: auto;
    scrollbar-width: none;
    min-width: 0;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .nav {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    flex: none;
    color: var(--muted);
  }
  .nav:hover {
    color: var(--fg);
    background: var(--hover);
  }
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    flex: 0 0 auto;
    max-width: 230px;
    min-width: 96px;
    height: 34px;
    border-radius: var(--r-m);
    color: var(--muted);
    cursor: grab;
    user-select: none;
    touch-action: none;
    transition: background-color 0.15s, color 0.15s;
  }
  /* the chosen tab: a line in its project's colour */
  .tab::after {
    content: '';
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 0;
    height: 3px;
    border-radius: 3px;
    background: var(--tab-accent);
    transform: scaleX(0);
    transition: transform 0.25s cubic-bezier(0.3, 1.2, 0.5, 1);
  }
  .tab:hover {
    background: var(--hover);
    color: var(--fg-2);
  }
  .tab.on {
    background: var(--surface-2);
    color: var(--fg);
  }
  .tab.on::after,
  .tab.shown::after {
    transform: scaleX(1);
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
    gap: 8px;
    height: 100%;
    padding: 0 2px 0 12px;
    text-align: left;
    cursor: inherit;
  }
  .role {
    font-weight: 550;
    min-width: 0;
    flex: 0 1 auto;
  }
  .proj {
    font-size: var(--t-xs);
    color: var(--muted);
    min-width: 0;
    flex: 0 2 auto;
  }
  .term {
    font-size: var(--t-xs);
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
    animation: pulse 1.4s infinite steps(3);
  }
  .dot.waiting {
    background: var(--warn);
    opacity: 1;
  }
  .dot.replied {
    background: var(--attn);
    opacity: 1;
  }
  .x {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    margin: 0 5px 0 2px;
    border-radius: var(--r-s);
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
    background: var(--hover);
    color: var(--fg);
  }
  .ghost {
    position: fixed;
    z-index: 90;
    pointer-events: none;
    padding: 4px 10px;
    border-radius: var(--r-m);
    font-size: var(--t-s);
    background: var(--surface-2);
    border: 1px solid var(--accent);
    box-shadow: var(--shadow);
    white-space: nowrap;
  }
  .layouts {
    margin-left: auto;
    flex: none;
  }
  .layouts button {
    padding: 2px 7px;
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
