<script>
  // Focus: one big session. Tabs = the selected role's sessions; handoff banner; usage footer.
  import {
    app, currentProject, currentRole, focusedTab, roleTab, visibleSessions, sessionTitle, openSession, newChatInNode,
    openNode, closeTab, restartTab, termSlot, roleStatus, linksOf, deliverToNode, nodeBudget, nodeAgentUsage,
    overrideToday, openNewChat, linkOf, chooseLink, historyOf, liveOf, setMode, ago, sessionBudget, teamMemberIds, pickAndAttach, confirmCloseTab,
    projectLook, roleLook, sessionLook,
  } from './state.svelte.js';
  import { fmtTokens, shortModel, STATUS_LABEL, isTeam, memberOf } from './logic.js';
  import Icon from './Icon.svelte';
  import ViewSwitch from './ViewSwitch.svelte';

  const project = $derived(app.page === 'project' ? currentProject() : null);
  const node = $derived(project ? currentRole() : null);
  const status = $derived(node ? roleStatus(node) : 'off');

  // which session Focus shows: the one you picked (if it belongs here), else the role's active one
  const shown = $derived.by(() => {
    const t = focusedTab();
    if (app.page === 'session') return t;
    if (!node) return null;
    if (t && node.sessions.some((s) => s.id === t.sessionId)) return t;
    return roleTab(node);
  });
  // a team lists its members first (lead first), then any other sessions newest first
  const sessions = $derived.by(() => {
    if (!node) return [];
    const vis = visibleSessions(node);
    if (!isTeam(node)) return [...vis].reverse();
    const m = teamMemberIds(node);
    return [...m.map((id) => vis.find((s) => s.id === id)), ...[...vis].reverse().filter((s) => !m.includes(s.id))];
  });
  const tabLabel = (sid) => {
    const m = node && memberOf(node, sid);
    return m ? `${m.name}${m.lead ? ' ★' : ''}` : sessionTitle(sid);
  };
  const incoming = $derived(project && node ? linksOf(project.id).filter((l) => l.to === node.id && l.unread > 0) : []);
  const unread = $derived(incoming.reduce((a, l) => a + l.unread, 0));
  const label = (id) => project?.nodes.find((n) => n.id === id)?.label ?? id;
  const bud = $derived(node ? nodeBudget(node) : null);
  const agents = $derived(node ? nodeAgentUsage(node) : []);
  const unlinked = $derived(app.page === 'session' && shown ? historyOf(shown.sessionId) : null);

  const look = $derived(shown ? sessionLook(shown.sessionId) : node ? roleLook(project, node) : projectLook(project));
  const tabOf = (sid) => app.tabs.find((t) => t.sessionId === sid);
</script>

