<script>
  import { baseName, trimFolder } from './logic.js';
  // "New chat" (1.5): start a session in any folder — no project needed. Folder, model, effort, permission
  // mode, view, optional extra instructions / folders / name, and an optional first message.
  import { tick, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { app, startLooseChat, newChatDefaults, recentFolders, toast, currentTab } from './state.svelte.js';
  import { setupItems, providerModels, tildePath } from './logic.js';
  import Pick from './Pick.svelte';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';

  let cwd = $state('');
  let model = $state('');
  let effort = $state('');
  let mode = $state('');
  let provider = $state(''); // '' = Claude (your account)
  let view = $state('chat');
  let name = $state('');
  let system = $state('');
  let addDirs = $state([]);
  let first = $state('');
  let more = $state(false);
  let busy = $state(false);
  let folderOk = $state(true);
  let firstEl = $state(null);
  let files = $state([]);
  let recent = $state([]);
  let where = $state('tab'); // 'tab' | 'beside'
  let roleId = $state(''); // '' = a free chat; else a role of the project the sheet was opened from

  // fill in from the last time whenever the sheet opens
  // (only app.newChat is tracked: the session list refreshes every few seconds and must not reset the form)
  $effect(() => {
    const req = app.newChat;
    if (req) untrack(() => fill(req));
  });
  function fill(req) {
    const d = newChatDefaults();
    cwd = req.cwd ?? d.cwd ?? app.home;
    model = d.model ?? '';
    effort = d.effort ?? '';
    mode = d.mode ?? '';
    provider = app.providers.some((p) => p.id === (req.opts?.provider ?? d.provider)) ? (req.opts?.provider ?? d.provider) : '';
    view = d.view ?? app.sessionView;
    name = system = '';
    first = req.first ?? '';
    files = req.files ?? [];
    if (req.opts) ({ model = model, effort = effort, mode = mode } = { model: req.opts.model ?? model, effort: req.opts.effort ?? effort, mode: req.opts.mode ?? mode });
    where = req.where ?? d.where ?? 'tab';
    roleId = '';
    addDirs = [];
    more = false;
    busy = false;
    recent = recentFolders();
    tick().then(() => firstEl?.focus());
    // a remembered folder that no longer exists → home
    (async () => {
      try {
        const i = await invoke('file_info', { path: cwd || '/' });
        if (!req.cwd && (!cwd || !(i.exists && i.isDir))) cwd = app.home || (await invoke('home_dir'));
      } catch {}
    })();
  }

  // does the folder exist? (checked as you type, quietly)
  let checkSeq = 0;
  $effect(() => {
    const path = cwd.trim();
    const n = ++checkSeq;
    if (!path) return void (folderOk = false);
    invoke('file_info', { path }).then((i) => n === checkSeq && (folderOk = i.exists && i.isDir), () => {});
  });

  const prov = $derived(app.providers.find((p) => p.id === provider) ?? null);
  const items = $derived(setupItems(prov ? providerModels(prov) : app.models, model));
  const provItems = $derived([{ value: '', label: 'Claude (your account)' }, ...app.providers.map((p) => ({ value: p.id, label: p.name, hint: p.kind }))]);
  function pickProvider(v) {
    provider = v;
    model = app.providers.find((p) => p.id === v)?.defaultModel ?? '';
    effort = '';
  }
  const models = $derived(items.models);
  const effortItems = $derived(items.efforts);
  const modeItems = $derived(items.modes);
  const modelLabel = $derived(items.modelLabel);
  const modeLabel = $derived(modeItems.find((m) => m.value === mode)?.label ?? 'Ask');
  const modeTone = $derived(mode === 'bypassPermissions' ? 'bad' : mode === 'plan' ? 'warn' : mode ? 'good' : '');
  const project = $derived(app.newChat?.projectId ? app.projects.find((p) => p.id === app.newChat.projectId) ?? null : null);
  const haveCurrent = $derived(!!currentTab());
  const inRole = $derived(!!project && !!roleId);

  async function browse() {
    const f = await invoke('pick_folder');
    if (f) cwd = f;
  }
  async function addDir() {
    const f = await invoke('pick_folder');
    if (f && !addDirs.includes(f)) addDirs = [...addDirs, f];
  }
  async function start() {
    if (busy) return;
    if (!folderOk) return toast('Pick a folder that exists.', true);
    busy = true;
    try {
      await startLooseChat({ cwd, name, system, first, files, view, where: haveCurrent ? where : 'tab', opts: { model, effort: prov ? '' : effort, mode, addDirs }, provider, role: inRole ? { projectId: project.id, nodeId: roleId } : null });
    } catch (e) {
      toast(e, true);
    } finally {
      busy = false;
    }
  }
  const close = () => (app.newChat = null);
  function onKey(e) {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
  function firstKey(e) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      start();
    }
  }
