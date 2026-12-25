<script>
  // Home: the message box, "Continue" (whatever needs you first, then your latest chats) and your projects —
  // as plain cards, or as the draggable map with a live mini-map of each project's roles and links.
  import {
    app, openProject, addProject, unreadTotal, unreadFor, projectToday, roleStatus, autoTalkOf, loadHomeGraphs, pref,
    setPref, selectRole, teamMemberIds, sessionStatus, activeSession, openSession, markSeen, isAsking,
    linkOf, isArchived, isEarlier, liveOf, ago,
    projectLook, sessionLook, setSetting, chatDot,
  } from './state.svelte.js';
  import { tildePath, fmtTokens, boardPos, BAR, WIN, isTeam, teamSize, memberName, STATUS_COLOR } from './logic.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';
  import { slide } from './motion.js';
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
  // "Continue": what needs you, then the latest chats anywhere — at least three cards
  const SAYS = { attention: 'Stopped with an error', asking: 'Asks you something', waiting: 'Replied' };
  const DOTS = { waiting: 'waiting', replied: 'waiting', working: 'working', idle: 'idle' };
  const next = $derived.by(() => {
    const out = needs.map((x) => ({
      key: 'n' + x.p.id + x.n.id + (x.sid ?? 'mail'), id: x.sid, look: x.n.id, label: x.n.label, title: x.who, where: x.p.name,
      colour: projectLook(x.p).colour, face: x.st === 'attention' ? 'attention' : 'waiting', need: true,
      says: x.st === 'mail' ? `${x.mail} handoff${x.mail === 1 ? '' : 's'} to read` : SAYS[x.st], open: () => openNeed(x),
    }));
    const recent = app.history
      .filter((h) => h.cwd && !isArchived(h.id) && !isEarlier(h.id) && !out.some((o) => o.id === h.id))
      .sort((a, b) => (b.lastAt ?? 0) - (a.lastAt ?? 0));
    for (const h of recent) {
      const l = linkOf(h.id);
      const d = chatDot(h.id);
      if (out.length >= 3 && !(d === 'waiting' || d === 'replied')) {
        if (out.length >= 6 || !d) break;
      }
      out.push({
        key: h.id, id: h.id, look: l?.node.id, label: l?.node.label ?? '', title: h.title, colour: sessionLook(h.id).colour,
        where: l ? `${l.project.name} › ${l.node.label}` : tildePath(h.cwd, app.home), face: DOTS[d] ?? 'off',
        need: d === 'waiting' || d === 'replied', says: d === 'working' ? 'Working' : d === 'waiting' ? 'Needs you' : d === 'replied' ? 'Replied' : ago(h.lastAt),
        open: () => openSession(h.id, h.cwd),
      });
      if (out.length >= 9) break;
    }
    return out;
  });
  const isMap = $derived(app.homeView === 'map');
  const working = (p) => p.nodes.filter((n) => roleStatus(n) === 'working').length;
  const waiting = (p) => p.nodes.filter((n) => roleStatus(n) === 'waiting').length;
</script>

