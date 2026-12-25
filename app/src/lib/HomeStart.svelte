<script>
  import { baseName } from './logic.js';
  // Home hero: a heading and a message box that starts a chat right here (folder, model, effort and mode
  // picked beside it). The crew working under it is optional (Settings › Home).
  import { invoke } from '@tauri-apps/api/core';
  import { app, startLooseChat, newChatDefaults, recentFolders, openNewChat, toast, pref, setPref } from './state.svelte.js';
  import { planCrew, stopPlanning, startCrew } from './crew.svelte.js';
  import { STARTERS } from './crews.js';
  import CrewPlan from './CrewPlan.svelte';
  import { slide } from './motion.js';
  import { describeChat, setupItems, providerModels, tildePath, trimFolder, plural } from './logic.js';
  import Pick from './Pick.svelte';
  import ChatSettings from './ChatSettings.svelte';
  import MicButton from './MicButton.svelte';
  import { voice } from './voice.svelte.js';
  import { insertSpoken } from './speech.js';
  import Icon from './Icon.svelte';
  import CrewScene from './CrewScene.svelte';

  let { animate = false } = $props();

  // ---------- the box
  const d0 = newChatDefaults();
  let cwd = $state(d0.cwd || app.home);
  let model = $state(d0.model ?? '');
  let effort = $state(d0.effort ?? '');
  let mode = $state(d0.mode ?? '');
  let provider = $state(app.providers.some((p) => p.id === d0.provider) ? d0.provider : '');
  let text = $state('');
  let files = $state([]);
  let busy = $state(false);
  let input = $state(null);

  // ---------- one chat, or a crew
  let kind = $state(app.crewDraft ? 'crew' : pref('homeKind', 'chat'));
  let planning = $state(false);
  $effect(() => {
    if (app.crewDraft) kind = 'crew'; // "Use" on the Crews page
  });
  function setKind(k) {
    kind = k;
    setPref('homeKind', k);
    if (k === 'chat') app.crewDraft = null;
    input?.focus();
  }
  // a crew works in a project: a real folder, not the whole home folder
  const inHome = $derived(!cwd || trimFolder(cwd) === app.home);
  const already = $derived(app.projects.find((p) => p.root === trimFolder(cwd)));
  const missing = $derived(!text.trim() ? 'Write above what the crew should do.' : inHome ? 'Choose a folder for the project first.' : '');
  async function plan() {
    if (!text.trim() || planning) return;
    if (inHome) await pickFolder('__browse');
    if (inHome) return;
    planning = true;
    try {
      const d = await planCrew(text, cwd);
      if (planning) app.crewDraft = d;
    } catch (e) {
      if (planning) toast(e instanceof Error ? e.message : e, true);
    } finally {
      planning = false;
    }
  }
  function stopPlan() {
    planning = false;
    stopPlanning();
  }
  async function start() {
    busy = true;
    try {
      if (await startCrew(app.crewDraft, { text, files, cwd })) (text = ''), (files = []);
    } catch (e) {
      if (e instanceof Error) toast(e.message, true);
    } finally {
      busy = false;
    }
  }

  // a remembered folder that no longer exists (deleted, drive unplugged) → home
  (async () => {
    try {
      const i = await invoke('file_info', { path: cwd || '/' });
      if (!cwd || !(i.exists && i.isDir)) cwd = app.home || (await invoke('home_dir'));
    } catch {}
  })();

  const prov = $derived(app.providers.find((p) => p.id === provider) ?? null);
  const items = $derived(setupItems(prov ? providerModels(prov) : app.models, model));
  const provItems = $derived([{ value: '', label: 'Claude (your account)' }, ...app.providers.map((p) => ({ value: p.id, label: p.name, hint: p.kind }))]);
  function pickProvider(v) {
    provider = v;
    model = app.providers.find((p) => p.id === v)?.defaultModel ?? '';
    effort = '';
  }
  const segments = $derived(describeChat({ model: items.modelLabel === 'Default' ? 'Default model' : items.modelLabel, provider: prov?.name, effort: prov ? '' : effort, mode: mode || app.permMode }));
  const sections = $derived([
    ...(app.providers.length ? [{ key: 'provider', label: 'Runs on', value: provider, items: provItems, onpick: pickProvider }] : []),
    { key: 'model', label: 'Model', value: model, items: items.models, onpick: (v) => (model = v) },
    ...(prov ? [] : [{ key: 'effort', label: 'Effort', value: effort, items: items.efforts, onpick: (v) => (effort = v) }]),
    { key: 'mode', label: 'Permissions', value: mode, items: items.modes, onpick: (v) => (mode = v) },
  ]);
  const folders = $derived.by(() => {
    // a crew works in a project's folder
    if (kind === 'crew') return [{ value: '__browse', label: 'Choose or make a folder…' }, ...app.projects.filter((p) => !p.error).map((p) => ({ value: p.root, label: p.name, hint: tildePath(p.root, app.home) })), ...(cwd && !inHome && !already ? [{ value: cwd, label: baseName(cwd), hint: tildePath(cwd, app.home) }] : [])];
    const list = recentFolders();
    if (cwd && !list.includes(cwd)) list.unshift(cwd);
    return [...list.map((f) => ({ value: f, label: f === app.home ? '~ (home)' : tildePath(f, app.home), hint: f })), { value: '__browse', label: 'Choose another folder…' }];
  });
  const folderLabel = $derived(cwd === app.home ? '~ (home)' : (baseName(cwd) || cwd));

  async function pickFolder(v) {
    if (v !== '__browse') return (cwd = v);
    const f = await invoke('pick_folder');
    if (f) cwd = f;
  }
  async function attach() {
    try {
      const f = await invoke('pick_files');
      files = [...files, ...f.filter((x) => !files.includes(x))];
    } catch (e) {
      toast(e, true);
    }
  }
  const canGo = $derived((text.trim() || files.length) && !busy);
  async function go() {
    if (!canGo) return;
    busy = true;
    try {
      const ok = await startLooseChat({ cwd, first: text, files, view: d0.view ?? app.sessionView, where: 'tab', opts: { model, effort: prov ? '' : effort, mode }, provider });
      if (ok) {
        text = '';
        files = [];
      }
    } catch (e) {
      toast(e, true);
    } finally {
      busy = false;
    }
  }
  function onKey(e) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      if (kind === 'chat') go();
      else if (!app.crewDraft) plan();
    }
  }
  function spoken(t) {
    const next = insertSpoken(text, t, input?.selectionStart ?? text.length, input?.selectionEnd ?? text.length);
    text = next.text;
    setTimeout(() => (input?.focus(), input?.setSelectionRange(next.pos, next.pos)));
  }
  const more = () => openNewChat(cwd, { first: text, files, opts: { model, effort, mode, provider } });
