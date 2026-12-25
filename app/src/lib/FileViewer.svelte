<script>
  import { baseName } from './logic.js';
  // File viewer: Markdown (formatted or raw), PDF, images and text. Opens from file paths in chats (tool
  // cards, links, `code`), attachment chips and the chat box's file button. Anything it can't show gets a
  // clear message and "Open with system app" instead of breaking.
  import { invoke } from '@tauri-apps/api/core';
  import { renderMarkdown } from './markdown.js';
  import { app, toast, openFile } from './state.svelte.js';
  import { bytes as fmtBytes } from './logic.js';
  import { filePathOf } from './chatlogic.js';
  import Icon from './Icon.svelte';
  import { slide } from './motion.js';
  import PdfView from './PdfView.svelte';

  const TEXT_MAX = 2 * 1024 * 1024; // characters shown of a text file
  const MD_MAX = 1024 * 1024; // larger Markdown shows raw (formatting it would freeze the window)

  let state = $state({ loading: true, kind: '', text: '', data: null, url: '', size: 0, error: '', cut: false });
  let raw = $state(false);
  let url = '';

  const path = $derived(app.viewer?.path ?? '');
  const name = $derived(baseName(path));
  const ext = $derived((name.match(/\.([^.]+)$/)?.[1] ?? '').toLowerCase());

  function kindOf(e) {
    if (e === 'pdf') return 'pdf';
    if (['md', 'markdown', 'mdx'].includes(e)) return 'md';
    if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'ico', 'avif'].includes(e)) return 'image';
    return 'text';
  }

  $effect(() => {
    const p = path;
    if (!p) return;
    let dead = false;
    raw = false;
    state = { loading: true, kind: kindOf(ext), text: '', data: null, url: '', size: 0, error: '', cut: false };
    (async () => {
      try {
        const info = await invoke('file_info', { path: p });
        if (!info.exists) throw new Error('This file does not exist (any more).');
        if (info.isDir) throw new Error('That is a folder, not a file.');
        const buf = new Uint8Array(await invoke('read_file', { path: p }));
        if (dead) return;
        const k = kindOf(ext);
        if (k === 'pdf') {
          state = { ...state, loading: false, size: buf.length, data: buf };
        } else if (k === 'image') {
          const type = ext === 'svg' ? 'image/svg+xml' : `image/${ext === 'jpg' ? 'jpeg' : ext}`;
          url = URL.createObjectURL(new Blob([buf], { type }));
          state = { ...state, loading: false, size: buf.length, url };
        } else {
          const head = buf.subarray(0, 8000);
          if (head.includes(0)) throw new Error(`Yeacrew can't show this kind of file (.${ext || 'binary'}).`);
          let text = new TextDecoder('utf-8', { fatal: false }).decode(buf);
          const cut = text.length > TEXT_MAX;
          if (cut) text = text.slice(0, TEXT_MAX);
          state = { ...state, loading: false, size: buf.length, text, cut };
          if (k === 'md' && text.length > MD_MAX) raw = true;
        }
      } catch (e) {
        if (!dead) state = { ...state, loading: false, error: String(e?.message ?? e) };
      }
    })();
    return () => {
      dead = true;
      if (url) URL.revokeObjectURL(url);
      url = '';
    };
  });

  const html = $derived.by(() => {
    if (state.kind !== 'md' || raw || !state.text) return '';
    try {
      return renderMarkdown(state.text);
    } catch {
      return '';
    }
  });

  const close = () => (app.viewer = null);
  async function external() {
    try {
      await invoke('open_external', { path });
    } catch (e) {
      toast(e, true);
    }
  }
  async function copyPath() {
    try {
      await invoke('clipboard_copy', { text: path });
      toast('Path copied.');
    } catch (e) {
      toast(e, true);
    }
  }
  // links inside Markdown: local files open here, web links are left alone (copied)
  function onClick(e) {
    const a = e.target.closest?.('a');
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute('href') ?? '';
    const dir = path.slice(0, Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')));
    const local = filePathOf(href) ?? (/^[^:#?]+\.[A-Za-z0-9]{1,8}$/.test(href) ? `${dir}/${href.replace(/^\.\//, '')}` : null);
    if (local) openFile(local);
    else if (/^https?:/.test(href)) invoke('clipboard_copy', { text: href }).then(() => toast('Web link copied — paste it in your browser.'));
  }
</script>

{#if app.viewer}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="scrim" onclick={close}></div>
  <div class="viewer" role="dialog" aria-label="File: {name}">
    <header>
      <Icon name="note" size={15} />
      <span class="nm ellipsis" title={path}><b>{name}</b> <span class="muted mono small">{path.replace(/^\/home\/[^/]+/, '~')}</span></span>
      {#if state.size}<span class="muted small mono">{fmtBytes(state.size)}</span>{/if}
      <span class="spacer"></span>
      {#if state.kind === 'md' && !state.error}
        <div class="seg small-seg" use:slide role="group" aria-label="Markdown view">
          <button class:on={!raw} disabled={state.text.length > MD_MAX} title={state.text.length > MD_MAX ? 'Too big to format — shown raw' : ''} onclick={() => (raw = false)}>Formatted</button>
          <button class:on={raw} onclick={() => (raw = true)}>Raw</button>
        </div>
      {/if}
      <button class="btn small ghost" onclick={copyPath}>Copy path</button>
      <button class="btn small ghost" onclick={external}><Icon name="expand" size={12} /> Open with system app</button>
      <button class="icon" aria-label="Close the viewer" title="Close (Esc)" onclick={close}><Icon name="close" size={14} stroke={2} /></button>
    </header>
    <div class="content">
      {#if state.loading}
        <p class="muted center">Loading…</p>
      {:else if state.error}
        <div class="err">
          <p>{state.error}</p>
          <button class="btn small" onclick={external}>Open with system app</button>
        </div>
      {:else if state.kind === 'pdf'}
        <PdfView bytes={state.data} onerror={(m) => (state = { ...state, error: m })} />
      {:else if state.kind === 'image'}
        <div class="img"><img src={state.url} alt={name} /></div>
      {:else if state.kind === 'md' && !raw && html}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
        <article class="md" onclick={onClick}>{@html html}</article>
      {:else}
        <pre class="txt">{state.text}</pre>
      {/if}
      {#if state.cut}<p class="muted center small">Only the first {fmtBytes(TEXT_MAX)} are shown — open it with the system app for the rest.</p>{/if}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 60;
  }
  .viewer {
    position: fixed;
    inset: 56px 6vw 28px;
    z-index: 61;
    display: flex;
    flex-direction: column;
    border-radius: var(--r-l);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px 8px 14px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .nm {
    min-width: 0;
  }
  .small {
    font-size: var(--t-s);
  }
  .spacer {
    flex: 1;
  }
  .small-seg button {
    font-size: var(--t-s);
    padding: 3px 9px;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: auto;
    background: var(--term-bg);
    display: flex;
    flex-direction: column;
  }
  .content > :global(.pdf) {
    flex: 1;
  }
  .center {
    text-align: center;
  }
  .err {
    margin: 60px auto;
    text-align: center;
    color: var(--fg-2);
    max-width: 460px;
  }
  .img {
    flex: 1;
    display: grid;
    place-items: center;
    padding: 20px;
  }
  .img img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    background: repeating-conic-gradient(#8882 0 25%, transparent 0 50%) 0 0 / 16px 16px;
  }
  .txt {
    margin: 0;
    padding: 16px 20px;
    font: var(--t-m)/1.55 var(--mono);
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--fg-2);
  }
  .md {
    max-width: 860px;
    width: 100%;
    margin: 0 auto;
    padding: 22px 28px 40px;
    box-sizing: border-box;
    line-height: 1.65;
    font-size: var(--t-l);
    word-break: break-word;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3) {
    color: var(--accent-fg);
    margin: 18px 0 8px;
    line-height: 1.3;
  }
  .md :global(h1) {
    font-size: var(--t-xl);
  }
  .md :global(h2) {
    font-size: var(--t-xl);
    border-bottom: 1px solid var(--line);
    padding-bottom: 4px;
  }
  .md :global(h3) {
    font-size: var(--t-l);
  }
  .md :global(code) {
    font: var(--t-m) var(--mono);
    background: var(--surface-3);
    padding: 1px 5px;
    border-radius: var(--r-s);
  }
  .md :global(pre) {
    background: var(--surface);
    border: 1px solid var(--line-2);
    border-radius: var(--r-m);
    padding: 10px 12px;
    overflow-x: auto;
  }
  .md :global(pre code) {
    background: none;
    padding: 0;
  }
  .md :global(table) {
    border-collapse: collapse;
    display: block;
    overflow-x: auto;
    margin: 8px 0;
  }
  .md :global(th),
  .md :global(td) {
    border: 1px solid var(--line-2);
    padding: 5px 9px;
    text-align: left;
  }
  .md :global(a) {
    color: var(--accent-fg);
  }
  .md :global(blockquote) {
    margin: 6px 0;
    padding-left: 12px;
    border-left: 3px solid var(--line-2);
    color: var(--fg-2);
  }
  .md :global(img) {
    max-width: 100%;
  }
  .md :global(hr) {
    border: none;
    border-top: 1px solid var(--line);
  }
</style>