<section class="home" class:map-on={isMap}>
  {#if app.homeHero || app.crewDraft}<HomeStart animate={app.homeAnim} />{/if}
  <div class="col">
    {#if next.length}
      <h3>Continue</h3>
      <div class="cont">
        {#each next as c (c.key)}
          <button class="go" class:need={c.need} data-ctx={c.id ? `chat:${c.id}` : null} title={c.title} onclick={c.open}>
            <Face label={c.label} id={c.look} status={c.face} size={40} colour={c.colour} />
            <span class="gt">
              <b class="ellipsis">{c.title}</b>
              <span class="gw ellipsis"><span class="says">{c.says}</span> · {c.where}</span>
            </span>
          </button>
        {/each}
      </div>
    {/if}
    <div class="ph">
      <h3>Projects</h3>
      <span class="spacer"></span>
      {#if isMap && app.projects.length > 2}<button class="btn small ghost" onclick={tidy} title="Put the projects back in a grid"><Icon name="grid" size={15} /> Tidy</button>{/if}
      {#if app.projects.length}
        <div class="seg quiet" role="group" aria-label="Show projects as" use:slide>
          <button class:on={!isMap} aria-pressed={!isMap} onclick={() => setSetting('homeView', 'cards')}>Cards</button>
          <button class:on={isMap} aria-pressed={isMap} onclick={() => setSetting('homeView', 'map')}>Map</button>
        </div>
      {/if}
      <button class="btn small" onclick={addProject}><Icon name="plus" size={15} /> New project</button>
    </div>
    {#if !isMap}
      <div class="grid">
        {#each app.projects as p (p.id)}
          {@const w = working(p)}
          {@const q = needs.filter((x) => x.p.id === p.id).length}
          {@const tok = projectToday(p)}
          <button class="pc" data-ctx="project:{p.id}" style="--accent: {projectLook(p).accent}" onclick={() => openProject(p.id)}>
            <span class="pt"><span class="swatch"></span><b class="ellipsis">{p.name}</b></span>
            {#if p.error}
              <span class="bad">Folder not readable (drive not mounted?)</span>
            {:else}
              <span class="faces">
                {#each p.nodes.slice(0, 7) as n (n.id)}<span title="{n.label}"><Face label={n.label} id={n.id} status={roleStatus(n)} size={28} /></span>{/each}
                {#if p.nodes.length > 7}<span class="muted">+{p.nodes.length - 7}</span>{/if}
              </span>
              <span class="pm">
                {p.nodes.length} {p.nodes.length === 1 ? 'role' : 'roles'}{#if tok}{' · '}{fmtTokens(tok)} today{/if}{#if w}<span class="ok">{' · '}{w} working</span>{/if}{#if q}<span class="att">{' · '}{q} need{q === 1 ? 's' : ''} you</span>{/if}
              </span>
            {/if}
          </button>
        {:else}
          <button class="pc first" onclick={addProject}>
            <Icon name="plus" size={24} />
            <b>Your first project</b>
            <span class="muted">Pick a folder. Its roles, teams, handoffs and notes live in a .sandbox folder inside it.</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if isMap}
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
          <header>
            <span class="swatch"></span>
            <span class="name" title={p.name}>{p.name}</span>
            {#if at2.on}<span class="chip" title="Auto-talk {at2.paused ? 'paused' : 'running'}">⚡ {at2.paused ? 'paused' : 'auto-talk'}</span>{/if}
            {#if mail}<span class="badge">{mail} new</span>{/if}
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
                  <rect x={b.x} y={b.y} width={b.w} height={b.h} rx="4" class="box" style="stroke: {STATUS_COLOR[st]}; fill: color-mix(in srgb, {STATUS_COLOR[st]} 10%, transparent)" />
                  <rect x={b.x} y={b.y} width={b.w} height={Math.min(b.h, 14)} rx="4" class="boxhead" style="fill: color-mix(in srgb, {STATUS_COLOR[st]} 20%, transparent)" />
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
  {/if}
</section>

<style>
  .home {
    height: 100%;
    overflow-y: auto;
    background: var(--bg);
    --behind: var(--surface);
  }
  .home.map-on {
    display: flex;
    flex-direction: column;
  }
  .col {
    box-sizing: border-box;
    width: 100%;
    max-width: 1020px;
    margin: 0 auto;
    padding: 6px 24px 40px;
    flex: none;
  }
  .map-on .col {
    max-width: none;
    padding-bottom: 12px;
  }
  .map-on .cont {
    max-width: 972px;
    margin-bottom: 18px;
  }
  h3 {
    margin: 0;
    font: var(--head-w) var(--t-l)/1.3 var(--head);
  }
  .cont,
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 270px), 1fr));
    gap: 12px;
    margin: 12px 0 30px;
  }
  .go,
  .pc {
    min-width: 0;
    text-align: left;
    border-radius: var(--r-l);
    background: var(--surface);
    border: 1.5px solid transparent;
    color: var(--fg);
    transition: background 0.15s;
  }
  .go:hover,
  .pc:hover {
    background: var(--surface-2);
    --behind: var(--surface-2);
  }
  .go {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 13px 15px;
  }
  .go.need {
    border-color: color-mix(in srgb, var(--attn) 60%, transparent);
  }
  .gt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .gt b {
    font-weight: 600;
  }
  .gw {
    font-size: var(--t-s);
    color: var(--muted);
  }
  .need .says,
  .att {
    color: var(--attn);
  }
  .ph {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .pc {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 18px;
  }
  .pt {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font: var(--head-w) var(--t-l)/1.3 var(--head);
  }
  .pt b {
    font-weight: inherit;
  }
  .faces {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 28px;
  }
  .pm {
    font-size: var(--t-s);
    color: var(--muted);
  }
  .bad {
    color: var(--err);
    font-size: var(--t-s);
  }
  .first {
    align-items: flex-start;
    border: 1.5px dashed var(--line-2);
    background: transparent;
  }
  .spacer {
    flex: 1;
  }
  .board {
    position: relative;
    flex: 1 0 380px;
    overflow: hidden;
    cursor: grab;
    border-top: 1px solid var(--line);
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
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    overflow: hidden;
    cursor: pointer;
    user-select: none;
    transition: border-color 0.15s;
  }
  .card:hover {
    border-color: var(--muted);
  }
  .card.busy {
    border-color: color-mix(in srgb, var(--ok) 55%, transparent);
  }
  .card header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
  }
  .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1;
    font-size: var(--t-l);
    font-weight: 650;
  }
  .path {
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .map {
    flex: none;
    border-radius: var(--r-m);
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
    font-size: var(--t-s);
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
    font: 600 11px var(--sans);
    fill: var(--fg-2);
  }
  .seat {
    fill: var(--accent);
  }
  .none {
    font-size: var(--t-xs);
    fill: var(--muted);
  }
  footer {
    margin-top: auto;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    font-size: var(--t-s);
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
    color: var(--fg-2);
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
