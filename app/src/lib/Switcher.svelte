<script>
  // Ctrl+Shift+K: jump to any project / node / chat. Ctrl+Shift+F (or Tab here): search inside chats.
  import { untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    app, openProject, selectRole, openSession, linkOf, liveOf, historyOf, sessionTitle, ago, toast, isEarlier,
  } from './state.svelte.js';
  import { rankItems, SHORTCUTS } from './logic.js';

  const sw = $derived(app.switcher);
  let query = $state('');
  let sel = $state(0);
  let inputEl = $state();
  let hits = $state([]); // search-inside results
  let searching = $state(false);
  let preview = $state([]);
  let listEl = $state();

  // reset each time it opens (switching mode keeps what was typed)
  const isOpen = $derived(!!app.switcher);
  $effect(() => {
    if (!isOpen) return;
    untrack(() => {
      query = '';
      sel = 0;
      hits = [];
    });
    queueMicrotask(() => inputEl?.focus());
  });

  const mode = $derived(sw?.mode ?? 'jump');

  // everything you can jump to; `text` is what the fuzzy match runs on
  const items = $derived.by(() => {
    if (!sw) return [];
    const out = [];
    const openIds = new Set(app.tabs.map((t) => t.sessionId));
    for (const t of app.tabs) {
      out.push({ key: `tab:${t.termId}`, kind: 'tab', sessionId: t.sessionId, label: t.title, sub: 'open tab', text: `${t.title} ${sessionTitle(t.sessionId)}`, cwd: t.cwd });
    }
    for (const p of app.projects) {
      out.push({ key: `p:${p.id}`, kind: 'project', label: p.name, sub: `project · ${p.nodes.length} roles`, text: p.name, project: p });
      for (const n of p.nodes)
        out.push({ key: `n:${p.id}/${n.id}`, kind: 'node', label: n.label, sub: `role in ${p.name} · ${n.sessions.length} session${n.sessions.length === 1 ? '' : 's'}`, text: `${n.label} ${p.name}`, project: p, node: n });
    }
    for (const h of app.history) {
      if (openIds.has(h.id) || isEarlier(h.id)) continue;
      const l = linkOf(h.id);
      out.push({
        key: `c:${h.id}`, kind: 'chat', sessionId: h.id, cwd: h.cwd ?? l?.project.root,
        label: h.title, sub: `${l ? `${l.project.name} · ${l.node.label}` : 'unlinked'} · ${ago(h.lastAt)}`,
        text: `${h.title} ${l ? `${l.project.name} ${l.node.label}` : ''}`,
      });
    }
    return out;
  });

  const results = $derived(
    mode === 'jump'
      ? rankItems(items, query, 60)
      : hits.map((c) => {
          const l = linkOf(c.sessionId);
          const h = historyOf(c.sessionId);
          return { key: `s:${c.sessionId}`, kind: 'hit', sessionId: c.sessionId, cwd: h?.cwd ?? l?.project.root, label: sessionTitle(c.sessionId), sub: `${c.count} match${c.count === 1 ? '' : 'es'}${l ? ` · ${l.project.name} · ${l.node.label}` : ''}`, hits: c.hits };
        }),
  );

  // search inside chats: debounced, newest query wins
  let seq = 0;
  let timer;
  $effect(() => {
    if (mode !== 'search') return;
    const q = query.trim();
    clearTimeout(timer);
    if (q.length < 2) {
      hits = [];
      return;
    }
    const mine = ++seq;
    searching = true;
    timer = setTimeout(async () => {
      try {
        const r = await invoke('search_chats', { query: q });
        if (mine === seq) hits = r;
      } catch (e) {
        toast(e, true);
      } finally {
        if (mine === seq) searching = false;
      }
    }, 300);
  });

  $effect(() => {
    results.length;
    if (sel >= results.length) sel = Math.max(0, results.length - 1);
  });

  // small preview of the highlighted chat
  let pseq = 0;
  $effect(() => {
    const it = results[sel];
    const id = it?.sessionId;
    preview = [];
    if (!id || !historyOf(id)) return;
    const mine = ++pseq;
    const t = setTimeout(() => {
      invoke('chat_preview', { sessionId: id, limit: 6 })
        .then((m) => mine === pseq && (preview = m))
        .catch(() => {});
    }, 120);
    return () => clearTimeout(t);
  });

  function close() {
    app.switcher = null;
  }

  function act(it) {
    if (!it) return;
    close();
    if (it.kind === 'project') openProject(it.project.id);
    else if (it.kind === 'node') selectRole(it.project, it.node, { open: true });
    else openSession(it.sessionId, it.cwd);
  }

  function key(e) {
    if (e.key === 'Escape') return close();
    if (e.key === 'ArrowDown') sel = Math.min(results.length - 1, sel + 1);
    else if (e.key === 'ArrowUp') sel = Math.max(0, sel - 1);
    else if (e.key === 'Enter') act(results[sel]); else if (e.key === 'Tab') {
      app.switcher = { mode: mode === 'jump' ? 'search' : 'jump' };
      sel = 0;
      queueMicrotask(() => inputEl?.focus());
    } else return;
    e.preventDefault();
    queueMicrotask(() => listEl?.querySelector('.sel')?.scrollIntoView({ block: 'nearest' }));
  }

  const icon = { tab: '▣', project: '◆', node: '●', chat: '›', hit: '⌕' };
  function mark(snippet, at) {
    const ch = [...snippet];
    return { pre: ch.slice(0, at[0]).join(''), hit: ch.slice(at[0], at[1]).join(''), post: ch.slice(at[1]).join('') };
  }
