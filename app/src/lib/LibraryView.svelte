<script>
  // Every Claude Code session on this machine. Open, link to a role (or drag onto one in the sidebar),
  // archive, or delete (moved to the Trash).
  import { projectLook,
    app, goLibrary, openSession, linkOf, liveOf, suggestProject, chooseLink, archiveChat, deleteChat, chatToday,
    ago, bytes, isEarlier, earlierOf,
  } from './state.svelte.js';
  import { fmtTokens } from './logic.js';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';

  let query = $state('');

  let vopen = $state({}); // chat id → its earlier versions are shown
  const items = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const match = (h) => h.title.toLowerCase().includes(q) || (h.cwd ?? '').toLowerCase().includes(q) || h.id.startsWith(q);
    return app.history.filter((h) => {
      const archived = app.archived.has(h.id);
      if (app.libFilter === 'archived' ? !archived : archived) return false;
      if (!archived && isEarlier(h.id)) return false; // listed under its newest version
      if (app.libFilter === 'unlinked' && linkOf(h.id)) return false;
      if (!q) return true;
      return match(h) || earlierOf(h.id).some(match);
    });
  });
  const heading = { all: 'All sessions', unlinked: 'Unlinked sessions', archived: 'Archived sessions' };
  const blurb = {
    all: 'Every Claude Code session on this computer, newest first.',
    unlinked: 'Sessions not part of a role yet. Link them, or drag one onto a role in the sidebar.',
    archived: 'Hidden from lists, not deleted.',
  };

  function dragStart(e, h) {
    e.dataTransfer.setData('text/x-session', h.id);
    e.dataTransfer.effectAllowed = 'link';
  }
</script>

<section class="lib">
  <header>
    <div class="titles">
      <h1>{heading[app.libFilter]}</h1>
      <p class="muted">{blurb[app.libFilter]}</p>
    </div>
    <div class="seg" use:slide role="group" aria-label="Show">
      <button class:on={app.libFilter === 'all'} onclick={() => goLibrary('all')}>All</button>
      <button class:on={app.libFilter === 'unlinked'} onclick={() => goLibrary('unlinked')}>Unlinked</button>
      <button class:on={app.libFilter === 'archived'} onclick={() => goLibrary('archived')}>Archived</button>
    </div>
    <label class="search">
      <Icon name="search" size={14} />
      <input bind:value={query} placeholder="Filter by title or folder" aria-label="Filter sessions" />
    </label>
  </header>

  <div class="list" role="list">
    {#snippet row(h, old = false)}
      {@const link = linkOf(h.id)}
      {@const live = liveOf(h.id)}
      {@const hint = !link ? suggestProject(h) : null}
      {@const tok = chatToday(h.id)}
      <div class="row" class:old role="listitem" data-ctx="chat:{h.id}" draggable="true" ondragstart={(e) => dragStart(e, h)}>
        <button class="main" onclick={() => openSession(h.id, h.cwd ?? link?.project.root)} title="Open this session">
          <span class="dot" class:waiting={live && live.status !== 'busy'} class:working={live?.status === 'busy'}></span>
          <span class="txt">
            <span class="t ellipsis" class:dim={h.titleSource === 'none'}>{h.title}</span>
            <span class="sub ellipsis">
              {ago(h.lastAt)} · {h.prompts} prompts · {bytes(h.size)}{#if tok}{' · '}{fmtTokens(tok)} tokens today{/if}{#if h.cwd}{' · '}{h.cwd.replace(/^\/home\/[^/]+/, '~')}{/if}
            </span>
          </span>
        </button>
        <div class="tags">
          {#if link}
            <button class="where" style="--accent: {projectLook(link.project).colour}" onclick={() => chooseLink(h, link.project.id)} title="Linked — click to move">
              <span class="sw"></span>{link.project.name} · {link.node.label}
            </button>
          {:else}
            {#if hint}<button class="btn small hint" onclick={() => chooseLink(h, hint.id)} title="Suggested from the title">→ {hint.name}?</button>{/if}
            <button class="btn small" onclick={() => chooseLink(h)}><Icon name="link" size={12} /> Link</button>
          {/if}
          {#if app.archived.has(h.id)}
            <button class="icon sm" title="Unarchive" aria-label="Unarchive" onclick={() => archiveChat(h.id, false)}><Icon name="inbox" size={14} /></button>
          {:else}
            <button class="icon sm" title="Archive (hide, not delete)" aria-label="Archive" onclick={() => archiveChat(h.id, true)}><Icon name="archive" size={14} /></button>
          {/if}
          <button class="icon sm del" title="Delete (moves its files to the Trash)" aria-label="Delete" onclick={() => deleteChat(h.id)}><Icon name="trash" size={14} /></button>
        </div>
      </div>
      {#if !old && app.libFilter !== 'archived'}
        {@const before = earlierOf(h.id).filter((b) => !app.archived.has(b.id))}
        {#if before.length}
          <button class="vers" aria-expanded={!!vopen[h.id]} title="You edited a sent message here. The chat went on in a new copy; these are the ones before it." onclick={() => (vopen = { ...vopen, [h.id]: !vopen[h.id] })}>
            <Icon name={vopen[h.id] ? 'down' : 'right'} size={11} stroke={2} />{before.length} earlier version{before.length === 1 ? '' : 's'}
          </button>
          {#if vopen[h.id]}{#each before as b (b.id)}{@render row(b, true)}{/each}{/if}
        {/if}
      {/if}
    {/snippet}
    {#each items as h (h.id)}{@render row(h)}{/each}
    {#if !app.scanning && !items.length}
      <p class="empty pad">{query ? 'Nothing matches.' : 'Nothing here.'}</p>
    {/if}
    {#if app.scanning}<p class="empty pad">Reading sessions…</p>{/if}
  </div>
</section>

<style>
  .vers {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px 6px 34px;
    font-size: var(--t-s);
    color: var(--muted);
  }
  .vers:hover {
    color: var(--fg);
  }
  .row.old {
    margin-left: 28px;
  }
  .lib {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--bg);
  }
  header {
    display: flex;
    align-items: flex-end;
    gap: 14px;
    flex-wrap: wrap;
    padding: 22px 24px 14px;
    border-bottom: 1px solid var(--line);
    background: var(--surface);
  }
  .titles {
    flex: 1;
    min-width: 240px;
  }
  h1 {
    margin: 0;
    font-size: var(--t-xl);
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .titles p {
    margin: 4px 0 0;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 260px;
    padding: 0 10px;
    border-radius: var(--r-m);
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    color: var(--muted);
  }
  .search input {
    border: none;
    background: transparent;
    padding: 6px 0;
    flex: 1;
    min-width: 0;
  }
  .search input:focus {
    outline: none;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 14px 24px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--r-m);
    border: 1px solid transparent;
    min-width: 0;
  }
  .row:hover {
    background: var(--surface);
    border-color: var(--line);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    padding: 4px 2px;
  }
  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .t {
    font-weight: 500;
  }
  .t.dim {
    color: var(--muted);
    font-style: italic;
  }
  .sub {
    font-size: var(--t-s);
    color: var(--muted);
  }
  .tags {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 9px;
    border-radius: var(--r-m);
    font-size: var(--t-s);
    color: var(--fg-2);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .sw {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--accent);
  }
  .hint {
    color: var(--accent-fg);
  }
  .del:hover {
    color: var(--err);
  }
  .pad {
    padding: 16px 10px;
  }
</style>
