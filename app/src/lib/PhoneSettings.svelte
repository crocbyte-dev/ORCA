<script>
  // Settings › Phone & admin: switch phone access on, connect through Tailscale, pair phones, and the admin password.
  import { invoke } from '@tauri-apps/api/core';
  import { app, toast, ask, refreshPhoneLock } from './state.svelte.js';
  import { lockName, stopFollowing, keyOf } from './follow.svelte.js';
  import { KEEP } from './phonelogic.js';
  import { ago } from './logic.js';
  import { loadRemote } from './remote.svelte.js';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';

  const r = $derived(app.remote);
  const a = $derived(app.admin);
  let tail = $state(null); // { installed, connected, address, serving }
  let waiting = $state('');
  let said = $state(''); // what Tailscale answered when it could not connect
  let pairing = $state(null); // { code, url, qr, minutes }

  const look = async () => (tail = await invoke('remote_tailscale').catch(() => null));
  $effect(() => {
    refreshPhoneLock();
    loadRemote().catch(() => {});
    look();
  });
  // paired: the code did its job
  let had = null;
  $effect(() => {
    const n = r.devices.length;
    if (had !== null && n > had && pairing) {
      pairing = null;
      toast('Phone added.');
    }
    had = n;
  });

  async function run(what, f) {
    waiting = what;
    try {
      await f();
    } catch (e) {
      toast(e, true);
    } finally {
      waiting = '';
      await loadRemote().catch(() => {});
    }
  }
  const enable = (on) =>
    run('on', async () => {
      await invoke('remote_enable', { on });
      pairing = null;
      await new Promise((res) => setTimeout(res, 300));
    });
  const awake = (on) =>
    run('awake', async () => {
      await invoke('remote_awake', { on });
      await new Promise((res) => setTimeout(res, 300));
    });
  const serve = (on) =>
    run('serve', async () => {
      said = '';
      try {
        await invoke('remote_serve', { on });
      } catch (e) {
        said = String(e);
      }
      await look();
    });
  const pair = () => run('pair', async () => (pairing = await invoke('remote_pair', { address: tail?.serving ? tail.address : `http://localhost:${r.port}` })));
  async function forget(d) {
    const ok = await ask({ kind: 'confirm', title: `Remove ${d.name}?`, message: 'It is signed out at once and can only come back with a new code. If you lost the phone, also remove it in your Tailscale account.', confirm: 'Remove' });
    if (ok) run('forget', () => invoke('remote_forget', { id: d.id }));
  }

  // ---------- phone lock
  let adding = $state('');
  const locks = $derived(Object.entries(app.phoneLock.projects));
  const unlocked = $derived([...app.projects.map((p) => p.id), '_'].filter((k) => !app.phoneLock.projects[k]));
  async function setKeep(key, keep) {
    await invoke('phone_lock_keep', { project: key, keep }).catch((e) => toast(e, true));
    refreshPhoneLock();
  }
  async function dropLock(key) {
    const ok = await ask({ kind: 'confirm', title: `Remove the phone lock of ${lockName(key)}?`, message: 'Its chats stop being followed on your phone, and the entry in your authenticator app no longer works.', confirm: 'Remove' });
    if (!ok) return;
    for (const t of app.tabs.filter((t) => t.follow && keyOf(t) === key)) await stopFollowing(t, { force: true });
    await invoke('phone_lock_remove', { project: key }).catch((e) => toast(e, true));
    refreshPhoneLock();
  }

  // ---------- admin password
  let form = $state(null); // { password, again, sudo, old }
  async function saveAdmin() {
    if (form.password !== form.again) return toast('The two passwords are not the same.', true);
    waiting = 'admin';
    try {
      await invoke('admin_set', { password: form.password, sudo: form.sudo, old: form.old });
      form = null;
      toast('Admin password set.');
    } catch (e) {
      toast(e, true);
    } finally {
      waiting = '';
      loadRemote().catch(() => {});
    }
  }
  async function clearAdmin() {
    const ok = await ask({ kind: 'confirm', title: 'Switch admin access off?', message: 'The stored password is deleted. Phones can still use your chats and projects.', confirm: 'Switch off' });
    if (ok) run('admin', () => invoke('admin_clear'));
  }
</script>

