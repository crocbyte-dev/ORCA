<script>
  // Settings as a page: every app option in one place, grouped like a system settings window.
  import { untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import {
    app, setSetting, cacheWeight, setPref, setBudgetAware, toast, trustMode, autoTalkDefaults, setAutoTalkDefaults,
    shownTheme, toggleSidebar, ask, refreshAccount, refreshClaudeInfo, refreshProviders, claudeUpdateAvailable,
  } from './state.svelte.js';
  import { SHORTCUTS, THEMES, fmtTokens, parseTokens, AUTOTALK, MAX_TEAM, PERM_MODES, PROVIDER_PRESETS } from './logic.js';
  import Icon from './Icon.svelte';

  const sections = [
    ['appearance', 'Appearance', 'palette'],
    ['account', 'Claude account', 'sparkle'],
    ['providers', 'Other AI', 'bolt'],
    ['sessions', 'Sessions', 'terminal'],
    ['tokens', 'Tokens & budgets', 'bolt'],
    ['autotalk', 'Auto-talk & teams', 'team'],
    ['keyboard', 'Keyboard', 'key'],
    ['data', 'Data & files', 'disk'],
    ['about', 'About', 'info'],
  ];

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
  const go = (id) => {
    app.settingsSection = id;
    document.getElementById(`set-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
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
      <button class="row" class:sel={app.settingsSection === id} onclick={() => go(id)}><Icon name={icon} size={15} /> {name}</button>
    {/each}
  </nav>

  <div class="content">
    <div class="group" id="set-appearance">
      <h2>Appearance</h2>
      <div class="card">
        <div class="field col">
          <span class="lab">Theme</span>
          <div class="themes" role="radiogroup" aria-label="Theme">
            <button role="radio" aria-checked={app.theme === 'system'} class="theme" class:on={app.theme === 'system'} onclick={() => setSetting('theme', 'system')}>
              <span class="prev split"><span style="background: #07090d"></span><span style="background: #eef0f4"></span></span>
              <b>Follow system</b><span class="muted">Midnight or Daylight</span>
            </button>
            {#each THEMES as t (t.id)}
              <button role="radio" aria-checked={app.theme === t.id} class="theme" class:on={app.theme === t.id} onclick={() => setSetting('theme', t.id)}>
                <span class="prev" style="background: {t.swatch[0]}">
                  <span class="pbar" style="background: {t.swatch[1]}"></span>
                  <span class="pdot" style="background: {t.swatch[2]}; box-shadow: 0 0 10px {t.swatch[2]}"></span>
                  <span class="pwin" style="border-color: {t.swatch[2]}; background: {t.swatch[1]}"></span>
                </span>
                <b>{t.name}</b><span class="muted">{t.note}</span>
              </button>
            {/each}
          </div>
          <span class="hint">Showing {THEMES.find((t) => t.id === shownTheme())?.name}. Right-click a project, role or chat › Theme to give it its own colour or theme.</span>
        </div>
        <div class="field">
          <span class="lab">Terminal text</span>
          <select value={app.termFont} onchange={(e) => setSetting('termFont', Number(e.currentTarget.value))}>
            {#each [11, 12, 13, 14, 15, 16, 18] as n (n)}<option value={n}>{n} px</option>{/each}
          </select>
        </div>
        <div class="field">
          <span class="lab">Home screen</span>
          <div class="seg">
            <button class:on={app.homeHero} onclick={() => setSetting('homeHero', true)}>Start-a-chat box</button>
            <button class:on={!app.homeHero} onclick={() => setSetting('homeHero', false)}>Projects only</button>
          </div>
        </div>
        <div class="field">
          <span class="lab">Home animation</span>
          <div class="seg">
            <button class:on={app.homeAnim} onclick={() => setSetting('homeAnim', true)}>On</button>
            <button class:on={!app.homeAnim} onclick={() => setSetting('homeAnim', false)}>Off</button>
          </div>
        </div>
        <span class="hint pad2">The sea only moves while Home is showing and the window is visible, and stays still if your system asks for reduced motion.</span>
        <div class="field">
          <span class="lab">Sidebar</span>
          <div class="seg">
            <button class:on={app.sidebar !== 'rail'} onclick={() => app.sidebar === 'rail' && toggleSidebar()}>Full</button>
            <button class:on={app.sidebar === 'rail'} onclick={() => app.sidebar !== 'rail' && toggleSidebar()}>Icons only</button>
          </div>
        </div>
      </div>
    </div>

    <div class="group" id="set-account">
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
        <span class="hint pad2">ORCA never sees or stores your login: signing in and out is Claude Code's own (<code>claude auth</code>). The sign-in page opens in your browser.</span>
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
        <span class="hint pad2">The model and agent menus use what Claude Code itself reports, so new models appear without an ORCA update. It refreshes by itself about every six hours and costs no tokens.</span>
      </div>
    </div>

    <div class="group" id="set-providers">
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

    <div class="group" id="set-sessions">
      <h2>Sessions</h2>
      <div class="card">
        <div class="field">
          <span class="lab">Sessions open as</span>
          <div class="seg">
            <button class:on={app.sessionView === 'chat'} onclick={() => setSetting('sessionView', 'chat')}>Chat</button>
            <button class:on={app.sessionView !== 'chat'} onclick={() => setSetting('sessionView', 'terminal')}>Terminal</button>
          </div>
        </div>
        <span class="hint pad2">Chat is ORCA's own view: formatted replies, tool cards with diffs, permission buttons, attachments, <code>/</code> commands and <code>@</code> files. Terminal is Claude Code itself. Each session can switch any time (Chat | Terminal in its bar).</span>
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

    <div class="group" id="set-tokens">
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

    <div class="group" id="set-autotalk">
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

    <div class="group" id="set-keyboard">
      <h2>Keyboard</h2>
      <div class="card">
        {#each SHORTCUTS as [k, d] (k)}<div class="field"><kbd>{k}</kbd><span class="hint grow">{d}</span></div>{/each}
        <span class="hint pad2">Every other key goes to the session you're typing in. Esc closes panels.</span>
      </div>
    </div>

    <div class="group" id="set-data">
      <h2>Data & files</h2>
      <div class="card">
        {#each [['Project list', `${home}/.config/agentic-sandbox/projects.json`], ['Claude Code sessions', `${home}/.claude/projects/`]] as [k, v] (k)}
          <div class="field"><span class="lab">{k}</span><button class="path mono ellipsis" title="Copy" onclick={() => copy(v)}>{v}</button></div>
        {/each}
        {#each app.projects as p (p.id)}
          <div class="field"><span class="lab ellipsis">{p.name}</span><button class="path mono ellipsis" title="Copy" onclick={() => copy(`${p.root}/.sandbox`)}>{p.root}/.sandbox</button></div>
        {/each}
        <span class="hint pad2">Each project keeps its roles, instructions, links, handoffs, team channels and notes in its own <code>.sandbox</code> folder — back that folder up with the project. Deleted sessions go to the system Trash.</span>
      </div>
    </div>

    <div class="group" id="set-about">
      <h2>About</h2>
      <div class="card about">
        <span class="logo" aria-hidden="true"></span>
        <div>
          <b>ORCA</b> <span class="muted">{version}</span>
          <p class="hint">ORChestrated Agents — Claude Code sessions as roles and teams in a project, with handoffs, auto-talk and budgets. Runs locally; uses your own Claude Code login. No telemetry.</p>
        </div>
      </div>
      <div class="card about brand">
        <img class="cb" src={shownTheme() === 'daylight' ? '/crocbyte-dark.png' : '/crocbyte-light.png'} alt="Crocbyte" />
        <p class="hint grow">Made by <b>Crocbyte</b>. Free and open source under the MIT License. Built with Claude (Anthropic's AI), guided, designed and tested by Crocbyte.</p>
      </div>
      <div class="card licenses">
        <details>
          <summary>Licenses</summary>
          <p class="hint">ORCA is released under the <b>MIT License</b> — © 2026 Crocbyte. ORCA is not affiliated with or endorsed by Anthropic; “Claude” and “Claude Code” belong to Anthropic and are used only to say what ORCA works with. It is built on these open-source projects (full list with versions: <code>THIRD_PARTY_LICENSES.md</code> in the source):</p>
          <ul class="hint">
            <li>Tauri, Svelte, Vite, xterm.js, marked — MIT</li>
            <li>Mozilla pdf.js — Apache-2.0</li>
            <li>DOMPurify — Apache-2.0 or MPL-2.0</li>
            <li>Inter and JetBrains Mono fonts — SIL Open Font License 1.1</li>
            <li>Rust crates (serde, ureq, portable-pty, and more) — MIT, Apache-2.0, ISC, BSD, Unicode, Zlib, MPL-2.0</li>
          </ul>
        </details>
      </div>
    </div>
  </div>
</section>

<style>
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
    border-radius: 8px;
    color: var(--fg-2);
    text-align: left;
  }
  .row:hover {
    background: var(--surface-3);
  }
  .row.sel {
    background: color-mix(in srgb, var(--accent) 16%, var(--surface-3));
    color: var(--fg);
  }
  .content {
    overflow-y: auto;
    padding: 22px 32px 60px;
    scroll-behavior: smooth;
  }
  .group {
    max-width: 760px;
    margin: 0 auto 26px;
  }
  h2 {
    font-size: 15px;
    font-weight: 650;
    margin: 0 0 8px 4px;
  }
  .warnt {
    color: var(--warn, #e0a030);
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
    font-size: 12px;
    color: var(--fg-2);
    width: 100%;
  }
  .pform input,
  .pform textarea {
    width: 100%;
  }
  .ok {
    color: var(--good, #4caf7a);
  }
  .err {
    color: var(--bad, #e5534b);
  }
  .card {
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--line);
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
    font-size: 12px;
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
    font-size: 12.5px;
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
    border-radius: 12px;
    border: 1px solid var(--line-2);
    background: var(--surface-2);
    text-align: left;
    font-size: 12.5px;
  }
  .theme .muted {
    font-size: 11px;
  }
  .theme.on {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent), 0 0 18px color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .prev {
    position: relative;
    display: block;
    width: 100%;
    height: 62px;
    border-radius: 8px;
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
    border-radius: 5px;
    border: 1px solid;
  }
  .path {
    font-size: 11.5px;
    color: var(--fg-2);
    max-width: 480px;
    text-align: right;
  }
  .path:hover {
    color: var(--accent-fg);
  }
  kbd {
    font: 11px var(--mono);
    padding: 2px 6px;
    border-radius: 5px;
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
    background: url('/orca-mark.svg') center / contain no-repeat;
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
