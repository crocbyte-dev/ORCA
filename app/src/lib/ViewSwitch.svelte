<script>
  // Chat | Terminal for one session. compact = icons only (Board windows, tiles).
  import { setTabView } from './state.svelte.js';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';

  let { tab, compact = false } = $props();
</script>

{#if tab}
  <div class="seg quiet vs" class:compact use:slide role="group" aria-label="Show this session as">
    <button class:on={tab.view === 'chat'} title="Chat" aria-label="Chat" aria-pressed={tab.view === 'chat'} onclick={(e) => { e.stopPropagation(); setTabView(tab, 'chat'); }} onpointerdown={(e) => e.stopPropagation()}>
      <Icon name="chat" size={compact ? 14 : 16} />{#if !compact}<span>Chat</span>{/if}
    </button>
    <button class:on={tab.view !== 'chat'} title="Terminal" aria-label="Terminal" aria-pressed={tab.view !== 'chat'} onclick={(e) => { e.stopPropagation(); setTabView(tab, 'terminal'); }} onpointerdown={(e) => e.stopPropagation()}>
      <Icon name="terminal" size={compact ? 14 : 16} />{#if !compact}<span>Terminal</span>{/if}
    </button>
  </div>
{/if}

<style>
  .vs {
    flex: none;
  }
  .compact button {
    min-height: 22px;
    padding: 0 6px;
  }
</style>
