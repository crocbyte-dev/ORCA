<script>
  // Settings as a page: every app option in one place, grouped like a system settings window.
  import { untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import {
    app, setSetting, cacheWeight, setPref, setBudgetAware, toast, trustMode, autoTalkDefaults, setAutoTalkDefaults,
    shownTheme, toggleSidebar, ask, refreshAccount, refreshClaudeInfo, refreshProviders, claudeUpdateAvailable,
    setShare, syncShare, resolveShare, refreshHistory, sessionTitle,
  } from './state.svelte.js';
  import { SHORTCUTS, THEMES, fmtTokens, parseTokens, AUTOTALK, MAX_TEAM, PERM_MODES, PROVIDER_PRESETS, isWinPath, plural, FONTS, TEXT_SIZES } from './logic.js';
  import Icon from './Icon.svelte';
  import Wordmark from './Wordmark.svelte';
  import Face from './Face.svelte';
  import { voice, checkVoice, downloadVoice, stopVoiceDownload, removeVoice } from './voice.svelte.js';
  import { megabytes } from './speech.js';
  if (voice.ready === null) checkVoice();
  import { slide } from './motion.js';
  import PhoneSettings from './PhoneSettings.svelte';

  // nav entry -> the cards it shows. Anything opened by its own name (openSettings('tokens')) lands on its group.
  const sections = [
    ['general', 'General', 'palette', ['appearance', 'voice', 'keyboard']],
    ['claude', 'Claude & models', 'sparkle', ['account', 'sessions', 'providers']],
    ['phone', 'Phone & admin', 'phone', ['phone']],
    ['share', 'Both systems', 'disk', ['share']],
    ['limits', 'Limits & teams', 'team', ['tokens', 'autotalk']],
    ['about', 'Data & about', 'info', ['data', 'about']],
  ];
  const group = $derived(sections.find((g) => g[0] === app.settingsSection || g[3].includes(app.settingsSection)) ?? sections[0]);
  const on = (id) => group[3].includes(id);

  let claudePath = $state('');
  let weight = $state(cacheWeight());
  let trustSel = $state(trustMode());
  let rounds = $state('');
  let cap = $state('');
  let version = $state('');
  $effect(() => {
    untrack(() => {
      const d = autoTalkDefaults();
      rounds = String(d.maxRounds);
      cap = fmtTokens(d.tokenCap);
    });
    invoke('get_settings').then((s) => (claudePath = s.claudePath ?? '')).catch(() => {});
    getVersion().then((v) => (version = v)).catch(() => {});
  });

  // ---------- Claude account + live options
  let signing = $state(false);
  let refreshing = $state(false);
  $effect(() => {
    untrack(() => {
      refreshAccount();
      refreshProviders();
    });
  });
  async function signIn() {
    signing = true;
    try {
      await invoke('auth_login');
      toast('Finish signing in in your browser…');
      for (let i = 0; i < 90 && signing; i++) {
        await new Promise((r) => setTimeout(r, 2000));
        await refreshAccount();
        if (app.account?.loggedIn) break;
      }
      if (app.account?.loggedIn) {
        toast('Signed in.');
        refreshClaudeInfo(true);
      }
    } catch (e) {
      toast(e, true);
    } finally {
      signing = false;
    }
  }
  async function signOut() {
    const ok = await ask({ kind: 'confirm', title: 'Sign out of Claude?', message: 'Sessions already open keep running until they end; new ones need you to sign in again. This signs you out of Claude Code on this computer, in every app that uses it.', confirm: 'Sign out' });
    if (!ok) return;
    try {
      await invoke('auth_logout');
    } catch (e) {
      toast(e, true);
    }
    refreshAccount();
  }
  async function refreshOptions() {
    refreshing = true;
    if (await refreshClaudeInfo(true)) toast('Models and agents are up to date.');
    refreshing = false;
  }
  let updating = $state(false);
  async function updateClaude() {
    updating = true;
    try {
      const out = await invoke('claude_update');
      toast(out.split('\n').filter(Boolean).pop() || 'Updated.');
      await refreshClaudeInfo(true);
    } catch (e) {
      toast(`Update failed: ${e}`, true);
    }
    updating = false;
  }
  const planOf = (a) => a?.subscriptionType ?? a?.subscription ?? a?.plan ?? '';

  // ---------- other AI (providers)
  const blank = () => ({ id: '', name: '', kind: 'custom', baseUrl: '', apiKey: '', apiKeyEnv: '', modelsText: '', defaultModel: '', hasKey: false, note: '' });
  let form = $state(null);
  let probe = $state(null); // { ok, models, error }
  let testing = $state(false);
  let found = $state(null);
  function fromPreset(pr) {
    form = { ...blank(), kind: pr.kind, name: pr.name.replace(' (local)', ''), baseUrl: pr.baseUrl, apiKeyEnv: pr.keyHint, note: pr.note };
    probe = null;
  }
  function editProvider(p) {
    form = { ...blank(), ...p, apiKey: '', modelsText: (p.models ?? []).join('\n'), note: PROVIDER_PRESETS.find((x) => x.kind === p.kind)?.note ?? '' };
    probe = null;
  }
  async function testProvider() {
    testing = true;
    probe = await invoke('provider_probe', { baseUrl: form.baseUrl, kind: form.kind, apiKey: form.apiKey || null, id: form.id || null });
    testing = false;
    if (probe.ok && probe.models.length && !form.modelsText.trim()) {
      form.modelsText = probe.models.join('\n');
      form.defaultModel ||= probe.models[0];
    }
  }
  async function saveProvider() {
    const models = form.modelsText.split(/[\n,]/).map((m) => m.trim()).filter(Boolean);
    try {
      await invoke('provider_save', {
        provider: { id: form.id, name: form.name, kind: form.kind, baseUrl: form.baseUrl, apiKeyEnv: form.apiKeyEnv.trim(), models, defaultModel: form.defaultModel.trim() || models[0] || '' },
        apiKey: form.apiKey || null,
      });
      form = null;
      await refreshProviders();
      toast('Saved. Pick it under "New chat".');
    } catch (e) {
      toast(e, true);
    }
  }
  async function removeProvider(p) {
    const ok = await ask({ kind: 'confirm', title: `Remove ${p.name}?`, message: 'Its saved key is deleted from this computer. Chats that ran on it can no longer be reopened until you add it again.', confirm: 'Remove' });
    if (!ok) return;
    await invoke('provider_delete', { id: p.id }).catch((e) => toast(e, true));
    refreshProviders();
  }
  async function detectLocal() {
    found = await invoke('providers_detect').catch(() => []);
  }
  function useDetected(d) {
    const pr = PROVIDER_PRESETS.find((x) => x.kind === d.kind);
    fromPreset(pr);
    form.modelsText = d.models.join('\n');
    form.defaultModel = d.models[0] ?? '';
  }

  function setTrust(mode) {
    trustSel = mode;
    setPref('trustMode', mode);
  }
  // ---------- same chats on both systems
  let shareWait = $state(false);
  async function shareDo(f) {
    shareWait = true;
    try {
      await f();
    } catch {
      // already shown
    } finally {
      shareWait = false;
    }
  }
  const OS = { windows: 'Windows', linux: 'Linux', macos: 'macOS' };
  const shareLine = $derived.by(() => {
    const systems = [...new Set(app.share.systems)].map((s) => OS[s] ?? s);
    const n = app.share.report ? ` · ${plural(app.share.report.shared, 'chat')} shared` : '';
    return `${n} · used by ${systems.join(' and ') || 'this system'}${systems.length < 2 ? ' — now pick the same drive in Yeacrew on your other system' : ''}`;
  });
  const pickShare = () =>
    shareDo(async () => {
      const dir = await invoke('pick_folder');
      if (dir) await setShare(dir);
    });
  const shareNow = () =>
    shareDo(async () => {
      const r = await syncShare();
      if (!r) return;
      await refreshHistory();
      if (!r.conflicts.length && !r.errors.length) toast(r.sent || r.received ? `${r.received} received, ${r.sent} sent.` : 'Everything is up to date.');
    });
  async function saveClaude() {
    try {
      await invoke('set_settings', { settings: { claudePath: claudePath.trim() || null } });
      toast(claudePath.trim() ? 'Claude path saved — used for sessions started from now on.' : 'Using the automatic Claude path.');
    } catch (e) {
      toast(e, true);
    }
  }
  function saveAutoTalk() {
    const r = Math.max(1, Math.min(500, parseInt(rounds, 10) || AUTOTALK.maxRounds));
    const c = parseTokens(cap) ?? AUTOTALK.tokenCap;
    setAutoTalkDefaults(r, c);
    rounds = String(r);
    cap = fmtTokens(c);
    toast('Saved. Projects that never changed their own limits use these.');
  }
  const copy = (text) => navigator.clipboard?.writeText(text).then(() => toast('Copied.')).catch(() => {});
  let content = $state(null);
  const go = (id) => {
    app.settingsSection = id;
    if (content) content.scrollTop = 0;
  };
  const home = $derived(app.home || '~');
  async function setPermMode(v) {
    if (v === 'bypassPermissions') {
      const ok = await ask({ kind: 'confirm', title: 'Start every new session in Bypass?', message: 'Claude will run every command and edit without asking, in every project — including deleting files. Consider "Auto" instead: it still stops risky actions.', confirm: 'Use Bypass' });
      if (!ok) return;
    }
    setSetting('permMode', v);
  }
</script>

<section class="page">
  <nav class="toc" aria-label="Settings sections">
    <span class="cap pad">Settings</span>
    {#each sections as [id, name, icon] (id)}
      <button class="row" class:sel={group[0] === id} onclick={() => go(id)}><Icon name={icon} size={15} /> {name}</button>
    {/each}
  </nav>

  <div class="content" bind:this={content}>
    <div class="group" hidden={!on('appearance')}>
      <h2>Appearance</h2>
      <div class="card">
        <div class="field col">
          <span class="lab">Theme</span>
          <div class="themes" role="radiogroup" aria-label="Theme">
            <button role="radio" aria-checked={app.theme === 'system'} class="theme" class:on={app.theme === 'system'} onclick={() => setSetting('theme', 'system')}>
              <span class="prev split"><span style="background: #26232b"></span><span style="background: #ffffff"></span></span>
              <b>Follow system</b><span class="muted">Soft dark or Soft light</span>
            </button>
            {#each THEMES as t (t.id)}
              <button role="radio" aria-checked={app.theme === t.id} class="theme" class:on={app.theme === t.id} onclick={() => setSetting('theme', t.id)}>
                <span class="prev" style="background: {t.swatch[0]}">
                  <span class="pbar" style="background: {t.swatch[1]}"></span>
                  <span class="pdot" style="background: {t.swatch[2]}"></span>
                  <span class="pwin" style="background: {t.swatch[1]}"></span>
                </span>
                <b>{t.name}</b><span class="muted">{t.note}</span>
              </button>
            {/each}
          </div>
          <span class="hint">Showing {THEMES.find((t) => t.id === shownTheme())?.name}. Right-click a project, role or chat › Theme to give it its own colour or theme.</span>
        </div>
        <div class="field col">
          <span class="lab">Font</span>
          <div class="fonts" role="radiogroup" aria-label="Font">
            {#each FONTS as f (f.id)}
              <button role="radio" aria-checked={app.font === f.id} class="theme" class:on={app.font === f.id} onclick={() => setSetting('font', f.id)}>
                <span class="fh" style="font-family: {f.head}, sans-serif; font-weight: {f.weight}">{f.name}</span>
                <span class="fb" style="font-family: {f.body}, sans-serif">Ready to review 12 files</span>
                <span class="muted">{f.note}</span>
              </button>
            {/each}
          </div>
        </div>
        <div class="field">
          <span class="lab">Chat text size</span>
          <div class="seg" use:slide role="group" aria-label="Chat text size">
            {#each TEXT_SIZES as [v, name] (v)}<button class:on={app.textSize === v} aria-pressed={app.textSize === v} onclick={() => setSetting('textSize', v)}>{name}</button>{/each}
          </div>
        </div>
        <div class="field">
          <span class="lab">Terminal text size</span>
          <select value={app.termFont} onchange={(e) => setSetting('termFont', Number(e.currentTarget.value))}>
            {#each [11, 12, 13, 14, 15, 16, 18] as n (n)}<option value={n}>{n} px</option>{/each}
          </select>
        </div>
        <div class="field">
          <span class="lab">Show agents as</span>
          {#if app.faces !== 'dots'}<span class="cast">{#each ['Main', 'Test', 'Design'] as n (n)}<Face label={n} size={28} />{/each}</span>{/if}
          <div class="seg" use:slide role="group" aria-label="Show agents as">
            {#each [['chars', 'Characters'], ['letters', 'Letters'], ['dots', 'Dots only']] as [v, name] (v)}<button class:on={app.faces === v} aria-pressed={app.faces === v} onclick={() => setSetting('faces', v)}>{name}</button>{/each}
          </div>
        </div>
        <span class="hint pad2">Each role gets a character from its name. Change one, or use your own picture, in the details panel on the right, under Role.</span>
        <label class="field">
          <span class="grow"><span class="lab">Animations</span><br /><span class="hint">Sliding switches, moving characters, page changes. Off also when your system asks for reduced motion.</span></span>
          <input type="checkbox" checked={app.motion} onchange={(e) => setSetting('motion', e.currentTarget.checked)} />
        </label>
        <label class="field">
          <span class="lab">Message box on Home</span>
          <input type="checkbox" checked={app.homeHero} onchange={(e) => setSetting('homeHero', e.currentTarget.checked)} />
        </label>
        <label class="field">
          <span class="grow"><span class="lab">The crew at work under the message box</span><br /><span class="hint">Only moves while Home is on screen.</span></span>
          <input type="checkbox" disabled={!app.homeHero} checked={app.homeAnim} onchange={(e) => setSetting('homeAnim', e.currentTarget.checked)} />
        </label>
        <div class="field">
          <span class="lab">Projects on Home</span>
          <div class="seg" use:slide role="group" aria-label="Projects on Home">
            <button class:on={app.homeView !== 'map'} onclick={() => setSetting('homeView', 'cards')}>Cards</button>
            <button class:on={app.homeView === 'map'} onclick={() => setSetting('homeView', 'map')}>Map</button>
          </div>
        </div>
        <div class="field">
          <span class="lab">Talk</span>
          <div class="seg" use:slide role="group" aria-label="Talk">
            <button class:on={app.talkView !== 'lanes'} onclick={() => setSetting('talkView', 'time')}>Timeline</button>
            <button class:on={app.talkView === 'lanes'} onclick={() => setSetting('talkView', 'lanes')}>Lanes</button>
          </div>
        </div>
        <div class="field">
          <span class="lab">Sidebar</span>
          <div class="seg" use:slide>
            <button class:on={app.sidebar !== 'rail'} onclick={() => app.sidebar === 'rail' && toggleSidebar()}>Full</button>
            <button class:on={app.sidebar === 'rail'} onclick={() => app.sidebar !== 'rail' && toggleSidebar()}>Icons only</button>
          </div>
        </div>
      </div>
    </div>

    <div class="group" hidden={!on('account')}>
      <h2>Claude account</h2>
      <div class="card">
        <div class="field">
          <span class="lab">Signed in as</span>
          <span class="grow right">
            {#if app.account?.loggedIn}
              <b>{app.account.email ?? 'your Claude account'}</b>{#if planOf(app.account)} <span class="chip">{planOf(app.account)}</span>{/if}
            {:else if app.account}<span class="muted">not signed in</span>{:else}<span class="muted">checking…</span>{/if}
          </span>
          {#if app.account?.loggedIn}
            <button class="btn small" onclick={signOut}>Sign out</button>
          {:else}
            <button class="btn small primary" disabled={signing} onclick={signIn}>{signing ? 'Waiting for the browser…' : 'Sign in'}</button>
          {/if}
        </div>
        <span class="hint pad2">Yeacrew never sees or stores your login: signing in and out is Claude Code's own (<code>claude auth</code>). The sign-in page opens in your browser.</span>
        <div class="field">
          <span class="lab">Models</span>
          <span class="hint grow right">{app.models.length ? app.models.map((m) => m.displayName ?? m.value).join(' · ') : 'not loaded yet'}</span>
        </div>
        <div class="field">
          <span class="lab">Agent types</span>
          <span class="hint grow right">{app.agentTypes.length ? app.agentTypes.map((a) => a.name).join(' · ') : 'not loaded yet'}</span>
        </div>
        <div class="field">
          <span class="lab">Claude Code</span>
          <span class="hint grow right">{app.claudeInfo?.version || '—'}{#if claudeUpdateAvailable()} · <b class="warnt">{claudeUpdateAvailable()} is available</b>{:else if app.claudeInfo?.latest} · up to date{/if}</span>
          {#if claudeUpdateAvailable()}<button class="btn small primary" disabled={updating} onclick={updateClaude} title="Runs Claude Code's own `claude update`">{updating ? 'Updating…' : 'Update'}</button>{/if}
          <button class="btn small" disabled={refreshing} onclick={refreshOptions}>{refreshing ? 'Refreshing…' : 'Refresh'}</button>
        </div>
        <span class="hint pad2">The model and agent menus use what Claude Code itself reports, so new models appear without a Yeacrew update. It refreshes by itself about every six hours and costs no tokens.</span>
      </div>
    </div>

    <div class="group" hidden={!on('providers')}>
      <h2>Other AI</h2>
      <div class="card">
        <span class="hint pad2">Run a chat on a local model (Ollama, LM Studio) or another service instead of your Claude account. Claude Code is still the tool that reads files and runs commands; only the model behind it changes. It must support tool use, and results depend on the model — small local models are much weaker than Claude. Other vendors (OpenAI, Gemini…) work through a LiteLLM-style proxy. Your Claude account is never sent to these servers.</span>
        {#each app.providers as p (p.id)}
          <div class="field">
            <span class="grow"><b>{p.name}</b> <span class="muted small mono">{p.baseUrl}</span><br /><span class="hint">{p.models.length ? p.models.join(' · ') : 'no models listed'}{p.hasKey ? ' · key saved' : ''}</span></span>
            <button class="btn small" onclick={() => editProvider(p)}>Edit</button>
            <button class="btn small ghost" onclick={() => removeProvider(p)}>Remove</button>
          </div>
        {/each}
        {#if !form}
          <div class="field col">
            <span class="lab">Add</span>
            <div class="presets">
              {#each PROVIDER_PRESETS as pr (pr.kind)}<button class="btn small" onclick={() => fromPreset(pr)}>{pr.name}</button>{/each}
              <button class="btn small ghost" onclick={detectLocal}>Find local servers</button>
            </div>
            {#if found}
              {#if found.length}
                {#each found as d (d.kind)}<div class="between"><span>{d.name} is running — {d.models.length} model{d.models.length === 1 ? '' : 's'}</span><button class="btn small primary" onclick={() => useDetected(d)}>Add</button></div>{/each}
              {:else}<span class="hint">No Ollama or LM Studio server answered on this computer.</span>{/if}
            {/if}
          </div>
        {:else}
          <div class="field col pform">
            <label>Name <input bind:value={form.name} /></label>
            <label>Address <input class="mono" bind:value={form.baseUrl} placeholder="http://localhost:11434" spellcheck="false" /></label>
            <label>Key <input type="password" bind:value={form.apiKey} autocomplete="off" placeholder={form.hasKey ? 'saved — leave empty to keep it' : 'not needed for local servers'} />
              <span class="hint">Stored only in a file on this computer that you alone can read — or name an environment variable instead:</span></label>
            <label>Key from environment variable <input class="mono" bind:value={form.apiKeyEnv} placeholder="e.g. OPENROUTER_API_KEY" spellcheck="false" /></label>
            <label>Models (one per line) <textarea rows="3" bind:value={form.modelsText} spellcheck="false"></textarea></label>
            <label>Default model <input class="mono" bind:value={form.defaultModel} spellcheck="false" /></label>
            {#if form.note}<span class="hint">{form.note}</span>{/if}
            {#if probe}<span class={probe.ok ? 'ok small' : 'err small'}>{probe.ok ? `Connected — ${probe.models.length} model${probe.models.length === 1 ? '' : 's'} found.` : `Could not connect: ${probe.error}`}</span>{/if}
            <div class="between">
              <button class="btn small" disabled={testing || !form.baseUrl} onclick={testProvider}>{testing ? 'Testing…' : 'Test connection'}</button>
              <span><button class="btn small ghost" onclick={() => (form = null)}>Cancel</button> <button class="btn small primary" disabled={!form.name || !form.baseUrl} onclick={saveProvider}>Save</button></span>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <div class="group" hidden={!on('sessions')}>
      <h2>Sessions</h2>
      <div class="card">
        <div class="field">
          <span class="lab">Sessions open as</span>
          <div class="seg" use:slide>
            <button class:on={app.sessionView === 'chat'} onclick={() => setSetting('sessionView', 'chat')}>Chat</button>
            <button class:on={app.sessionView !== 'chat'} onclick={() => setSetting('sessionView', 'terminal')}>Terminal</button>
          </div>
        </div>
        <span class="hint pad2">Chat is Yeacrew's own view: formatted replies, tool cards with diffs, permission buttons, attachments, <code>/</code> commands and <code>@</code> files. Terminal is Claude Code itself. Each session can switch any time (Chat | Terminal in its bar).</span>
        <div class="field col">
          <span class="lab">Permissions — new sessions start in</span>
          {#each PERM_MODES as m (m.value)}
            <label class="radio"><input type="radio" name="permmode" checked={app.permMode === m.value} onchange={() => setPermMode(m.value)} /> <b>{m.label}</b> — {m.hint}</label>
          {/each}
          <span class="hint">Applies to sessions started or reopened from now on (chat and terminal). Each chat can still change it in its message box. "Auto" lets a safety check approve routine reads, edits and commands, and asks only about risky ones.</span>
        </div>
        <div class="field col">
          <span class="lab">Claude Code program</span>
          <div class="row2">
            <input class="grow" bind:value={claudePath} placeholder="automatic (~/.local/bin/claude, then PATH)" />
            <button class="btn" onclick={saveClaude}>Save</button>
          </div>
          <span class="hint">Full path to <code>claude</code>. Leave empty to find it automatically.</span>
        </div>
        <div class="field col">
          <span class="lab">When Claude asks "trust this folder?"</span>
          <label class="radio"><input type="radio" name="trust" checked={trustSel === 'auto'} onchange={() => setTrust('auto')} /> Answer Yes for my project folders and my home folder</label>
          <label class="radio"><input type="radio" name="trust" checked={trustSel === 'ask'} onchange={() => setTrust('ask')} /> Ask me every time</label>
          <span class="hint">Claude asks once per new folder, except your home folder ({home}), which it asks about on every start. Folders outside your projects always ask you.{trustSel === null ? ' Not decided yet — you will be asked the first time.' : ''}</span>
        </div>
        <div class="field">
          <span class="lab">Refresh every</span>
          <select value={app.pollMs} onchange={(e) => setSetting('pollMs', Number(e.currentTarget.value))}>
            <option value={1000}>1 s</option>
            <option value={3000}>3 s (default)</option>
            <option value={5000}>5 s</option>
            <option value={10000}>10 s</option>
          </select>
        </div>
        <span class="hint pad2">How often sessions, live status, handoffs, team posts and tokens are re-read.</span>
      </div>
    </div>

    {#if on('phone')}<PhoneSettings />{/if}

    <div class="group" hidden={!on('share')}>
      <h2>Both systems</h2>
      <div class="card">
        <div class="field">
          <span class="lab">Shared chats folder</span>
          <div class="row2">
            {#if app.share.dir}
              <button class="btn" disabled={shareWait || app.share.busy} onclick={shareNow}>{shareWait || app.share.busy ? 'Copying…' : 'Sync now'}</button>
              <button class="btn" disabled={shareWait} onclick={() => shareDo(() => setShare(null))}>Turn off</button>
            {/if}
            <button class="btn" disabled={shareWait} onclick={pickShare}>{app.share.dir ? 'Change…' : 'Choose a drive or folder…'}</button>
          </div>
        </div>
        {#if app.share.dir}
          <div class="field col">
            <span class="mono ellipsis" title={app.share.dir}>{app.share.dir}</span>
            <span class="hint">
              {#if !app.share.connected}
                <span class="err">Not connected — is the drive mounted?</span>
              {:else}
                <span class="ok">On</span>{shareLine}
              {/if}
            </span>
          </div>
        {/if}
        {#each app.share.report?.conflicts ?? [] as id (id)}
          <div class="field">
            <span class="lab ellipsis" title={id}>{sessionTitle(id)}</span>
            <div class="row2">
              <button class="btn" disabled={app.share.busy} onclick={() => shareDo(() => resolveShare(id, 'mine'))}>Keep this one</button>
              <button class="btn" disabled={app.share.busy} onclick={() => shareDo(() => resolveShare(id, 'shared'))}>Use the other one</button>
            </div>
          </div>
        {/each}
        <span class="hint pad2">For a computer with Windows and Linux: pick a drive that both can open, once on each system. Yeacrew keeps a copy of <b>every</b> Claude Code chat there and brings over what is new, at start, every 20 seconds and when you quit. Anyone who can read that drive can read the chats. A chat continued separately on both systems is never mixed: you pick a version here. A chat you delete stops being shared but stays on the other system. If a chat's folder does not exist on this system, the chat opens in your home folder.</span>
      </div>
    </div>

    <div class="group" hidden={!on('tokens')}>
      <h2>Tokens & budgets</h2>
      <div class="card">
        <div class="field">
          <span class="lab">Cache reads count as</span>
          <select value={weight} onchange={(e) => { weight = Number(e.currentTarget.value); setPref('cacheReadWeight', weight); }}>
            <option value={0.1}>10% (default)</option>
            <option value={0.25}>25%</option>
            <option value={1}>100%</option>
          </select>
        </div>
        <div class="field col">
          <span class="lab">Budget-aware projects</span>
          <span class="hint">Sessions of roles with a daily budget are told their budget when they start (in a team: each member its own), and get a one-line check message at 50 / 80 / 95 %.</span>
          {#each app.projects as p (p.id)}
            <label class="radio"><input type="checkbox" checked={!!p.budgetAware} onchange={(e) => setBudgetAware(p, e.currentTarget.checked)} /> {p.name}</label>
          {:else}
            <span class="hint">No projects yet.</span>
          {/each}
        </div>
        <span class="hint pad2">Daily budgets are set per role in the Inspector (Role › Daily budget). Your subscription's own limit is shared by every session.</span>
      </div>
    </div>

    <div class="group" hidden={!on('autotalk')}>
      <h2>Auto-talk & teams</h2>
      <div class="card">
        <div class="field col">
          <span class="lab">Default limits for auto-talk</span>
          <div class="row2">
            <label class="mini">Max rounds <input bind:value={rounds} inputmode="numeric" /></label>
            <label class="mini">Token cap <input bind:value={cap} placeholder="100k" /></label>
            <button class="btn" onclick={saveAutoTalk}>Save</button>
          </div>
          <span class="hint">A round is one automatic delivery — a handoff between roles or a team post. Auto-talk pauses at either limit; the bar on the Board resumes it. Each project can override these from that bar.</span>
        </div>
        <div class="field col">
          <span class="lab">Teams</span>
          <span class="hint">
            Any role can be a team of up to {MAX_TEAM} sessions (Inspector › Role › Team). Member 1 leads: it receives the role's handoffs,
            gives teammates tasks in the team channel, and writes the handoff when they're done. Members are woken by the lead's posts; the lead by
            anyone's. Read everything in a project's <b>Talk</b> view.
          </span>
        </div>
      </div>
    </div>

    <div class="group" hidden={!on('voice')}>
      <h2>Voice</h2>
      <div class="card">
        <div class="field">
          <span class="grow"><span class="lab">Talk instead of typing</span><br /><span class="hint">The microphone beside the message box. Works in 25 European languages and without internet; what you say never leaves this computer. It uses the microphone chosen in your system's sound settings.</span></span>
          {#if voice.down}
            <span class="nowrap">{Math.floor((voice.down.done / voice.down.total) * 100)}% of {megabytes(voice.down.total)}</span>
            <button class="btn small" onclick={stopVoiceDownload}>Pause</button>
          {:else if voice.ready}
            <span class="ok">Ready</span>
            <button class="btn small ghost" onclick={() => removeVoice().catch((e) => toast(e, true))}>Remove ({megabytes(voice.size)})</button>
          {:else}
            <button class="btn small primary" onclick={downloadVoice}>Download ({megabytes(voice.size)})</button>
          {/if}
        </div>
        {#if voice.error}<span class="hint pad2 err">{voice.error}</span>{/if}
        <label class="field">
          <span class="grow"><span class="lab">Tidy up what I say</span><br /><span class="hint">Takes out "um", "uh", "hmm" and words said twice by accident.</span></span>
          <input type="checkbox" checked={app.voiceTidy} onchange={(e) => setSetting('voiceTidy', e.currentTarget.checked)} />
        </label>
      </div>
    </div>

    <div class="group" hidden={!on('keyboard')}>
      <h2>Keyboard</h2>
      <div class="card">
        {#each SHORTCUTS as [k, d] (k)}<div class="field"><kbd>{k}</kbd><span class="hint grow">{d}</span></div>{/each}
        <span class="hint pad2">Every other key goes to the session you're typing in. Esc closes panels.</span>
      </div>
    </div>

    <div class="group" hidden={!on('data')}>
      <h2>Data & files</h2>
      <div class="card">
        {#each [['Project list', isWinPath(home) ? `${home}\\AppData\\Roaming\\agentic-sandbox\\projects.json` : `${home}/.config/agentic-sandbox/projects.json`], ['Claude Code sessions', `${home}/.claude/projects/`]] as [k, v] (k)}
          <div class="field"><span class="lab">{k}</span><button class="path mono ellipsis" title="Copy" onclick={() => copy(v)}>{v}</button></div>
        {/each}
        {#each app.projects as p (p.id)}
          <div class="field"><span class="lab ellipsis">{p.name}</span><button class="path mono ellipsis" title="Copy" onclick={() => copy(`${p.root}/.sandbox`)}>{p.root}/.sandbox</button></div>
        {/each}
        <span class="hint pad2">Each project keeps its roles, instructions, links, handoffs, team channels and notes in its own <code>.sandbox</code> folder — back that folder up with the project. Deleted sessions go to the system Trash.</span>
      </div>
    </div>

    <div class="group" hidden={!on('about')}>
      <h2>About</h2>
      <div class="card about">
        <span class="logo" aria-hidden="true"></span>
        <div>
          <span class="named"><Wordmark height={26} /> <span class="muted">{version}</span></span>
          <p class="hint">Your crew of AI agents — Claude Code sessions as roles and teams in a project, with handoffs, auto-talk and budgets. Runs locally; uses your own Claude Code login. No telemetry.</p>
        </div>
      </div>
      <div class="card about brand">
        <img class="cb" src={['daylight', 'soft-light'].includes(shownTheme()) ? '/crocbyte-dark.png' : '/crocbyte-light.png'} alt="Crocbyte" />
        <p class="hint grow">Made by <b>Crocbyte</b>. Free and open source under the MIT License. Built with Claude (Anthropic's AI), guided, designed and tested by Crocbyte.</p>
      </div>
      <div class="card licenses">
        <details>
          <summary>Licenses</summary>
          <p class="hint">Yeacrew is released under the <b>MIT License</b> — © 2026 Crocbyte. Yeacrew is not affiliated with or endorsed by Anthropic; “Claude” and “Claude Code” belong to Anthropic and are used only to say what Yeacrew works with. It is built on these open-source projects (full list with versions: <code>THIRD_PARTY_LICENSES.md</code> in the source):</p>
          <ul class="hint">
            <li>Tauri, Svelte, Vite, xterm.js, marked — MIT</li>
            <li>Mozilla pdf.js — Apache-2.0</li>
            <li>DOMPurify — Apache-2.0 or MPL-2.0</li>
            <li>Speech: NVIDIA Parakeet TDT 0.6b v3 (CC BY 4.0, ONNX version by k2-fsa), sherpa-onnx (Apache-2.0) and ONNX Runtime (MIT)</li>
            <li>Fonts (Bricolage Grotesque, Figtree, Nunito, Atkinson Hyperlegible Next, Funnel Display, Hanken Grotesk, Saira, IBM Plex Sans, Inter, JetBrains Mono) — SIL Open Font License 1.1</li>
            <li>Rust crates (serde, ureq, portable-pty, and more) — MIT, Apache-2.0, ISC, BSD, Unicode, Zlib, MPL-2.0</li>
          </ul>
        </details>
      </div>
    </div>
  </div>
</section>

<style>
  .named {
    display: flex;
    align-items: baseline;
    gap: 10px;
    color: var(--fg);
  }
  .page {
    height: 100%;
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    background: var(--bg);
  }
  .toc {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 18px 10px;
    border-right: 1px solid var(--line);
    background: var(--surface);
  }
  .pad {
    padding: 0 8px 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--r-m);
    color: var(--fg-2);
    text-align: left;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.sel {
    background: var(--selected);
    color: var(--fg);
  }
  .content {
    overflow-y: auto;
    padding: 22px 32px 60px;
  }
  .group {
    max-width: 760px;
    margin: 0 auto 26px;
  }
  h2 {
    font: var(--head-w) var(--t-xl)/1.3 var(--head);
    margin: 0 0 8px 4px;
  }
  .warnt {
    color: var(--warn);
  }
  .right {
    text-align: right;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pform label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--t-s);
    color: var(--fg-2);
    width: 100%;
  }
  .pform input,
  .pform textarea {
    width: 100%;
  }
  .ok {
    color: var(--ok);
  }
  .err {
    color: var(--err);
  }
  .card {
    border-radius: var(--r-l);
    background: var(--surface);
    overflow: hidden;
  }
  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .field:last-child {
    border-bottom: none;
  }
  .field.col {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .field.col .lab {
    max-width: none;
  }
  .lab {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    font-weight: 550;
    flex: none;
    max-width: 220px;
  }
  .hint {
    font-size: var(--t-s);
    color: var(--muted);
    line-height: 1.5;
  }
  .pad2 {
    display: block;
    padding: 10px 16px 12px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .row2 {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .mini {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--t-m);
    color: var(--fg-2);
  }
  .mini input {
    width: 90px;
  }
  .radio {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--fg-2);
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 10px;
  }
  .theme {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 8px;
    border-radius: var(--r-l);
    border: 2px solid transparent;
    background: var(--surface-2);
    text-align: left;
    font-size: var(--t-m);
  }
  .fonts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 10px;
  }
  .fonts .theme {
    padding: 12px 14px;
    gap: 3px;
  }
  .fh {
    font-size: 19px;
    line-height: 1.25;
  }
  .cast {
    display: flex;
    gap: 6px;
    margin-left: auto;
  }
  .theme .muted {
    font-size: var(--t-xs);
  }
  .theme.on {
    border-color: var(--fg-2);
  }
  .prev {
    position: relative;
    display: block;
    width: 100%;
    height: 62px;
    border-radius: var(--r-m);
    margin-bottom: 6px;
    overflow: hidden;
    border: 1px solid rgb(128 128 128 / 0.25);
  }
  .prev.split {
    display: flex;
  }
  .prev.split span {
    flex: 1;
  }
  .pbar {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 24%;
  }
  .pdot {
    position: absolute;
    left: 8%;
    top: 12px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .pwin {
    position: absolute;
    left: 36%;
    top: 14px;
    width: 52%;
    height: 32px;
    border-radius: var(--r-s);
  }
  .path {
    font-size: var(--t-s);
    color: var(--fg-2);
    max-width: 480px;
    text-align: right;
  }
  .path:hover {
    color: var(--accent-fg);
  }
  kbd {
    font: var(--t-xs) var(--mono);
    padding: 2px 6px;
    border-radius: var(--r-s);
    border: 1px solid var(--line-2);
    white-space: nowrap;
  }
  .about {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 16px;
  }
  .logo {
    width: 48px;
    height: 48px;
    flex: none;
    background: url('/yeacrew-mark.svg') center / contain no-repeat;
  }
  .about p {
    margin: 4px 0 0;
  }
  .brand {
    margin-top: 10px;
  }
  .cb {
    width: 110px;
    flex: none;
  }
  .licenses {
    margin-top: 10px;
    padding: 12px 16px;
  }
  .licenses summary {
    cursor: pointer;
    font-weight: 600;
  }
  .licenses ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }
</style>