<section class="focus" data-theme={look.theme} style="--accent: {look.accent}">
  {#if !node && app.page !== 'session'}
    <div class="empty-state">
      <Icon name="focus" size={34} stroke={1.2} />
      <h2>{project ? 'Pick a role' : 'No session open'}</h2>
      <p>{project ? 'Choose a role in the sidebar, or add one with ＋ next to the project.' : 'Open a session from the Library, or pick a role in a project.'}</p>
    </div>
  {:else}
    <header class="bar" data-ctx={shown ? `tab:${shown.termId}` : node ? `role:${project.id}/${node.id}` : null}>
      {#if node}
        <span class="stripe"></span>
        <span class="title" title={node.label}>{node.label}</span>
        <span class="pill {status}">{STATUS_LABEL[status]}</span>
        <div class="tabs" role="tablist" aria-label="{node.label} sessions">
          {#each sessions as s (s.id)}
            {@const t = tabOf(s.id)}
            <div class="tab" class:on={shown?.sessionId === s.id} role="presentation" data-ctx={t ? `tab:${t.termId}` : `chat:${s.id}`}>
              <button role="tab" aria-selected={shown?.sessionId === s.id} class="tab-btn ellipsis" title={sessionTitle(s.id)} onclick={() => openSession(s.id, s.cwd)}>
                {#if t?.started && !t.exited}<span class="live"></span>{/if}
                {#if app.sending[s.id]}<span title="Waiting to type the {app.sending[s.id]}">⏳</span>{/if}
                {tabLabel(s.id)}
              </button>
              {#if t?.started}
                <button class="x" title="Stop this session" aria-label="Stop {sessionTitle(s.id)}" onclick={() => confirmCloseTab(t)}><Icon name="close" size={11} stroke={2} /></button>
              {/if}
            </div>
          {/each}
        </div>
        <button class="icon sm" title="New session in {node.label}" aria-label="New session" onclick={() => newChatInNode(project, node)}><Icon name="plus" size={14} /></button>
        <span class="spacer"></span>
        {#if shown?.started && !shown.exited && shown.view !== 'chat'}<button class="btn small ghost" title="Attach files to this session (or paste / drop them on it)" onclick={() => pickAndAttach(shown)}><Icon name="clip" size={14} /> Attach</button>{/if}
        {#if shown}<ViewSwitch tab={shown} />{/if}
        <button class="btn small ghost" onclick={() => openNewChat(shown?.cwd ?? null, { projectId: project.id })} title="New chat — in a new tab or beside this one (Ctrl+Shift+N)"><Icon name="plus" size={14} /> New chat</button>
        <button class="btn small ghost" onclick={() => setMode('board')}><Icon name="board" size={14} /> Board</button>
      {:else if shown}
        <span class="stripe"></span>
        <span class="title plain ellipsis">{sessionTitle(shown.sessionId)}</span>
        <span class="pill off">unlinked</span>
        <span class="spacer"></span>
        {#if shown.started && !shown.exited && shown.view !== 'chat'}<button class="btn small ghost" title="Attach files (or paste / drop them on the session)" onclick={() => pickAndAttach(shown)}><Icon name="clip" size={14} /> Attach</button>{/if}
        <ViewSwitch tab={shown} />
        <button class="btn small ghost" onclick={() => openNewChat(shown.cwd)} title="New chat — in a new tab or beside this one (Ctrl+Shift+N)"><Icon name="plus" size={14} /> New chat</button>
        {#if unlinked}<button class="btn small" onclick={() => chooseLink(unlinked)}><Icon name="link" size={14} /> Link to a role…</button>{/if}
        {#if shown.started && !shown.exited}<button class="btn small ghost" onclick={() => confirmCloseTab(shown)} title="Stop this session"><Icon name="stop" size={12} /> Stop</button>{/if}
      {/if}
    </header>

    {#if unread}
      <div class="banner" role="status">
        <Icon name="mail" size={16} />
        <span class="grow"><b>{unread} handoff{unread === 1 ? '' : 's'}</b> from {[...new Set(incoming.map((l) => label(l.from)))].join(', ')}</span>
        <button class="btn small ghost" onclick={() => (app.linkView = { projectId: project.id, linkId: incoming[0].id })}>Read</button>
        <button class="btn small primary" onclick={() => deliverToNode(project, node)}>Deliver</button>
      </div>
    {/if}

    <div class="screen">
      {#if shown?.started}
        <div class="slot" use:termSlot={shown.termId}></div>
        {#if shown.exited && shown.view !== 'chat'}
          <div class="overlay">
            Session ended{shown.code != null && shown.code !== 0 ? ` (code ${shown.code})` : ''}.
            <button class="btn small primary" onclick={() => restartTab(shown)}>Reopen</button>
            <button class="btn small" onclick={() => closeTab(shown)}>Close</button>
          </div>
        {/if}
        {#if shown.blocked && node && shown.view !== 'chat'}
          {@const sb = sessionBudget(node, shown.sessionId)}
          <div class="overlay bad">
            <b>{memberOf(node, shown.sessionId)?.name ?? node.label}</b> reached today's budget ({fmtTokens(sb.used)} / {fmtTokens(sb.limit)}). Typing is paused.
            <button class="btn small primary" onclick={() => overrideToday(project, node)}>Override for today</button>
          </div>
        {/if}
      {:else if node}
        <div class="empty-state">
          {#if isTeam(node)}
            <h2>{node.label} is a team of {node.team}</h2>
            <p>Starting it opens every member: {node.label} 1 leads, the others take tasks from the team channel.</p>
            <button class="btn primary" onclick={() => openNode(project, node)}><Icon name="play" size={14} /> Start team</button>
          {:else if sessions.length}
            <h2>{sessionTitle(sessions[0].id)}</h2>
            <p>Not running · last active {historyOf(sessions[0].id) ? ago(historyOf(sessions[0].id).mtime) : 'never'}{liveOf(sessions[0].id) ? ' · open in another terminal' : ''}</p>
            <button class="btn primary" onclick={() => openNode(project, node)}><Icon name="play" size={14} /> Resume session</button>
          {:else}
            <h2>{node.label} has no sessions yet</h2>
            <p>Start one: it gets this role's instructions, model, subagents and handoff files.</p>
            <button class="btn primary" onclick={() => newChatInNode(project, node)}><Icon name="plus" size={14} /> Start a session</button>
          {/if}
        </div>
      {/if}
    </div>

    {#if node && bud}
      <footer class="usage">
        <button class="u" onclick={() => { app.inspector = true; app.inspectorTab = 'tokens'; }} title="Tokens and budget">
          <span class="cap">today</span>
          <span class="meter"><span class="fill {bud.level}" style="width: {Math.min(100, bud.pct * 100)}%"></span></span>
          <span class="mono">{fmtTokens(bud.used)}{#if bud.limit} / {fmtTokens(bud.limit)}{/if}</span>
        </button>
        <span class="mono muted">{node.model ? shortModel(node.model) : 'default model'}</span>
        {#each agents.slice(0, 3) as a (a.agent)}<span class="mono muted">{a.agent} · {shortModel(a.model)}</span>{/each}
        <span class="spacer"></span>
        {#if shown}<span class="mono muted ellipsis" title={shown.cwd}>{shown.cwd.replace(/^\/home\/[^/]+/, '~')}</span>{/if}
      </footer>
    {/if}
  {/if}
</section>

<style>
  .focus {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--term-bg);
  }
  .bar {
    height: 46px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 0;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .stripe {
    width: 3px;
    align-self: stretch;
    background: var(--accent);
    box-shadow: 0 0 10px var(--accent);
    flex: none;
  }
  .title {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    font: 600 13px var(--mono);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    flex: none;
    max-width: 220px;
  }
  .title.plain {
    font: 600 13px var(--sans);
    letter-spacing: 0;
    text-transform: none;
    flex: 1;
    max-width: none;
  }
  .pill {
    white-space: nowrap;
    font-size: 11.5px;
    padding: 2px 8px;
    border-radius: 10px;
    flex: none;
    color: var(--muted);
    background: var(--surface-3);
  }
  .pill.working {
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 14%, transparent);
  }
  .pill.waiting {
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 14%, transparent);
  }
  .pill.attention {
    color: var(--err);
    background: color-mix(in srgb, var(--err) 14%, transparent);
  }
  .tabs {
    display: flex;
    gap: 3px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    margin-left: 6px;
  }
  .tabs::-webkit-scrollbar {
    display: none;
  }
  .tab {
    display: flex;
    align-items: center;
    border-radius: 7px;
    flex: 0 1 200px;
    min-width: 90px;
    color: var(--muted);
  }
  .tab:hover {
    background: var(--surface-3);
  }
  .tab.on {
    background: var(--surface-3);
    color: var(--fg);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .tab-btn {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 4px 5px 10px;
    text-align: left;
  }
  .live {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
  }
  .x {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin: 0 4px 0 2px;
    opacity: 0;
    border-radius: 5px;
    color: var(--muted);
    flex: none;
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
  .spacer {
    flex: 1;
  }
  .banner {
    margin: 10px 12px 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px 8px 12px;
    border-radius: 10px;
    color: var(--fg-2);
    background: color-mix(in srgb, var(--warn) 10%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent);
  }
  .banner :global(svg) {
    color: var(--warn);
    flex: none;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .screen {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .slot {
    position: absolute;
    inset: 0;
  }
  .overlay {
    position: absolute;
    left: 50%;
    bottom: 18px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: calc(100% - 32px);
    padding: 8px 10px 8px 14px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    z-index: 3;
  }
  .overlay.bad {
    top: 16px;
    bottom: auto;
    border-color: var(--err);
  }
  .empty-state {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 24px;
    text-align: center;
    color: var(--muted);
  }
  .empty-state h2 {
    margin: 8px 0 0;
    color: var(--fg);
    font-size: 17px;
    font-weight: 600;
  }
  .empty-state p {
    margin: 0 0 10px;
    max-width: 420px;
  }
  .usage {
    height: 32px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 12px;
    font-size: 11.5px;
    background: var(--surface);
    border-top: 1px solid var(--line);
    min-width: 0;
  }
  .u {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--fg-2);
  }
  .meter {
    width: 90px;
    height: 5px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .fill.ok {
    background: var(--ok);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
</style>
