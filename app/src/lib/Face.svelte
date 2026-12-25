<script>
  // An agent, as you chose to see them: a character that shows what it is doing, two letters, or a status dot.
  // Colour: --accent of whatever it sits in, or `colour`. Small ones stay still; only big ones move.
  import { faceCfg } from './facecfg.svelte.js';
  import { FACES, resolveFace, moodOf, lettersOf } from './faces.js';

  let { label = '', id = null, status = null, size = 34, colour = null, show = null } = $props();
  // id = role id (its saved character); show = draw exactly this character (pickers)
  const how = $derived(show ? 'chars' : faceCfg.how);
  const mood = $derived(status == null ? null : moodOf(status));
  const f = $derived(show ? resolveFace(show) : resolveFace(id ? faceCfg.looks[`r:${id}`]?.face : null, label));
  const d = $derived(f.id ? FACES[f.id] : null);
  const asleep = $derived(mood === 'off' || mood === 'idle');
</script>

{#if how === 'dots'}
  {#if status != null}<span class="dot {status}" aria-hidden="true"></span>{/if}
{:else}
  <span class="face {mood ?? ''}" class:small={size < 30} class:off={mood === 'off'} style="--z: {size}px;{colour ? ` --accent: ${colour};` : ''}" aria-hidden="true">
    {#if f.src}
      <img src={f.src} alt="" />
    {:else if how === 'letters'}
      <span class="let">{lettersOf(label)}</span>
    {:else}
      <svg viewBox="0 0 48 48"><g class="all">{@html d.body}<g class="look">{#if asleep}{@html d.shut}{:else}<g class="eyes" style="animation-delay: -{(label.length * 1.7) % 6}s">{@html d.eyes}</g>{/if}</g>{@html d.front}</g></svg>
    {/if}
    {#if mood === 'working' || mood === 'need'}<i class="mark"></i>{/if}
  </span>
{/if}

<style>
  .face {
    position: relative;
    display: inline-block;
    flex: none;
    width: var(--z);
    height: var(--z);
    line-height: 0;
  }
  svg {
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .off svg,
  .off .let,
  .off img {
    opacity: 0.6;
  }
  .face :global(.body) {
    fill: var(--accent);
  }
  .face :global(.ink) {
    fill: var(--on-accent);
  }
  .face :global(.ex) {
    fill: var(--fg);
  }
  .face :global(.st),
  .face :global(.as) {
    fill: none;
    stroke: var(--on-accent);
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .face :global(.as) {
    stroke: var(--fg);
  }
  img,
  .let {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    border-radius: 34%;
    object-fit: cover;
  }
  .let {
    background: var(--accent);
    color: var(--on-accent);
    font: 700 calc(var(--z) * 0.4) / 1 var(--sans);
  }
  .mark {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: max(9px, calc(var(--z) * 0.32));
    height: max(9px, calc(var(--z) * 0.32));
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 2px var(--behind, var(--surface));
  }
  .need .mark {
    background: var(--attn);
  }
  .eyes {
    transform-box: fill-box;
    transform-origin: center;
  }
  .working:not(.small) .eyes {
    animation: face-blink 6s step-end infinite; /* loops move in steps: smooth ones redraw the window 60 times a second */
  }
  .working:not(.small) .look {
    animation: face-look 3s infinite steps(3);
  }
  .need:not(.small) .all {
    transform-origin: 50% 100%;
    animation: face-hop 2.6s 3; /* asks for attention, then waits quietly */
  }
  @keyframes face-blink {
    0%,
    95%,
    100% {
      transform: scaleY(1);
    }
    97.5% {
      transform: scaleY(0.1);
    }
  }
  @keyframes face-look {
    0%,
    20%,
    100% {
      transform: translateX(-2.5px);
    }
    45%,
    70% {
      transform: translateX(2.5px);
    }
  }
  @keyframes face-hop {
    0%,
    78%,
    100% {
      transform: none;
    }
    84% {
      transform: translateY(-4px);
    }
    90% {
      transform: scaleY(0.94);
    }
  }
</style>