<div class="group">
  <h2>Follow in the Claude app</h2>
  <div class="card">
    <span class="hint pad2 top">The phone button in a chat’s bar shows that chat in the Claude app: you read it and answer permission requests there. Sending a message needs a code from your authenticator app. Nothing else on this computer can be reached this way.</span>
    {#each locks as [key, l] (key)}
      <div class="field">
        <Icon name="lock" size={16} />
        <span class="grow"><b>{lockName(key)}</b>{#if l.blocked}<span class="hint err">Five wrong codes were tried. Unlock it in the chat.</span>{/if}</span>
        <select aria-label="Stay unlocked" title="After a code, stay unlocked" value={l.keep} onchange={(e) => setKeep(key, e.currentTarget.value)}>{#each KEEP as k (k.value)}<option value={k.value}>{k.label}</option>{/each}</select>
        <button class="btn small ghost" onclick={() => (app.lockSetup = { key })}>New QR code</button>
        <button class="btn small ghost" onclick={() => dropLock(key)}>Remove</button>
      </div>
    {/each}
    {#if unlocked.length}
      <div class="field">
        <span class="grow"><b>Add a phone lock</b><span class="hint">One entry in your authenticator app per project.</span></span>
        <select aria-label="Add a phone lock" bind:value={adding} onchange={() => { app.lockSetup = { key: adding }; adding = ''; }}><option value="" disabled>Choose a project…</option>{#each unlocked as k (k)}<option value={k}>{lockName(k)}</option>{/each}</select>
      </div>
    {/if}
    <span class="hint pad2">Allow and Deny work without a code, also with a typed reason, and the chat stays readable, so keep a screen lock on the phone and a fingerprint lock on the authenticator app. While a chat is followed, Anthropic’s servers store its text. Everything locks when Yeacrew closes.</span>
  </div>
</div>

<div class="group">
  <h2>Yeacrew’s own phone page</h2>
  <div class="card">
    <div class="field">
      <span class="lab">Use Yeacrew on my phone</span>
      <span class="state">{#if r.enabled && r.error}<span class="err">{r.error}</span>{:else if r.online}<span class="ok">{r.online} connected</span>{/if}</span>
      <div class="seg" use:slide>
        <button class:on={r.enabled} disabled={waiting === 'on'} onclick={() => !r.enabled && enable(true)}>On</button>
        <button class:on={!r.enabled} disabled={waiting === 'on'} onclick={() => r.enabled && enable(false)}>Off</button>
      </div>
    </div>
    {#if r.enabled}
      <div class="field">
        <span class="n">1</span>
        <span class="grow">
          <b>Connect through Tailscale</b>
          <span class="hint">
            {#if !tail}Checking…
            {:else if !tail.installed}Tailscale is a free private network between your own devices. Install it here and on your phone (tailscale.com/download), sign in to the same account on both, then come back.
            {:else if !tail.connected}Tailscale is installed but not connected. Sign in to it, then check again.
            {:else if tail.serving}Your phone can reach <span class="mono">{tail.address}</span> from anywhere. Nobody outside your Tailscale account can.
            {:else}Ready. This makes Yeacrew reachable for your own Tailscale devices only, encrypted.{/if}
          </span>
        </span>
        {#if tail?.serving}<button class="btn small ghost" disabled={!!waiting} onclick={() => serve(false)}>Disconnect</button>
        {:else if tail?.connected}<button class="btn small primary" disabled={!!waiting} onclick={() => serve(true)}>{waiting === 'serve' ? 'Connecting…' : 'Connect'}</button>
        {:else if tail}<button class="btn small" onclick={look}>Check again</button>{/if}
      </div>
      {#if said}<pre class="said">{said}</pre>{/if}
      <div class="field">
        <span class="n">2</span>
        <span class="grow"><b>Add your phone</b><span class="hint">Scan the code with the phone’s camera. On the page that opens, use “Add to Home screen” to keep it like an app.</span></span>
        <button class="btn small" class:primary={tail?.serving && !r.devices.length} disabled={!!waiting || r.enabled && !r.running} onclick={pair}>{pairing ? 'New code' : 'Add a phone'}</button>
      </div>
      {#if pairing}
        <div class="pairing">
          <img alt="QR code that opens Yeacrew on the phone" src="data:image/svg+xml;utf8,{encodeURIComponent(pairing.qr)}" />
          <div>
            <span class="code mono">{pairing.code}</span>
            <span class="hint">Works once, for {pairing.minutes} minutes. Do not share it: whoever uses it can use your chats.</span>
            {#if !tail?.serving}<span class="hint warnt">Tailscale is not connected yet, so this code only works in a browser on this computer.</span>{/if}
          </div>
        </div>
      {/if}
      <div class="field">
        <span class="grow"><b>Stay awake for my phone</b><span class="hint">{!r.awake || r.holding ? '' : r.plugged ? 'Your system did not accept this, so check its own power settings. ' : 'Not right now: this computer is on battery. '}While plugged in, this computer does not go to sleep by itself. The screen can still lock. Closing the lid does what your system settings say.</span></span>
        <div class="seg" use:slide>
          <button class:on={r.awake} disabled={!!waiting} onclick={() => !r.awake && awake(true)}>On</button>
          <button class:on={!r.awake} disabled={!!waiting} onclick={() => r.awake && awake(false)}>Off</button>
        </div>
      </div>
      {#each r.devices as d (d.id)}
        <div class="field">
          <Icon name="phone" size={16} />
          <span class="grow"><b>{d.name}</b><span class="hint">{d.online ? 'connected now' : `last used ${ago(d.seen)}`}</span></span>
          <button class="btn small ghost" onclick={() => forget(d)}>Remove</button>
        </div>
      {/each}
    {/if}
    <span class="hint pad2">The phone shows the same running chats as this window. It works while this computer is awake and Yeacrew is open. A paired phone can use your chats, start new ones, and open files inside your projects. Everything else on this computer needs the admin password below.</span>
  </div>
</div>

<div class="group">
  <h2>Admin password</h2>
  <div class="card">
    {#if a.visit}
      <div class="field live"><Icon name="lock" size={16} /><span class="grow"><b>Open now on {a.visit.name}</b></span><button class="btn small danger" onclick={() => invoke('admin_end')}>End now</button></div>
    {/if}
    {#if a.locked}
      <div class="field"><span class="grow"><b class="err">Locked after too many wrong passwords</b><span class="hint">If that was not you, remove phones you do not know first.</span></span><button class="btn small" onclick={() => run('admin', () => invoke('admin_unlock'))}>Allow again</button></div>
    {/if}
    {#if !form}
      <div class="field">
        <span class="grow"><b>{a.ready ? 'Set' : 'Not set'}</b><span class="hint">{a.root ? 'Opens system files, the root folder and a root terminal on your phone, ten minutes at a time.' : 'Opens all files and a PowerShell terminal on your phone, ten minutes at a time.'}</span></span>
        <button class="btn small" class:primary={!a.ready} onclick={() => (form = { password: '', again: '', sudo: '', old: '' })}>{a.ready ? 'Change…' : 'Set a password…'}</button>
        {#if a.ready}<button class="btn small ghost" onclick={clearAdmin}>Switch off</button>{/if}
      </div>
    {:else}
      <form class="field form" onsubmit={(e) => (e.preventDefault(), saveAdmin())}>
        {#if a.ready && !a.root}<label>Current admin password <input type="password" autocomplete="off" bind:value={form.old} /></label>{/if}
        <label>New admin password <input type="password" autocomplete="new-password" bind:value={form.password} /><span class="hint">At least 10 characters, different from your sudo password.</span></label>
        <label>Again <input type="password" autocomplete="new-password" bind:value={form.again} /></label>
        {#if a.root}<label>Your sudo password, once <input type="password" autocomplete="off" bind:value={form.sudo} /><span class="hint">Checked now, then stored only locked with the admin password. Yeacrew changes no sudo rules.</span></label>{/if}
        <div class="end"><button type="button" class="btn small ghost" onclick={() => (form = null)}>Cancel</button><button class="btn small primary" disabled={waiting === 'admin' || !form.password || (a.root && !form.sudo)}>{waiting === 'admin' ? 'Checking…' : 'Save'}</button></div>
      </form>
    {/if}
    {#if a.log?.length}
      <details class="log"><summary>Recent activity</summary><pre class="mono">{a.log.join('\n')}</pre></details>
    {/if}
    <span class="hint pad2">
      Access ends by itself after ten minutes, or a minute after the phone loses its connection. Files are copied before they are changed. Claude chats do not get this access. After ten wrong passwords it locks until you allow it here.
      {#if !a.root}Windows cannot approve its administrator prompt from a phone, so access here has the same rights as Yeacrew itself.{:else}Programs running under your own account are not fully walled off from Yeacrew, so choose a long password and do not run code you do not trust.{/if}
    </span>
  </div>
</div>

<style>
  .group { max-width: 760px; margin: 0 auto 26px; }
  h2 { font-size: var(--t-l); font-weight: 650; margin: 0 0 8px 4px; }
  .card { border-radius: var(--r-l); background: var(--surface); border: 1px solid var(--line); overflow: hidden; }
  .field { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-bottom: 1px solid var(--line); min-width: 0; }
  .lab { font-weight: 550; }
  .state { flex: 1; text-align: right; }
  .grow { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .hint { font-size: var(--t-s); color: var(--muted); line-height: 1.5; overflow-wrap: anywhere; }
  .top { border-bottom: 1px solid var(--line); }
  .pad2 { display: block; padding: 10px 16px 12px; }
  .n { display: grid; place-items: center; width: 22px; height: 22px; flex: none; border-radius: 50%; background: var(--surface-3); color: var(--fg-2); font-size: var(--t-s); }
  .btn { flex: none; }
  .ok { color: var(--ok); }
  .err { color: var(--err); }
  .warnt { color: var(--warn); }
  .said, .log pre { margin: 0; padding: 10px 16px; white-space: pre-wrap; overflow-wrap: anywhere; font: var(--t-s)/1.5 var(--mono); color: var(--fg-2); border-bottom: 1px solid var(--line); max-height: 220px; overflow-y: auto; }
  .pairing { display: flex; align-items: center; gap: 18px; padding: 16px; border-bottom: 1px solid var(--line); }
  .pairing img { width: 168px; height: 168px; flex: none; padding: 8px; border-radius: var(--r-m); background: #fff; }
  .pairing div { display: flex; flex-direction: column; gap: 6px; }
  .code { font-size: var(--t-xl); letter-spacing: 0.08em; user-select: all; }
  .live { background: color-mix(in srgb, var(--attn) 12%, transparent); }
  .form { flex-direction: column; align-items: stretch; }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: var(--t-s); color: var(--fg-2); }
  .end { display: flex; justify-content: flex-end; gap: 8px; }
  .log summary { padding: 10px 16px; cursor: pointer; color: var(--fg-2); }
</style>
