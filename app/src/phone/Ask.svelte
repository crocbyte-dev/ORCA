<script>
  // One permission request or question, answered with the thumb. The full command is always shown.
  import { act } from './link.svelte.js';
  import { renderMarkdown } from '../lib/markdown.js';
  import Diff from './Diff.svelte';

  let { id, perm, disabled = false } = $props();
  let picks = $state({}); // question -> label, or labels when several may be picked
  let sent = $state(false);
  let why = $state(null); // text of "no, do this instead", or null

  async function answer(decision, reason = '') {
    sent = true;
    const r = await act('chat.answer', { id, requestId: perm.requestId, decision, reason });
    if (!r.ok) sent = false;
  }
  function pick(q, label) {
    if (!q.multi) return (picks[q.question] = label);
    const now = picks[q.question] ?? [];
    picks[q.question] = now.includes(label) ? now.filter((x) => x !== label) : [...now, label];
  }
  const on = (q, label) => (q.multi ? (picks[q.question] ?? []).includes(label) : picks[q.question] === label);
  const all = $derived((perm.questions ?? []).every((q) => picks[q.question]?.length));
  async function answerAll() {
    sent = true;
    const answers = Object.fromEntries(perm.questions.map((q) => [q.question, q.multi ? picks[q.question].join(', ') : picks[q.question]]));
    const r = await act('chat.answers', { id, requestId: perm.requestId, answers });
    if (!r.ok) sent = false;
  }
</script>

<div class="ask">
  {#if perm.questions}
    {#each perm.questions as q (q.question)}
      <div class="q"><b>{q.question}</b>
        {#each q.options as o (o.label)}
          <button class="opt" class:on={on(q, o.label)} aria-pressed={on(q, o.label)} onclick={() => pick(q, o.label)}><span>{o.label}</span>{#if o.hint}<span class="quiet small">{o.hint}</span>{/if}</button>
        {/each}
      </div>
    {/each}
    <div class="go"><button class="btn primary" disabled={disabled || sent || !all} onclick={answerAll}>Answer</button><button class="btn" disabled={disabled || sent} onclick={() => answer('deny')}>Skip</button></div>
  {:else}
    {#if perm.plan !== null}<div class="plan md">{@html renderMarkdown(perm.plan)}</div>
    {:else}<span class="quiet small">Wants to use {perm.tool}</span><pre>{perm.what}</pre>{#if perm.diff}<Diff diff={perm.diff} />{/if}{/if}
    {#if perm.note}<span class="quiet small">{perm.note}</span>{/if}
    {#if why === null}
      <div class="go">
        <button class="btn" disabled={disabled || sent} onclick={() => answer('deny')}>{perm.plan !== null ? 'Keep planning' : 'Deny'}</button>
        <button class="btn primary" disabled={disabled || sent} onclick={() => answer('allow')}>{sent ? 'Sent' : perm.plan !== null ? 'Approve plan' : 'Allow once'}</button>
      </div>
      <div class="less">
        {#if perm.always}<button disabled={disabled || sent} onclick={() => answer('always')}>Always allow <span class="mono">{perm.always}</span></button>{/if}
        <button disabled={disabled || sent} onclick={() => (why = '')}>No, do this instead…</button>
      </div>
    {:else}
      <textarea rows="2" bind:value={why} placeholder="What should it do instead?"></textarea>
      <div class="go"><button class="btn" onclick={() => (why = null)}>Back</button><button class="btn primary" disabled={disabled || sent || !why.trim()} onclick={() => answer('deny', why)}>Send</button></div>
    {/if}
  {/if}
</div>

<style>
  .ask, .q { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  pre, .plan { margin: 0; max-height: 40vh; overflow: auto; padding: 10px 12px; border-radius: 10px; background: var(--bg); border: 1px solid var(--line-2); }
  pre { font: 13px/1.5 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .go { display: flex; gap: 8px; }
  .go .btn { flex: 1; min-height: 48px; }
  .less { display: flex; flex-direction: column; }
  .less button { min-height: 40px; color: var(--fg-2); font-size: 13px; border-radius: 8px; overflow-wrap: anywhere; }
  .opt { display: flex; flex-direction: column; gap: 2px; min-height: 48px; justify-content: center; padding: 8px 14px; text-align: left; border-radius: 10px; border: 1px solid var(--line-2); }
  .opt.on { background: var(--selected); border-color: var(--accent); }
</style>
