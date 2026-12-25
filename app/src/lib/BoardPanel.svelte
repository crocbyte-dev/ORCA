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
  import Face from './Face.svelte';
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
    <span class="fc" title={STATUS_LABEL[status]}><Face label={node.label} id={node.id} {status} size={open ? 32 : 28} /></span>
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
      <button class="badge" title="{mail} handoff(s) waiting — deliver" onclick={() => deliverToNode(project, node)}>{mail}</button>
    {/if}
    <span class="tok mono" title="Tokens today">{fmtTokens(used)}{#if bud.limit}/{fmtTokens(bud.limit)}{/if}</span>
    {#if open && tab?.started}<ViewSwitch {tab} compact />{/if}
    {#if open && tab?.started && !tab.exited && tab.view !== 'chat'}
      <button class="icon sm" title="Attach files (or drop them on the window)" aria-label="Attach files to {node.label}" onclick={() => pickAndAttach(tab)}><Icon name="plus" size={15} /></button>
    {/if}
    {#if open}
      <button class="icon sm" title="Open in Focus" aria-label="Open {node.label} in Focus" onclick={() => openNode(project, node)}><Icon name="expand" size={15} /></button>
    {/if}
    <button class="icon sm" title={open ? 'Collapse to a bar' : 'Open as a window'} aria-label={open ? 'Collapse' : 'Open'} onclick={ontoggle}>
      <Icon name={open ? 'collapse' : 'expand'} size={15} />
    </button>
    <button class="handle" title="Drag onto another role to link them" aria-label="Link {node.label} to another role" onpointerdown={(e) => { e.stopPropagation(); onlink(e); }}><Icon name="flow" size={16} /></button>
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
    border-radius: var(--r-l);
    background: var(--surface-2);
    --behind: var(--surface-2);
    border: 1.5px solid var(--line-2);
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.35);
    user-select: none;
    touch-action: none;
  }
  .panel.working {
    border-color: color-mix(in srgb, var(--ok) 55%, var(--line-2));
  }
  .panel.waiting {
    border-color: var(--attn);
  }
  .panel.attention {
    border-color: var(--err);
  }
  .panel.selected {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
    outline-offset: 3px;
  }
  .head {
    height: 46px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 8px 0 11px;
    border-radius: var(--r-l);
    cursor: grab;
    min-width: 0;
  }
  .open .head {
    border-radius: var(--r-l) var(--r-l) 0 0;
    border-bottom: 1px solid var(--line);
  }
  .fc {
    display: grid;
    flex: none;
  }
  .name {
    white-space: nowrap;
    font: var(--head-w) var(--t-m) var(--head);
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
    font-size: var(--t-s);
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
    font-size: var(--t-xs);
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
    border-radius: var(--r-s);
    color: var(--muted);
    cursor: crosshair;
  }
  .handle:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--bg);
    border-radius: 0 0 calc(var(--r-l) - 2px) calc(var(--r-l) - 2px);
    overflow: hidden;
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
    font-size: var(--t-s);
  }
  .mini {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 6px 5px 10px;
    border-radius: var(--r-m);
    background: var(--surface);
    border: 1px solid var(--line-2);
    font-size: var(--t-s);
  }
  .grip {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 16px;
    height: 16px;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 50%, var(--line-2) 50%);
    border-bottom-right-radius: 16px;
  }
</style>
