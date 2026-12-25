<script>
  // Yeacrew — your crew of AI agents. Shell: toolbar · sidebar · centre view · inspector, plus overlays.
  import { onMount } from 'svelte';
  import { projectLook,
    app, refreshProjects, refreshHistory, loadArchived, loadPrefs, refreshProviders, refreshClaudeInfo, loadHome, loadShare, syncShare, restorePlace, restoreTabs, persistTabs,
    openSwitcher, pref, setPref, currentProject, roleStatus, setMode, setTiles, toggleInspector, goProjects,
    focusedTab, sessionTitle, toggleSidebar, openNewChat,
  } from './lib/state.svelte.js';
  import { shortcutFor, plural } from './lib/logic.js';
  import Sidebar from './lib/Sidebar.svelte';
  import ProjectsHome from './lib/ProjectsHome.svelte';
  import LibraryView from './lib/LibraryView.svelte';
  import FocusView from './lib/FocusView.svelte';
  import BoardView from './lib/BoardView.svelte';
  import TilesView from './lib/TilesView.svelte';
  import Inspector from './lib/Inspector.svelte';
  import HandoffPanel from './lib/HandoffPanel.svelte';
  import TermHost from './lib/TermHost.svelte';
  import Modal from './lib/Modal.svelte';
  import Switcher from './lib/Switcher.svelte';
  import TemplatePicker from './lib/TemplatePicker.svelte';
  import CrewBar from './lib/CrewBar.svelte';
  import CrewsPage from './lib/CrewsPage.svelte';
  import KitPage from './lib/KitPage.svelte';
  import CrewSheet from './lib/CrewSheet.svelte';
  import LookSheet from './lib/LookSheet.svelte';
  import ScopeSheet from './lib/ScopeSheet.svelte';
  import AgentSheet from './lib/AgentSheet.svelte';
  import { loadKit, loadCrews, agentsSeen } from './lib/crew.svelte.js';
  import SettingsPage from './lib/SettingsPage.svelte';
  import TalkView from './lib/TalkView.svelte';
  import AgentsEditor from './lib/AgentsEditor.svelte';
  import NewChatSheet from './lib/NewChatSheet.svelte';
  import { faceCfg } from './lib/facecfg.svelte.js';
  import Icon from './lib/Icon.svelte';
  import Wordmark from './lib/Wordmark.svelte';
  import TabStrip from './lib/TabStrip.svelte';
  import ContextMenu from './lib/ContextMenu.svelte';
  import SplitView from './lib/SplitView.svelte';
  import { loadRemote } from './lib/remote.svelte.js';
  import { invoke } from '@tauri-apps/api/core';
  import UsageBars from './lib/UsageBars.svelte';
  import { slide } from './lib/motion.js';
  import FileViewer from './lib/FileViewer.svelte';
  import PhoneLockSetup from './lib/PhoneLockSetup.svelte';

  let sidebarW = $state(pref('sidebarW', 252));
  let ready = false;

  loadPrefs();

  // re-read sessions / live status / handoffs every few seconds (only new bytes are read)
  $effect(() => {
    const iv = setInterval(refreshHistory, app.pollMs);
    return () => clearInterval(iv);
  });

  // chats shared with the other system: only sizes and dates are looked at unless something changed
  $effect(() => {
    const iv = setInterval(() => ready && syncShare(), 20000);
    return () => clearInterval(iv);
  });

  // an agent file can appear at any time (a plugin, a skill, Claude itself)
  $effect(() => {
    const iv = setInterval(() => ready && loadKit(), 60000);
    return () => clearInterval(iv);
  });
  const newAgent = $derived(app.kit?.agents.find((a) => app.found.includes(a.name)));

  onMount(() => {
    (async () => {
      try {
        await loadShare();
        await syncShare(); // before anything opens: what was said on the other system comes first
      } catch {}
      try {
        await refreshProjects();
      } catch {}
      await loadArchived();
      await loadHome(); // before sessions start, so the trust watcher knows the home folder
      await refreshHistory(); // sessions need history + live status to resume correctly
      await restorePlace();
      restoreTabs();
      ready = true;
      loadRemote().catch(() => {});
      refreshProviders();
      loadCrews();
      loadKit();
      setTimeout(() => refreshClaudeInfo(), 5000); // live model / agent lists, at most every 6 h
    })();
    // The one app shortcut: Ctrl+Shift+K. Caught before the terminal sees it; every other key goes to Claude.
    const onKey = (e) => {
      // Escape closes the top-most sheet or panel, wherever the keyboard focus is
      if (e.key === 'Escape' && !app.modal && !app.switcher) {
        const closers = [
          [app.viewer, () => (app.viewer = null)],
          [app.agentsEdit, () => (app.agentsEdit = null)],
          [app.stage, () => (app.stage = null)],
          [app.scopeEdit, () => (app.scopeEdit = null)],
          [app.agentAdd, () => (app.agentAdd = null)],
          [app.templatePick, () => (app.templatePick = null)],
          [app.linkView, () => (app.linkView = null)],
        ];
        const open = closers.find(([on]) => on);
        if (open) {
          e.preventDefault();
          e.stopPropagation();
          open[1]();
          return;
        }
      }
      const action = shortcutFor(e);
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      if (action === 'switcher') openSwitcher('jump');
      if (action === 'newchat' && !app.modal) openNewChat();
    };
    addEventListener('keydown', onKey, true);
    return () => removeEventListener('keydown', onKey, true);
  });

  // Remember open sessions (after the startup restore, so it isn't overwritten with nothing).
  $effect(() => {
    app.tabs.map((t) => t.sessionId + t.title + t.view).join();
    app.activeTab;
    if (ready) persistTabs();
  });

  function dragSidebar(e) {
    const move = (ev) => (sidebarW = Math.min(380, Math.max(210, ev.clientX)));
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      setPref('sidebarW', sidebarW);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    e.preventDefault();
  }

  const project = $derived(app.page === 'project' ? currentProject() : null);
  const showInspector = $derived(!!project && app.inspector);
  const rail = $derived(app.sidebar === 'rail');
  const working = $derived(project ? project.nodes.filter((n) => roleStatus(n) === 'working').length : 0);
  $effect.pre(() => {
    faceCfg.how = app.faces;
    faceCfg.looks = app.looks;
  });
  const waiting = $derived(project ? project.nodes.filter((n) => roleStatus(n) === 'waiting').length : 0);
  const layouts = [
    [0, 'lay-free', 'Free: drag windows anywhere'],
    [1, 'lay-1', 'One window'],
    [2, 'lay-2', 'Two side by side'],
    [3, 'lay-3', 'Three side by side'],
    [4, 'lay-4', 'Four (2×2)'],
  ];
  const views = [
    ['focus', 'focus', 'Focus', 'One session, large'],
    ['board', 'board', 'Board', 'All roles side by side'],
    ['talk', 'talk', 'Talk', 'What the sessions say to each other'],
  ];