</script>

<section class="hero" class:crew={animate} aria-label="Start a chat">
  <div class="inner">
    <h2>What are we working on?</h2>

    <div class="box">
      <label class="sr" for="home-msg">Message</label>
      <textarea id="home-msg" bind:this={input} bind:value={text} onkeydown={onKey} rows="2" placeholder={kind === 'chat' ? 'Describe a task to start a new chat…' : app.crewDraft ? `What should “${app.crewDraft.crew.name}” do?` : 'Describe what you want to get done. Claude suggests a crew for it…'}></textarea>
      {#if files.length}
        <div class="files">
          {#each files as f (f)}
            <span class="chip mono" title={f}>{baseName(f)}<button aria-label="Remove {f}" onclick={() => (files = files.filter((x) => x !== f))}><Icon name="close" size={9} stroke={2} /></button></span>
          {/each}
        </div>
      {/if}
      <div class="bar">
        <button class="icon" title="Add files or photos" aria-label="Add files or photos" onclick={attach}><Icon name="plus" size={18} /></button>
        <div class="seg quiet kind" use:slide role="group" aria-label="One chat or a crew">
          <button class:on={kind === 'chat'} aria-pressed={kind === 'chat'} onclick={() => setKind('chat')}>One chat</button>
          <button class:on={kind === 'crew'} aria-pressed={kind === 'crew'} title="Several Claudes with their own jobs, working together in one folder" onclick={() => setKind('crew')}>Crew</button>
        </div>
        <Pick down label={kind === 'crew' && inHome ? 'Choose a folder' : folderLabel} title={cwd} items={folders} value={cwd} onpick={pickFolder} />
        {#if kind === 'chat'}<ChatSettings {segments} {sections} down hasExtra>
          {#snippet extra()}<button class="btn small ghost" onclick={more}>Instructions, name, extra folders…</button>{/snippet}
        </ChatSettings>{/if}
        <span class="spacer"></span>
        <MicButton id="home" ontext={spoken} down />
        {#if kind === 'crew'}
          {#if planning}<button class="btn" onclick={stopPlan}>Stop</button>
          {:else if !app.crewDraft}<button class="btn primary" disabled={!text.trim()} onclick={plan}>Plan my crew</button>
          {:else if app.crewDraft.from === 'plan'}<button class="btn" disabled={!text.trim() || busy} onclick={plan}>Plan again</button>{/if}
        {:else if voice.phase === 'off' || voice.owner !== 'home'}<button class="btn primary go" disabled={!canGo} onclick={go} title="Start the chat (Enter)" aria-label="Start the chat"><Icon name="send" size={17} /></button>{/if}
      </div>
    </div>
    {#if kind === 'crew'}
      {#if planning}
        <p class="wait" role="status"><span class="dot working"></span> Claude is putting a crew together…</p>
      {:else if app.crewDraft}
        <CrewPlan onstart={start} {busy} canStart={!missing} why={missing} note={already?.nodes.length ? `Joins “${already.name}”, next to the ${plural(already.nodes.length, 'role')} it has.` : ''} />
      {:else}
        <p class="or">or take one: {#each STARTERS.slice(0, 4) as s (s.id)}<button onclick={() => (app.crewDraft = { crew: s, ...pref('crewWay', { way: 'alone', daily: 300_000 }), from: 'crew' })}>{s.name}</button>{/each}</p>
      {/if}
    {/if}
  </div>
  {#if animate && !app.crewDraft}<CrewScene />{/if}
</section>

<style>
  .hero {
    container-type: inline-size;
    position: relative;
    flex: none;
    z-index: 2;
  }
  .inner {
    position: relative;
    max-width: 820px;
    margin: 0 auto;
    padding: 44px 24px 30px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
  }
  .crew .inner {
    padding-bottom: 18px; /* the crew sits right under the box */
  }
  .kind button {
    min-height: 24px;
    padding: 1px 12px;
  }
  .kind {
    background: var(--surface);
  }
  .wait {
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 0;
    color: var(--fg-2);
  }
  .or {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 7px;
    margin: 0;
    color: var(--muted);
  }
  .or button {
    padding: 4px 12px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line-2);
    color: var(--fg-2);
  }
  .or button:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .go {
    padding: 0 11px;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    font: var(--head-w) var(--t-hero)/1.2 var(--head);
    text-align: center;
    color: var(--fg);
  }
  .box {
    width: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 14px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line);
    transition: border-color 0.15s;
  }
  .box:focus-within {
    border-color: var(--muted);
  }
  textarea {
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    font: var(--t-l)/1.5 var(--sans);
    min-height: 44px;
    max-height: 160px;
    padding: 2px 8px;
  }
  .bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 7px;
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 220px;
    padding: 2px 8px;
    border-radius: var(--r-pill);
    font-size: var(--t-s);
    background: var(--surface-3);
    border: 1px solid var(--line-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip button {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  @media (max-height: 760px) {
    h2 {
      font-size: var(--t-xl);
    }
    .inner {
      padding: 22px 24px 18px;
      gap: 12px;
    }
  }
</style>
