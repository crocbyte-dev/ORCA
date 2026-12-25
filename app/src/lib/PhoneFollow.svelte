<script>
  // "Follow on phone" in a chat's bar; while following, whether the phone may send messages, with Lock / Unlock.
  import { followState, followOnPhone, stopFollowing, setLocked, keyOf } from './follow.svelte.js';
  import { app, openSettings } from './state.svelte.js';
  import { KEEP } from './phonelogic.js';
  import Icon from './Icon.svelte';

  let { tab, compact = false } = $props();
  let open = $state(false);
  let root = $state(null);
  const st = $derived(followState(tab));
  const lock = $derived(app.phoneLock.projects[keyOf(tab)]);
  const SAY = { starting: 'Connecting…', locked: 'Locked', open: 'Unlocked' };

  function press() {
    if (st === 'off') followOnPhone(tab);
    else open = !open;
  }
  $effect(() => {
    if (!open) return;
    const away = (e) => root && !root.contains(e.target) && (open = false);
    const key = (e) => e.key === 'Escape' && (open = false);
    addEventListener('pointerdown', away, true);
    addEventListener('keydown', key, true);
    return () => (removeEventListener('pointerdown', away, true), removeEventListener('keydown', key, true));
  });
</script>

{#if !tab.provider}
  <span class="pf" bind:this={root}>
    {#if st === 'off'}
      <button class="icon" class:sm={compact} title="Follow on phone: see this chat in the Claude app" aria-label="Follow on phone" onclick={press}><Icon name="phone" size={compact ? 14 : 17} /></button>
    {:else}
      <button class="chip {st}" title="Followed on your phone. {st === 'open' ? 'Messages from the phone are accepted.' : 'Messages need a code.'}" aria-haspopup="dialog" aria-expanded={open} onclick={press}>
        <Icon name={st === 'open' ? 'unlock' : 'lock'} size={14} />{#if !compact}{SAY[st]}{/if}
      </button>
    {/if}
    {#if open && st !== 'off'}
      <div class="card" role="dialog" aria-label="Followed on your phone">
        <b>Followed on your phone</b>
        {#if st === 'starting'}
          <p>Connecting this chat to the Claude app…</p>
        {:else if lock?.blocked}
          <p class="bad">Five wrong codes were tried. If that was not you, stop following and sign out of Claude on that phone.</p>
        {:else if st === 'locked'}
          <p>Open the Claude app, then Code, and find this chat. You can read it and answer permission requests. To send a message, start it with the code from your authenticator app:</p>
          <p class="mono ex">482913 fix the login page</p>
          <p>Typing here needs the code too, or press Unlock.</p>
        {:else}
          <p>Messages are accepted without a code{lock ? `, ${KEEP.find((k) => k.value === lock.keep)?.long}` : ''}. Send <span class="mono">lock</span> from the phone to lock it.</p>
        {/if}
        {#if app.sending[tab.sessionId] && st === 'locked'}<p class="wait">A {app.sending[tab.sessionId]} from another role waits until you unlock.</p>{/if}
        <div class="row">
          {#if st === 'open'}<button class="btn small primary" onclick={() => setLocked(tab, true)}><Icon name="lock" size={14} /> Lock</button>
          {:else if st === 'locked'}<button class="btn small primary" onclick={() => setLocked(tab, false)}><Icon name="unlock" size={14} /> Unlock</button>{/if}
          <button class="btn small" onclick={() => ((open = false), stopFollowing(tab))}>Stop following</button>
          <button class="btn small ghost" onclick={() => ((open = false), openSettings('phone'))}>Settings</button>
        </div>
      </div>
    {/if}
  </span>
{/if}

<style>
  .pf { position: relative; display: inline-flex; flex: none; }
  .chip { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 11px; border-radius: 15px; border: 0; background: var(--surface-3); color: var(--fg); font-size: var(--t-s); font-weight: 550; white-space: nowrap; }
  .chip.open { background: color-mix(in srgb, var(--attn) 22%, var(--surface)); }
  .chip.starting { color: var(--muted); }
  .card { position: absolute; right: 0; top: calc(100% + 8px); z-index: 34; width: 320px; padding: 14px 16px; display: flex; flex-direction: column; gap: 9px; border-radius: var(--r-l); background: var(--surface-2); border: 1px solid var(--line-2); box-shadow: var(--shadow); animation: rise 0.16s ease-out; font-size: var(--t-m); white-space: normal; }
  .card p { margin: 0; color: var(--fg-2); line-height: 1.45; }
  .card .bad { color: var(--err); }
  .card .wait { color: var(--attn); }
  .ex { padding: 7px 10px; border-radius: var(--r-s); background: var(--surface-3); }
  .row { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 2px; }
</style>