</script>

{#if app.newChat}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={close}>
    <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="nc-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={onKey}>
      <header>
        <Icon name="chat" size={16} />
        <h3 id="nc-title">New chat</h3>
        <span class="muted small">no project needed — you can link it to a role later</span>
        <span class="spacer"></span>
        <button class="icon sm" aria-label="Close" onclick={close}><Icon name="close" size={13} /></button>
      </header>

      {#if !inRole}
      <div class="row">
        <label class="lab" for="nc-folder">Folder</label>
        <div class="grow">
          <div class="folder" class:bad={!folderOk}>
            <input id="nc-folder" class="mono" bind:value={cwd} spellcheck="false" placeholder="/path/to/folder" />
            <button class="btn small ghost" onclick={browse} title="Choose a folder"><Icon name="folder" size={13} /> Browse…</button>
          </div>
          {#if !folderOk && cwd.trim()}<span class="err small">This folder doesn't exist.</span>{/if}
          {#if recent.length}
            <div class="recent" aria-label="Recent folders">
              {#each recent as f (f)}
                <button class="chip" class:on={f === trimFolder(cwd.trim())} title={f} onclick={() => (cwd = f)}>{f === app.home ? '~ (home)' : (baseName(f) || f)}</button>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      {/if}

      {#if project}
        <div class="row">
          <label class="lab" for="nc-role">Start in</label>
          <div class="grow">
            <select id="nc-role" bind:value={roleId}>
              <option value="">A free chat in {project.name}'s folder</option>
              {#each project.nodes as n (n.id)}<option value={n.id}>Role: {n.label}</option>{/each}
            </select>
            {#if inRole}<span class="muted small">A role chat uses the role's instructions, model and handoffs.</span>{/if}
          </div>
        </div>
      {/if}

      {#if !inRole}
      <div class="row">
        <span class="lab">Setup</span>
        <div class="grow picks">
          {#if app.providers.length}<Pick down label={prov ? prov.name : 'Claude'} title="Which AI runs this chat" items={provItems} value={provider} onpick={pickProvider} />{/if}
          <Pick down label={modelLabel} title="Model" items={models} value={model} onpick={(v) => (model = v)} />
          {#if !prov}<Pick down label={`Effort: ${effort || 'default'}`} title="Effort — how much it thinks" items={effortItems} value={effort} onpick={(v) => (effort = v)} />{/if}
          <Pick down label={modeLabel} title="Permissions — what it may do without asking" items={modeItems} value={mode} tone={modeTone} onpick={(v) => (mode = v)} />
          <div class="seg" use:slide role="group" aria-label="Open as">
            <button class:on={view === 'chat'} onclick={() => (view = 'chat')}>Chat</button>
            <button class:on={view === 'terminal'} onclick={() => (view = 'terminal')}>Terminal</button>
          </div>
        </div>
      </div>

      {/if}

      {#if haveCurrent && !inRole}
        <div class="row">
          <span class="lab">Open</span>
          <div class="seg" use:slide role="group" aria-label="Where it opens">
            <button class:on={where === 'tab'} onclick={() => (where = 'tab')}>New tab</button>
            <button class:on={where === 'beside'} onclick={() => (where = 'beside')} title="Split the screen: the new chat next to the one you're in">Beside this one</button>
          </div>
        </div>
      {/if}

      {#if !inRole}
      <button class="more" aria-expanded={more} onclick={() => (more = !more)}>
        <Icon name={more ? 'down' : 'right'} size={12} stroke={2} /> More
        <span class="muted small">instructions, extra folders, name</span>
      </button>
      {#if more}
        <div class="more-body">
          <label class="col">
            <span class="small muted">Extra instructions (added to its system prompt)</span>
            <textarea rows="3" bind:value={system} placeholder="e.g. Answer briefly. Never touch files outside src/."></textarea>
          </label>
          <div class="col">
            <span class="small muted">Other folders it may read and change</span>
            <div class="dirs">
              {#each addDirs as d (d)}
                <span class="chip mono" title={d}>{tildePath(d, app.home)}<button aria-label="Remove {d}" onclick={() => (addDirs = addDirs.filter((x) => x !== d))}><Icon name="close" size={9} stroke={2} /></button></span>
              {/each}
              <button class="btn small ghost" onclick={addDir}><Icon name="plus" size={12} /> Add folder</button>
            </div>
          </div>
          <label class="col">
            <span class="small muted">Chat name (optional — otherwise the folder name)</span>
            <input bind:value={name} placeholder="e.g. Tax notes" />
          </label>
        </div>
      {/if}

      {/if}

      {#if files.length}
        <div class="dirs">{#each files as f (f)}<span class="chip mono" title={f}>{baseName(f)}</span>{/each}</div>
      {/if}
      <label class="col firstmsg">
        <span class="small muted">First message (optional)</span>
        <textarea bind:this={firstEl} rows="3" bind:value={first} onkeydown={firstKey} placeholder="What do you want to work on?"></textarea>
      </label>

      <footer>
        <span class="muted small">Enter starts · Shift+Enter new line · Esc closes</span>
        <span class="spacer"></span>
        <button class="btn" onclick={close}>Cancel</button>
        <button class="btn primary" disabled={busy || !folderOk} onclick={start}><Icon name="play" size={12} /> Start chat</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    display: grid;
    place-items: center;
    z-index: 45; /* under Modal (50): the "trust this folder?" question shows on top */
  }
  .sheet {
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100vh - 40px);
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 18px 16px;
    border-radius: var(--r-l);
    background: var(--panel, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--line-2));
    box-shadow: 0 18px 60px rgb(0 0 0 / 0.5);
  }
  header {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--accent-fg);
  }
  h3 {
    margin: 0;
    font-size: var(--t-l);
    color: var(--fg);
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .lab {
    width: 52px;
    flex: none;
    padding-top: 7px;
    font-size: var(--t-s);
    color: var(--muted);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .folder {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .folder input {
    flex: 1;
    min-width: 0;
    font-size: var(--t-m);
  }
  .folder.bad input {
    border-color: var(--err);
  }
  .recent,
  .dirs {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 7px;
    align-items: center;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 220px;
    padding: 3px 9px;
    border-radius: var(--r-pill);
    font-size: var(--t-s);
    color: var(--fg-2);
    background: var(--surface-3);
    border: 1px solid var(--line-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button.chip:hover {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--line-2));
  }
  .chip.on {
    color: var(--fg);
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, var(--surface));
  }
  .chip button {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .picks {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    align-items: center;
  }
  .more {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    align-self: flex-start;
    font-size: var(--t-m);
    color: var(--fg-2);
  }
  .more-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r-m);
    background: var(--surface-2);
    border: 1px solid var(--line);
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  textarea {
    resize: vertical;
    font: var(--t-m)/1.5 var(--sans);
    min-height: 54px;
  }
  .firstmsg textarea {
    min-height: 64px;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 2px;
  }
  .small {
    font-size: var(--t-s);
  }
  .muted {
    color: var(--muted);
  }
  .err {
    color: var(--err);
  }
</style>
