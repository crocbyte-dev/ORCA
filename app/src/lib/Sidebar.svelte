<script>
  // Library (all / unlinked / archived sessions) · Projects → Roles. Drag a session from the Library onto a role to link it.
  import {
    app, goLibrary, goProjects, openProject, selectRole, addProject, addNode, roleStatus, unreadFor, unreadTotal,
    visibleSessions, linkOf, linkSession, chooseLink, nodeBudget, pref, setPref, openSettings, openNewChat, historyOf,
    openChat, splitChat, chatDot, archiveChat, dropDragged, currentTab, ago, claudeUpdateAvailable, projectLook, sessionLook, roleLook,
  } from './state.svelte.js';
  import { STATUS_LABEL, groupChats, shownChats, tildePath, backgroundAgents } from './logic.js';
  import Icon from './Icon.svelte';

  let folded = $state(pref('foldedProjects', {}));
  let dropTarget = $state(null);
  // ---- 1.7: every chat visible, in categories
  let q = $state('');
  let gmode = $state(pref('sbGroup', 'folder')); // how unlinked chats are grouped: 'folder' | 'date'
  let gfold = $state(pref('sbFolded', {})); // group key → collapsed
  let rfold = $state(pref('sbRolesFolded', {})); // role id → its chats hidden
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
      .sort((a, b) => (b.mtime ?? 0) - (a.mtime ?? 0));
  const labelHit = (t) => !ql || t.toLowerCase().includes(ql);
  const projectShown = (p) => !ql || labelHit(p.name) || p.nodes.some((n) => labelHit(n.label) || roleChats(n).length);

  const openTabs = $derived(app.tabs.filter((t) => t.started && !t.exited && (!ql || t.title.toLowerCase().includes(ql))));
  const bg = $derived(backgroundAgents(app.live).filter((l) => !ql || (l.name ?? "").toLowerCase().includes(ql) || (l.cwd ?? "").toLowerCase().includes(ql)));
  const unlinkedChats = $derived(app.history.filter((h) => !app.archived.has(h.id) && !linkOf(h.id) && (h.prompts > 0 || app.tabs.some((t) => t.sessionId === h.id))));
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

  // a chat / role with its own colour or theme shows it as a stripe on its row
  const mark = (k, id, look) => (app.looks[`${k}:${id}`] ? `--accent: ${look().colour}; box-shadow: inset 3px 0 0 var(--accent)` : null);

  const counts = $derived.by(() => {
    let all = 0, unlinked = 0, archived = 0;
    for (const h of app.history) {
      if (app.archived.has(h.id)) archived++;
      else {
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

{#snippet chatRow(h, depth)}
  <div class="row chat d{depth}" data-ctx="chat:{h.id}" style={mark('s', h.id, () => sessionLook(h.id))} class:sel={shown(h.id)} role="presentation" onpointerdown={(e) => chatDown(e, h)}>
    <span class="cdot {chatDot(h.id)}" aria-hidden="true"></span>
    <button class="grow name ellipsis" class:fresh={chatDot(h.id) === 'replied'} title="{h.title}\n{tildePath(h.cwd ?? '', app.home)}" onclick={() => chatClick(h)}>{h.title}</button>
    <span class="ago">{ago(h.mtime).replace(' ago', '')}</span>
    <span class="acts">
      <button class="icon sm" title="Open beside what you are looking at" aria-label="Split {h.title}" onclick={() => splitChat(h.id, h.cwd)}><Icon name="tiles" size={12} /></button>
      {#if !linkOf(h.id)}<button class="icon sm" title="Link to a role…" aria-label="Link {h.title} to a role" onclick={() => chooseLink(h)}><Icon name="link" size={12} /></button>{/if}
      <button class="icon sm" title="Archive (hide; not deleted)" aria-label="Archive {h.title}" onclick={() => archiveChat(h.id, true)}><Icon name="archive" size={12} /></button>
    </span>
  </div>
{/snippet}

{#if app.sidebar === 'rail'}
<nav class="rail" aria-label="Library and projects">
  <button class="ri newchat-i" title="New chat — any folder, no project (Ctrl+Shift+N)" aria-label="New chat" onclick={() => openNewChat()}><Icon name="chat" size={18} /></button>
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
  <button class="ri" class:sel={app.page === 'settings'} title="Settings" aria-label="Settings" onclick={() => openSettings()}><Icon name="gear" size={18} />{#if claudeUpdateAvailable()}<span class="upd" title="A newer Claude Code is available"></span>{/if}</button>
</nav>
{:else}
<nav class="side" aria-label="Chats and projects">
  <button class="newchat" onclick={() => openNewChat()} title="Start a session in any folder — no project needed (Ctrl+Shift+N)">
    <Icon name="chat" size={15} /><span class="grow">New chat</span><kbd>Ctrl ⇧ N</kbd>
  </button>
  <label class="filter">
    <Icon name="search" size={13} />
    <input bind:value={q} placeholder="Filter chats and projects…" aria-label="Filter chats and projects" onkeydown={(e) => e.key === 'Escape' && q && ((q = ''), e.stopPropagation())} />
    {#if q}<button class="x" aria-label="Clear filter" onclick={() => (q = '')}><Icon name="close" size={11} stroke={2} /></button>{/if}
  </label>

  <div class="body">
    {#if openTabs.length}
      <div class="group">
        <div class="head"><span class="cap">Open now</span><span class="count">{openTabs.length}</span></div>
        {#each openTabs as t (t.termId)}
          {@const h = historyOf(t.sessionId)}
          <div class="row chat" class:sel={shown(t.sessionId)} data-ctx="tab:{t.termId}" style={mark('s', t.sessionId, () => sessionLook(t.sessionId))} role="presentation" onpointerdown={(e) => chatDown(e, { id: t.sessionId, title: t.title })}>
            <span class="cdot {chatDot(t.sessionId)}" aria-hidden="true"></span>
            <button class="grow name ellipsis" class:fresh={chatDot(t.sessionId) === 'replied'} title={t.title} onclick={() => chatClick({ id: t.sessionId, cwd: t.cwd })}>{t.title}</button>
            <span class="acts">
              <button class="icon sm" title="Open beside what you are looking at" aria-label="Split" onclick={() => splitChat(t.sessionId, t.cwd)}><Icon name="tiles" size={12} /></button>
            </span>
          </div>
        {/each}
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
          <div class="row prow" class:sel={app.page === 'project' && app.selectedProject === project.id && !app.selectedRole}>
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
                class:sel={app.page === 'project' && app.selectedProject === project.id && app.selectedRole === node.id}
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
                  <span class="dot {st}"></span>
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
        <span class="cap">Chats</span>
        <div class="seg tiny" role="group" aria-label="Group chats by">
          <button class:on={gmode === 'folder'} onclick={() => setMode('folder')} title="Group by the folder they ran in">Folder</button>
          <button class:on={gmode === 'date'} onclick={() => setMode('date')} title="Group by when they were last used">Date</button>
        </div>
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

  <div class="libs">
    <button class="row" class:sel={app.page === 'library' && app.libFilter !== 'archived'} onclick={() => goLibrary('all')} title="Search, archive, delete and link all sessions">
      <Icon name="library" size={14} /><span class="grow">All sessions</span><span class="count">{counts.all}</span>
    </button>
    <button class="row" class:sel={app.page === 'library' && app.libFilter === 'archived'} onclick={() => goLibrary('archived')}>
      <Icon name="archive" size={14} /><span class="grow">Archived</span><span class="count">{counts.archived}</span>
    </button>
  </div>

  <div class="foot">
    <button class="row grow" onclick={addProject}><Icon name="plus" /> New Project</button>
    <button class="icon" class:on={app.page === 'settings'} title="Settings" aria-label="Settings" onclick={() => openSettings()}><Icon name="gear" size={17} />{#if claudeUpdateAvailable()}<span class="upd" title="A newer Claude Code is available"></span>{/if}</button>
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
    gap: 9px;
    margin: 0;
    padding: 7px 10px;
    border-radius: 9px;
    font-weight: 600;
    font-size: 13px;
    color: var(--fg);
    background: color-mix(in srgb, var(--accent) 16%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--line-2));
  }
  .newchat:hover {
    background: color-mix(in srgb, var(--accent) 26%, var(--surface));
  }
  .newchat kbd {
    font: 10px var(--mono);
    color: var(--muted);
    padding: 1px 4px;
    border-radius: 4px;
    border: 1px solid var(--line-2);
  }
  .newchat-i {
    color: var(--accent-fg);
  }
  .rail {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
    background: var(--surface);
    border-right: 1px solid var(--line);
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
    border-radius: 10px;
    color: var(--fg-2);
  }
  .ri:hover {
    background: var(--surface-3);
    color: var(--fg);
  }
  .ri.sel {
    background: color-mix(in srgb, var(--accent) 18%, var(--surface-3));
    color: var(--fg);
  }
  .proj-i {
    border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .proj-i.sel {
    box-shadow: 0 0 12px color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .mono-letter {
    font: 700 12px var(--mono);
    text-transform: uppercase;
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
    box-shadow: 0 0 6px var(--ok);
  }
  .rbadge {
    position: absolute;
    right: -3px;
    top: -3px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    font: 600 10px/16px var(--mono);
    background: var(--warn);
    color: #000;
  }
  .side {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 10px 10px;
    background: var(--surface);
    border-right: 1px solid var(--line);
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
  .scroll {
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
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
    height: 30px;
    padding: 0 8px;
    border-radius: 7px;
    color: var(--fg-2);
    text-align: left;
  }
  .row:hover {
    background: var(--surface-3);
    color: var(--fg);
  }
  .row.sel {
    background: color-mix(in srgb, var(--accent) 16%, var(--surface-3));
    color: var(--fg);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .grow {
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .count {
    font: 11.5px var(--mono);
    color: var(--muted);
    flex: none;
  }
  .proj {
    border-radius: 8px;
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
    border-radius: 3px;
    background: var(--accent);
    box-shadow: 0 0 6px color-mix(in srgb, var(--accent) 60%, transparent);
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
    padding-left: 20px;
    height: 28px;
    gap: 4px;
  }
  .addrole {
    color: var(--muted);
    gap: 6px;
  }
  .pct {
    font: 10.5px var(--mono);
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
    font-size: 11.5px;
    color: var(--err);
  }
  .filter {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--line-2);
    background: var(--surface-2, var(--surface));
    color: var(--muted);
  }
  .filter:focus-within {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--line-2));
  }
  .filter input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    font-size: 12.5px;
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
    gap: 14px;
    scrollbar-width: thin;
  }
  .libs {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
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
    font-size: 11.5px;
    color: var(--muted);
    font-weight: 600;
  }
  .ghead:hover {
    color: var(--fg);
  }
  .more {
    height: 24px;
    font-size: 11.5px;
    color: var(--muted);
    padding-left: 34px;
  }
  .chat {
    height: 27px;
    gap: 7px;
    cursor: default;
    user-select: none;
  }
  .chat.d1 {
    padding-left: 18px;
  }
  .chat.d2 {
    padding-left: 40px;
  }
  .chat .name {
    font-size: 12.5px;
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
    background: var(--warn, #e0a030);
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
    box-shadow: 0 0 6px var(--ok);
  }
  .cdot.waiting {
    background: var(--warn);
    border-color: transparent;
    box-shadow: 0 0 6px var(--warn);
  }
  .cdot.replied {
    background: var(--accent);
    border-color: transparent;
    box-shadow: 0 0 6px var(--accent);
  }
  .ago {
    font: 10.5px var(--mono);
    color: var(--muted);
    flex: none;
  }
  .acts {
    display: none;
    gap: 0;
    flex: none;
  }
  .chat:hover .acts,
  .chat:focus-within .acts {
    display: inline-flex;
  }
  .chat:hover .ago,
  .chat:focus-within .ago {
    display: none;
  }
  .seg.tiny button {
    padding: 1px 7px;
    font-size: 10.5px;
  }
  .ghost {
    position: fixed;
    z-index: 90;
    pointer-events: none;
    max-width: 280px;
    padding: 5px 10px;
    border-radius: 8px;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    background: var(--surface);
    border: 1px solid var(--accent);
    box-shadow: var(--shadow);
  }
  .muted {
    color: var(--muted);
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  .foot .row {
    color: var(--muted);
  }
</style>
