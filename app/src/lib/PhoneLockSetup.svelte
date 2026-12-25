<script>
  // Set up the phone lock of a project: scan a QR code with an authenticator app, prove it with one code.
  import { invoke } from '@tauri-apps/api/core';
  import { app, toast, refreshPhoneLock } from './state.svelte.js';
  import { lockName } from './follow.svelte.js';
  import { KEEP } from './phonelogic.js';

  const m = $derived(app.lockSetup); // { key, then }
  let made = $state(null); // { secret, qr }
  let code = $state('');
  let keep = $state('manual');
  let wrong = $state('');
  let show = $state(false);
  let box = $state(null);
  const has = $derived(m && app.phoneLock.projects[m.key]);

  $effect(() => {
    const key = m?.key;
    made = null;
    code = wrong = '';
    show = false;
    if (!key) return;
    keep = app.phoneLock.projects[key]?.keep ?? 'manual';
    invoke('phone_lock_new', { project: key, name: lockName(key) }).then((r) => {
      if (app.lockSetup?.key !== key) return;
      made = r;
      queueMicrotask(() => box?.focus());
    }, (e) => (wrong = String(e)));
  });
  const close = () => (app.lockSetup = null);
  async function save(e) {
    e.preventDefault();
    wrong = '';
    const then = m.then;
    try {
      await invoke('phone_lock_confirm', { project: m.key, code, keep });
    } catch (x) {
      code = '';
      wrong = String(x);
      return box?.focus();
    }
    await refreshPhoneLock();
    close();
    toast('Phone lock set up.');
    then?.();
  }
</script>

{#if m}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={close} onkeydown={(e) => e.key === 'Escape' && close()}>
    <form class="sheet" onclick={(e) => e.stopPropagation()} onsubmit={save} aria-label="Phone lock">
      <h3>Phone lock for {lockName(m.key)}</h3>
      <p>Before your phone can send a message to {m.key === '_' ? 'these chats' : 'chats in this project'}, it has to start with a 6-digit code that changes every 30 seconds.</p>
      <div class="two">
        <div class="qr">{#if made}<img alt="QR code for your authenticator app" src="data:image/svg+xml;utf8,{encodeURIComponent(made.qr)}" />{/if}</div>
        <div class="col">
          <p><b>1.</b> On your phone, open an authenticator app (Aegis, Google Authenticator …) and scan this.{#if has} The entry you had for this project stops working.{/if}</p>
          {#if show && made}<span class="mono key">{made.secret.match(/.{4}/g).join(' ')}</span>{:else}<button type="button" class="btn small ghost" onclick={() => (show = true)}>Can’t scan? Show the key</button>{/if}
          <label><span><b>2.</b> Type the code it shows</span>
            <input class="mono" bind:this={box} bind:value={code} inputmode="numeric" autocomplete="off" maxlength="7" placeholder="000000" aria-label="Code" /></label>
          {#if wrong}<p class="bad" role="alert">{wrong}</p>{/if}
        </div>
      </div>
      <label class="keep"><span><b>3.</b> After a code, stay unlocked</span>
        <select bind:value={keep}>{#each KEEP as k (k.value)}<option value={k.value}>{k.label}</option>{/each}</select></label>
      <p class="hint">Allow and Deny on the phone work without a code, and the chat can still be read there. Give the authenticator app its own fingerprint lock.</p>
      <div class="end"><button type="button" class="btn" onclick={close}>Cancel</button><button class="btn primary" disabled={!made || code.replace(/\D/g, '').length !== 6}>Turn on</button></div>
    </form>
  </div>
{/if}

<style>
  .sheet { width: min(600px, calc(100vw - 40px)); display: flex; flex-direction: column; gap: 14px; }
  .sheet h3, p { margin: 0; }
  p { color: var(--fg-2); line-height: 1.5; }
  .two { display: flex; gap: 20px; align-items: flex-start; }
  .qr { width: 190px; height: 190px; flex: none; padding: 9px; border-radius: var(--r-m); background: #fff; }
  .qr img { width: 100%; height: 100%; }
  .col { display: flex; flex-direction: column; align-items: flex-start; gap: 11px; min-width: 0; }
  label { display: flex; flex-direction: column; gap: 6px; color: var(--fg-2); }
  .col input { width: 150px; font-size: var(--t-l); letter-spacing: 0.14em; }
  .key { font-size: var(--t-s); user-select: all; overflow-wrap: anywhere; }
  .keep { flex-direction: row; align-items: center; justify-content: space-between; }
  .hint { font-size: var(--t-s); color: var(--muted); }
  .bad { color: var(--err); }
  .end { display: flex; justify-content: flex-end; gap: 8px; }
</style>
