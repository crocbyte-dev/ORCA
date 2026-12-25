<script>
  // Every started session has exactly one live view, mounted here for as long as its tab exists: Yeacrew's chat
  // (default) or the real terminal. Views only provide a slot (use:termSlot); the session moves into it.
  import { app } from './state.svelte.js';
  import Term from './Term.svelte';
  import ChatView from './ChatView.svelte';
</script>

{#each app.tabs as tab (tab.termId)}
  {#if tab.started}
    {#if tab.view === 'chat'}
      <ChatView {tab} />
    {:else}
      <Term {tab} blocked={!!tab.blocked} />
    {/if}
  {/if}
{/each}
