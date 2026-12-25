<script>
  // The microphone beside a message box. Press, talk, press again: the words appear in the box, you still send them.
  import { onMount } from 'svelte';
  import { voice, checkVoice, downloadVoice, stopVoiceDownload, startVoice, finishVoice, cancelVoice } from './voice.svelte.js';
  import { clock, megabytes } from './speech.js';
  import Icon from './Icon.svelte';

  let { id, ontext, disabled = false, down = false } = $props();
  let card = $state(false);
  let root = $state(null);
  const mine = $derived(voice.owner === id && voice.phase !== 'off');
  const failed = $derived(voice.owner === id && voice.phase === 'off' && voice.error);

  onMount(() => {
    if (voice.ready === null) checkVoice();
    return () => voice.owner === id && cancelVoice();
  });
  async function press() {
    if (voice.phase === 'on' && voice.owner === id) return finishVoice();
    if (voice.phase !== 'off') return;
    if (!(await checkVoice())) return (card = !card);
    card = false;
    startVoice(id, ontext);
  }
  function onKey(e) {
    if (e.key !== 'Escape' || !(mine || card)) return;
    e.preventDefault();
    e.stopPropagation();
    card = false;
    cancelVoice();
  }
  $effect(() => {
    if (!card) return;
    const away = (e) => root && !root.contains(e.target) && (card = false);
    addEventListener('pointerdown', away, true);
    return () => removeEventListener('pointerdown', away, true);
  });
</script>

<svelte:window onkeydowncapture={onKey} />

<span class="mic" bind:this={root}>
  {#if mine}
    <span class="live" role="status">
      {#if voice.phase === 'writing'}
        <span class="say">Writing…</span>
      {:else}
        <span class="bars" aria-hidden="true">{#each voice.levels as l, i (i)}<i style="height: {4 + l * 16}px"></i>{/each}</span>
        <span class="time">{voice.phase === 'starting' ? 'Opening…' : clock(voice.secs)}</span>
        <button class="icon" title="Throw it away (Esc)" aria-label="Cancel recording" onclick={cancelVoice}><Icon name="close" size={14} /></button>
        <button class="btn small done" title="Write it down" disabled={voice.phase !== 'on'} onclick={finishVoice}><Icon name="check" size={15} /> Done</button>
      {/if}
    </span>
  {:else}
    <button class="icon" title="Talk instead of typing" aria-label="Talk instead of typing" disabled={disabled || voice.phase !== 'off'} onclick={press}><Icon name="mic" size={18} /></button>
  {/if}
  {#if card || failed}
    <div class="card" class:down role="dialog" aria-label="Voice input">
      {#if failed}
        <p class="bad">{voice.error}</p>
        <button class="btn small" onclick={() => (voice.error = '')}>OK</button>
      {:else if voice.down}
        <b>Downloading… {Math.floor((voice.down.done / voice.down.total) * 100)}%</b>
        <span class="meter"><span style="width: {(voice.down.done / voice.down.total) * 100}%"></span></span>
        <p>{megabytes(voice.down.done)} of {megabytes(voice.down.total)}. You can go on working.</p>
        <button class="btn small" onclick={stopVoiceDownload}>Pause</button>
      {:else if voice.ready}
        <b>Voice input is ready</b>
        <p>Press the microphone and talk. Press Done, and the text appears in the box for you to check and send.</p>
        <button class="btn small primary" onclick={press}><Icon name="mic" size={15} /> Try it</button>
      {:else}
        <b>Talk instead of typing</b>
        <p>Needs one download of {megabytes(voice.size)}. After that it works without internet, in 25 European languages. What you say never leaves this computer.</p>
        {#if voice.error}<p class="bad">{voice.error}</p>{/if}
        <button class="btn small primary" onclick={downloadVoice}>Download</button>
      {/if}
    </div>
  {/if}
</span>

<style>
  .mic {
    position: relative;
    display: inline-flex;
    flex: none;
  }
  .live {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    height: 34px;
    padding: 0 3px 0 11px;
    border-radius: var(--r-m);
    background: var(--surface-3);
    white-space: nowrap;
  }
  .say {
    padding-right: 9px;
    color: var(--muted);
  }
  .bars {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 20px;
  }
  .bars i {
    width: 3px;
    border-radius: 2px;
    background: var(--err);
  }
  .time {
    min-width: 30px;
    font-variant-numeric: tabular-nums;
  }
  .done {
    height: 28px;
  }
  .card {
    position: absolute;
    right: 0;
    bottom: calc(100% + 10px);
    z-index: 32;
    width: 290px;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 9px;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    animation: rise 0.16s ease-out;
    font-size: var(--t-m);
  }
  .card.down {
    bottom: auto;
    top: calc(100% + 10px);
  }
  .card p {
    margin: 0;
    color: var(--fg-2);
    line-height: 1.45;
  }
  .card .bad {
    color: var(--err);
  }
  .meter {
    width: 100%;
    height: 6px;
    border-radius: 3px;
    overflow: hidden;
    background: var(--surface-3);
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
</style>
