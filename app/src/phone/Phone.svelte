<script>
  // Yeacrew on a phone: what needs you, your chats, and the computer. Three places, one thing on screen at a time.
  import { s, connect, reconnect, pair, openChat, act, ask, toast } from './link.svelte.js';
  import { splitHome } from '../lib/phonelogic.js';
  import { ago, resetLabel } from '../lib/logic.js';
  import Icon from '../lib/Icon.svelte';
  import Face from '../lib/Face.svelte';
  import Chat from './Chat.svelte';
  import Ask from './Ask.svelte';
  import NewChat from './NewChat.svelte';
  import Computer from './Computer.svelte';

  let tab = $state('you'); // you | chats | computer
  let fresh = $state(null); // the new-chat sheet: {} or { projectId, nodeId }
  let q = $state('');
  let project = $state(null);
  let code = $state('');
  let pairing = $state(false);
  let wrong = $state('');
  let perms = $state({}); // chat id -> its open question, loaded for the card

  document.documentElement.dataset.theme = matchMedia('(prefers-color-scheme: light)').matches ? 'soft-light' : 'soft';

  // a scanned code comes as #CODE; it is taken out of the address at once
  const given = /^#([A-Za-z0-9-]{8,9})$/.exec(location.hash)?.[1];
  if (location.hash) history.replaceState(null, '', '/');
  async function doPair(c) {
    pairing = true;
    wrong = '';
    try {
      await pair(c);
      code = '';
    } catch (e) {
      wrong = e.message;
      s.link = 'unpaired';
    }
    pairing = false;
  }
  if (given) doPair(given);
  else connect();

  // Android's back gesture closes what is on top instead of leaving Yeacrew
  const depth = $derived(s.chat || fresh ? 1 : 0);
  let pushed = false;
  $effect(() => {
    if (depth && !pushed) {
      history.pushState({ yeacrew: 1 }, '');
      pushed = true;
    }
  });
  function onPop() {
    pushed = false;
    if (fresh) fresh = null;
    else s.chat = null;
  }
  const back = () => (pushed ? history.back() : onPop());

  const home = $derived(s.home ? splitHome(s.home.chats) : { needs: [], rest: [] });
  const hit = (c) => !q.trim() || `${c.title} ${c.project} ${c.role}`.toLowerCase().includes(q.trim().toLowerCase());
  const chats = $derived([...home.needs, ...home.rest].filter((c) => hit(c) && (!project || project.roles.some((r) => r.chats.includes(c.id)))));
  const names = { waiting: 'asks', replied: 'replied', working: 'working', idle: 'open', off: '' };

  async function open(id) {
    try {
      await openChat(id);
    } catch (e) {
      toast(e);
    }
  }
  // cards show the exact question, so load it for each waiting chat (and again when it changes)
  $effect(() => {
    for (const c of home.needs) {
      if (c.state !== 'waiting' || perms[c.id]?.what === c.what) continue;
      perms[c.id] = { what: c.what, list: [] };
      ask('chat.view', { id: c.id, limit: 20 }).then((v) => (perms[c.id] = { what: c.what, list: v.perms }), () => delete perms[c.id]);
    }
  });
  const online = $derived(s.link === 'on');
</script>

<svelte:window onpopstate={onPop} />

