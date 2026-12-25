<script>
  // One chat, full screen. What you see is the computer's own state; sending goes through its window.
  import { tick } from 'svelte';
  import { s, act, openChat, toast } from './link.svelte.js';
  import { renderMarkdown } from '../lib/markdown.js';
  import Icon from '../lib/Icon.svelte';
  import ChatSettings from '../lib/ChatSettings.svelte';
  import Ask from './Ask.svelte';
  import Diff from './Diff.svelte';
  import { upload } from './upload.js';

  let { onback } = $props();
  const c = $derived(s.chat);
  const online = $derived(s.link === 'on');
  let text = $state(sessionStorage.getItem(`draft:${s.chat.id}`) ?? '');
  let files = $state([]);
  let sending = $state(false);
  let opened = $state({});
  let feed = $state(null);
  let stick = true;

  $effect(() => sessionStorage.setItem(`draft:${c.id}`, text)); // a dropped connection never loses what you typed
  $effect(() => {
    c.items;
    c.live;
    c.perms.length;
    if (stick) tick().then(() => feed && (feed.scrollTop = feed.scrollHeight));
  });
  const onscroll = () => (stick = feed.scrollHeight - feed.scrollTop - feed.clientHeight < 90);

  async function send(t = text) {
    if (sending || (!t.trim() && !files.length)) return;
    sending = true;
    stick = true;
    const wasOpen = c.open;
    const r = await act('chat.send', { id: c.id, text: t.trim(), files: files.map((f) => f.path) });
    sending = false;
    if (r.why === 'TERMINAL') return toast('This chat is open as a terminal on the computer. Switch it to the chat view first.');
    if (!r.ok) return;
    if (t === text) text = '';
    files = [];
    if (!wasOpen) refresh();
  }
  // a chat that is just starting: ask again until it runs
  async function refresh() {
    const id = c.id;
    for (let i = 0; i < 12 && s.chat?.id === id; i++) {
      await openChat(id, s.chat.limit).catch(() => {});
      if (s.chat?.open && s.chat.items.length) return;
      await new Promise((r) => setTimeout(r, 700));
    }
  }
  if (!s.chat.items.length) refresh();
  async function attach(e) {
    for (const f of e.currentTarget.files) {
      try {
        files.push(await upload(f));
      } catch (x) {
        toast(x);
      }
    }
    e.target.value = '';
  }
  const sections = $derived(c.sections.map((x) => ({ ...x, onpick: (value) => act('chat.set', { id: c.id, key: x.key, value }) })));
  async function stopChat() {
    const r = await act('chat.close', { id: c.id });
    if (r.ok) onback();
  }
</script>

