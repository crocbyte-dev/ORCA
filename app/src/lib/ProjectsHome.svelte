<script>
  // Home: a whiteboard of projects. Each project is a window with a live mini-map of its roles and links;
  // "Needs you" lists every session across projects that is waiting for you, needs attention or has mail.
  import {
    app, openProject, addProject, unreadTotal, unreadFor, projectToday, roleStatus, autoTalkOf, loadHomeGraphs, pref,
    setPref, selectRole, teamMemberIds, sessionStatus, activeSession, openSession, markSeen, isAsking,
    openNewChat, linkOf, isArchived, liveOf, ago,
    projectLook, sessionLook,
  } from './state.svelte.js';
  import { tildePath, fmtTokens, boardPos, BAR, WIN, isTeam, teamSize, memberName, STATUS_COLOR, plural } from './logic.js';
  import Icon from './Icon.svelte';
  import HomeStart from './HomeStart.svelte';

  const CARD = { w: 380, h: 290 };
  const MAP = { w: 352, h: 176 };
  let pos = $state(pref('homePos', {}));
  let pan = $state(pref('homePan', { x: 0, y: 0 }));
  let moving = $state(null);
  let el = $state();
  let z = $state({});
  let top = 0;

  $effect(() => {
    app.projects.length;
    loadHomeGraphs();
  });

  const defaultPos = (i) => ({ x: 40 + (i % 3) * (CARD.w + 36), y: 30 + Math.floor(i / 3) * (CARD.h + 36) });
  const cardPos = (p, i) => (moving?.id === p.id ? moving : pos[p.id] ?? defaultPos(i));

  // ---- mini-map: the project's Board scaled into the card
  function miniMap(p) {
    const g = app.homeGraphs[p.id];
    const boxes = p.nodes.map((n, i) => {
      const at = g?.positions?.[n.id] ?? boardPos(i);
      const w = g?.windows?.[n.id]?.open ? (g.windows[n.id].w ?? WIN.w) : BAR.w;
      const h = g?.windows?.[n.id]?.open ? (g.windows[n.id].h ?? WIN.h) : BAR.h;
      return { n, x: at.x, y: at.y, w, h };
    });
    if (!boxes.length) return { boxes: [], lines: [] };
    const minX = Math.min(...boxes.map((b) => b.x)), minY = Math.min(...boxes.map((b) => b.y));
    const maxX = Math.max(...boxes.map((b) => b.x + b.w)), maxY = Math.max(...boxes.map((b) => b.y + b.h));
    const pad = 10;
    const k = Math.min((MAP.w - 2 * pad) / Math.max(1, maxX - minX), (MAP.h - 2 * pad) / Math.max(1, maxY - minY), 0.35);
    const ox = (MAP.w - (maxX - minX) * k) / 2, oy = (MAP.h - (maxY - minY) * k) / 2;
    const sb = boxes.map((b) => ({ ...b, x: ox + (b.x - minX) * k, y: oy + (b.y - minY) * k, w: Math.max(26, b.w * k), h: Math.max(10, b.h * k) }));
    const by = Object.fromEntries(sb.map((b) => [b.n.id, b]));
    const lines = (g?.links ?? [])
      .filter((l) => by[l.from] && by[l.to])
      .map((l) => {
        const a = by[l.from], b = by[l.to];
        return { id: l.id, auto: l.auto, x1: a.x + a.w / 2, y1: a.y + a.h / 2, x2: b.x + b.w / 2, y2: b.y + b.h / 2 };
      });
    return { boxes: sb, lines };
  }

  // ---- needs you: across all projects
  const needs = $derived.by(() => {
    const out = [];
    for (const p of app.projects)
      for (const n of p.nodes) {
        const mail = unreadFor(p.id, n.id);
        const seats = isTeam(n)
          ? teamMemberIds(n).map((sid, i) => ({ sid, who: memberName(n, i), st: sessionStatus(n, sid) }))
          : [{ sid: activeSession(n)?.id, who: n.label, st: roleStatus(n) }];
        for (const s of seats) {
          // waiting only counts when it finished a reply you haven't looked at yet
          if (s.st === 'attention') out.push({ p, n, sid: s.sid, who: s.who, st: 'attention', mail: 0 });
          else if (s.sid && isAsking(s.sid)) out.push({ p, n, sid: s.sid, who: s.who, st: 'asking', mail: 0 });
          else if (s.st === 'waiting' && s.sid && app.replied[s.sid]) out.push({ p, n, sid: s.sid, who: s.who, st: 'waiting', mail: 0, at: app.replied[s.sid] });
        }
        if (mail && !out.some((o) => o.n === n)) out.push({ p, n, who: n.label, st: 'mail', mail });
      }
    const rank = { attention: 0, asking: 1, mail: 2, waiting: 3 };
    return out.sort((a, b) => rank[a.st] - rank[b.st]);
  });

  async function openNeed(x) {
    if (x.sid) {
      const s = x.n.sessions.find((v) => v.id === x.sid);
      await openSession(x.sid, s?.cwd ?? x.n.launchCwd);
      markSeen(x.sid);
    } else selectRole(x.p, x.n, { open: true });
  }

  // ---- dragging cards and panning the board
  function startCard(p, i, e) {
    if (e.button !== 0) return;
    z = { ...z, [p.id]: ++top };
    const start = cardPos(p, i);
    const s = { x: e.clientX, y: e.clientY };
    let moved = false;
    const move = (ev) => {
      const dx = ev.clientX - s.x, dy = ev.clientY - s.y;
      if (!moved && Math.abs(dx) + Math.abs(dy) < 4) return;
      moved = true;
      moving = { id: p.id, x: Math.round(start.x + dx), y: Math.round(start.y + dy) };
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      if (moved && moving) {
        pos = { ...pos, [p.id]: { x: moving.x, y: moving.y } };
        setPref('homePos', pos);
      }
      moving = null;
      if (!moved) openProject(p.id);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    e.preventDefault();
  }
  function startPan(e) {
    if (e.button !== 0 || e.target !== el) return;
    const s = { x: e.clientX - pan.x, y: e.clientY - pan.y };
    const move = (ev) => (pan = { x: ev.clientX - s.x, y: ev.clientY - s.y });
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      setPref('homePan', pan);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }
  function wheel(e) {
    pan = { x: pan.x - (e.shiftKey ? e.deltaY : e.deltaX), y: pan.y - (e.shiftKey ? 0 : e.deltaY) };
    setPref('homePan', pan);
  }
  function tidy() {
    pos = {};
    pan = { x: 0, y: 0 };
    setPref('homePos', pos);
    setPref('homePan', pan);
  }
  // 1.5: the latest sessions anywhere (project or not), to jump straight back in
  const recentChats = $derived(
    [...app.history]
      .filter((h) => !isArchived(h.id) && h.cwd)
      .sort((a, b) => (b.mtime ?? 0) - (a.mtime ?? 0))
      .slice(0, 8)
      .map((h) => ({ h, link: linkOf(h.id), live: liveOf(h.id) })),
  );
  const working = (p) => p.nodes.filter((n) => roleStatus(n) === 'working').length;
  const waiting = (p) => p.nodes.filter((n) => roleStatus(n) === 'waiting').length;
</script>

<section class="home">
  <header class="strip" aria-label="Needs you">
    <span class="cap">Needs you</span>
    <div class="chips">
      {#each needs as x (x.p.id + x.who + x.st)}
        <button class="need {x.st}" style="--accent: {projectLook(x.p).colour}" onclick={() => openNeed(x)} title="{x.p.name} › {x.who}">
          {#if x.st === 'mail'}<Icon name="mail" size={13} />{:else}<span class="dot {x.st === 'asking' ? 'attention' : x.st}"></span>{/if}
          <span class="pn">{x.p.name}</span><span class="sep">›</span>{x.who}
          <span class="what">{x.st === 'attention' ? 'needs attention' : x.st === 'asking' ? 'asks you something' : x.st === 'mail' ? `${x.mail} handoff${x.mail === 1 ? '' : 's'}` : 'replied'}</span>
        </button>
      {:else}
        <span class="calm"><span class="dot"></span> Nothing needs you right now.</span>
      {/each}
    </div>
    <span class="spacer"></span>
    <button class="btn small ghost" onclick={tidy} title="Put the projects back in a grid"><Icon name="grid" size={13} /> Tidy</button>
    <button class="btn small" onclick={() => openNewChat()} title="Start a session in any folder — no project needed (Ctrl+Shift+N)"><Icon name="chat" size={13} /> New chat</button>
    <button class="btn small primary" onclick={addProject}><Icon name="plus" size={13} /> New project</button>
  </header>
  {#if app.homeHero}<HomeStart animate={app.homeAnim} />{/if}
  {#if recentChats.length}
    <nav class="strip recent" aria-label="Recent chats">
      <span class="cap">Recent</span>
      <div class="chips">
        {#each recentChats as r (r.h.id)}
          <button class="rc" data-ctx="chat:{r.h.id}" style="--accent: {sessionLook(r.h.id).colour}" title={`${r.h.title}\n${r.h.cwd}`} onclick={() => openSession(r.h.id, r.h.cwd)}>
            <span class="dot {r.live ? (r.live.status === 'busy' ? 'working' : 'idle') : ''}"></span>
            <span class="rt ellipsis">{r.h.title}</span>
            <span class="rw ellipsis">{r.link ? `${r.link.project.name} › ${r.link.node.label}` : tildePath(r.h.cwd, app.home)} · {ago(r.h.mtime)}</span>
          </button>
        {/each}
      </div>
    </nav>
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="board grid-bg" bind:this={el} onpointerdown={startPan} onwheel={wheel} style="background-position: {pan.x}px {pan.y}px">
    <div class="layer" style="transform: translate({pan.x}px, {pan.y}px)">
      {#each app.projects as p, i (p.id)}
        {@const at = cardPos(p, i)}
        {@const map = miniMap(p)}
        {@const w = working(p)}
        {@const q = waiting(p)}
        {@const mail = unreadTotal(p.id)}
        {@const tok = projectToday(p)}
        {@const at2 = autoTalkOf(p.id)}
        {@const look = projectLook(p)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <article
          class="card"
          class:busy={w > 0}
          data-ctx="project:{p.id}"
          data-theme={look.theme}
          style="--accent: {look.accent}; left: {at.x}px; top: {at.y}px; width: {CARD.w}px; height: {CARD.h}px; z-index: {z[p.id] ?? 1}"
          onpointerdown={(e) => startCard(p, i, e)}
          aria-label="{p.name} — open"
        >
          <span class="glowline" aria-hidden="true"></span>
          <header>
            <span class="swatch"></span>
            <span class="name" title={p.name}>{p.name}</span>
            {#if at2.on}<span class="chip" title="Auto-talk {at2.paused ? 'paused' : 'running'}">⚡ {at2.paused ? 'paused' : 'auto-talk'}</span>{/if}
            {#if mail}<span class="badge">✉ {mail}</span>{/if}
          </header>
          <span class="path mono ellipsis">{p.root.replace(/^\/home\/[^/]+/, '~')}</span>
          {#if p.error}
            <div class="map err">Folder not readable (drive not mounted?)</div>
          {:else}
            <svg class="map" viewBox="0 0 {MAP.w} {MAP.h}" width={MAP.w} height={MAP.h} aria-hidden="true">
              {#each map.lines as l (l.id)}
                <line x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} class="ln" class:auto={l.auto} />
              {/each}
              {#each map.boxes as b (b.n.id)}
                {@const st = roleStatus(b.n)}
                <g>
                  <rect x={b.x} y={b.y} width={b.w} height={b.h} rx="4" class="box" style="stroke: {STATUS_COLOR[st]}; fill: {STATUS_COLOR[st]}1a" />
                  <rect x={b.x} y={b.y} width={b.w} height={Math.min(b.h, 14)} rx="4" class="boxhead" style="fill: {STATUS_COLOR[st]}33" />
                  <text x={b.x + 6} y={b.y + Math.min(b.h / 2 + 3.5, 10.5)} class="lbl">{b.n.label.slice(0, Math.max(3, Math.floor(b.w / 6.5)))}</text>
                  {#if isTeam(b.n)}
                    {#each Array.from({ length: teamSize(b.n) }) as _, k (k)}
                      <circle cx={b.x + b.w - 6 - k * 6} cy={b.y + 5} r="2" class="seat" />
                    {/each}
                  {/if}
                </g>
              {/each}
              {#if !map.boxes.length}<text x={MAP.w / 2} y={MAP.h / 2} class="none" text-anchor="middle">no roles yet</text>{/if}
            </svg>
          {/if}
          <footer>
            <span><b>{p.nodes.length}</b> {p.nodes.length === 1 ? 'role' : 'roles'}</span>
            {#if tok}<span><b>{fmtTokens(tok)}</b> today</span>{/if}
            {#if w}<span class="ok">{w} working</span>{/if}
            {#if q}<span class="warn">{q} waiting</span>{/if}
            <span class="spacer"></span>
            <span class="open">Open <Icon name="right" size={12} /></span>
          </footer>
        </article>
      {/each}
      {#if !app.projects.length}
        <button class="card add" style="left: 40px; top: 30px; width: {CARD.w}px; height: {CARD.h}px" onclick={addProject}>
          <Icon name="plus" size={24} stroke={1.5} />
          <b>Your first project</b>
          <span class="muted">Pick a folder. Its roles, teams, handoffs and notes live in a .sandbox folder inside it.</span>
        </button>
      {/if}
    </div>
  </div>
</section>

<style>
  .home {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .strip.recent {
    min-height: 44px;
    padding-top: 6px;
    padding-bottom: 6px;
  }
  .rc {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    position: relative;
    flex: none;
    width: 190px;
    padding: 4px 10px 4px 20px;
    border-radius: 8px;
    text-align: left;
    background: var(--surface);
    border: 1px solid var(--line-2);
    border-left: 3px solid var(--accent);
  }
  .rc:hover {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--line-2));
  }
  .rc .dot {
    position: absolute;
    left: 8px;
    top: 10px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--line-2);
  }
  .rc .dot.working {
    background: var(--ok);
  }
  .rc .dot.idle {
    background: var(--accent);
  }
  .rt {
    max-width: 100%;
    font-size: 12px;
    color: var(--fg);
  }
  .rw {
    max-width: 100%;
    font-size: 10.5px;
    color: var(--muted);
  }
  .strip > .cap {
    white-space: nowrap;
  }
  .strip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
    background: color-mix(in srgb, var(--surface) 90%, transparent);
  }
  .chips {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    min-width: 0;
    scrollbar-width: none;
  }
  .need {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: 14px;
    white-space: nowrap;
    font-size: 12px;
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    color: var(--fg);
    flex: none;
  }
  .need:hover {
    border-color: var(--accent);
  }
  .need.asking,
  .need.attention {
    border-color: color-mix(in srgb, var(--err) 60%, transparent);
  }
  .need.mail {
    border-color: color-mix(in srgb, var(--warn) 55%, transparent);
    color: var(--fg);
  }
  .pn {
    color: var(--accent-fg);
    font-weight: 600;
  }
  .sep {
    color: var(--muted);
  }
  .what {
    color: var(--muted);
  }
  .calm {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12.5px;
  }
  .calm .dot {
    background: var(--ok);
  }
  .spacer {
    flex: 1;
  }
  .board {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    cursor: grab;
  }
  .layer {
    position: absolute;
    left: 0;
    top: 0;
  }
  .card {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 14px 14px 12px;
    border-radius: 14px;
    background: linear-gradient(160deg, color-mix(in srgb, var(--accent) 10%, var(--surface)), var(--surface) 55%);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--line-2));
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.35);
    overflow: hidden;
    cursor: pointer;
    user-select: none;
    transition: border-color 0.15s, box-shadow 0.15s;
  }
  .card:hover {
    border-color: color-mix(in srgb, var(--accent) 80%, transparent);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.35), 0 0 30px color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .card.busy {
    border-color: color-mix(in srgb, var(--ok) 55%, transparent);
  }
  .glowline {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 2px;
    background: linear-gradient(90deg, var(--accent), transparent 80%);
    box-shadow: 0 0 12px var(--accent);
  }
  .card header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
    flex: none;
  }
  .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1;
    font-size: 15px;
    font-weight: 650;
  }
  .path {
    font-size: 11px;
    color: var(--muted);
  }
  .map {
    flex: none;
    border-radius: 10px;
    background: color-mix(in srgb, var(--bg) 70%, transparent);
    border: 1px solid var(--line);
    background-image: linear-gradient(var(--grid) 1px, transparent 1px), linear-gradient(90deg, var(--grid) 1px, transparent 1px);
    background-size: 14px 14px;
  }
  .map.err {
    height: 176px;
    display: grid;
    place-items: center;
    color: var(--err);
    font-size: 12px;
  }
  .ln {
    stroke: color-mix(in srgb, var(--accent) 70%, transparent);
    stroke-width: 1.4;
  }
  .ln.auto {
    stroke-dasharray: 4 3;
    stroke: var(--accent);
  }
  .box {
    stroke-width: 1.3;
  }
  .boxhead {
    stroke: none;
  }
  .lbl {
    font: 600 8.5px var(--mono);
    fill: var(--fg-2);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .seat {
    fill: var(--accent);
  }
  .none {
    font-size: 11px;
    fill: var(--muted);
  }
  footer {
    margin-top: auto;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    font-size: 12px;
    color: var(--muted);
  }
  footer b {
    color: var(--fg);
    font-weight: 600;
  }
  .ok {
    color: var(--ok);
  }
  .warn {
    color: var(--warn);
  }
  .open {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    color: var(--accent-fg);
    font-weight: 600;
  }
  .add {
    align-items: center;
    justify-content: center;
    text-align: center;
    border-style: dashed;
    background: transparent;
    gap: 8px;
  }
  @media (prefers-reduced-motion: reduce) {
    .card {
      transition: none;
    }
  }
</style>