</script>

<div class="app" style="--accent: {projectLook(project).colour}; grid-template-columns: {rail ? 60 : sidebarW}px {rail ? 0 : 6}px minmax(0, 1fr) {showInspector ? '324px' : '0px'}">
  <header class="toolbar">
    <button class="icon" title={rail ? 'Show the sidebar' : 'Collapse the sidebar'} aria-label="Toggle sidebar" onclick={toggleSidebar}><Icon name="sidebar" size={18} /></button>
    <button class="brand" onclick={goProjects} title="Home">
      <span class="mark" aria-hidden="true"></span>
      <Wordmark height={17} />
    </button>
    <span class="sep"></span>

    {#if project}
      <span class="ctx" title="{plural(project.nodes.length, 'role')}{working ? ` · ${working} working` : ''}{waiting ? ` · ${waiting} need you` : ''}">
        <span class="swatch"></span>
        <span class="ctx-name ellipsis">{project.name}</span>
      </span>
      <div class="seg" use:slide role="group" aria-label="View">
        {#each views as [id, icon, name, hint] (id)}
          <button class:on={app.mode === id} aria-pressed={app.mode === id} title={hint} onclick={() => setMode(id)}><Icon name={icon} size={16} /> <span class="vn">{name}</span></button>
        {/each}
      </div>
      {#if app.mode === 'board'}
        <div class="seg quiet lay" use:slide role="group" aria-label="Board layout">
          {#each layouts as [n, icon, hint] (n)}
            <button class:on={app.tiles === n} aria-pressed={app.tiles === n} title={hint} aria-label={hint} onclick={() => setTiles(n)}><Icon name={icon} size={17} stroke={1.8} /></button>
          {/each}
        </div>
      {/if}
      <CrewBar {project} />
    {:else if app.page === 'library'}
      <span class="ctx"><span class="ctx-name">All sessions</span></span>
    {:else if app.page === 'crews'}
      <span class="ctx"><span class="ctx-name">Crews</span></span>
    {:else if app.page === 'kit'}
      <span class="ctx"><span class="ctx-name">Skills & rules</span></span>
    {:else if app.page === 'settings'}
      <span class="ctx"><span class="ctx-name">Settings</span></span>
    {:else if app.page === 'session'}
      <span class="ctx"><span class="ctx-name ellipsis">{focusedTab() ? sessionTitle(focusedTab().sessionId) : 'Session'}</span></span>
    {:else if app.page === 'split'}
      <span class="ctx"><span class="ctx-name">Split view</span></span>
    {:else}
      <span class="ctx"><span class="ctx-name">Home</span></span>
    {/if}

    <span class="spacer"></span>
    <UsageBars />
    <button class="icon" title="Search projects, roles and chats (Ctrl+Shift+K)" aria-label="Search" onclick={() => openSwitcher('jump')}><Icon name="search" size={18} /></button>
    {#if project}
      <button class="icon" class:on={app.inspector} title={app.inspector ? 'Hide the details panel' : 'Show the details panel'} aria-label="Toggle details panel" onclick={toggleInspector}><Icon name="inspector" size={18} /></button>
    {/if}
  </header>

  <Sidebar />
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="resize" class:gone={rail} onpointerdown={dragSidebar}></div>

  <main class="work">
  {#if app.tabs.length}<TabStrip />{/if}
  <div class="center">
    {#if app.page === 'projects'}
      <ProjectsHome />
    {:else if app.page === 'library'}
      <LibraryView />
    {:else if app.page === 'crews'}
      <CrewsPage />
    {:else if app.page === 'kit'}
      <KitPage />
    {:else if app.page === 'settings'}
      <SettingsPage />
    {:else if app.page === 'session'}
      <FocusView />
    {:else if app.page === 'split'}
      <SplitView />
    {:else if app.mode === 'board'}
      {#if app.tiles}<TilesView />{:else}<BoardView />{/if}
    {:else if app.mode === 'talk'}
      <TalkView />
    {:else}
      <FocusView />
    {/if}
    <HandoffPanel />
    {#if app.dragTab}
      <div class="zones" class:split={app.page === 'split'} aria-hidden="true">
        {#each ['left', 'right', 'top', 'bottom', ...(app.page === 'split' ? [] : ['center'])] as z (z)}
          <div class="zone {z}" class:over={app.dropTarget === `zone:${z}`} data-drop="zone:{z}">
            <span>{z === 'center' ? 'Show here' : `Split ${z}`}</span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
  </main>

  {#if showInspector}
    <Inspector />
  {:else}
    <div></div>
  {/if}
</div>

{#if app.admin.visit}
  <div class="visit" role="status"><Icon name="lock" size={14} /> Admin access is open on <b>{app.admin.visit.name}</b> <button class="btn small" onclick={() => invoke("admin_end")}>End now</button></div>
{/if}

{#if newAgent && !app.agentAdd}
  <div class="found" role="status"><span>New agent found: <b>{newAgent.title}</b>. Add it to a crew?</span><button class="btn small" onclick={agentsSeen}>Not now</button><button class="btn small primary" onclick={() => (app.agentAdd = newAgent)}>Add it</button></div>
{/if}

<TermHost />
<FileViewer />
<PhoneLockSetup />
<Modal />
<Switcher />
<TemplatePicker />
<CrewSheet />
<LookSheet />
<ScopeSheet />
<AgentSheet />
<AgentsEditor />
<NewChatSheet />
<ContextMenu />

{#if app.toast}
  <div class="toast" class:error={app.toast.isError} role="status">{app.toast.msg}</div>
{/if}

<style>
  .app {
    display: grid;
    grid-template-rows: 54px minmax(0, 1fr);
    height: 100vh;
    background: var(--surface);
  }
  .found {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 11px 13px 11px 17px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    animation: rise 0.25s ease-out;
  }
  .toolbar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 12px;
    background: var(--surface);
    min-width: 0;
  }
  .brand {
    color: var(--fg);
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 6px;
    border-radius: var(--r-m);
  }
  .brand:hover {
    background: var(--hover);
  }
  .mark {
    width: 24px;
    height: 24px;
    border-radius: var(--r-s);
    background: url('/yeacrew-mark-small.svg') center / contain no-repeat;
  }
  .sep {
    width: 1px;
    height: 22px;
    background: var(--line-2);
  }
  .ctx {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
  }
  .ctx-name {
    font: var(--head-w) var(--t-l)/1.3 var(--head);
    max-width: 260px;
  }
  .seg button {
    min-height: 30px;
    padding: 2px 13px;
  }
  .lay button {
    padding: 2px 8px;
  }
  .spacer {
    flex: 1;
  }
  .resize {
    cursor: col-resize;
    margin: 14px 2px;
    border-radius: 3px;
    transition: background-color 0.15s;
  }
  .resize:hover {
    background: var(--line-2);
  }
  .resize.gone {
    visibility: hidden; /* keeps its (0px) grid column */
    pointer-events: none;
  }
  .work {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    margin: 0 10px 10px 0;
    border-radius: var(--r-l);
    background: var(--bg);
    overflow: hidden;
  }
  .center {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .zones {
    position: absolute;
    inset: 0;
    z-index: 40;
    pointer-events: none;
  }
  .zone {
    position: absolute;
    pointer-events: auto;
    display: grid;
    place-items: center;
    border-radius: var(--r-m);
    border: 2px dashed transparent;
    color: transparent;
    font-size: var(--t-s);
    font-weight: 600;
    transition: background 0.1s;
  }
  .zone.left {
    left: 0;
    top: 0;
    bottom: 0;
    width: 22%;
  }
  .zone.right {
    right: 0;
    top: 0;
    bottom: 0;
    width: 22%;
  }
  .zone.top {
    left: 22%;
    right: 22%;
    top: 0;
    height: 24%;
  }
  .zone.bottom {
    left: 22%;
    right: 22%;
    bottom: 0;
    height: 24%;
  }
  .zones.split .zone.left,
  .zones.split .zone.right {
    width: 48px;
  }
  .zones.split .zone.top,
  .zones.split .zone.bottom {
    height: 40px;
    left: 48px;
    right: 48px;
  }
  .zone.center {
    left: 22%;
    right: 22%;
    top: 24%;
    bottom: 24%;
  }
  .zone.over {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    border-color: var(--accent);
    color: var(--fg);
  }
  /* someone (you, on a phone) has the keys to this computer: impossible to miss */
  .visit {
    position: fixed;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    z-index: 85;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 14px;
    border-radius: var(--r-pill);
    background: var(--surface-2);
    border: 1px solid var(--attn);
    box-shadow: var(--shadow), 0 0 0 3px color-mix(in srgb, var(--attn) 25%, transparent);
  }
  .toast {
    position: fixed;
    right: 18px;
    top: 64px; /* under the toolbar: never covers bottom bars and buttons */
    max-width: 460px;
    padding: 10px 14px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    z-index: 80;
    animation: rise 0.2s ease-out;
  }
  .toast.error {
    border-color: var(--err);
    color: var(--fg);
    box-shadow: var(--shadow), 0 0 18px color-mix(in srgb, var(--err) 30%, transparent);
  }
  /* narrow windows: names give way to icons, nothing is cut off */
  @media (max-width: 1240px) {
    .lay ~ :global(.usage .rs) {
      display: none;
    }
    .word {
      display: none;
    }
  }
  @media (max-width: 1060px) {
    .vn {
      display: none;
    }
    .ctx-name {
      max-width: 150px;
    }
  }
</style>