</script>

{#if sw}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={close}>
    <div class="box" onclick={(e) => e.stopPropagation()} onkeydown={key} role="dialog" tabindex="-1">
      <div class="modes">
        <button class:on={mode === 'jump'} onclick={() => (app.switcher = { mode: 'jump' })}>Jump to</button>
        <button class:on={mode === 'search'} onclick={() => (app.switcher = { mode: 'search' })}>Search inside sessions</button>
        <span class="hint">Tab switches · ↑↓ · Enter opens · Esc</span>
      </div>
      <input
        bind:this={inputEl}
        bind:value={query}
        placeholder={mode === 'jump' ? 'Project, role or session name…' : 'Words said in any session… (2+ letters)'}
      />
      <div class="body">
        <div class="list" bind:this={listEl}>
          {#each results as it, i (it.key)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="item" class:sel={i === sel} onmouseenter={() => (sel = i)} onclick={() => act(it)}>
              <span class="ic">{icon[it.kind]}</span>
              <span class="txt">
                <span class="label">
                  {#if it.sessionId && liveOf(it.sessionId)}<span class="dot live"></span>{/if}
                  {it.label}
                </span>
                <span class="sub">{it.sub}</span>
                {#if it.hits}
                  {#each it.hits as h, j (j)}
                    {@const m = mark(h.snippet, h.at)}
                    <span class="snip"><b>{h.role === 'user' ? 'You' : 'Claude'}:</b> {m.pre}<mark>{m.hit}</mark>{m.post}</span>
                  {/each}
                {/if}
              </span>
            </div>
          {/each}
          {#if mode === 'search' && searching}<p class="muted">Searching…</p>{/if}
          {#if !results.length && !searching}
            <p class="muted">{mode === 'search' && query.trim().length < 2 ? 'Type at least 2 letters.' : 'Nothing found.'}</p>
          {/if}
        </div>
        <div class="peek">
          {#if preview.length}
            {#each preview as m, i (i)}
              <div class="pm {m.role}">{m.role === 'tool' ? '⚙ ' : m.role === 'user' ? 'You: ' : ''}{m.text}</div>
            {/each}
          {:else}
            <div class="shortcuts">
              {#each SHORTCUTS as [k, d] (k)}<div><kbd>{k}</kbd> {d}</div>{/each}
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.45);
    z-index: 60;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 8vh;
  }
  .box {
    width: min(920px, calc(100vw - 32px));
    max-height: 78vh;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--r-m);
    box-shadow: 0 16px 48px rgb(0 0 0 / 0.45);
    overflow: hidden;
  }
  .modes {
    display: flex;
    gap: 4px;
    align-items: center;
    padding: 8px 10px 0;
  }
  .modes button {
    padding: 4px 10px;
    border-radius: var(--r-s);
    color: var(--muted);
  }
  .modes button.on {
    background: var(--hover);
    color: var(--fg);
    font-weight: 600;
  }
  .hint {
    margin-left: auto;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  input {
    margin: 8px 10px;
    font-size: var(--t-l);
    padding: 8px 10px;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    min-height: 0;
    flex: 1;
    border-top: 1px solid var(--line);
  }
  .list {
    overflow-y: auto;
    padding: 4px;
    max-height: 60vh;
  }
  .item {
    display: flex;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--r-s);
    cursor: pointer;
  }
  .item.sel {
    background: var(--hover);
    outline: 1px solid var(--accent);
  }
  .ic {
    width: 18px;
    text-align: center;
    color: var(--muted);
    flex: none;
  }
  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .snip {
    font-size: var(--t-s);
    color: var(--muted);
    margin-top: 2px;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  mark {
    background: var(--accent-soft);
    color: var(--fg);
    border-radius: 2px;
  }
  .peek {
    border-left: 1px solid var(--line);
    padding: 8px 10px;
    overflow-y: auto;
    max-height: 60vh;
    font-size: var(--t-s);
  }
  .pm {
    margin-bottom: 6px;
    white-space: pre-wrap;
    word-break: break-word;
    display: -webkit-box;
    -webkit-line-clamp: 6;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .pm.tool {
    color: var(--muted);
    font-family: monospace;
    font-size: var(--t-xs);
  }
  .pm.user {
    font-weight: 600;
  }
  .shortcuts div {
    margin-bottom: 5px;
    color: var(--muted);
  }
  kbd {
    font: var(--t-xs) monospace;
    color: var(--fg);
    border: 1px solid var(--line);
    border-radius: var(--r-s);
    padding: 1px 4px;
  }
  .muted {
    color: var(--muted);
    padding: 8px;
  }
</style>
