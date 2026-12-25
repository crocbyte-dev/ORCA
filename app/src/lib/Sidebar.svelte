<script>
  // Library (all / unlinked / archived sessions) · Projects → Roles. Drag a session from the Library onto a role to link it.
  import {
    app, goCrews, goKit, goLibrary, goProjects, openProject, selectRole, addProject, addNode, roleStatus, unreadFor, unreadTotal,
    visibleSessions, linkOf, linkSession, chooseLink, nodeBudget, pref, setPref, openSettings, openNewChat, historyOf,
    openChat, chatDot, isEarlier, earlierOf, dropDragged, currentTab, ago, claudeUpdateAvailable, projectLook, sessionLook, roleLook,
  } from './state.svelte.js';
  import { STATUS_LABEL, groupChats, shownChats, tildePath, backgroundAgents } from './logic.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';

  let folded = $state(pref('foldedProjects', {}));
  let dropTarget = $state(null);
  // ---- 1.7: every chat visible, in categories
  let q = $state('');
  let gmode = $state(pref('sbGroup', 'folder')); // how unlinked chats are grouped: 'folder' | 'date'
  let gfold = $state(pref('sbFolded', {})); // group key → collapsed
  let rfold = $state(pref('sbRolesFolded', {})); // role id → its chats hidden
  let vopen = $state({}); // chat id → its earlier versions are shown
  let more = $state({}); // list key → "show all"
  let ghost = $state(null); // { x, y, title } while dragging a chat
  let moved = false; // the click after a drag is not a click

  const ql = $derived(q.trim().toLowerCase());
  const setMode = (m) => ((gmode = m), setPref('sbGroup', m));
  const toggle = (map, key, save) => {
    const next = { ...map, [key]: !map[key] };
    setPref(save, next);
    return next;
  };
  const hit = (h) => !ql || (h.title ?? '').toLowerCase().includes(ql) || (h.cwd ?? '').toLowerCase().includes(ql);
  /** a role's chats, newest first, narrowed by the filter */
  const roleChats = (node) =>
    visibleSessions(node)
      .map((s) => historyOf(s.id))
      .filter((h) => h && hit(h))
      .sort((a, b) => (b.lastAt ?? 0) - (a.lastAt ?? 0));
  const labelHit = (t) => !ql || t.toLowerCase().includes(ql);
  const projectShown = (p) => !ql || labelHit(p.name) || p.nodes.some((n) => labelHit(n.label) || roleChats(n).length);

  // every open chat, the ones that need you first (orange), then working, then the quiet ones
  let filtering = $state(false);
  let allOpen = $state(false);
  const RANK = { waiting: 0, replied: 1, working: 2, idle: 3, '': 4 };
  const SAYS = { waiting: 'Needs you', replied: 'Replied', working: 'Working', idle: 'Ready', '': '' };
  const openNow = $derived(
    app.tabs
      .filter((t) => !ql || t.title.toLowerCase().includes(ql))
      .map((t) => {
        const l = linkOf(t.sessionId);
        const st = chatDot(t.sessionId);
        return { t, st, l, name: l ? t.title.split(' · ')[0] : historyOf(t.sessionId)?.title ?? t.title, where: l?.project.name ?? '' };
      })
      .sort((a, b) => RANK[a.st] - RANK[b.st]),
  );
  const openShown = $derived(allOpen || ql ? openNow : openNow.slice(0, Math.max(6, openNow.filter((o) => RANK[o.st] < 2).length)));
  /** "⋯" opens the same menu as a right-click on the row. */
  function menuHere(e) {
    const r = e.currentTarget.getBoundingClientRect();
    e.currentTarget.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left, clientY: r.bottom + 2 }));
  }
  const bg = $derived(backgroundAgents(app.live).filter((l) => !ql || (l.name ?? "").toLowerCase().includes(ql) || (l.cwd ?? "").toLowerCase().includes(ql)));
  const unlinkedChats = $derived(app.history.filter((h) => !app.archived.has(h.id) && !isEarlier(h.id) && !linkOf(h.id) && (h.prompts > 0 || app.tabs.some((t) => t.sessionId === h.id))));
  const groups = $derived(groupChats(unlinkedChats, gmode, { home: app.home, query: q }));
  const shown = (id) => currentTab()?.sessionId === id || (app.page === 'split' && app.split.panes.includes(id));

  // drag a chat with the pointer onto the work area (split it), a role / project (link it): WebKitGTK's own
  // drag-and-drop is unreliable, so this mirrors the tab strip
  const targetAt = (x, y) => document.elementFromPoint(x, y)?.closest('[data-drop]')?.dataset.drop ?? null;
  function chatDown(e, h) {
    if (e.button !== 0 || e.target.closest('.acts')) return;
    const x0 = e.clientX;
    const y0 = e.clientY;
    moved = false;
    const move = (ev) => {
      if (!app.dragTab) {
        if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
        app.dragTab = `sess:${h.id}`;
        moved = true;
      }
      ghost = { x: ev.clientX, y: ev.clientY, title: h.title };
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
  const chatClick = (h) => (moved ? (moved = false) : openChat(h.id, h.cwd));

  // a chat / role with its own colour or theme shows it in its row
  const mark = (k, id, look) => (app.looks[`${k}:${id}`]?.accent || app.looks[`${k}:${id}`]?.theme ? `--accent: ${look().colour}` : null);

  const counts = $derived.by(() => {
    let all = 0, unlinked = 0, archived = 0;
    for (const h of app.history) {
      if (app.archived.has(h.id)) archived++;
      else if (!isEarlier(h.id)) {
        all++;
        if (!linkOf(h.id)) unlinked++;
      }
    }
    return { all, unlinked, archived };
  });

  function fold(id) {
    folded = { ...folded, [id]: !folded[id] };
    setPref('foldedProjects', folded);
  }

  const dragged = (e) => {
    const id = e.dataTransfer.getData('text/x-session');
    return id ? app.history.find((h) => h.id === id) : null;
  };
  function over(e, key) {
    if (!e.dataTransfer.types.includes('text/x-session')) return;
    e.preventDefault();
    dropTarget = key;
  }
  async function dropOnRole(e, project, node) {
    e.preventDefault();
    e.stopPropagation();
    dropTarget = null;
    const item = dragged(e);
    if (item) await linkSession({ projectId: project.id, nodeId: node.id, sessionId: item.id, cwd: item.cwd ?? project.root });
  }
  async function dropOnProject(e, project) {
    e.preventDefault();
    dropTarget = null;
    const item = dragged(e);
    if (item) await chooseLink(item, project.id);
  }
</script>

{#snippet chatRow(h, depth, old = false)}
  <div class="row chat d{depth}" class:old data-ctx="chat:{h.id}" style={mark('s', h.id, () => sessionLook(h.id))} class:cur={shown(h.id)} role="presentation" onpointerdown={(e) => chatDown(e, h)}>
    <span class="cdot {chatDot(h.id)}" aria-hidden="true"></span>
    <button class="grow name ellipsis" class:fresh={chatDot(h.id) === 'replied'} title="{h.title}\n{tildePath(h.cwd ?? '', app.home)}" onclick={() => chatClick(h)}>{h.title}</button>
    <span class="ago">{ago(h.lastAt).replace(' ago', '')}</span>
    <button class="icon sm acts" title="More" aria-label="More for {h.title}" onclick={menuHere}><Icon name="more" size={15} /></button>
  </div>
  {#if !old}
    {@const before = earlierOf(h.id)}
    {#if before.length}
      <button class="row vers d{depth}" aria-expanded={!!vopen[h.id]} title="You edited a sent message here. The chat went on in a new copy; these are the ones before it." onclick={() => (vopen = { ...vopen, [h.id]: !vopen[h.id] })}>
        <Icon name={vopen[h.id] ? 'down' : 'right'} size={10} stroke={2} />{before.length} earlier version{before.length === 1 ? '' : 's'}
      </button>
      {#if vopen[h.id]}{#each before as b (b.id)}{@render chatRow(b, depth, true)}{/each}{/if}
    {/if}
  {/if}
{/snippet}

{#if app.sidebar === 'rail'}
<nav class="rail" aria-label="Library and projects">
  <button class="ri newchat-i" title="New chat — any folder, no project (Ctrl+Shift+N)" aria-label="New chat" onclick={() => openNewChat()}><Icon name="newchat" size={19} /></button>
  <button class="ri" class:sel={app.page === 'projects'} title="All projects" aria-label="All projects" onclick={goProjects}><Icon name="home" size={18} /></button>
  <button class="ri" class:sel={app.page === 'library'} title="Library — {counts.all} sessions" aria-label="Library" onclick={() => goLibrary('all')}><Icon name="library" size={18} /></button>
  <span class="rsep"></span>
  <div class="rscroll">
    {#each app.projects as project (project.id)}
      {@const mail = unreadTotal(project.id)}
      {@const working = project.nodes.some((n) => roleStatus(n) === 'working')}
      <button
        class="ri proj-i"
        data-ctx="project:{project.id}"
        class:sel={app.page === 'project' && app.selectedProject === project.id}
        style="--accent: {projectLook(project).colour}"
        title="{project.name} — {project.nodes.length} roles"
        aria-label={project.name}
        onclick={() => openProject(project.id)}
      >
        <span class="mono-letter">{project.name.slice(0, 2)}</span>
        {#if working}<span class="live"></span>{/if}
        {#if mail}<span class="rbadge">{mail}</span>{/if}
      </button>
    {/each}
    <button class="ri" title="Add a project folder" aria-label="Add a project folder" onclick={addProject}><Icon name="plus" size={16} /></button>
  </div>
  <button class="ri" class:sel={app.page === 'crews'} title="Crews" aria-label="Crews" onclick={goCrews}><Icon name="team" size={18} /></button>
  <button class="ri" class:sel={app.page === 'kit'} title="Skills & rules" aria-label="Skills and rules" onclick={goKit}><Icon name="book" size={18} />{#if app.found.length}<span class="upd" title="A new agent was found"></span>{/if}</button>
  <button class="ri" class:sel={app.page === 'settings'} title="Settings" aria-label="Settings" onclick={() => openSettings()}><Icon name="gear" size={18} />{#if claudeUpdateAvailable()}<span class="upd" title="A newer Claude Code is available"></span>{/if}</button>
</nav>
{:else}
<nav class="side" aria-label="Chats and projects">
  <div class="top">
    <button class="newchat grow" onclick={() => openNewChat()} title="Start a session in any folder — no project needed (Ctrl+Shift+N)">
      <Icon name="newchat" size={17} /> New chat
    </button>
    <button class="icon" class:on={filtering} title="Filter this list" aria-label="Filter chats and projects" onclick={() => ((filtering = !filtering), (q = ''))}><Icon name="search" size={15} /></button>
  </div>
  {#if filtering}
    <label class="filter">
      <Icon name="search" size={13} />
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={q} autofocus placeholder="Filter this list…" aria-label="Filter chats and projects" onkeydown={(e) => e.key === 'Escape' && ((q = ''), (filtering = false), e.stopPropagation())} />
      <button class="x" aria-label="Close filter" onclick={() => ((q = ''), (filtering = false))}><Icon name="close" size={11} stroke={2} /></button>
    </label>
  {/if}

  <div class="body">
    {#if openNow.length}
      <div class="group">
        <div class="head"><span class="cap">Open now</span></div>
        {#each openShown as o (o.t.termId)}
          <div class="row open" class:cur={shown(o.t.sessionId)} data-ctx="tab:{o.t.termId}" role="presentation" onpointerdown={(e) => chatDown(e, { id: o.t.sessionId, cwd: o.t.cwd, title: o.t.title })}>
            <button class="grow openbtn" title="{o.t.title}{SAYS[o.st] ? ` — ${SAYS[o.st]}` : ''}" onclick={() => chatClick({ id: o.t.sessionId, cwd: o.t.cwd })}>
              <Face label={o.l?.node.label ?? ''} id={o.l?.node.id} status={o.st || 'off'} size={26} colour={sessionLook(o.t.sessionId).colour} />
              <span class="grow ellipsis"><span class="oname">{o.name}</span>{#if o.where}<span class="muted">{' · '}{o.where}</span>{/if}</span>
              <span class="says" class:needs={RANK[o.st] < 2}>{SAYS[o.st]}</span>
            </button>
          </div>
        {/each}
        {#if openShown.length < openNow.length}<button class="row more" onclick={() => (allOpen = true)}>Show {openNow.length - openShown.length} more</button>{/if}
      </div>
    {/if}

    {#if bg.length}
      <div class="group">
        <div class="head"><span class="cap">Background agents</span><span class="count">{bg.length}</span></div>
        {#each bg as l (l.pid)}
          <div class="row chat" data-ctx={l.sessionId ? `chat:${l.sessionId}` : null} role="presentation">
            <span class="cdot {l.status === 'busy' ? 'working' : 'idle'}" aria-hidden="true"></span>
            <button class="grow name ellipsis" title="{l.cwd ?? ''} — Claude Code is running this in the background. Click to open it here." onclick={() => l.sessionId && chatClick({ id: l.sessionId, cwd: l.cwd })}>{l.name || (l.cwd ?? '').split('/').filter(Boolean).pop() || 'Background agent'}</button>
            <span class="small muted">{l.status === 'busy' ? 'working' : 'waiting'}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="group projects">
      <div class="head">
        <button class="cap linkish" class:on={app.page === 'projects'} onclick={goProjects} title="All projects">Projects</button>
        <button class="icon sm" title="Add a project folder" aria-label="Add a project folder" onclick={addProject}><Icon name="plus" size={14} /></button>
      </div>
      {#each app.projects.filter(projectShown) as project (project.id)}
        {@const mail = unreadTotal(project.id)}
        <div
          class="proj"
          class:drop={dropTarget === project.id || app.dropTarget === `proj:${project.id}`}
          style="--accent: {projectLook(project).colour}"
          data-ctx="project:{project.id}"
          role="group"
          aria-label={project.name}
          data-drop="proj:{project.id}"
          ondragover={(e) => over(e, project.id)}
          ondragleave={() => (dropTarget = null)}
          ondrop={(e) => dropOnProject(e, project)}
        >
          <div class="row prow" class:cur={app.page === 'project' && app.selectedProject === project.id && !app.selectedRole}>
            <button class="caret" aria-label={folded[project.id] ? 'Show roles' : 'Hide roles'} onclick={() => fold(project.id)}>
              <Icon name={folded[project.id] && !ql ? 'right' : 'down'} size={12} stroke={2} />
            </button>
            <span class="swatch"></span>
            <button class="grow name ellipsis" title={project.root} onclick={() => openProject(project.id)}>{project.name}</button>
            {#if mail}<span class="badge" title="Handoffs waiting">{mail}</span>{/if}
            <button class="icon sm hover" title="Add a role" aria-label="Add a role to {project.name}" onclick={() => addNode(project)}><Icon name="plus" size={13} /></button>
          </div>
          {#if project.error}
            <p class="err">Folder not readable (drive not mounted?)</p>
          {:else if !folded[project.id] || ql}
            {#each project.nodes.filter((n) => !ql || labelHit(project.name) || labelHit(n.label) || roleChats(n).length) as node (node.id)}
              {@const st = roleStatus(node)}
              {@const n = unreadFor(project.id, node.id)}
              {@const bud = nodeBudget(node)}
              {@const chats = roleChats(node)}
              {@const key = `r:${node.id}`}
              <div
                class="row role"
                class:cur={app.page === 'project' && app.selectedProject === project.id && app.selectedRole === node.id}
                class:drop={dropTarget === `${project.id}/${node.id}` || app.dropTarget === `role:${project.id}/${node.id}`}
                data-drop="role:{project.id}/{node.id}"
                data-ctx="role:{project.id}/{node.id}"
                style={mark('r', node.id, () => roleLook(project, node))}
                role="presentation"
                ondragover={(e) => { e.stopPropagation(); over(e, `${project.id}/${node.id}`); }}
                ondrop={(e) => dropOnRole(e, project, node)}
              >
                <button class="caret" aria-label={rfold[node.id] ? 'Show chats' : 'Hide chats'} onclick={() => (rfold = toggle(rfold, node.id, 'sbRolesFolded'))}>
                  <Icon name={rfold[node.id] && !ql ? 'right' : 'down'} size={11} stroke={2} />
                </button>
                <button class="grow rolebtn" title="{node.label} — {STATUS_LABEL[st]}" onclick={() => selectRole(project, node)}>
                  <Face label={node.label} id={node.id} status={st} size={22} colour={roleLook(project, node).colour} />
                  <span class="grow ellipsis">{node.label}</span>
                  {#if n}<span class="badge" title="{n} handoff(s) waiting">{n}</span>{/if}
                  {#if bud.limit}<span class="pct {bud.level}" title="Today's budget used">{Math.round(bud.pct * 100)}%</span>{/if}
                  <span class="count">{visibleSessions(node).length}</span>
                </button>
              </div>
              {#if !rfold[node.id] || ql}
                {#each shownChats(chats, more[key] || !!ql, 5) as h (h.id)}{@render chatRow(h, 2)}{/each}
                {#if chats.length > 5 && !more[key] && !ql}
                  <button class="row more" onclick={() => (more = { ...more, [key]: true })}>Show {chats.length - 5} more</button>
                {/if}
              {/if}
            {/each}
            {#if !project.nodes.length}
              <button class="row role addrole" onclick={() => addNode(project)}><Icon name="plus" size={13} /> Add a role</button>
            {/if}
          {/if}
        </div>
      {/each}
      {#if !app.projects.length}
        <p class="empty pad">No projects yet.</p>
      {/if}
    </div>

    <div class="group">
      <div class="head">
        <span class="cap">Other chats</span>
        <button class="by" title="Group these chats by folder or by date" onclick={() => setMode(gmode === 'folder' ? 'date' : 'folder')}>by {gmode === 'folder' ? 'folder' : 'date'}</button>
      </div>
      {#each groups as g (g.key)}
        {@const collapsed = gfold[g.key] && !ql}
        <button class="row ghead" title={g.hint} onclick={() => (gfold = toggle(gfold, g.key, 'sbFolded'))}>
          <Icon name={collapsed ? 'right' : 'down'} size={11} stroke={2} />
          <span class="grow ellipsis">{g.label}</span>
          <span class="count">{g.items.length}</span>
        </button>
        {#if !collapsed}
          {#each shownChats(g.items, more[`g:${g.key}`] || !!ql, 8) as h (h.id)}{@render chatRow(h, 1)}{/each}
          {#if g.items.length > 8 && !more[`g:${g.key}`] && !ql}
            <button class="row more" onclick={() => (more = { ...more, [`g:${g.key}`]: true })}>Show {g.items.length - 8} more</button>
          {/if}
        {/if}
      {:else}
        <p class="empty pad">{ql ? 'No chat matches.' : 'No chats outside projects yet.'}</p>
      {/each}
    </div>
  </div>

  <div class="foot">
    <button class="row" class:cur={app.page === 'library'} onclick={() => goLibrary('all')} title="Search, archive, delete and link all sessions, also the archived ones"><Icon name="library" size={17} /><span class="grow">All sessions</span><span class="count">{counts.all}</span></button>
    <button class="row" class:cur={app.page === 'crews'} title="Your crews, and ones to start from" onclick={goCrews}><Icon name="team" size={17} /><span class="grow">Crews</span></button>
    <button class="row" class:cur={app.page === 'kit'} title="What every Claude chat should know" onclick={goKit}><Icon name="book" size={17} /><span class="grow">Skills & rules</span>{#if app.found.length}<span class="updt">New</span>{/if}</button>
    <button class="row" class:cur={app.page === 'settings'} title="Settings" onclick={() => openSettings()}><Icon name="gear" size={17} /><span class="grow">Settings</span>{#if claudeUpdateAvailable()}<span class="updt">Update</span>{/if}</button>
  </div>
</nav>
{#if ghost}
  <div class="ghost" style="left: {ghost.x + 12}px; top: {ghost.y + 10}px">{ghost.title}<span class="muted">{app.dropTarget?.startsWith('zone:') ? ` → split ${app.dropTarget.slice(5)}` : app.dropTarget?.startsWith('pane:') ? ' → this pane' : app.dropTarget?.startsWith('role:') || app.dropTarget?.startsWith('proj:') ? ' → link' : ''}</span></div>
{/if}
{/if}

<style>
  .newchat {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    height: 38px;
    border-radius: var(--r-m);
    font-weight: 600;
    background: var(--surface-3);
  }
  .newchat:hover {
    background: color-mix(in srgb, var(--surface-3) 86%, var(--fg));
  }
  .newchat:active {
    transform: scale(0.98);
  }
  .grow.newchat {
    text-align: center;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .by {
    font-size: var(--t-xs);
    flex: none;
  }
  .open {
    height: 40px;
  }
  .openbtn {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 100%;
    min-width: 0;
  }
  .oname {
    color: var(--fg);
  }
  .says {
    flex: none;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .says.needs {
    color: var(--attn);
    font-weight: 600;
  }
  .by {
    padding: 2px 7px;
    border-radius: var(--r-s);
    color: var(--muted);
  }
  .by:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .rail {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
    min-height: 0;
  }
  .rscroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 100%;
  }
  .rsep {
    width: 24px;
    height: 1px;
    background: var(--line-2);
    margin: 2px 0;
  }
  .ri {
    position: relative;
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: var(--r-m);
    color: var(--fg-2);
  }
  .ri:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .ri.sel {
    background: var(--surface-3);
    color: var(--fg);
  }
  .mono-letter {
    font: 700 var(--t-s) var(--sans);
    color: var(--accent-fg);
  }
  .live {
    position: absolute;
    left: 3px;
    top: 3px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
  }
  .rbadge {
    position: absolute;
    right: -3px;
    top: -3px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: var(--r-pill);
    font: 650 11px/16px var(--sans);
    background: var(--attn);
    color: var(--on-attn);
  }
  .side {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 4px 4px 12px 10px;
    min-width: 0;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .projects {
    flex: none;
  }
  .pad {
    padding: 0 8px 6px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 0 4px 8px;
  }
  .linkish:hover,
  .linkish.on {
    color: var(--fg);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-width: 0;
    height: 34px;
    padding: 0 8px;
    border-radius: 10px;
    color: var(--fg-2);
    text-align: left;
  }
  .row:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .row.cur {
    background: var(--surface-3);
    color: var(--fg);
    --behind: var(--surface-3);
  }
  .grow {
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .count {
    font: var(--t-s) var(--sans);
    font-variant-numeric: tabular-nums;
    color: var(--muted);
    flex: none;
  }
  .proj {
    border-radius: var(--r-m);
    border: 1px solid transparent;
  }
  .proj.drop,
  .row.drop {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .prow {
    gap: 6px;
    padding-left: 2px;
  }
  .prow .name {
    font-weight: 600;
    color: var(--fg);
  }
  .caret {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    color: var(--muted);
    flex: none;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
  }
  .hover {
    opacity: 0;
  }
  .prow:hover .hover,
  .hover:focus-visible {
    opacity: 1;
  }
  .role {
    padding-left: 18px;
    height: 34px;
    gap: 4px;
  }
  .addrole {
    color: var(--muted);
    gap: 6px;
  }
  .pct {
    font: var(--t-xs) var(--sans);
    color: var(--muted);
  }
  .pct.warn {
    color: var(--warn);
  }
  .pct.over {
    color: var(--err);
  }
  .err {
    margin: 0 0 4px 30px;
    font-size: var(--t-s);
    color: var(--err);
  }
  .filter {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 8px;
    border-radius: var(--r-m);
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    color: var(--muted);
  }
  .filter:focus-within {
    border-color: var(--muted);
  }
  .filter input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    font-size: var(--t-m);
  }
  .filter .x {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding-right: 4px;
  }
  .rolebtn {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    height: 100%;
    text-align: left;
    color: inherit;
  }
  .ghead {
    height: 26px;
    gap: 6px;
    padding-left: 4px;
    font-size: var(--t-s);
    color: var(--muted);
    font-weight: 600;
  }
  .ghead:hover {
    color: var(--fg);
  }
  .more {
    height: 24px;
    font-size: var(--t-s);
    color: var(--muted);
    padding-left: 34px;
  }
  .chat {
    height: 30px;
    gap: 9px;
    cursor: default;
    user-select: none;
  }
  .chat.d1 {
    padding-left: 18px;
  }
  .chat.d2 {
    padding-left: 44px;
  }
  .chat.old {
    padding-left: 34px;
  }
  .chat.old.d2 {
    padding-left: 60px;
  }
  .chat.old:not(.cur) .name {
    color: var(--muted);
  }
  .vers {
    height: 22px;
    gap: 5px;
    padding-left: 34px;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .vers.d2 {
    padding-left: 60px;
  }
  .chat .name {
    font-size: var(--t-m);
  }
  .chat .name.fresh {
    color: var(--fg);
    font-weight: 600;
  }
  .upd {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--attn);
  }
  .updt {
    font-size: var(--t-xs);
    font-weight: 600;
    color: var(--attn);
  }
  button:has(> .upd) {
    position: relative;
  }
  .cdot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: transparent;
    border: 1px solid var(--line-2);
  }
  .cdot.idle {
    background: var(--muted);
    border-color: transparent;
  }
  .cdot.working {
    background: var(--ok);
    border-color: transparent;
  }
  .cdot.waiting {
    background: var(--warn);
    border-color: transparent;
  }
  .cdot.replied {
    background: var(--attn);
    border-color: transparent;
  }
  .ago {
    font: var(--t-xs) var(--sans);
    color: var(--muted);
    flex: none;
  }
  .acts {
    display: none;
  }
  .chat:hover .acts,
  :global([data-menu-open]) .acts,
  .chat:focus-within .acts {
    display: inline-grid;
  }
  .chat:hover .ago,
  :global([data-menu-open]) .ago,
  .chat:focus-within .ago {
    display: none;
  }
  .ghost {
    position: fixed;
    z-index: 90;
    pointer-events: none;
    max-width: 280px;
    padding: 5px 10px;
    border-radius: var(--r-m);
    font-size: var(--t-s);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    background: var(--surface-2);
    border: 1px solid var(--accent);
    box-shadow: var(--shadow);
  }
  .muted {
    color: var(--muted);
  }
  .foot {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
</style>
