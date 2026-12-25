<script module>
  // Terminals live here while no view shows them (still running, still sized), so switching between
  // Focus / Board / Tiles moves a terminal instead of restarting it.
  let park = null;
  function parking() {
    if (!park) {
      park = document.createElement('div');
      park.setAttribute('aria-hidden', 'true');
      park.style.cssText = 'position:fixed;left:-20000px;top:0;width:900px;height:600px;overflow:hidden;';
      document.body.appendChild(park);
    }
    return park;
  }
</script>

<script>
  // One real terminal running `claude` in a pseudo-terminal on the Rust side.
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import '@xterm/xterm/css/xterm.css';
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { app, attach, markExited, onTrustPrompt, toast, setAsking, markSeen, copyText, sessionLook } from './state.svelte.js';
  import { trustPromptKind, yesSelected, looksLikeQuestion, TRUST_DOWN, TRUST_ENTER, uriListToPaths, attachText } from './logic.js';

  import { phoneArgs } from './follow.svelte.js';

  let { tab, blocked = false } = $props();
  let el = null; // created imperatively so it can move between views without Svelte owning its place
  let term;
  let fit;
  let ready = $state(false);

  function safeFit() {
    if (!term || !el || el.offsetWidth === 0 || el.offsetHeight === 0) return;
    const { cols, rows } = term;
    fit.fit();
    if (term.cols !== cols || term.rows !== rows)
      invoke('pty_resize', { id: tab.termId, cols: term.cols, rows: term.rows }).catch(() => {});
  }

  onMount(() => {
    const id = tab.termId;
    const sessionId = tab.sessionId;
    el = document.createElement('div');
    el.className = 'yeacrew-term';
    el.addEventListener('pointerdown', () => {
      app.focusTerm = id;
      markSeen(tab.sessionId);
    });
    // Right-click belongs to Yeacrew's menu: Claude Code would otherwise see it too and paste straight away.
    for (const n of ['mousedown', 'mouseup']) el.addEventListener(n, (e) => e.button === 2 && e.stopPropagation(), true);
    // the right-click menu reads the selection and pastes through this
    el.yeacrew = { termId: () => tab.termId, selection: () => term.getSelection(), paste: () => (pasteSmart(''), term.focus()) };
    parking().appendChild(el);

    term = new Terminal({
      fontFamily: '"JetBrains Mono Variable", "JetBrains Mono", "DejaVu Sans Mono", monospace',
      fontSize: app.termFont,
      lineHeight: 1.18,
      cursorBlink: true,
      scrollback: 10000,
      allowTransparency: true,
      theme: {
        background: '#00000000',
        foreground: '#d7dde6',
        cursor: '#a78bfa',
        cursorAccent: '#080b10',
        selectionBackground: '#2e3a5299',
      },
    });
    // the cursor takes the chat's own colour
    $effect(() => {
      const c = sessionLook(tab.sessionId).colour;
      term.options.theme = { ...term.options.theme, cursor: c.startsWith('#') ? c : '#a78bfa' };
    });
    fit = new FitAddon();
    term.loadAddon(fit);

    let disposed = false;
    // the bundled font must be loaded before xterm measures its cells
    document.fonts
      .load(`${app.termFont}px "JetBrains Mono Variable"`)
      .catch(() => {})
      .finally(() => {
        if (disposed) return;
        term.open(el);
        safeFit();
        ready = true;
        start();
      });

    // Paste: text as text; copied files (file:// lists) as their paths; an image on the clipboard is saved
    // as a PNG and its path typed in (Claude Code shows it as [Image #n]).
    async function pasteSmart(text) {
      // the webview's clipboard API often returns nothing here, so Yeacrew reads the clipboard itself
      if (!text) {
        try {
          const c = await invoke('clipboard_paste');
          if (c.kind === 'image') return term.paste(attachText([c.path]));
          if (c.kind === 'text') text = c.text;
        } catch (e) {
          return toast(`Couldn't read the clipboard: ${e}`, true);
        }
      }
      if (!text) return toast('Nothing to paste.');
      const paths = uriListToPaths(text);
      term.paste(paths ? attachText(paths) : text);
    }
    // plain Ctrl+V arrives as a browser paste event
    el.addEventListener(
      'paste',
      (e) => {
        const text = e.clipboardData?.getData('text/plain') ?? '';
        const uris = e.clipboardData?.getData('text/uri-list') ?? '';
        if (text && !uriListToPaths(text) && !uris) return; // ordinary text: xterm pastes it
        e.preventDefault();
        e.stopPropagation();
        pasteSmart(uris || text);
      },
      true,
    );
    // drop files (file manager, browser) onto the session: their paths are typed in
    const hasFiles = (e) => [...(e.dataTransfer?.types ?? [])].some((t) => t === 'Files' || t === 'text/uri-list');
    el.addEventListener('dragover', (e) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      el.classList.add('dropping');
    });
    el.addEventListener('dragleave', () => el.classList.remove('dropping'));
    el.addEventListener('drop', async (e) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      el.classList.remove('dropping');
      let paths = uriListToPaths(e.dataTransfer.getData('text/uri-list'));
      if (!paths?.length) {
        paths = [];
        for (const f of e.dataTransfer.files ?? []) {
          try {
            paths.push(await invoke('save_attachment', { name: f.name || 'dropped', bytes: [...new Uint8Array(await f.arrayBuffer())] }));
          } catch (err) {
            toast(err, true);
          }
        }
      }
      if (paths.length) {
        term.paste(attachText(paths));
        app.focusTerm = id;
        term.focus();
      }
    });

    // Ctrl+Shift+C / Ctrl+Shift+V like a normal Linux terminal (plain Ctrl+C stays "interrupt").
    term.attachCustomKeyEventHandler((e) => {
      // plain Ctrl+V: Yeacrew pastes (text, copied files, or a clipboard image saved as a file). Sent through,
      // Claude Code would try to read images itself with xclip, which most Linux setups don't have.
      if (e.type === 'keydown' && e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && e.code === 'KeyV') {
        e.preventDefault();
        pasteSmart('');
        return false;
      }
      if (e.type !== 'keydown' || !e.ctrlKey || !e.shiftKey) return true;
      if (e.code === 'KeyC') {
        if (term.hasSelection()) copyText(term.getSelection(), false);
        return false;
      }
      if (e.code === 'KeyV') {
        e.preventDefault();
        pasteSmart('');
        return false;
      }
      return true;
    });

    // Watch the first output for Claude Code's "trust this folder?" question (see onTrustPrompt).
    const started = Date.now();
    let early = '';
    let trustSeen = false;
    let lastData = Date.now();
    let capture = null; // output collected after we press Down
    // Recent output, to see when the session is asking something (never type into a question).
    let askTimer = null;
    // What the terminal shows right now (not the raw stream: a question that was answered and redrawn
    // away must stop counting, or nothing would ever be typed into that session again).
    const screenText = () => {
      const b = term.buffer.active;
      const lines = [];
      for (let i = b.viewportY; i < b.viewportY + term.rows; i++) lines.push(b.getLine(i)?.translateToString(true) ?? '');
      return lines.join('\n');
    };
    const checkAsking = () => {
      askTimer = null;
      setAsking(sessionId, looksLikeQuestion(screenText()));
    };

    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const send = (data) => invoke('pty_write', { id, data }).catch(() => {});

    /** Answer "Yes" safely: wait until Claude stops drawing, press Down, and press Enter ONLY once the
     *  screen shows the arrow on "Yes" (keys sent too early are lost and Enter would pick "No, exit"). */
    async function answerYes() {
      for (let tries = 0; tries < 2; tries++) {
        const t0 = Date.now();
        while (Date.now() - lastData < 600 && Date.now() - t0 < 5000) await sleep(100);
        capture = '';
        await send(TRUST_DOWN);
        const t1 = Date.now();
        while (Date.now() - t1 < 1500 && !yesSelected(capture)) await sleep(50);
        const ok = yesSelected(capture);
        const nothingRedrawn = capture === '';
        capture = null;
        if (ok) return send(TRUST_ENTER);
        // Down got no redraw at all = it was lost, so one more try is safe. If the screen changed but
        // doesn't show "❯ Yes", stop pressing keys and leave it to the user.
        if (!nothingRedrawn) break;
      }
      toast('Could not select "Yes" on Claude\'s trust question — please choose it yourself (↓ then Enter).', true);
    }

    const detach = attach(id, {
      data: (d) => {
        term.write(d);
        lastData = Date.now();
        if (capture !== null) capture = (capture + d).slice(-8000);
        if (!askTimer) askTimer = setTimeout(checkAsking, 250);
        if (!trustSeen && Date.now() - started < 60_000) {
          early = (early + d).slice(-16_000);
          const kind = trustPromptKind(early);
          if (kind) {
            trustSeen = true; // once per start
            early = '';
            onTrustPrompt(tab, kind).then((yes) => yes && answerYes());
          }
        }
      },
      exit: (code) => {
        markExited(id, code);
        setAsking(sessionId, false);
        term.write(`\r\n\x1b[2m[session ended${code != null ? ` · code ${code}` : ''}]\x1b[0m\r\n`);
      },
    });
    term.onData((d) => invoke('pty_write', { id, data: d }).catch(() => {}));

    function start() {
      invoke('pty_spawn', { id, cwd: tab.cwd, args: tab.args, cols: term.cols, rows: term.rows, provider: tab.provider ?? null, phone: phoneArgs(tab) }).catch((e) => {
        term.write(`\x1b[31mCould not start claude: ${e}\x1b[0m\r\n`);
        markExited(id, null);
      });
    }

    const ro = new ResizeObserver(() => safeFit());
    ro.observe(el);

    return () => {
      disposed = true;
      ro.disconnect();
      detach();
      clearTimeout(askTimer);
      setAsking(sessionId, false);
      invoke('pty_kill', { id }).catch(() => {});
      term.dispose();
      el.remove();
    };
  });

  // Move the terminal into the view that shows it now (or back to the parking spot).
  $effect(() => {
    const slot = app.slots[tab.termId];
    if (!el || !ready) return;
    const target = slot ?? parking();
    if (el.parentNode !== target) target.appendChild(el);
    requestAnimationFrame(() => {
      safeFit();
      if (slot && app.focusTerm === tab.termId) term?.focus();
    });
  });

  // keyboard focus follows the session you picked
  $effect(() => {
    if (ready && app.focusTerm === tab.termId && app.slots[tab.termId]) requestAnimationFrame(() => term?.focus());
  });

  // text size from Settings
  $effect(() => {
    const size = app.termFont;
    if (term && ready && term.options.fontSize !== size) {
      term.options.fontSize = size;
      safeFit();
    }
  });

  // over budget in block mode: keystrokes are ignored until overridden
  $effect(() => {
    if (term) term.options.disableStdin = blocked;
  });
</script>

<style>
  :global(.yeacrew-term) {
    position: absolute;
    inset: 8px 6px 6px 12px;
  }
  :global(.yeacrew-term.dropping) {
    outline: 2px dashed var(--accent);
    outline-offset: 2px;
    border-radius: var(--r-m);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  :global(.yeacrew-term .xterm-viewport) {
    background: transparent !important;
  }
</style>