<section class="chat" style="--accent: {c.colour}">
  <header>
    <button class="icon big" aria-label="Back" onclick={onback}><Icon name="left" size={20} stroke={2} /></button>
    <b class="ellipsis">{c.title}</b>
    {#if c.open}<button class="btn small ghost" disabled={!online} onclick={stopChat}>Close</button>{/if}
  </header>
  <div class="feed" bind:this={feed} {onscroll}>
    {#if c.more}<button class="btn small ghost" onclick={() => ((stick = false), openChat(c.id, c.limit + 120).catch(toast))}>Show earlier messages</button>{/if}
    {#each c.items as it (it.key)}
      {#if it.kind === 'user' && it.yeacrew}<details class="yeacrew"><summary>{it.yeacrew.title} <span class="quiet">from Yeacrew</span></summary><pre>{it.yeacrew.body}</pre></details>
      {:else if it.kind === 'user'}<div class="me" class:queued={it.queued}>{it.text}{#if it.images}<span class="quiet small">{it.text ? '\n' : ''}{it.images} image{it.images > 1 ? 's' : ''}</span>{/if}</div>
      {:else if it.kind === 'note'}<p class="note {it.tone}">{it.text}</p>
      {:else}
        {#each it.blocks as b, i (b.id ?? i)}
          {#if b.type === 'text'}<div class="md">{@html renderMarkdown(b.text)}</div>
          {:else}
            <div class="tool" class:bad={b.isError}>
              <button onclick={() => (opened[b.id] = !opened[b.id])} aria-expanded={!!opened[b.id]}><span class="tn">{b.name}</span><span class="ellipsis quiet">{b.sum}</span>{#if !b.done}<span class="run">running</span>{:else if b.isError}<span class="fail">failed</span>{/if}</button>
              {#if opened[b.id]}<pre>{b.sum}</pre>{#if b.diff}<Diff diff={b.diff} />{/if}{#if b.result}<pre>{b.result}</pre>{/if}{/if}
            </div>
          {/if}
        {/each}
      {/if}
    {:else}<p class="quiet center">{c.open || sending ? 'Starting…' : 'No messages yet.'}</p>{/each}
    {#if c.live}<div class="md">{@html renderMarkdown(c.live)}</div>{:else if c.busy && !c.perms.length}<p class="quiet">{c.thinking ? 'Thinking…' : 'Working…'}</p>{/if}
    {#each c.perms.slice(0, 1) as p (p.requestId)}<div class="card"><Ask id={c.id} perm={p} disabled={!online} /></div>{/each}
  </div>
  {#if c.view !== 'chat'}
    <div class="box"><p class="quiet">This chat is open as a terminal on the computer.</p><button class="btn" disabled={!online} onclick={async () => (await act('chat.toChat', { id: c.id })).ok && refresh()}>Show it as a chat here and there</button></div>
  {:else}
    <div class="box">
      {#if c.todos.some((t) => t.status !== 'completed')}{@const now = c.todos.find((t) => t.status === 'in_progress')}<p class="quiet small ellipsis">{c.todos.filter((t) => t.status === 'completed').length}/{c.todos.length} done{now ? ` · ${now.text}` : ''}</p>{/if}
      {#if c.replies.length && !text}<div class="replies">{#each c.replies as r (r.send)}<button disabled={!online || sending} onclick={() => send(r.send)}>{r.label}</button>{/each}</div>{/if}
      {#if files.length}<div class="replies">{#each files as f (f.path)}<button onclick={() => (files = files.filter((x) => x !== f))}>{f.name} ✕</button>{/each}</div>{/if}
      <div class="line">
        <label class="icon big" aria-label="Add a photo or file"><Icon name="plus" size={22} /><input type="file" multiple hidden onchange={attach} disabled={!online} /></label>
        <textarea rows="1" bind:value={text} placeholder={c.open ? 'Message' : 'Message to continue this chat'} aria-label="Message"></textarea>
        {#if c.busy && !text.trim()}<button class="round stop" disabled={!online} aria-label="Stop" onclick={() => act('chat.stop', { id: c.id })}><Icon name="stop" size={18} /></button>
        {:else}<button class="round" disabled={!online || sending || (!text.trim() && !files.length)} aria-label="Send" onclick={() => send()}><Icon name="send" size={18} /></button>{/if}
      </div>
      {#if c.open && c.segments.length}<ChatSettings sheet segments={c.segments} {sections} />{/if}
    </div>
  {/if}
</section>

<style>
  .chat { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--chat-bg); }
  header { flex: none; display: flex; align-items: center; gap: 6px; height: 52px; padding: 0 8px; background: var(--surface); border-bottom: 1px solid var(--line); }
  header b { flex: 1; }
  .big { width: 44px; height: 44px; }
  .feed { flex: 1; min-height: 0; overflow-y: auto; padding: 14px; display: flex; flex-direction: column; gap: 12px; }
  .feed > :global(*) { flex: none; }
  .center { margin: auto; }
  .me { align-self: flex-end; max-width: 86%; padding: 9px 13px; border-radius: 18px; background: var(--surface-2); white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.45; }
  .queued { opacity: 0.6; }
  .note { margin: 0; text-align: center; color: var(--muted); font-size: 13px; white-space: pre-wrap; }
  .note.error, .fail { color: var(--err); }
  .yeacrew { padding: 9px 12px; border-radius: 10px; border: 1px solid var(--line-2); font-size: 13px; }
  .tool { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; background: var(--surface); }
  .tool > button { display: flex; align-items: center; gap: 9px; width: 100%; min-height: 40px; padding: 0 12px; text-align: left; font-size: 13px; }
  .tool .ellipsis { flex: 1; font-family: var(--mono); }
  .tn { font-weight: 600; flex: none; }
  .run { color: var(--ok); flex: none; }
  .tool.bad { border-color: color-mix(in srgb, var(--err) 45%, var(--line)); }
  pre { margin: 0; padding: 9px 12px; max-height: 45vh; overflow: auto; font: 12px/1.5 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; color: var(--fg-2); }
  .card { padding: 12px; border-radius: 14px; background: var(--surface); border: 1px solid color-mix(in srgb, var(--attn) 60%, var(--line-2)); }
  .box { flex: none; display: flex; flex-direction: column; gap: 6px; padding: 8px 10px calc(8px + env(safe-area-inset-bottom)); background: var(--surface); border-top: 1px solid var(--line); }
  .box p { margin: 0 4px; }
  .line { display: flex; align-items: flex-end; gap: 6px; }
  textarea { flex: 1; min-width: 0; min-height: 44px; max-height: 32vh; field-sizing: content; resize: none; padding: 10px 14px; border-radius: 20px; line-height: 1.4; }
  .round { width: 44px; height: 44px; flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--accent); color: var(--on-accent); }
  .round.stop { background: var(--surface-3); color: var(--fg); }
  .replies { display: flex; gap: 7px; overflow-x: auto; scrollbar-width: none; }
  .replies button { flex: none; max-width: 80vw; min-height: 36px; padding: 0 14px; border-radius: 999px; border: 1px solid var(--line-2); font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  :global(.md) { line-height: 1.55; overflow-wrap: anywhere; min-width: 0; }
  :global(.md p) { margin: 0 0 9px; }
  :global(.md p:last-child) { margin: 0; }
  :global(.md h1), :global(.md h2), :global(.md h3), :global(.md h4) { margin: 12px 0 6px; font-size: 16px; }
  :global(.md ul), :global(.md ol) { margin: 4px 0 9px; padding-left: 22px; }
  :global(.md code) { font: 13px var(--mono); background: var(--surface-3); padding: 1px 5px; border-radius: 5px; }
  :global(.md pre) { max-height: none; margin: 8px 0; padding: 10px 12px; overflow-x: auto; white-space: pre; border-radius: 10px; background: var(--surface-2); border: 1px solid var(--line-2); }
  :global(.md pre code) { background: none; padding: 0; }
  :global(.md table) { display: block; overflow-x: auto; border-collapse: collapse; font-size: 13px; }
  :global(.md th), :global(.md td) { border: 1px solid var(--line-2); padding: 5px 9px; text-align: left; }
  :global(.md a) { color: var(--accent-fg); }
</style>
