<script>
  // A terminal on the computer, with the keys a phone keyboard lacks.
  import { onMount } from 'svelte';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import '@xterm/xterm/css/xterm.css';
  import { ask, on, toast } from './link.svelte.js';
  import Icon from '../lib/Icon.svelte';

  let { id = null, root = false, tail = '', onclose } = $props();
  let box;
  let term;
  let ended = $state(false);
  let ctrl = $state(false);
  const KEYS = [['Esc', '\x1b'], ['Tab', '\t'], ['↑', '\x1b[A'], ['↓', '\x1b[B'], ['←', '\x1b[D'], ['→', '\x1b[C'], ['/', '/'], ['-', '-'], ['|', '|'], ['~', '~']];

  // one at a time and in order; keys typed meanwhile go together
  let out = '';
  let going = false;
  async function type(d) {
    if (ctrl && d.length === 1 && /[a-z\[\]\\ ]/i.test(d)) {
      d = String.fromCharCode(d.toUpperCase().charCodeAt(0) & 31);
      ctrl = false;
    }
    out += d;
    if (going || !id) return;
    going = true;
    try {
      while (out) {
        const now = out;
        out = '';
        await ask('term.write', { id, data: now });
      }
    } catch (e) {
      out = '';
      if (!ended) toast(e.message === 'admin' ? 'Admin access has ended.' : e);
    }
    going = false;
  }

  onMount(() => {
    term = new Terminal({ fontFamily: '"JetBrains Mono Variable", monospace', fontSize: 13, cursorBlink: true, scrollback: 3000, theme: { background: '#080b10', foreground: '#d7dde6', cursor: root ? '#ff9f0a' : '#a78bfa' } });
    const fit = new FitAddon();
    term.loadAddon(fit);
    const early = []; // output that arrives before the answer to term.open
    const off = [
      on('term', (d) => (id ? d.id === id && term.write(d.data) : early.push(d))),
      on('term-end', (d) => d.id === id && ((ended = true), term.write('\r\n\x1b[2m[closed]\x1b[0m\r\n'))),
      on('back', async () => {
        const mine = id && (await ask('term.list').catch(() => []))?.find((t) => t.id === id);
        if (!mine) return void (ended = true);
        term.reset();
        term.write(mine.tail);
      }),
    ];
    term.onData(type);
    document.fonts.load('13px "JetBrains Mono Variable"').catch(() => {}).finally(async () => {
      term.open(box);
      fit.fit();
      try {
        if (id) {
          term.write(tail ?? '');
          await ask('term.resize', { id, cols: term.cols, rows: term.rows });
        } else {
          id = (await ask('term.open', { root, cols: term.cols, rows: term.rows })).id;
          for (const d of early) if (d.id === id) term.write(d.data);
          if (out) type('');
        }
      } catch (e) {
        toast(e);
        onclose();
      }
      term.focus();
    });
    const ro = new ResizeObserver(() => {
      if (!term.element) return;
      fit.fit();
      if (id && !ended) ask('term.resize', { id, cols: term.cols, rows: term.rows }).catch(() => {});
    });
    ro.observe(box);
    return () => (off.forEach((f) => f()), ro.disconnect(), term.dispose());
  });
  async function close() {
    if (id && !ended) await ask('term.close', { id }).catch(() => {});
    onclose();
  }
  const paste = async () => type(await navigator.clipboard.readText().catch(() => (toast('Allow clipboard access to paste.'), '')));
</script>

<div class="shell" class:root>
  <header><button class="icon big" aria-label="Back, keep it running" onclick={onclose}><Icon name="left" size={20} /></button><b>{root ? 'Root terminal' : 'Terminal'}</b><button class="btn small ghost" onclick={close}>Close it</button></header>
  <div class="t" bind:this={box}></div>
  <div class="keys">
    <button class:on={ctrl} aria-pressed={ctrl} onpointerdown={(e) => (e.preventDefault(), (ctrl = !ctrl))}>Ctrl</button>
    <button onpointerdown={(e) => (e.preventDefault(), type('\x03'))}>^C</button>
    {#each KEYS as [n, k] (n)}<button onpointerdown={(e) => (e.preventDefault(), type(k))}>{n}</button>{/each}
    <button onclick={paste}>Paste</button>
  </div>
</div>

<style>
  .shell { position: fixed; inset: 0; height: 100dvh; z-index: 50; display: flex; flex-direction: column; background: #080b10; padding: env(safe-area-inset-top) 0 env(safe-area-inset-bottom); }
  .shell.root { box-shadow: inset 0 0 0 3px var(--attn); }
  header { flex: none; display: flex; align-items: center; gap: 6px; height: 50px; padding: 0 8px; background: var(--surface); }
  header b { flex: 1; }
  .root header { color: var(--attn); }
  .big { width: 44px; height: 44px; }
  .t { flex: 1; min-height: 0; padding: 6px 8px; overflow: hidden; }
  .keys { flex: none; display: flex; gap: 5px; overflow-x: auto; padding: 7px 8px; background: var(--surface); scrollbar-width: none; }
  .keys button { flex: none; min-width: 44px; height: 40px; padding: 0 10px; border-radius: 8px; background: var(--surface-3); font: 14px var(--mono); }
  .keys button.on { background: var(--accent); color: var(--on-accent); }
</style>
