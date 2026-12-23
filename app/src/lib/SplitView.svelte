<script>
  // Up to four sessions from any projects at once. Each pane is a full chat or terminal (the session moves in,
  // it isn't restarted). Click a pane to make it active: tab-strip clicks then show their session there.
  import { openNewChat, app, termSlot, activateTab, showInSplit, clearPane, setActivePane, setLayout, restartTab, linkOf, sessionTitle, liveOf, isAsking, confirmCloseTab, sessionLook, projectLook } from './state.svelte.js';
  import { paneCount } from './logic.js';
  import Icon from './Icon.svelte';
  import ViewSwitch from './ViewSwitch.svelte';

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
        <span class="stripe"></span>
        {#if t}
          <span class="dot {statusOf(t)}" aria-hidden="true"></span>
          <span class="pt ellipsis" title={t.title}><b>{t.title.split(' · ')[0]}</b>{#if l}<span class="muted"> · {l.project.name}</span>{/if}</span>
          <span class="spacer"></span>
          <ViewSwitch tab={t} compact />
          <button class="icon sm" title="New chat beside this one" aria-label="New chat" onclick={() => openNewChat(t.cwd)}><Icon name="plus" size={13} /></button>
          <button class="icon sm" title="Show only this one (Focus)" aria-label="Show only this session" onclick={() => focusOnly(i)}><Icon name="focus" size={13} /></button>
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
    border-radius: 8px;
    overflow: hidden;
    background: var(--term-bg);
    border: 1px solid var(--line-2);
  }
  .pane.active {
    border-color: color-mix(in srgb, var(--accent) 70%, var(--line-2));
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .pane.over {
    outline: 2px dashed var(--accent);
    outline-offset: -4px;
  }
  .ph {
    height: 34px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 7px;
    padding-right: 6px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .stripe {
    width: 3px;
    align-self: stretch;
    background: var(--accent);
    flex: none;
  }
  .pt {
    font-size: 12.5px;
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
    background: var(--muted);
  }
  .dot.off {
    background: transparent;
    border: 1.5px solid var(--muted);
  }
  .dot.busy {
    background: var(--ok);
  }
  .dot.waiting {
    background: var(--warn);
    box-shadow: 0 0 6px var(--warn);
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
    border-radius: 9px;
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
    font-size: 11.5px;
  }
</style>
