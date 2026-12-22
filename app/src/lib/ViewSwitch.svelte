<script>
  // Chat | Terminal for one session. compact = icons only (Board windows, tiles).
  import { setTabView } from './state.svelte.js';
  import Icon from './Icon.svelte';

  let { tab, compact = false } = $props();
</script>

{#if tab}
  <div class="vs" class:compact role="group" aria-label="Show this session as">
    <button class:on={tab.view === 'chat'} title="Chat" aria-label="Chat" aria-pressed={tab.view === 'chat'} onclick={(e) => { e.stopPropagation(); setTabView(tab, 'chat'); }} onpointerdown={(e) => e.stopPropagation()}>
      <Icon name="chat" size={compact ? 11 : 13} stroke={2} />{#if !compact}<span>Chat</span>{/if}
    </button>
    <button class:on={tab.view !== 'chat'} title="Terminal" aria-label="Terminal" aria-pressed={tab.view !== 'chat'} onclick={(e) => { e.stopPropagation(); setTabView(tab, 'terminal'); }} onpointerdown={(e) => e.stopPropagation()}>
      <Icon name="terminal" size={compact ? 11 : 13} stroke={2} />{#if !compact}<span>Terminal</span>{/if}
    </button>
  </div>
{/if}

<style>
  .vs {
    display: inline-flex;
    flex: none;
    padding: 2px;
    border-radius: 8px;
    border: 1px solid var(--line-2);
    background: var(--surface-2);
  }
  .vs button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 10px;
    border-radius: 6px;
    color: var(--muted);
    white-space: nowrap;
  }
  .vs button.on {
    background: var(--accent);
    color: #111;
    font-weight: 600;
  }
  .vs.compact button {
    height: 20px;
    width: 24px;
    padding: 0;
    justify-content: center;
  }
</style>
