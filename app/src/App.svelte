<script>
  // ORCA — ORChestrated Agents. Shell: toolbar · sidebar · centre view · inspector, plus overlays.
  import { onMount } from 'svelte';
  import { projectLook,
    app, refreshProjects, refreshHistory, loadArchived, loadPrefs, refreshProviders, refreshClaudeInfo, loadHome, restorePlace, restoreTabs, persistTabs,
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
  import SettingsPage from './lib/SettingsPage.svelte';
  import TalkView from './lib/TalkView.svelte';
  import AgentsEditor from './lib/AgentsEditor.svelte';
  import NewChatSheet from './lib/NewChatSheet.svelte';
  import Icon from './lib/Icon.svelte';
  import TabStrip from './lib/TabStrip.svelte';
  import ContextMenu from './lib/ContextMenu.svelte';
  import SplitView from './lib/SplitView.svelte';
  import UsageBars from './lib/UsageBars.svelte';
  import FileViewer from './lib/FileViewer.svelte';

  let sidebarW = $state(pref('sidebarW', 252));
  let ready = false;

  loadPrefs();

  // re-read sessions / live status / handoffs every few seconds (only new bytes are read)
  $effect(() => {
    const iv = setInterval(refreshHistory, app.pollMs);
    return () => clearInterval(iv);
  });

  onMount(() => {
    (async () => {
      try {
        await refreshProjects();
      } catch {}
      await loadArchived();
      await loadHome(); // before sessions start, so the trust watcher knows the home folder
      await refreshHistory(); // sessions need history + live status to resume correctly
      await restorePlace();
      restoreTabs();
      ready = true;
      refreshProviders();
      setTimeout(() => refreshClaudeInfo(), 5000); // live model / agent lists, at most every 6 h
    })();
    // The one app shortcut: Ctrl+Shift+K. Caught before the terminal sees it; every other key goes to Claude.
    const onKey = (e) => {
      // Escape closes the top-most sheet or panel, wherever the keyboard focus is
      if (e.key === 'Escape' && !app.modal && !app.switcher) {
        const closers = [
          [app.viewer, () => (app.viewer = null)],
          [app.agentsEdit, () => (app.agentsEdit = null)],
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
  const waiting = $derived(project ? project.nodes.filter((n) => roleStatus(n) === 'waiting').length : 0);
  const tileModes = [
    [0, 'Free'],
    [1, '1'],
    [2, '2'],
    [3, '3'],
    [4, '2×2'],
  ];
</script>

<div class="app" style="--accent: {projectLook(project).colour}; grid-template-columns: {rail ? 56 : sidebarW}px {rail ? 0 : 1}px minmax(0, 1fr) {showInspector ? '320px' : '0px'}">
  <header class="toolbar">
    <button class="icon" class:on={!rail} title={rail ? 'Show the sidebar' : 'Collapse the sidebar'} aria-label="Toggle sidebar" onclick={toggleSidebar}><Icon name="sidebar" size={17} /></button>
    <button class="brand" onclick={goProjects} title="All projects">
      <span class="mark" aria-hidden="true"></span>
      <span class="word">ORCA</span>
    </button>
    <span class="sep"></span>

    {#if project}
      <span class="ctx">
        <span class="swatch"></span>
        <span class="ctx-text">
          <span class="ctx-name ellipsis">{project.name}</span>
          <span class="ctx-sub">{plural(project.nodes.length, 'role')}{#if working} · <span class="ok">{working} working</span>{/if}{#if waiting} · <span class="warn">{waiting} waiting</span>{/if}</span>
        </span>
      </span>
      <div class="seg" role="group" aria-label="View">
        <button class:on={app.mode === 'focus'} onclick={() => setMode('focus')}><Icon name="focus" size={14} /> Focus</button>
        <button class:on={app.mode === 'board'} onclick={() => setMode('board')}><Icon name="board" size={14} /> Board</button>
        <button class:on={app.mode === 'talk'} onclick={() => setMode('talk')} title="What the sessions say to each other"><Icon name="chat" size={14} /> Talk</button>
      </div>
      <button class="icon" onclick={() => openNewChat(project.root, { projectId: project.id })} title="New chat in {project.name} — free, or inside one of its roles (Ctrl+Shift+N for any folder)" aria-label="New chat in {project.name}"><Icon name="chat" size={17} /></button>
      {#if app.mode === 'board'}
        <div class="seg" role="group" aria-label="Board layout">
          {#each tileModes as [n, name] (n)}
            <button class:on={app.tiles === n} onclick={() => setTiles(n)} title={n ? `Tile ${name} in flow order` : 'Place windows freely'}>{name}</button>
          {/each}
        </div>
      {/if}
    {:else if app.page === 'library'}
      <span class="ctx"><span class="ctx-name">Library</span></span>
    {:else if app.page === 'settings'}
      <span class="ctx"><span class="ctx-name">Settings</span></span>
    {:else if app.page === 'session'}
      <span class="ctx"><span class="ctx-name ellipsis">{focusedTab() ? sessionTitle(focusedTab().sessionId) : 'Session'}</span></span>
    {:else if app.page === 'split'}
      <span class="ctx"><span class="ctx-name">Split view</span></span>
    {:else}
      <span class="ctx"><span class="ctx-name">Projects</span></span>
    {/if}

    <span class="spacer"></span>
    <UsageBars />
    <button class="jump" onclick={() => openSwitcher('jump')}>
      <Icon name="search" size={14} />
      <span class="grow">Jump to anything</span>
      <kbd>Ctrl ⇧ K</kbd>
    </button>
    {#if project}
      <button class="icon" class:on={app.inspector} title={app.inspector ? 'Hide inspector' : 'Show inspector'} aria-label="Toggle inspector" onclick={toggleInspector}><Icon name="inspector" size={17} /></button>
    {/if}
  </header>

  <TabStrip />

  <Sidebar />
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="resize" class:gone={rail} onpointerdown={dragSidebar}></div>

  <main class="center">
    {#if app.page === 'projects'}
      <ProjectsHome />
    {:else if app.page === 'library'}
      <LibraryView />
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
  </main>

  {#if showInspector}
    <Inspector />
  {:else}
    <div></div>
  {/if}
</div>

<TermHost />
<FileViewer />
<Modal />
<Switcher />
<TemplatePicker />
<AgentsEditor />
<NewChatSheet />
<ContextMenu />

{#if app.toast}
  <div class="toast" class:error={app.toast.isError} role="status">{app.toast.msg}</div>
{/if}

<style>
  .app {
    display: grid;
    grid-template-rows: 50px 34px minmax(0, 1fr);
    height: 100vh;
  }
  .toolbar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 12px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 6px;
    border-radius: 8px;
  }
  .brand:hover {
    background: var(--surface-3);
  }
  .mark {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: url('/orca-mark.svg') center / contain no-repeat;
  }
  .word {
    font: 700 13px var(--mono);
    letter-spacing: 0.24em;
    color: var(--accent-fg);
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
    border-radius: 3px;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
    flex: none;
  }
  .ctx-text {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
    min-width: 0;
  }
  .ctx-name {
    font-weight: 650;
    font-size: 14px;
    max-width: 260px;
  }
  .ctx-sub {
    font-size: 11.5px;
    color: var(--muted);
  }
  .ok {
    color: var(--ok);
  }
  .warn {
    color: var(--warn);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .spacer {
    flex: 1;
  }
  .jump {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 250px;
    height: 32px;
    padding: 0 8px 0 10px;
    border-radius: 9px;
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    color: var(--muted);
  }
  .jump:hover {
    color: var(--fg);
    border-color: color-mix(in srgb, var(--accent) 50%, var(--line-2));
  }
  .grow {
    flex: 1;
    text-align: left;
  }
  kbd {
    font: 10.5px var(--mono);
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--line-2);
  }
  .resize {
    cursor: col-resize;
    background: var(--line);
  }
  .resize:hover {
    background: var(--accent);
  }
  .resize.gone {
    visibility: hidden; /* keeps its (0px) grid column */
    pointer-events: none;
  }
  .center {
    position: relative;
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
    border-radius: 10px;
    border: 2px dashed transparent;
    color: transparent;
    font-size: 12px;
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
  .toast {
    position: fixed;
    right: 18px;
    top: 96px; /* under the toolbar and tabs: never covers bottom bars and buttons */
    max-width: 460px;
    padding: 10px 14px;
    border-radius: 12px;
    background: var(--surface);
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--line-2));
    box-shadow: var(--shadow);
    z-index: 80;
  }
  .toast.error {
    border-color: var(--err);
    color: var(--fg);
    box-shadow: var(--shadow), 0 0 18px color-mix(in srgb, var(--err) 30%, transparent);
  }
  @media (max-width: 1000px) {
    .jump {
      width: 40px;
    }
    .jump .grow,
    .jump kbd {
      display: none;
    }
  }
</style>
