<script>
  // Something from a folder, a file or GitHub: look first, then add.
  import { app } from './state.svelte.js';
  import { addStaged } from './crew.svelte.js';
  import { plural } from './logic.js';
  import StageItems from './StageItems.svelte';
  let picked = $state([]);
  let busy = $state(false);
  const s = $derived(app.stage);
  // one thing: it is what you came for. Many: you choose
  $effect(() => {
    picked = s?.items.length === 1 ? [s.items[0].rel] : [];
  });
  async function add() {
    busy = true;
    try {
      await addStaged(picked);
    } catch {
    } finally {
      busy = false;
    }
  }
</script>

{#if s}
  <div class="backdrop" role="presentation">
    <div class="sheet look" role="dialog" aria-label="Look before you add it">
      <h3>Look before you add it</h3>
      <p class="muted">Found {plural(s.items.length, 'thing')} in <span class="mono src">{s.source}</span>. Add only what comes from someone you trust: Claude follows what is written here, and Yeacrew can’t check if it is safe.</p>
      <div class="scroll"><StageItems items={s.items} bind:picked /></div>
      <div class="buttons">
        <button class="btn" onclick={() => (app.stage = null)}>Cancel</button>
        <button class="btn primary" disabled={!picked.length || busy} onclick={add}>{picked.length > 1 ? `Add ${picked.length}` : 'Add'}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .look {
    width: min(680px, calc(100vw - 40px));
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  p {
    margin: 0 0 14px;
  }
  .src {
    font-size: var(--t-s);
    color: var(--fg-2);
    overflow-wrap: anywhere;
  }
  .scroll {
    overflow-y: auto;
    min-height: 0;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
