<script>
  // A role on the Board: a slim bar, or an open window with its live session inside.
  // Border = status, stripe/tint = project accent. Drag the title to move, ››› to link, corner to resize.
  import {
    app, roleTab, visibleSessions, sessionTitle, openNode, newChatInNode, termSlot, unreadFor, deliverToNode,
    nodeToday, nodeBudget, restartTab, linkSession, openSession, activeSession, shownTab, pickAndAttach,
    roleLook, sessionLook,
  } from './state.svelte.js';
  import { fmtTokens, shortModel, STATUS_LABEL, isTeam, teamSize } from './logic.js';
  import Icon from './Icon.svelte';
  import MemberTabs from './MemberTabs.svelte';
  import ViewSwitch from './ViewSwitch.svelte';

  let { project, node, rect, open, status, selected, z = 1, onraise = () => {}, onmove, onresize, onlink, ontoggle } = $props();

  const team = $derived(isTeam(node));
  const look = $derived(open && tab ? sessionLook(tab.sessionId) : roleLook(project, node));
  const tab = $derived(shownTab(node));
  const sessions = $derived(visibleSessions(node));
  const active = $derived(activeSession(node));
  const mail = $derived(unreadFor(project.id, node.id));
  const used = $derived(nodeToday(node).eff);
  const bud = $derived(nodeBudget(node));

  function grab(e) {
    onraise();
    if (e.button !== 0 || e.target.closest('button, select, input, .slot')) return;
    app.selectedRole = node.id;
    onmove(e);
  }

  async function pickSession(e) {
    const s = sessions.find((x) => x.id === e.currentTarget.value);
    if (!s) return;
    // re-linking moves it to the end = it becomes the role's active session
    await linkSession({ projectId: project.id, nodeId: node.id, sessionId: s.id, cwd: s.cwd });
    openSession(s.id, s.cwd, undefined, { navigate: false });
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="panel {status}"
  class:open
  class:selected
  data-role-id={node.id}
  data-ctx="role:{project.id}/{node.id}"
  data-theme={look.theme}
  style="--accent: {look.accent}; left: {rect.x}px; top: {rect.y}px; width: {rect.w}px; height: {rect.h}px; z-index: {z}"
  onpointerdown={grab}
>
  <div class="head">
    <span class="stripe"></span>
    <span class="dot {status}" title={STATUS_LABEL[status]}></span>
    <span class="name" title={node.label}>{node.label}</span>
    {#if team}
      <MemberTabs {node} compact={!open || rect.w < 470} />
      <span class="sess"></span>
    {:else if open && sessions.length > 1}
      <select class="pick" value={active?.id} onchange={pickSession} aria-label="Session shown in {node.label}">
        {#each [...sessions].reverse() as s (s.id)}<option value={s.id}>{sessionTitle(s.id)}</option>{/each}
      </select>
    {:else}
      <span class="sess ellipsis">{active ? sessionTitle(active.id) : 'no session yet'}</span>
    {/if}
    {#if mail}
      <button class="badge" title="{mail} handoff(s) waiting — deliver" onclick={() => deliverToNode(project, node)}>✉ {mail}</button>
    {/if}
    <span class="tok mono" title="Tokens today">{fmtTokens(used)}{#if bud.limit}/{fmtTokens(bud.limit)}{/if}</span>
    {#if open && tab?.started}<ViewSwitch {tab} compact />{/if}
    {#if open && tab?.started && !tab.exited && tab.view !== 'chat'}
      <button class="icon sm" title="Attach files (or drop them on the window)" aria-label="Attach files to {node.label}" onclick={() => pickAndAttach(tab)}><Icon name="clip" size={13} /></button>
    {/if}
    {#if open}
      <button class="icon sm" title="Open in Focus" aria-label="Open {node.label} in Focus" onclick={() => openNode(project, node)}><Icon name="expand" size={13} /></button>
    {/if}
    <button class="icon sm" title={open ? 'Collapse to a bar' : 'Open as a window'} aria-label={open ? 'Collapse' : 'Open'} onclick={ontoggle}>
      <Icon name={open ? 'collapse' : 'expand'} size={13} />
    </button>
    <button class="handle" title="Drag onto another role to link them" aria-label="Link {node.label} to another role" onpointerdown={(e) => { e.stopPropagation(); onlink(e); }}>›››</button>
  </div>

  {#if open}
    <div class="body">
      {#if tab?.started}
        <div class="slot" use:termSlot={tab.termId}></div>
        {#if tab.exited && tab.view !== 'chat'}
          <div class="mini">
            Session ended <button class="btn small" onclick={() => restartTab(tab)}>Reopen</button>
          </div>
        {/if}
      {:else}
        <div class="start">
          <span class="muted">{node.model ? shortModel(node.model) : 'default model'} · {team ? `team of ${teamSize(node)}` : `${sessions.length} session${sessions.length === 1 ? '' : 's'}`}</span>
          {#if team}
            <button class="btn small primary" onclick={() => openNode(project, node, { navigate: false })}><Icon name="play" size={12} /> Start team</button>
          {:else if active}
            <button class="btn small primary" onclick={() => openNode(project, node, { navigate: false })}><Icon name="play" size={12} /> Resume</button>
          {:else}
            <button class="btn small primary" onclick={() => newChatInNode(project, node, { navigate: false })}><Icon name="plus" size={12} /> Start a session</button>
          {/if}
        </div>
      {/if}
    </div>
    <div class="grip" title="Resize" aria-hidden="true" onpointerdown={(e) => { e.stopPropagation(); onresize(e); }}></div>
  {/if}
</div>

<style>
  .panel {
    position: absolute;
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    border: 1px solid var(--off);
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.35);
    backdrop-filter: blur(6px);
    user-select: none;
    touch-action: none;
  }
  .panel.working {
    border-color: var(--ok);
    box-shadow: var(--glow) color-mix(in srgb, var(--ok) 28%, transparent), 0 6px 24px rgb(0 0 0 / 0.35);
  }
  .panel.waiting {
    border-color: var(--warn);
    box-shadow: var(--glow) color-mix(in srgb, var(--warn) 24%, transparent), 0 6px 24px rgb(0 0 0 / 0.35);
  }
  .panel.attention {
    border-color: var(--err);
    box-shadow: var(--glow) color-mix(in srgb, var(--err) 30%, transparent), 0 6px 24px rgb(0 0 0 / 0.35);
  }
  .panel.selected {
    outline: 1px solid color-mix(in srgb, var(--accent) 80%, transparent);
    outline-offset: 3px;
  }
  .head {
    height: 38px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 4px 0 0;
    border-radius: 10px;
    cursor: grab;
    background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 16%, transparent), transparent 60%);
    min-width: 0;
  }
  .open .head {
    border-radius: 10px 10px 0 0;
    border-bottom: 1px solid var(--line);
  }
  .stripe {
    width: 3px;
    height: 18px;
    margin-left: 8px;
    border-radius: 2px;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
    flex: none;
  }
  .name {
    white-space: nowrap;
    font: 600 12px var(--mono);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    flex: 0 0 auto;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sess {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1;
    color: var(--fg-2);
  }
  .pick {
    flex: 1;
    min-width: 0;
    height: 24px;
    padding: 0 6px;
    font-size: 12px;
    background: transparent;
    border-color: transparent;
    color: var(--fg-2);
  }
  .pick:hover {
    border-color: var(--line-2);
  }
  .tok {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 1 !important;
    font-size: 10.5px;
    color: var(--muted);
    flex: none;
  }
  .badge {
    cursor: pointer;
  }
  .handle {
    flex: none;
    height: 24px;
    padding: 0 6px;
    border-radius: 6px;
    font: 600 11px var(--mono);
    letter-spacing: -0.12em;
    color: var(--accent-fg);
    cursor: crosshair;
  }
  .handle:hover {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--term-bg);
    border-radius: 0 0 10px 10px;
    cursor: default;
    user-select: text;
  }
  .slot {
    position: absolute;
    inset: 0;
  }
  .start {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: 12px;
  }
  .mini {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 6px 5px 10px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    font-size: 12px;
  }
  .grip {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 16px;
    height: 16px;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 50%, color-mix(in srgb, var(--accent) 60%, transparent) 50%);
    border-bottom-right-radius: 10px;
  }
</style>