{#if s.link === 'unpaired'}
  <main class="pair">
    <span class="mark" aria-hidden="true"></span>
    <h1>Add this phone</h1>
    <p>In Yeacrew on your computer, open Settings › Phone & admin, press “Add a phone”, and type the code here.</p>
    <form onsubmit={(e) => (e.preventDefault(), doPair(code))}>
      <input bind:value={code} placeholder="ABCD-2345" aria-label="Code" autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="9" />
      <button class="btn primary" disabled={pairing || code.replace(/[^a-z0-9]/gi, '').length !== 8}>{pairing ? 'Checking…' : 'Add'}</button>
    </form>
    {#if wrong}<p class="err" role="alert">{wrong}</p>{/if}
  </main>
{:else}
  <div class="shell" class:admin={s.admin.visit?.device === s.me}>
    {#if s.link === 'off'}
      <div class="offline" role="status"><span>Computer not reachable{s.seen ? `, last seen ${ago(s.seen)}` : ''}. Is it awake, with Yeacrew open?</span><button class="btn small" onclick={reconnect}>Try now</button></div>
    {/if}
    {#if s.chat}
      <Chat onback={back} />
    {:else}
      <main class="page">
        {#if !s.home}
          <p class="quiet center">{s.link === 'off' ? 'Your chats show here once the computer is back.' : 'Connecting…'}</p>
        {:else if tab === 'you'}
          <h1>{home.needs.length ? 'Needs you' : 'Nothing needs you'}</h1>
          {#each home.needs as c (c.id)}
            <article class="card" class:ask={c.state === 'waiting'}>
              <button class="ch" onclick={() => open(c.id)}>
                <span class="ct"><b class="ellipsis">{c.title}</b><span class="quiet">{c.state === 'waiting' ? 'asks you' : 'replied'}{c.since ? ` · ${ago(c.since)}` : ''}</span></span>
                <Icon name="right" size={16} />
              </button>
              {#if c.state === 'waiting' && perms[c.id]?.list.length}
                <Ask id={c.id} perm={perms[c.id].list[0]} disabled={!online} />
              {:else if c.what}<p class="what">{c.what}</p>{/if}
              {#if c.state === 'replied'}<div class="two"><button class="btn" onclick={() => open(c.id)}>Read and reply</button><button class="btn ghost" onclick={() => act('chat.seen', { id: c.id })}>Mark as seen</button></div>{/if}
            </article>
          {/each}
          {#if home.rest.some((c) => c.open)}
            <h2>Running</h2>
            {#each home.rest.filter((c) => c.open) as c (c.id)}{@render line(c)}{/each}
          {/if}
          {#if !home.needs.length && !home.rest.some((c) => c.open)}<p class="quiet">No chat is running. Start one, or pick an earlier one under Chats.</p>{/if}
          {#if s.home.rate?.util5h != null && s.home.rate.resetsAt * 1000 > Date.now()}<p class="quiet small">Plan: {Math.round(s.home.rate.util5h * 100)}% of the 5-hour window used, resets {resetLabel(s.home.rate.resetsAt, Date.now())}</p>{/if}
        {:else if tab === 'chats'}
          <h1>{project ? project.name : 'Chats'}</h1>
          <input class="search" bind:value={q} placeholder="Search" aria-label="Search chats" />
          <div class="chips">
            <button class:on={!project} onclick={() => (project = null)}>All</button>
            {#each s.home.projects as p (p.id)}<button class:on={project?.id === p.id} onclick={() => (project = p)}>{p.name}</button>{/each}
          </div>
          {#if project}
            {#each project.roles as r (r.id)}
              <button class="row" onclick={() => (fresh = { projectId: project.id, nodeId: r.id })}><Icon name="plus" size={15} /><span class="ct"><span>New {r.label} chat</span></span></button>
            {/each}
          {/if}
          {#each chats as c (c.id)}{@render line(c)}{:else}<p class="quiet">No chat found.</p>{/each}
        {:else}
          <Computer {online} />
        {/if}
      </main>
      {#if tab !== 'computer' && s.home}<button class="fab" disabled={!online} aria-label="New chat" onclick={() => (fresh = {})}><Icon name="plus" size={22} stroke={2} /></button>{/if}
      <nav>
        {#each [['you', 'Needs you', 'inbox'], ['chats', 'Chats', 'chat'], ['computer', 'Computer', 'disk']] as [id, name, icon] (id)}
          <button class:on={tab === id} aria-current={tab === id ? 'page' : undefined} onclick={() => (tab = id)}>
            <span class="ni"><Icon name={icon} size={20} />{#if id === 'you' && home.needs.length}<span class="count">{home.needs.length}</span>{/if}</span>{name}
          </button>
        {/each}
      </nav>
    {/if}
    {#if fresh}<NewChat at={fresh} onclose={back} />{/if}
  </div>
{/if}
{#if s.toast}<div class="toast" role="status">{s.toast}</div>{/if}

{#snippet line(c)}
  <button class="row" onclick={() => open(c.id)}>
    {#if c.role}<Face label={c.role} status={c.state || 'off'} size={34} />{:else}<Face status={c.state || 'off'} size={34} />{/if}
    <span class="ct"><span class="ellipsis">{c.title}</span><span class="quiet small ellipsis">{[names[c.state], c.project && `${c.role} · ${c.project}`, c.time && ago(c.time)].filter(Boolean).join(' · ')}</span></span>
  </button>
{/snippet}

<style>
  :global(html), :global(body) { font-size: 15px; overscroll-behavior: none; }
  :global(input), :global(textarea) { font-size: 16px; } /* smaller text makes iPhones zoom in */
  :global(.btn) { min-height: 44px; padding: 0 16px; font-size: 15px; justify-content: center; }
  :global(.btn.small) { min-height: 36px; padding: 0 12px; font-size: 13px; }
  :global(.quiet) { color: var(--muted); }
  :global(.small) { font-size: 13px; }
  .shell { height: 100dvh; display: flex; flex-direction: column; background: var(--bg); padding-top: env(safe-area-inset-top); }
  .shell.admin { box-shadow: inset 0 0 0 3px var(--attn); padding: calc(3px + env(safe-area-inset-top)) 3px 3px; }
  .shell :global(.btn), .pair :global(.btn) { border-radius: 12px; }
  .page { flex: 1; min-height: 0; overflow-y: auto; padding: 14px 14px 90px; display: flex; flex-direction: column; gap: 8px; }
  h1 { margin: 6px 2px 8px; font: var(--head-w) 25px/1.2 var(--head); }
  h2 { margin: 16px 2px 2px; font-size: 13px; font-weight: 600; color: var(--muted); }
  .center { margin: auto; text-align: center; }
  .card { flex: none; display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 18px; background: var(--surface); border: 1.5px solid transparent; }
  .card.ask { border-color: color-mix(in srgb, var(--attn) 60%, var(--line-2)); }
  .ch, .row { display: flex; align-items: center; gap: 12px; width: 100%; text-align: left; border-radius: 10px; }
  .row { flex: none; min-height: 54px; padding: 7px 10px; }
  .ct { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .what { margin: 0; color: var(--fg-2); overflow-wrap: anywhere; }
  .two { display: flex; gap: 8px; }
  .search { width: 100%; flex: none; height: 44px; padding: 0 14px; }
  .chips { display: flex; gap: 7px; overflow-x: auto; flex: none; scrollbar-width: none; }
  .chips button { flex: none; min-height: 36px; padding: 0 14px; border-radius: 999px; border: 1px solid var(--line-2); color: var(--fg-2); }
  .chips button.on { background: var(--selected); border-color: transparent; color: var(--fg); }
  .fab { position: fixed; right: 16px; bottom: calc(78px + env(safe-area-inset-bottom)); width: 56px; height: 56px; display: grid; place-items: center; border-radius: 18px; background: var(--accent); color: var(--on-accent); box-shadow: var(--shadow); }
  nav { flex: none; display: flex; background: var(--surface); border-top: 1px solid var(--line); padding-bottom: env(safe-area-inset-bottom); }
  nav button { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 9px 0 8px; font-size: 12px; color: var(--muted); }
  nav button.on { color: var(--fg); }
  .ni { position: relative; }
  .count { position: absolute; left: 14px; top: -6px; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--attn); color: var(--on-attn); font: 600 11px/18px var(--sans); text-align: center; }
  .offline { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 9px 14px; background: color-mix(in srgb, var(--attn) 16%, var(--surface)); font-size: 13px; }
  .pair { height: 100dvh; display: flex; flex-direction: column; justify-content: center; gap: 12px; padding: 28px; }
  .pair p { margin: 0; color: var(--fg-2); line-height: 1.5; }
  .pair form { display: flex; gap: 8px; margin-top: 8px; }
  .pair input { flex: 1; min-width: 0; height: 48px; padding: 0 14px; font: 18px var(--mono); letter-spacing: 0.08em; text-transform: uppercase; }
  .pair .btn { height: 48px; }
  .mark { width: 52px; height: 52px; background: url('/yeacrew-mark.svg') center / contain no-repeat; }
  .err { color: var(--err) !important; }
  .toast { position: fixed; left: 14px; right: 14px; bottom: calc(88px + env(safe-area-inset-bottom)); z-index: 90; padding: 12px 14px; border-radius: 12px; background: var(--surface-3); border: 1px solid var(--line-2); box-shadow: var(--shadow); }
</style>
