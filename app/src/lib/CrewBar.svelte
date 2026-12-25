<script>
  // In the top bar of a project with a crew: is it passing work on, how much of today's limit is used, pause / go on.
  import { crewOf, autoTalkOf, autoTalkUsed, startAutoTalk, pauseAutoTalk } from './state.svelte.js';
  import { wayOf } from './crews.js';
  import { fmtTokens } from './logic.js';
  import Icon from './Icon.svelte';
  let { project } = $props();
  const crew = $derived(crewOf(project.id));
  const at = $derived(autoTalkOf(project.id));
  const used = $derived(autoTalkUsed(project));
  const limit = $derived(at.daily || 0);
  const going = $derived(at.on && !at.paused);
  const why = { day: 'Daily limit reached', rounds: 'Many rounds done' };
  const go = () => (at.on && !why[at.reason] ? pauseAutoTalk(project.id, false) : startAutoTalk(project.id));
</script>

{#if crew && wayOf(crew.way).auto}
  <span class="crew" title="{going ? 'The crew passes work on by itself.' : 'The crew passes nothing on until you press Go on.'} Used today: {fmtTokens(used)}{limit ? ` of ${fmtTokens(limit)}` : ''} tokens.">
    <span class="dot" class:working={going}></span>
    <span class="t">{going ? 'Crew on' : why[at.reason] ?? 'Crew paused'}{limit ? ` · ${fmtTokens(used)}/${fmtTokens(limit)}` : ''}</span>
    {#if going}<button class="icon sm" title="Pause the crew" aria-label="Pause the crew" onclick={() => pauseAutoTalk(project.id)}><Icon name="pause" size={13} /></button>
    {:else}<button class="icon sm" title={at.reason === 'day' ? 'Go on, with as much again' : 'Go on'} aria-label="Let the crew go on" onclick={go}><Icon name="play" size={13} /></button>{/if}
  </span>
{/if}

<style>
  .crew {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 4px 0 12px;
    border-radius: var(--r-m);
    background: var(--surface-2);
    font-size: var(--t-s);
    color: var(--fg-2);
    white-space: nowrap;
  }
  @media (max-width: 1180px) {
    .t {
      display: none;
    }
  }
</style>
