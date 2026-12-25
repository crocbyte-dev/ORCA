<script>
  // Tiles: the project's roles in flow order (following links from the start), 1 / 2 / 3 / 2×2 at a time.
  // Each title bar shows "››› NEXT"; the flow strip pages through the chain.
  import {
    app, currentProject, roleStatus, roleTab, visibleSessions, sessionTitle, openNode, newChatInNode, termSlot,
    unreadFor, deliverToNode, nodeToday, restartTab, activeSession, shownTab, pickAndAttach,
    projectLook, roleLook, sessionLook,
  } from './state.svelte.js';
  import { flowOrder, tilePage, fmtTokens, STATUS_LABEL, isTeam } from './logic.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';
  import MemberTabs from './MemberTabs.svelte';
  import ViewSwitch from './ViewSwitch.svelte';

  const project = $derived(currentProject());
  const look = $derived(projectLook(project));
  const links = $derived(app.graph?.projectId === project?.id ? app.graph.links : []);
  const order = $derived(project ? flowOrder(project.nodes.map((n) => n.id), links) : []);
  const size = $derived(app.tiles || 4);
  const page = $derived(tilePage(order, size, app.tilePage));
  const byId = $derived(Object.fromEntries((project?.nodes ?? []).map((n) => [n.id, n])));
  const cols = $derived(size === 4 ? 2 : size);
  const rows = $derived(size === 4 ? 2 : 1);
  const nextOf = (id) => {
    const out = links.filter((l) => l.from === id).map((l) => byId[l.to]?.label).filter(Boolean);
    return out.length ? out.join(', ') : null;
  };
  const go = (d) => (app.tilePage = Math.min(Math.max(0, page.page + d), page.pages - 1));
</script>

{#if project}
  <section class="tiles" data-ctx="project:{project.id}" data-theme={look.theme} style="--accent: {look.accent}" aria-label="Tiled sessions of {project.name}">
    <div class="flow">
      <button class="icon sm" disabled={page.page === 0} aria-label="Previous roles in the flow" onclick={() => go(-1)}><Icon name="left" size={13} /></button>
      
      <div class="chain">
        {#each order as id, i (id)}
          {@const n = byId[id]}
          <button class="step" class:on={page.ids.includes(id)} onclick={() => (app.tilePage = Math.floor(i / size))} title={STATUS_LABEL[roleStatus(n)]}>
            <span class="dot {roleStatus(n)}"></span>{n.label}
          </button>
          {#if i < order.length - 1}<span class="chev" aria-hidden="true"><Icon name="right" size={13} /></span>{/if}
        {/each}
      </div>
      <span class="mono muted count">{page.page * size + 1}–{page.page * size + page.ids.length} of {order.length}</span>
      <button class="btn small next" disabled={page.page >= page.pages - 1} onclick={() => go(1)}>Next <Icon name="right" size={12} /></button>
    </div>

    {#if !order.length}
      <div class="none">No roles yet — add some on the Board.</div>
    {:else}
      <div class="grid" style="grid-template-columns: repeat({cols}, minmax(0, 1fr)); grid-template-rows: repeat({rows}, minmax(0, 1fr))">
        {#each page.ids as id, k (id)}
          {@const n = byId[id]}
          {@const st = roleStatus(n)}
          {@const tab = shownTab(n)}
          {@const s = activeSession(n)}
          {@const mail = unreadFor(project.id, id)}
          {@const lk = tab ? sessionLook(tab.sessionId) : roleLook(project, n)}
          <article class="win {st}" class:sel={app.selectedRole === id} data-ctx="role:{project.id}/{id}" data-theme={lk.theme} style="--accent: {lk.accent}">
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <header onclick={() => (app.selectedRole = id)}>
              <Face label={n.label} id={n.id} status={st} size={32} />
              <span class="name" title={n.label}>{n.label}</span>
              {#if isTeam(n)}<MemberTabs node={n} compact={cols > 1} /><span class="sess"></span>{:else}<span class="sess ellipsis">{s ? sessionTitle(s.id) : 'no session yet'}</span>{/if}
              {#if mail}<button class="badge" onclick={() => deliverToNode(project, n)} title="Deliver {mail} handoff(s)">{mail}</button>{/if}
              <span class="mono muted tok">{fmtTokens(nodeToday(n).eff)}</span>
              {#if nextOf(id)}<span class="chip" title="Hands off to">→ {nextOf(id)}</span>{/if}
              {#if tab?.started}<ViewSwitch {tab} compact />{/if}
              {#if tab?.started && !tab.exited && tab.view !== 'chat'}<button class="icon sm" title="Attach files (or drop them on the tile)" aria-label="Attach files to {n.label}" onclick={(e) => { e.stopPropagation(); pickAndAttach(tab); }}><Icon name="plus" size={15} /></button>{/if}
              <button class="icon sm" title="Open in Focus" aria-label="Open {n.label} in Focus" onclick={() => openNode(project, n)}><Icon name="expand" size={15} /></button>
            </header>
            <div class="body">
              {#if tab?.started}
                <div class="slot" use:termSlot={tab.termId}></div>
                {#if tab.exited && tab.view !== 'chat'}<div class="mini">Session ended <button class="btn small" onclick={() => restartTab(tab)}>Reopen</button></div>{/if}
              {:else if s || isTeam(n)}
                <div class="start"><button class="btn small primary" onclick={() => openNode(project, n, { navigate: false })}><Icon name="play" size={12} /> {isTeam(n) ? 'Start team' : 'Resume'}</button></div>
              {:else}
                <div class="start"><button class="btn small primary" onclick={() => newChatInNode(project, n, { navigate: false })}><Icon name="plus" size={12} /> Start a session</button></div>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .tiles {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 10px 14px 14px;
    min-width: 0;
  }
  .flow {
    height: 34px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .chain {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .step {
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 9px;
    border-radius: var(--r-m);
    font: 550 var(--t-s) var(--sans);
    color: var(--muted);
    flex: none;
  }
  .step.on {
    color: var(--fg);
    background: var(--surface-2);
  }
  .chev {
    display: grid;
    color: var(--muted);
    flex: none;
  }
  .count {
    font-size: var(--t-s);
    flex: none;
  }
  .next {
    flex: none;
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    gap: 12px;
  }
  .win {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-radius: var(--r-l);
    border: 1.5px solid var(--line-2);
    background: var(--surface-2);
    --behind: var(--surface-2);
    overflow: hidden;
  }
  .win.working {
    border-color: color-mix(in srgb, var(--ok) 55%, var(--line-2));
  }
  .win.waiting {
    border-color: var(--attn);
  }
  .win.attention {
    border-color: var(--err);
  }
  .win.sel {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
    outline-offset: 1px;
  }
  header {
    height: 46px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 8px 0 11px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
    cursor: default;
  }
  .name {
    font: var(--head-w) var(--t-m) var(--head);
    flex: 0 1 auto;
    min-width: 40px;
    max-width: 200px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sess {
    flex: 1;
    color: var(--fg-2);
  }
  .tok {
    font-size: var(--t-xs);
    flex: none;
  }
  .badge {
    cursor: pointer;
  }
  .body {
    background: var(--bg);
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .slot {
    position: absolute;
    inset: 0;
  }
  .start,
  .none {
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--muted);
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
</style>
