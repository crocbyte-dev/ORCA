<script>
  // Up to four sessions from any projects at once. Each pane is a full chat or terminal (the session moves in,
  // it isn't restarted). Click a pane to make it active: tab-strip clicks then show their session there.
  import { openNewChat, app, termSlot, activateTab, showInSplit, clearPane, setActivePane, setLayout, restartTab, linkOf, sessionTitle, liveOf, isAsking, confirmCloseTab, sessionLook, projectLook, historyOf,
  } from './state.svelte.js';
  import { paneCount } from './logic.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';
  import ViewSwitch from './ViewSwitch.svelte';
  import PhoneFollow from './PhoneFollow.svelte';

  const n = $derived(paneCount(app.split.layout));
  const panes = $derived(Array.from({ length: n }, (_, i) => app.split.panes[i] ?? null));
  const tabOf = (sid) => (sid ? app.tabs.find((t) => t.sessionId === sid) ?? null : null);

  // a pane whose session isn't running yet starts it (tabs restored at launch start lazily)
  $effect(() => {
    for (const sid of panes) {
      const t = tabOf(sid);
      if (t && !t.started) activateTab(t, { navigate: false });
    }
  });

  const others = (sid) => app.tabs.filter((t) => !app.split.panes.includes(t.sessionId) || t.sessionId === sid);
  const statusOf = (t) => (!t?.started || t.exited ? 'off' : isAsking(t.sessionId) || liveOf(t.sessionId)?.status === 'waiting' ? 'waiting' : liveOf(t.sessionId)?.status === 'busy' ? 'busy' : 'idle');
  function focusOnly(i) {
    setActivePane(i);
    setLayout('one');
  }
</script>

<section class="split {app.split.layout}" aria-label="Split view">
  {#each panes as sid, i (i)}
    {@const t = tabOf(sid)}
    {@const l = t ? linkOf(t.sessionId) : null}
    {@const look = t ? sessionLook(t.sessionId) : projectLook(null)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="pane"
      class:active={app.split.active === i}
      class:over={app.dropTarget === `pane:${i}`}
      data-theme={look.theme}
      data-ctx={t ? `tab:${t.termId}` : null}
      style="--accent: {look.accent}"
      data-drop="pane:{i}"
      onpointerdowncapture={() => setActivePane(i)}
    >
      <header class="ph">
        {#if t}
          <Face label={l?.node.label ?? ''} id={l?.node.id} status={statusOf(t)} size={30} />
          <span class="pt ellipsis" title={t.title}><b>{l ? t.title.split(' · ')[0] : historyOf(t.sessionId)?.title ?? t.title}</b>{#if l}<span class="muted">{' · '}{l.project.name}</span>{/if}</span>
          <span class="spacer"></span>
          <PhoneFollow tab={t} compact />
          <ViewSwitch tab={t} compact />
          <button class="icon sm" title="New chat beside this one" aria-label="New chat" onclick={() => openNewChat(t.cwd)}><Icon name="plus" size={13} /></button>
          <button class="icon sm" title="Show only this one (Focus)" aria-label="Show only this session" onclick={() => focusOnly(i)}><Icon name="focus" size={15} /></button>
          <button class="icon sm" title="Take it out of this pane (it keeps running in its tab)" aria-label="Empty this pane" onclick={() => clearPane(i)}><Icon name="close" size={12} stroke={2} /></button>
        {:else}
          <span class="pt muted">Empty pane</span>
          <span class="spacer"></span>
        {/if}
      </header>
      <div class="body">
        {#if t?.started}
          <div class="slot" use:termSlot={t.termId}></div>
          {#if t.exited && t.view !== 'chat'}
            <div class="ov">
              Session ended. <button class="btn small primary" onclick={() => restartTab(t)}>Reopen</button>
              <button class="btn small" onclick={() => confirmCloseTab(t)}>Close</button>
            </div>
          {/if}
        {:else if sid && !t}
          <div class="empty"><p>That session isn't open any more.</p></div>
        {:else if !t}
          <div class="empty">
            <p>Drag a tab here, or pick one:</p>
            <div class="list">
              {#each others(sid) as o (o.termId)}
                <button class="btn small" onclick={() => showInSplit(o, i)}>{o.title}</button>
              {:else}
                <span class="muted small">No other sessions open — open one from the sidebar or Library.</span>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/each}
</section>

<style>
  .split {
    position: absolute;
    inset: 0;
    display: grid;
    gap: 4px;
    padding: 4px;
    background: var(--line);
  }
  .split.cols {
    grid-template-columns: 1fr 1fr;
  }
  .split.rows {
    grid-template-rows: 1fr 1fr;
  }
  .split.grid {
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
  }
  .pane {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-radius: var(--r-l);
    overflow: hidden;
    background: var(--bg);
    border: 1.5px solid var(--line-2);
  }
  .pane.active {
    border-color: color-mix(in srgb, var(--accent) 70%, var(--line-2));
  }
  .pane.over {
    outline: 2px dashed var(--accent);
    outline-offset: -4px;
  }
  .ph {
    height: 46px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 8px 0 12px;
    background: var(--surface-2);
    --behind: var(--surface-2);
    min-width: 0;
  }
  .pt {
    font-size: var(--t-m);
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .slot {
    position: absolute;
    inset: 0;
  }
  .ov {
    position: absolute;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: var(--r-m);
    background: var(--surface);
    border: 1px solid var(--line-2);
    z-index: 3;
    white-space: nowrap;
  }
  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 16px;
    color: var(--muted);
    text-align: center;
  }
  .empty p {
    margin: 0;
  }
  .list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    justify-content: center;
    max-width: 420px;
  }
  .small {
    font-size: var(--t-s);
  }
</style>
