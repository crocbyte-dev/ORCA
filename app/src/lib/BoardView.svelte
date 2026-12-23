<script>
  // The Board: roles as bars / windows on a grid, glowing links between them, pulses for pending handoffs.
  // Pan by dragging the background or with the mouse wheel. No zoom, so terminals always stay sharp.
  import {
    app, currentProject, roleStatus, saveGraph, linksOf, refreshHistory, addNode, pref, setPref, autoTalkOf,
    projectLook,
  } from './state.svelte.js';
  import { boardPos, routeLinks, connectEdge, flowOrder, BAR, WIN } from './logic.js';
  import BoardPanel from './BoardPanel.svelte';
  import AutoTalkBar from './AutoTalkBar.svelte';
  import Icon from './Icon.svelte';

  const project = $derived(currentProject());
  const look = $derived(projectLook(project));
  const graph = $derived(app.graph?.projectId === project?.id ? app.graph : null);

  // live overrides while dragging / resizing (saved on release)
  let moving = $state(null); // { id, x, y }
  let sizing = $state(null); // { id, w, h }
  let draft = $state(null); // { from, x, y } while drawing a new link
  let pan = $state({ x: 0, y: 0 });
  let el = $state();

  // stacking: the panel you touched last is on top; open windows sit above bars
  let z = $state({});
  let top = 0;
  const raise = (id) => (z = { ...z, [id]: ++top });

  // first time a project's board is shown, centre it; afterwards keep where you left it
  let centredFor = null;
  $effect(() => {
    if (!project) return;
    const saved = pref(`pan:${project.id}`, null);
    if (saved) {
      pan = saved;
      centredFor = project.id;
    } else if (graph && centredFor !== project.id && el) {
      centredFor = project.id;
      requestAnimationFrame(center);
    }
  });

  const winOf = (id) => graph?.windows?.[id] ?? { open: false, w: WIN.w, h: WIN.h };
  function rectOf(n, i) {
    const p = moving?.id === n.id ? moving : graph?.positions?.[n.id] ?? boardPos(i);
    const w = winOf(n.id);
    const size = sizing?.id === n.id ? sizing : w;
    return w.open ? { x: p.x, y: p.y, w: size.w, h: size.h } : { x: p.x, y: p.y, w: BAR.w, h: BAR.h };
  }
  const rects = $derived(project ? Object.fromEntries(project.nodes.map((n, i) => [n.id, rectOf(n, i)])) : {});

  const states = $derived(Object.fromEntries(linksOf(project?.id).map((l) => [l.id, l])));
  const talking = $derived(project ? autoTalkOf(project.id) : null);
  // links take right-angled routes around the windows; parallel ones keep their own tracks
  const routes = $derived(routeLinks(rects, (graph?.links ?? []).filter((l) => rects[l.from] && rects[l.to])));
  const links = $derived(
    (graph?.links ?? [])
      .filter((l) => routes[l.id])
      .map((l) => {
        const st = states[l.id];
        const geo = routes[l.id];
        const unread = st?.unread ?? 0;
        const live = unread > 0 || (l.auto && talking?.on && !talking.paused);
        return { ...l, geo, unread, live };
      }),
  );

  const SPAN = 10000; // board coordinates covered by the link surface: -SPAN … 2×SPAN

  const arrow = (g) => {
    const a = (g.angle * Math.PI) / 180;
    const p = (dx, dy) => `${g.end.x + dx * Math.cos(a) - dy * Math.sin(a)},${g.end.y + dx * Math.sin(a) + dy * Math.cos(a)}`;
    return `${p(-9, -5)} ${p(0, 0)} ${p(-9, 5)}`;
  };

  // ---- saving
  function currentPositions() {
    return Object.fromEntries(project.nodes.map((n, i) => {
      const r = rects[n.id];
      return [n.id, { x: Math.round(r.x), y: Math.round(r.y) }];
    }));
  }
  function save(windows) {
    saveGraph(project.id, currentPositions(), graph?.links ?? [], windows ?? graph?.windows ?? {});
  }

  // ---- pointer helpers (board coordinates = screen minus board origin minus pan)
  function toBoard(e) {
    const b = el.getBoundingClientRect();
    return { x: e.clientX - b.left - pan.x, y: e.clientY - b.top - pan.y };
  }
  function track(onMove, onUp) {
    const move = (ev) => onMove(ev);
    const up = (ev) => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      onUp(ev);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  function startMove(node, e) {
    const r = rects[node.id];
    const s = toBoard(e);
    const off = { x: s.x - r.x, y: s.y - r.y };
    let moved = false;
    track(
      (ev) => {
        const p = toBoard(ev);
        moving = { id: node.id, x: Math.round(p.x - off.x), y: Math.round(p.y - off.y) };
        moved = true;
      },
      () => {
        if (moved) save();
        moving = null;
      },
    );
  }

  function startResize(node, e) {
    const r = rects[node.id];
    const s = { x: e.clientX, y: e.clientY };
    track(
      (ev) => (sizing = { id: node.id, w: Math.max(360, r.w + ev.clientX - s.x), h: Math.max(220, r.h + ev.clientY - s.y) }),
      () => {
        if (sizing) save({ ...(graph?.windows ?? {}), [node.id]: { open: true, w: Math.round(sizing.w), h: Math.round(sizing.h) } });
        sizing = null;
      },
    );
  }

  function toggle(node) {
    const w = winOf(node.id);
    raise(node.id);
    save({ ...(graph?.windows ?? {}), [node.id]: { ...w, open: !w.open } });
  }

  /** Lay the roles out in flow order, left to right, wrapping to new rows; then bring them into view. */
  function tidy() {
    const order = flowOrder(project.nodes.map((n) => n.id), graph?.links ?? []);
    const maxW = Math.max(300, (el?.clientWidth ?? 1200) - 80); // wrap rows to what is visible
    const gap = 70;
    let x = 0;
    let y = 0;
    let rowH = 0;
    const positions = {};
    for (const id of order) {
      const r = rects[id];
      if (x > 0 && x + r.w > maxW) {
        x = 0;
        y += rowH + gap;
        rowH = 0;
      }
      positions[id] = { x, y };
      x += r.w + gap;
      rowH = Math.max(rowH, r.h);
    }
    saveGraph(project.id, positions, graph?.links ?? [], graph?.windows ?? {});
    requestAnimationFrame(center);
  }

  function startLink(node, e) {
    const s = toBoard(e);
    draft = { from: node.id, x: s.x, y: s.y };
    track(
      (ev) => (draft = { ...draft, ...toBoard(ev) }),
      async (ev) => {
        const target = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('[data-role-id]')?.getAttribute('data-role-id');
        const from = draft.from;
        draft = null;
        if (!target || target === from) return;
        const edge = connectEdge((graph?.links ?? []).map((l) => ({ id: l.id })), { source: from, target });
        if (!edge) return;
        await saveGraph(project.id, currentPositions(), [...(graph?.links ?? []), { id: edge.id, from, to: target, auto: false }], graph?.windows ?? {});
        await refreshHistory();
      },
    );
  }

  function startPan(e) {
    if (e.button !== 0 || e.target !== e.currentTarget) return;
    const s = { x: e.clientX - pan.x, y: e.clientY - pan.y };
    track(
      (ev) => (pan = { x: ev.clientX - s.x, y: ev.clientY - s.y }),
      () => setPref(`pan:${project.id}`, pan),
    );
  }
  function wheel(e) {
    if (e.target.closest('.slot')) return; // scrolling inside a terminal scrolls the terminal
    e.preventDefault();
    pan = { x: pan.x - (e.shiftKey ? e.deltaY : e.deltaX), y: pan.y - (e.shiftKey ? 0 : e.deltaY) };
    setPref(`pan:${project.id}`, pan);
  }

  /** Bring everything into view. */
  function center() {
    const rs = Object.values(rects);
    if (!rs.length || !el) return;
    const minX = Math.min(...rs.map((r) => r.x));
    const minY = Math.min(...rs.map((r) => r.y));
    const maxX = Math.max(...rs.map((r) => r.x + r.w));
    const maxY = Math.max(...rs.map((r) => r.y + r.h));
    const b = el.getBoundingClientRect();
    pan = { x: Math.round((b.width - (maxX - minX)) / 2 - minX), y: Math.round(Math.max(20, (b.height - (maxY - minY)) / 2) - minY) };
    setPref(`pan:${project.id}`, pan);
  }
</script>

{#if project}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <section class="board grid-bg" bind:this={el} data-ctx="project:{project.id}" data-theme={look.theme} style="--accent: {look.accent}; background-position: {pan.x}px {pan.y}px" onpointerdown={startPan} onwheel={wheel} aria-label="Board of {project.name}">
    <div class="layer" style="transform: translate({pan.x}px, {pan.y}px)">
      <!-- one large drawing surface in board coordinates (works for panels placed anywhere, even negative) -->
      <svg class="links" viewBox="{-SPAN} {-SPAN} {SPAN * 3} {SPAN * 3}" style="left: {-SPAN}px; top: {-SPAN}px; width: {SPAN * 3}px; height: {SPAN * 3}px" aria-hidden="true">
        <g class="glow">
          {#each links as l (l.id)}
            <path d={l.geo.d} class="line" class:live={l.live} class:auto={l.auto} />
            <polygon points={arrow(l.geo)} class="head" class:live={l.live} />
          {/each}
          {#if draft}
            {@const r = rects[draft.from]}
            <path d="M{r.x + r.w} {r.y + r.h / 2} L{draft.x} {draft.y}" class="line live draft" />
          {/if}
        </g>
        {#each links as l (l.id)}
          <!-- wide invisible hit line: click to open the link's handoffs (keyboard: Inspector › Handoffs lists every link) -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <path class="hit" d={l.geo.d} onclick={() => (app.linkView = { projectId: project.id, linkId: l.id })} />
        {/each}
      </svg>
      {#each links as l (l.id)}
        {#if l.live}
          <span class="pulse" style="offset-path: path('{l.geo.d}')" aria-hidden="true"></span>
        {/if}
        {#if l.unread || l.auto}
          <button class="tag" class:mail={l.unread} style="left: {l.geo.mid.x}px; top: {l.geo.mid.y}px" onclick={() => (app.linkView = { projectId: project.id, linkId: l.id })} title="Handoffs on this link">
            {#if l.unread}✉ {l.unread}{/if}{#if l.auto}<span class="bolt">⚡</span>{/if}
          </button>
        {/if}
      {/each}

      {#each project.nodes as node (node.id)}
        <BoardPanel
          z={z[node.id] ? 100 + z[node.id] : winOf(node.id).open ? 10 : 1}
          onraise={() => raise(node.id)}
          {project}
          {node}
          rect={rects[node.id]}
          open={winOf(node.id).open}
          status={roleStatus(node)}
          selected={app.selectedRole === node.id}
          onmove={(e) => startMove(node, e)}
          onresize={(e) => startResize(node, e)}
          onlink={(e) => startLink(node, e)}
          ontoggle={() => toggle(node)}
        />
      {/each}
    </div>

    <div class="tools">
      <button class="btn small" onclick={() => addNode(project)}><Icon name="plus" size={13} /> Role</button>
      <button class="btn small" onclick={() => (app.templatePick = project)}><Icon name="sparkle" size={13} /> Template…</button>
      <button class="btn small" onclick={center} title="Bring everything into view"><Icon name="fit" size={13} /> Center</button>
      <button class="btn small" onclick={tidy} title="Arrange the roles in flow order"><Icon name="flow" size={13} /> Tidy</button>
    </div>

    {#if !project.nodes.length}
      <div class="hint">
        <h2>An empty board</h2>
        <p>Add roles (Main, Dev, Test…) or start from a template. Drag ››› from one role onto another to link them.</p>
      </div>
    {:else if !(graph?.links ?? []).length}
      <div class="hint low"><span>Drag <b>›››</b> from one role onto another to link them — handoffs travel along links.</span></div>
    {/if}

    <AutoTalkBar {project} />
  </section>
{/if}

<style>
  .board {
    position: relative;
    height: 100%;
    overflow: hidden;
    cursor: grab;
  }
  .board:active {
    cursor: grabbing;
  }
  .layer {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
  }
  .links {
    position: absolute;
    pointer-events: none; /* only the hit lines take clicks */
  }
  .glow {
    filter: drop-shadow(0 0 4px color-mix(in srgb, var(--accent) 70%, transparent));
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-opacity: 0.45;
    stroke-width: 1.8;
    stroke-dasharray: 7 6;
  }
  .line.live,
  .line.auto {
    stroke-dasharray: none;
  }
  .line.live {
    stroke-opacity: 1;
    stroke-width: 2.4;
  }
  .line.draft {
    stroke-dasharray: 4 4;
  }
  .head {
    fill: var(--accent);
    fill-opacity: 0.55;
  }
  .head.live {
    fill-opacity: 1;
  }
  .hit {
    fill: none;
    stroke: transparent;
    stroke-width: 20;
    pointer-events: stroke;
    cursor: pointer;
  }
  .hit:hover {
    stroke: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .pulse {
    position: absolute;
    left: 0;
    top: 0;
    width: 9px;
    height: 9px;
    margin: -4.5px 0 0 -4.5px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 10px 3px var(--accent);
    pointer-events: none;
    animation: travel 1.8s linear infinite;
  }
  @keyframes travel {
    from {
      offset-distance: 0%;
    }
    to {
      offset-distance: 100%;
    }
  }
  .tag {
    position: absolute;
    transform: translate(-50%, -50%);
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 2px 8px;
    border-radius: 10px;
    font: 600 11px var(--mono);
    color: var(--accent-fg);
    background: var(--surface);
    border: 1px solid var(--accent);
    box-shadow: 0 0 10px color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .tag.mail {
    background: var(--warn);
    border-color: var(--warn);
    color: #1b1200;
  }
  .bolt {
    font-size: 11px;
  }
  .tools {
    position: absolute;
    top: 12px;
    left: 12px;
    display: flex;
    gap: 6px;
    z-index: 5;
  }
  .tools .btn {
    background: color-mix(in srgb, var(--surface) 90%, transparent);
    backdrop-filter: blur(6px);
  }
  .hint {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    pointer-events: none;
    color: var(--muted);
    text-align: center;
    padding: 24px;
  }
  .hint h2 {
    margin: 0;
    color: var(--fg);
    font-size: 17px;
  }
  .hint p {
    margin: 0;
    max-width: 440px;
  }
  .hint.low {
    inset: auto 0 84px 0;
    font-size: 12.5px;
  }
  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none;
      offset-distance: 50%;
    }
  }
</style>
