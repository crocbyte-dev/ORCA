<script module>
  // Chats live here while no view shows them (still running), like terminals: switching Focus / Board / Tiles
  // moves the chat instead of restarting it.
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
  // One session shown as ORCA's own chat: `claude` in stream-json mode (chat.rs), drawn from chatlogic.js items.
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { renderMarkdown } from './markdown.js';
  import {
    app, chatSay, chatAnswer, chatAnswerQuestion, interruptTab, restartTab, markExited, markSeen, toast, sessionBudget,
    linkOf, providerById, attachPaths, chatSetModel, chatSetEffort, chatSetMode, editAndResend, openFile,
  } from './state.svelte.js';
  import {
    newChat, fromHistory, toolSummary, toolDiff, alwaysLabel, isImagePath, initLine, slashQuery, filterCommands, mentionAt,
    filterFiles, suggestReplies, editPoint, itemText, filePathOf,
  } from './chatlogic.js';
  import { providerModels, fmtTokens, shortModel, uriListToPaths, PERM_MODES, permLabel } from './logic.js';
  import Icon from './Icon.svelte';
  import Pick from './Pick.svelte';

  let { tab } = $props();
  let el = $state(null);
  let scroller = $state(null);
  let ready = $state(false);
  let stick = true;
  let open = $state({}); // tool id -> expanded?
  let denyWhy = $state(null); // requestId being denied with a reason
  let why = $state('');
  let picks = $state({}); // AskUserQuestion: question -> chosen label
  let dropping = $state(false);

  const chat = $derived(app.chats[tab.termId]);
  const draft = $derived(app.drafts[tab.termId] ?? { text: '', files: [] });
  const link = $derived(linkOf(tab.sessionId));
  const bud = $derived(link ? sessionBudget(link.node, tab.sessionId) : null);
  const perm = $derived(chat?.perms[0] ?? null);
  const who = $derived(tab.title.split(' · ')[0]);

  function ensureDraft() {
    return (app.drafts[tab.termId] ??= { text: '', files: [] });
  }

  const md = (t) => renderMarkdown(t, { copyButtons: true });

  onMount(() => {
    const id = tab.termId;
    app.chats[id] = newChat();
    (async () => {
      const fork = tab.fork; // an edited prompt: history up to just before it, then send the new text
      try {
        const lines = await invoke('chat_history', { sessionId: tab.sessionId, limit: 400, until: fork?.at ?? null });
        if (app.chats[id]) fromHistory(app.chats[id], lines);
      } catch {}
      ready = true;
      await scrollDown(true);
      try {
        await invoke('chat_start', { id, cwd: tab.cwd, args: tab.args, provider: tab.provider ?? null });
        await invoke('chat_send', { id, line: initLine() });
        if (fork?.text) await chatSay(tab, fork.text);
        // "New chat" with a first message
        const first = tab.first;
        if (first) {
          tab.first = null;
          await chatSay(tab, first.text, first.files ?? []);
        }
      } catch (e) {
        app.chats[id]?.items.push({ kind: 'note', key: 'start', text: `Could not start claude: ${e}`, tone: 'error' });
        markExited(id, null);
      }
    })();
    return () => {
      invoke('chat_kill', { id }).catch(() => {});
      delete app.chats[id];
      el?.remove();
    };
  });

  // move into the view that shows this session now (or back to the parking spot)
  $effect(() => {
    const slot = app.slots[tab.termId];
    if (!el) return;
    const target = slot ?? parking();
    if (el.parentNode !== target) {
      target.appendChild(el);
      scrollDown(true);
    }
  });

  // Follow the conversation while you're at the bottom: whenever the content grows (new text, a tool result,
  // an image finishing loading, a card opening) the feed scrolls with it. Scroll up and it stays put; the
  // "↓ latest" button (or sending a message) brings you back.
  let col = $state(null);
  let away = $state(false);
  let programmatic = false;
  let lastTop = 0;
  $effect(() => {
    if (!col || !scroller) return;
    const ro = new ResizeObserver(() => stick && pin());
    ro.observe(col);
    ro.observe(scroller);
    return () => ro.disconnect();
  });
  $effect(() => {
    chat?.items.length;
    chat?.live && Object.values(chat.live.blocks).map((b) => b.text).join('');
    chat?.perms.length;
    chat?.busy;
    if (stick) scrollDown();
  });
  // a permission prompt needs you: bring it into view even if you had scrolled up
  let lastPerm = null;
  $effect(() => {
    const p = chat?.perms[0] ?? null;
    if (p && p !== lastPerm) scrollDown(true);
    lastPerm = p;
  });
  function pin() {
    if (!scroller) return;
    stick = true;
    programmatic = true;
    scroller.scrollTop = scroller.scrollHeight;
    lastTop = scroller.scrollTop;
    away = false;
    requestAnimationFrame(() => (programmatic = false));
  }
  // force: pin even if a scroll event in between said otherwise (moving the chat between views resets its
  // scroll position to the top, which used to switch following off)
  let forceUntil = 0;
  async function scrollDown(force = false) {
    if (force) {
      stick = true;
      forceUntil = performance.now() + 400;
    }
    await tick();
    // after layout (formatted text and images change the height), twice to be safe
    requestAnimationFrame(() => {
      if (force || stick) pin();
      requestAnimationFrame(() => (force || stick) && pin());
    });
  }
  // Only YOU can stop the following: the view moved up (wheel, scrollbar, keys). New text arriving makes the
  // gap to the bottom grow too — that used to be read as "scrolled away" when a reply came in big chunks.
  function onScroll() {
    const top = scroller.scrollTop;
    const gap = scroller.scrollHeight - top - scroller.clientHeight;
    const movedUp = top < lastTop - 2;
    lastTop = top;
    if (performance.now() < forceUntil) return pin();
    // only a move up that YOU made stops following. Content that shrinks for a moment (a streamed reply
    // being swapped for the finished one, a code block re-rendering) also lowers scrollTop; that's not you.
    if (movedUp && !programmatic && performance.now() < userUntil) stick = false;
    else if (gap < 80) stick = true; // back at (or near) the bottom: follow again
    if (stick && gap > 0) pin();
    away = !stick && gap > 200;
  }
  // wheel / keys up = you want to read back: stop following right away (even mid-stream). Scrolling inside a
  // code block or tool output that can still scroll itself doesn't count: that's reading the block.
  let userUntil = 0;
  const markUser = () => (userUntil = performance.now() + 600);
  function innerCanScrollUp(el) {
    for (let n = el; n && n !== scroller; n = n.parentElement) {
      if (n.scrollHeight > n.clientHeight + 1 && n.scrollTop > 0 && /auto|scroll/.test(getComputedStyle(n).overflowY)) return true;
    }
    return false;
  }
  function onWheel(e) {
    if (e.deltaY >= 0 || innerCanScrollUp(e.target)) return;
    markUser();
    stick = false;
  }
  const onFeedKey = (e) => ['ArrowUp', 'PageUp', 'Home'].includes(e.key) && markUser();

  // ---- composer
  let input = $state(null);
  async function send(textOverride = null) {
    const d = ensureDraft();
    const text = (textOverride ?? d.text).trim();
    const files = textOverride == null ? d.files : [];
    if ((!text && !files.length) || tab.exited || tab.blocked) return;
    if (textOverride == null) {
      d.text = '';
      d.files = [];
    }
    menu = null;
    scrollDown(true);
    try {
      await chatSay(tab, text, files);
    } catch (e) {
      toast(e, true);
      if (textOverride == null) {
        d.text = text;
        d.files = files;
      }
    }
  }

  // "/" commands and "@" files: a small menu above the box
  let menu = $state(null); // { kind: 'cmd' | 'file', items, cur, start? }
  let files = $state(null); // project files for @ (loaded on first use)
  let caret = $state(0);
  async function updateMenu() {
    const text = draft.text;
    const q = slashQuery(text);
    if (q !== null && chat?.commands?.length) {
      const items = filterCommands(chat.commands, q);
      menu = items.length ? { kind: 'cmd', items, cur: Math.min(menu?.kind === 'cmd' ? menu.cur : 0, items.length - 1) } : null;
      return;
    }
    const m = mentionAt(text, caret);
    if (m) {
      if (!files) {
        files = [];
        try {
          files = await invoke('list_files', { root: tab.cwd });
        } catch {}
      }
      const items = filterFiles(files, m.q).map((f) => ({ name: f }));
      menu = items.length ? { kind: 'file', items, cur: 0, start: m.start } : null;
      return;
    }
    menu = null;
  }
  function pickMenu(i = menu?.cur ?? 0) {
    const it = menu?.items[i];
    if (!it) return;
    const d = ensureDraft();
    if (menu.kind === 'cmd') {
      d.text = `/${it.name}${it.argumentHint ? ' ' : ''}`;
      menu = null;
      if (!it.argumentHint) send();
    } else {
      const before = d.text.slice(0, menu.start);
      const after = d.text.slice(caret);
      d.text = `${before}@${it.name} ${after.replace(/^\S*/, '')}`;
      menu = null;
      tick().then(() => {
        const pos = before.length + it.name.length + 2;
        input?.setSelectionRange(pos, pos);
        input?.focus();
      });
    }
  }
  const lastOwn = () => [...(chat?.items ?? [])].reverse().find((i) => i.kind === 'user' && !i.orca)?.text ?? '';
  function onKey(e) {
    if (menu) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        menu.cur = (menu.cur + (e.key === 'ArrowDown' ? 1 : -1) + menu.items.length) % menu.items.length;
        return;
      }
      if ((e.key === 'Enter' && !e.shiftKey) || e.key === 'Tab') {
        e.preventDefault();
        pickMenu();
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        menu = null;
        return;
      }
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    } else if (e.key === 'ArrowUp' && !draft.text && lastOwn()) {
      e.preventDefault();
      ensureDraft().text = lastOwn();
    } else if (e.key === 'Escape' && chat?.busy) {
      e.preventDefault();
      e.stopPropagation();
      interruptTab(tab);
    }
  }
  function onInput(e) {
    ensureDraft().text = e.currentTarget.value;
    caret = e.currentTarget.selectionStart ?? 0;
    updateMenu();
    autoGrow();
  }
  function autoGrow() {
    if (!input) return;
    input.style.height = 'auto';
    input.style.height = Math.min(220, input.scrollHeight) + 'px';
  }
  $effect(() => {
    draft.text;
    tick().then(autoGrow);
  });

  // ---- model / effort / mode
  const prov = $derived(tab.provider ? providerById(tab.provider) : null);
  const models = $derived(tab.provider ? providerModels(prov) : (chat?.models ?? []));
  // the model this session runs: picked here, else what Claude reported, else the role's --model, else the default
  const argModel = $derived.by(() => {
    const i = (tab.args ?? []).lastIndexOf('--model');
    return i >= 0 ? tab.args[i + 1] : '';
  });
  const curModel = $derived(
    models.find((m) => m.value === tab.opts?.model) ??
      (tab.provider ? models.find((m) => m.value === chat?.model) : null) ??
      models.find((m) => m.resolvedModel === chat?.model && m.value !== 'default') ??
      models.find((m) => m.value === argModel) ??
      (!chat?.model && !argModel ? models.find((m) => m.value === 'default') : null) ??
      null,
  );
  const modelItems = $derived(models.map((m) => ({ value: m.value, label: m.displayName ?? m.value, hint: m.description })));
  const efforts = $derived((curModel ?? models[0])?.supportedEffortLevels ?? ['low', 'medium', 'high', 'xhigh', 'max']);
  const effortItems = $derived([{ value: '', label: 'Default', hint: "The model's own default" }, ...efforts.map((l) => ({ value: l, label: l[0].toUpperCase() + l.slice(1), hint: { low: 'Fastest, fewest tokens', medium: 'Balanced', high: 'Thinks more', xhigh: 'Thinks a lot', max: 'Deepest thinking, most tokens' }[l] ?? '' }))]);
  const mode = $derived(chat?.permMode || tab.opts?.mode || 'default');
  const modeItems = $derived(PERM_MODES.filter((m) => m.value !== 'auto' || !curModel || curModel.supportsAutoMode !== false).map((m) => ({ ...m })));
  const modeTone = $derived(mode === 'bypassPermissions' ? 'bad' : mode === 'plan' ? 'warn' : mode === 'auto' || mode === 'acceptEdits' ? 'good' : '');

  // ---- context meter
  let ctxOpen = $state(false);
  const ctx = $derived(chat?.ctx);

  // ---- suggested replies (Claude's own, else made from the reply: options / yes-no)
  const lastAssistantText = $derived.by(() => {
    const it = chat?.items.at(-1);
    return it?.kind === 'assistant' ? it.blocks.filter((b) => b.type === 'text').map((b) => b.text).join('\n\n') : '';
  });
  const suggestions = $derived(!chat || chat.busy || chat.perms.length || tab.exited || draft.text ? [] : suggestReplies(lastAssistantText, chat.suggestion));
  function useSuggestion(e, sg) {
    if (e.shiftKey) {
      ensureDraft().text = sg.send;
      input?.focus();
    } else send(sg.send);
  }

  // ---- edit a sent prompt
  let editing = $state(null); // item key
  let editText = $state('');
  function startEdit(it) {
    editing = it.key;
    editText = it.text;
  }
  async function saveEdit(it) {
    const t = editText.trim();
    editing = null;
    if (!t || t === it.text.trim()) return;
    await editAndResend(tab, it, t);
  }

  // ---- copy
  async function copy(text) {
    try {
      await invoke('clipboard_copy', { text });
      toast('Copied.');
    } catch (e) {
      toast(e, true);
    }
  }

  // ---- find in this chat (Ctrl+F)
  let find = $state(null); // { q, hits: [key], at }
  let findInput = $state(null);
  function openFind() {
    find = { q: find?.q ?? '', hits: [], at: 0 };
    tick().then(() => findInput?.select());
  }
  function runFind(q) {
    const l = q.toLowerCase();
    const hits = l ? (chat?.items ?? []).filter((it) => itemText(it).toLowerCase().includes(l)).map((it) => it.key) : [];
    find = { q, hits, at: hits.length ? hits.length - 1 : 0 };
    showHit();
  }
  function stepFind(d) {
    if (!find?.hits.length) return;
    find.at = (find.at + d + find.hits.length) % find.hits.length;
    showHit();
  }
  function showHit() {
    const k = find?.hits[find.at];
    if (!k) return;
    stick = false;
    tick().then(() => el?.querySelector(`[data-key="${k}"]`)?.scrollIntoView({ block: 'center' }));
  }
  function onRootKey(e) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      openFind();
    } else if (e.key === 'Escape' && find) {
      e.preventDefault();
      e.stopPropagation();
      find = null;
    } else if (e.key === 'Escape' && chat?.busy && !perm && document.activeElement !== input) {
      e.preventDefault();
      interruptTab(tab);
    }
  }

  // ---- files: paths in messages open in the viewer
  function onFeedClick(e) {
    const cb = e.target.closest?.('.code-copy');
    if (cb) {
      const pre = cb.closest('.codeblk')?.querySelector('pre');
      if (pre) {
        copy(pre.textContent.replace(/\n$/, ''));
        cb.textContent = 'Copied';
        setTimeout(() => (cb.textContent = 'Copy'), 1200);
      }
      return;
    }
    const a = e.target.closest?.('a');
    if (a) {
      const p = filePathOf(a.getAttribute('href'));
      e.preventDefault();
      if (p) openFile(p);
      else if (/^https?:/.test(a.getAttribute('href') ?? '')) copy(a.getAttribute('href'));
      return;
    }
    const c = e.target.closest?.('.md code');
    if (c && !c.closest('pre')) {
      const p = filePathOf(c.textContent) ?? (/^[\w./-]+\.[A-Za-z0-9]{1,8}$/.test(c.textContent.trim()) && !c.textContent.includes('://') ? `${tab.cwd}/${c.textContent.trim().replace(/^\.\//, '')}` : null);
      if (p) openFile(p);
    }
  }
  const absPath = (p) => (p?.startsWith('/') ? p : p ? `${tab.cwd}/${p}` : null);
  async function pickToView() {
    try {
      const ps = await invoke('pick_files');
      if (ps?.[0]) openFile(ps[0]);
    } catch (e) {
      toast(e, true);
    }
  }
  const removeFile = (f) => (ensureDraft().files = draft.files.filter((x) => x !== f));
  // pasted images are saved as "<timestamp>-pasted-image.png": show just "pasted-image.png"
  const fileName = (p) => p.split('/').pop().replace(/^\d{8}-\d{9}-/, '');

  // paste: an image on the clipboard (or copied files) become attachments; text pastes as text
  async function onPaste(e) {
    const files = [...(e.clipboardData?.files ?? [])];
    const uris = uriListToPaths(e.clipboardData?.getData('text/uri-list') ?? '');
    const text = e.clipboardData?.getData('text/plain') ?? '';
    if (uris) {
      e.preventDefault();
      return attachPaths(tab, uris);
    }
    if (files.length) {
      e.preventDefault();
      return saveFiles(files);
    }
    if (!text) {
      e.preventDefault();
      try {
        const c = await invoke('clipboard_paste');
        if (c.kind === 'image') attachPaths(tab, [c.path]);
        else if (c.kind === 'text') insertText(c.text);
      } catch (err) {
        toast(`Couldn't read the clipboard: ${err}`, true);
      }
    }
  }
  function insertText(t) {
    const d = ensureDraft();
    d.text = (d.text ?? '') + t;
  }
  async function saveFiles(files) {
    const paths = [];
    for (const f of files) {
      try {
        paths.push(await invoke('save_attachment', { name: f.name || 'pasted', bytes: [...new Uint8Array(await f.arrayBuffer())] }));
      } catch (err) {
        toast(err, true);
      }
    }
    attachPaths(tab, paths);
  }
  const hasFiles = (e) => [...(e.dataTransfer?.types ?? [])].some((t) => t === 'Files' || t === 'text/uri-list');
  function onDragOver(e) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dropping = true;
  }
  async function onDrop(e) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dropping = false;
    const paths = uriListToPaths(e.dataTransfer.getData('text/uri-list'));
    if (paths?.length) attachPaths(tab, paths);
    else await saveFiles([...(e.dataTransfer.files ?? [])]);
    input?.focus();
  }
  async function pick() {
    try {
      attachPaths(tab, await invoke('pick_files'));
    } catch (e) {
      toast(e, true);
    }
  }

  // ---- permissions
  async function answer(decision) {
    if (!perm) return;
    if (decision === 'deny-why') {
      denyWhy = perm.requestId;
      why = '';
      return;
    }
    await chatAnswer(tab, perm, decision === 'deny-send' ? 'deny' : decision, decision === 'deny-send' ? why : '');
    denyWhy = null;
  }
  async function answerQuestions() {
    await chatAnswerQuestion(tab, perm, $state.snapshot(picks));
    picks = {};
  }

  const isOpen = (b) => open[b.id] ?? (['Edit', 'MultiEdit', 'Write'].includes(b.name) || (!b.done && b.name === 'Bash'));
  const toggle = (b) => (open = { ...open, [b.id]: !isOpen(b) });
  const toolTone = (n) => (['Edit', 'MultiEdit', 'Write', 'NotebookEdit'].includes(n) ? 'edit' : n === 'Bash' ? 'bash' : ['Read', 'Grep', 'Glob', 'LS'].includes(n) ? 'read' : 'other');
  const imgSrc = (im) => (im.data ? `data:${im.mediaType};base64,${im.data}` : null);
  const liveBlocks = $derived(chat?.live ? Object.values(chat.live.blocks) : []);
  const liveText = $derived(liveBlocks.filter((b) => b.type === 'text').map((b) => b.text).join(''));
  const thinkingNow = $derived(liveBlocks.some((b) => b.type === 'thinking'));
  const initials = $derived(who.split(/\s+/).map((w) => w[0]).join('').slice(0, 2).toUpperCase());
  const todosLeft = $derived(chat?.todos ? chat.todos.filter((t) => t.status !== 'completed').length : 0);
  let todosOpen = $state(true);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="orca-chat"
  data-term={tab.termId}
  class:dropping
  bind:this={el}
  ondragover={onDragOver}
  ondragleave={() => (dropping = false)}
  ondrop={onDrop}
  onkeydown={onRootKey}
  onpointerdown={() => {
    app.focusTerm = tab.termId;
    markSeen(tab.sessionId);
  }}
>
  {#if find}
    <div class="find" role="search">
      <Icon name="search" size={13} />
      <input bind:this={findInput} value={find.q} placeholder="Find in this chat" oninput={(e) => runFind(e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), stepFind(e.shiftKey ? 1 : -1))} />
      <span class="mono muted small">{find.hits.length ? `${find.at + 1}/${find.hits.length}` : find.q ? '0' : ''}</span>
      <button class="icon sm" aria-label="Previous match" onclick={() => stepFind(-1)}>↑</button>
      <button class="icon sm" aria-label="Next match" onclick={() => stepFind(1)}>↓</button>
      <button class="icon sm" aria-label="Close find" onclick={() => (find = null)}><Icon name="close" size={11} stroke={2} /></button>
    </div>
  {/if}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="feed" bind:this={scroller} onscroll={onScroll} onwheel={onWheel} onclick={onFeedClick} onkeydown={onFeedKey} onpointerdown={markUser} ontouchmove={markUser}>
    <div class="col" bind:this={col}>
      {#if !ready}
        <p class="muted center">Loading the conversation…</p>
      {:else if chat && !chat.items.length && !chat.busy}
        <div class="empty">
          <Icon name="chat" size={26} stroke={1.3} />
          <p>Say hello to <b>{who}</b>. Drop or paste files and screenshots right into the box below.</p>
        </div>
      {/if}

      {#each chat?.items ?? [] as it, n (it.key)}
        {@const hit = find?.hits[find.at] === it.key}
        {#if it.kind === 'user' && it.orca}
          <details class="orca-card" class:hit data-key={it.key}>
            <summary><Icon name="mail" size={13} /> <b>{it.orca.title}</b> <span class="muted">from ORCA</span></summary>
            <pre>{it.orca.body}</pre>
          </details>
        {:else if it.kind === 'user'}
          <div class="you" class:queued={it.queued} class:hit data-key={it.key}>
            {#if it.images?.length}
              <div class="thumbs">
                {#each it.images as im, k (k)}{#if imgSrc(im)}<img src={imgSrc(im)} alt="attached" />{/if}{/each}
              </div>
            {/if}
            {#if editing === it.key}
              <div class="edit-box">
                <!-- svelte-ignore a11y_autofocus -->
                <textarea bind:value={editText} rows="3" autofocus onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); saveEdit(it); } else if (e.key === 'Escape') { e.stopPropagation(); editing = null; } }}></textarea>
                <span class="muted small">Continues from just before this message as a new session — the original conversation is kept.</span>
                <div class="eb">
                  <button class="btn small ghost" onclick={() => (editing = null)}>Cancel</button>
                  <button class="btn small primary" onclick={() => saveEdit(it)}>Send edited</button>
                </div>
              </div>
            {:else if it.text}
              <div class="bubble">{it.text}</div>
              <div class="acts">
                <button class="act" title="Copy" aria-label="Copy message" onclick={() => copy(it.text)}>⧉</button>
                {#if editPoint(it) && !tab.exited}<button class="act" title="Edit and resend" aria-label="Edit message" onclick={() => startEdit(it)}><Icon name="edit" size={11} /></button>{/if}
              </div>
            {/if}
            {#if it.queued}<span class="meta">queued — sent when the current reply ends</span>{/if}
          </div>
        {:else if it.kind === 'assistant'}
          <div class="ai" class:hit data-key={it.key}>
            <span class="av" class:ghost={chat.items[n - 1]?.kind === 'assistant'} aria-hidden="true">{initials}</span>
            <div class="ai-body">
              {#each it.blocks as b, k (b.id ?? `${it.key}-${k}`)}
                {#if b.type === 'text'}
                  <div class="md">{@html md(b.text)}</div>
                {:else if b.type === 'tool'}
                  {@const diff = toolDiff(b.name, b.input)}
                  <div class="tool {toolTone(b.name)}" class:err={b.isError} class:running={!b.done}>
                    <button class="th" onclick={() => toggle(b)} aria-expanded={isOpen(b)}>
                      <Icon name={isOpen(b) ? 'down' : 'right'} size={12} stroke={2} />
                      {#if !b.done}<span class="spin" aria-label="running"></span>{/if}
                      <span class="tn">{b.name}</span>
                      <span class="ts ellipsis" title={toolSummary(b.name, b.input)}>{toolSummary(b.name, b.input)}</span>
                      {#if diff}<span class="dc"><span class="plus">+{diff.added}</span> <span class="minus">−{diff.removed}</span></span>{/if}
                      {#if b.isError}<span class="bad">failed</span>{/if}
                    </button>
                    {#if b.input?.file_path && ['Read', 'Edit', 'MultiEdit', 'Write'].includes(b.name)}
                      <button class="open-f" title="Open {b.input.file_path} in the viewer" aria-label="Open file" onclick={() => openFile(absPath(b.input.file_path))}><Icon name="expand" size={11} /></button>
                    {/if}
                    {#if isOpen(b)}
                      {#if diff}
                        <div class="diff">
                          {#each diff.lines as l, n (n)}<div class="dl {l.t === '+' ? 'add' : l.t === '-' ? 'del' : ''}">{l.t} {l.s}</div>{/each}
                          {#if diff.more}<div class="dl more">… {diff.more} more lines</div>{/if}
                        </div>
                      {/if}
                      {#if b.result != null && (!diff || b.isError)}
                        <div class="codeblk out-blk">{#if b.result}<div class="code-bar"><button type="button" class="code-copy" title="Copy the output" aria-label="Copy output">Copy</button></div>{/if}<pre class="out">{b.result || '(no output)'}</pre></div>
                      {:else if !b.done && !diff}
                        <pre class="out muted">running…</pre>
                      {/if}
                    {/if}
                  </div>
                {/if}
              {/each}
              {#if it.blocks.some((b) => b.type === 'text')}
                <div class="ai-acts"><button class="act copy-ai" title="Copy the whole reply" aria-label="Copy reply" onclick={() => copy(it.blocks.filter((b) => b.type === 'text').map((b) => b.text).join('\n\n'))}>⧉ Copy</button></div>
              {/if}
            </div>
          </div>
        {:else if it.kind === 'note'}
          <p class="note {it.tone}" data-key={it.key}>{it.text}</p>
        {/if}
      {/each}

      {#if liveText}
        <div class="ai">
          <span class="av" aria-hidden="true">{initials}</span>
          <div class="ai-body"><div class="md">{@html md(liveText)}<span class="caret" aria-hidden="true"></span></div></div>
        </div>
      {:else if chat?.busy && !perm}
        <div class="working" role="status"><span class="dots"><i></i><i></i><i></i></span> {thinkingNow ? 'Thinking…' : `${who} is working…`}</div>
      {/if}

      {#if perm}
        <div class="perm" role="alertdialog" aria-label="Permission needed">
          <div class="ph"><Icon name="key" size={14} /> <b>{who} wants to use {perm.tool}</b> <span class="muted small">nothing runs until you answer · auto-talk waits</span></div>
          {#if perm.tool === 'AskUserQuestion'}
            {#each perm.input.questions ?? [] as q (q.question)}
              <div class="q">
                <b>{q.question}</b>
                <div class="opts">
                  {#each q.options ?? [] as o (o.label)}
                    <button class="btn small" class:primary={picks[q.question] === o.label} onclick={() => (picks = { ...picks, [q.question]: o.label })} title={o.description}>{o.label}</button>
                  {/each}
                </div>
              </div>
            {/each}
            <div class="pa">
              <button class="btn small primary" disabled={!(perm.input.questions ?? []).every((q) => picks[q.question])} onclick={answerQuestions}>Answer</button>
              <button class="btn small" onclick={() => answer('deny')}>Skip</button>
            </div>
          {:else}
            {#if perm.tool === 'ExitPlanMode'}
              <div class="md plan">{@html md(perm.input.plan ?? '')}</div>
            {:else if toolDiff(perm.tool, perm.input)}
              {@const d = toolDiff(perm.tool, perm.input)}
              <code class="cmd">{toolSummary(perm.tool, perm.input)}</code>
              <div class="diff small">
                {#each d.lines.slice(0, 16) as l, n (n)}<div class="dl {l.t === '+' ? 'add' : l.t === '-' ? 'del' : ''}">{l.t} {l.s}</div>{/each}
              </div>
            {:else}
              <code class="cmd">{toolSummary(perm.tool, perm.input) || JSON.stringify(perm.input)}</code>
            {/if}
            {#if perm.description}<span class="muted small">{perm.description}</span>{/if}
            {#if denyWhy === perm.requestId}
              <div class="pa">
                <input class="grow" bind:value={why} placeholder="Why not / what to do instead…" onkeydown={(e) => e.key === 'Enter' && answer('deny-send')} />
                <button class="btn small danger" onclick={() => answer('deny-send')}>Deny</button>
                <button class="btn small ghost" onclick={() => (denyWhy = null)}>Back</button>
              </div>
            {:else}
              <div class="pa">
                <button class="btn small primary" onclick={() => answer('allow')}>{perm.tool === 'ExitPlanMode' ? 'Approve plan' : 'Allow once'}</button>
                {#if alwaysLabel(perm)}<button class="btn small" title="Saved in this project's .claude/settings.local.json" onclick={() => answer('always')}>Always allow <span class="mono muted">{alwaysLabel(perm)}</span></button>{/if}
                <button class="btn small danger-o" onclick={() => answer('deny')}>{perm.tool === 'ExitPlanMode' ? 'Keep planning' : 'Deny'}</button>
                <span class="spacer"></span>
                <button class="btn small ghost" onclick={() => answer('deny-why')}>Deny and say why…</button>
              </div>
            {/if}
          {/if}
          {#if chat.perms.length > 1}<span class="muted small">{chat.perms.length - 1} more waiting</span>{/if}
        </div>
      {/if}

      {#if tab.exited}
        <div class="ended">Session stopped. <button class="btn small primary" onclick={() => restartTab(tab)}>Reopen</button></div>
      {/if}
    </div>
  </div>

  {#if away}
    <button class="latest" onclick={() => scrollDown(true)}><Icon name="down" size={12} stroke={2} /> Latest</button>
  {/if}

  <div class="composer" class:off={tab.exited || tab.blocked}>
    {#if menu}
      <div class="menu" role="listbox" aria-label={menu.kind === 'cmd' ? 'Commands' : 'Files'}>
        {#each menu.items as it, i (it.name)}
          <button role="option" aria-selected={i === menu.cur} class="mi" class:cur={i === menu.cur} onpointerenter={() => (menu.cur = i)} onpointerdown={(e) => e.preventDefault()} onclick={() => pickMenu(i)}>
            {#if menu.kind === 'cmd'}
              <span class="mn mono">/{it.name}{#if it.argumentHint}<span class="muted">&nbsp;{it.argumentHint.length > 24 ? it.argumentHint.slice(0, 22) + '…' : it.argumentHint}</span>{/if}</span>
              <span class="md2 ellipsis">{(it.description ?? '').replace(/\s*\((user|project|plugin|bundled)\)$/, '')}</span>
            {:else}
              <span class="mn mono ellipsis">{it.name}</span>
            {/if}
          </button>
        {/each}
        <span class="mh muted">↑↓ choose · Enter / Tab pick · Esc close</span>
      </div>
    {/if}
    {#if chat?.todos?.length}
      <div class="todos">
        <button class="tt" onclick={() => (todosOpen = !todosOpen)} aria-expanded={todosOpen}>
          <Icon name={todosOpen ? 'down' : 'right'} size={11} stroke={2} /> To-dos <span class="muted">{chat.todos.length - todosLeft}/{chat.todos.length} done</span>
        </button>
        {#if todosOpen}
          <ul>
            {#each chat.todos as td, i (i)}
              <li class={td.status}><span class="ck" aria-hidden="true">{td.status === 'completed' ? '✓' : td.status === 'in_progress' ? '▸' : '○'}</span>{td.status === 'in_progress' ? td.activeForm ?? td.content : td.content}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
    {#if suggestions.length}
      <div class="sugg" aria-label="Suggested replies">
        {#each suggestions as sg (sg.send)}
          <button class="sg" title="Send “{sg.send}” · Shift+click to edit it first" onclick={(e) => useSuggestion(e, sg)}>{sg.label}</button>
        {/each}
      </div>
    {/if}
    {#if draft.files.length}
      <div class="chips">
        {#each draft.files as f (f)}
          <span class="chip-f" title={f}>
            {#if isImagePath(f)}<Icon name="sparkle" size={11} />{:else}<Icon name="note" size={11} />{/if}
            <button class="ellipsis fname" title="View {f}" onclick={() => openFile(f)}>{fileName(f)}</button>
            <button aria-label="Remove {fileName(f)}" onclick={() => removeFile(f)}><Icon name="close" size={10} stroke={2} /></button>
          </span>
        {/each}
      </div>
    {/if}
    <label class="sr" for="msg-{tab.termId}">Message {who}</label>
    <textarea
      id="msg-{tab.termId}"
      class="composer-input"
      bind:this={input}
      value={draft.text}
      oninput={onInput}
      onclick={(e) => (caret = e.currentTarget.selectionStart ?? 0)}
      onkeydown={onKey}
      onpaste={onPaste}
      onfocus={() => (app.focusTerm = tab.termId)}
      rows="2"
      disabled={tab.exited || tab.blocked}
      placeholder={tab.blocked ? 'Budget reached — typing is paused.' : `Message ${who}…`}
      title="Enter sends · Shift+Enter new line · / commands · @ files · ↑ last message · Esc stops · Ctrl+F find"
    ></textarea>
    <div class="bar">
      <button class="icon sm" title="Attach files" aria-label="Attach files" onclick={pick}><Icon name="clip" size={14} /></button>
      <button class="icon sm" title="Open a file in the viewer (Markdown, PDF, images, text)" aria-label="View a file" onclick={pickToView}><Icon name="note" size={14} /></button>
      {#if models.length}
        <Pick label={curModel?.displayName?.replace(/ \(.*\)$/, '') || shortModel(chat.model) || argModel || 'Model'} title="Model — applies from the next message" items={modelItems} value={curModel?.value ?? null} onpick={(v) => chatSetModel(tab, v)} />
      {:else if chat?.model}<span class="pill mono">{shortModel(chat.model)}</span>{/if}
      {#if prov}<span class="pill" title="This chat runs on {prov.name}, not your Claude account">{prov.name}</span>{/if}
      {#if models.length}
        {#if !prov}<Pick label={`Effort: ${tab.opts?.effort || 'default'}`} title="Effort — how much it thinks" items={effortItems} value={tab.opts?.effort ?? ''} onpick={(v) => chatSetEffort(tab, v)} />{/if}
        <Pick label={permLabel(mode)} title="Permissions — what it may do without asking" items={modeItems} value={mode} tone={modeTone} onpick={(v) => chatSetMode(tab, v)} />
      {/if}
      {#if ctx}
        <span class="ctxw">
          <button class="ctx mono" title="Context window: {fmtTokens(ctx.used)} of {fmtTokens(ctx.max)}{ctx.compactAt ? ` · compacts at ${fmtTokens(ctx.compactAt)}` : ''} — click for details" onclick={() => (ctxOpen = !ctxOpen)}>
            <svg width="14" height="14" viewBox="0 0 36 36" aria-hidden="true"><circle cx="18" cy="18" r="15" fill="none" stroke="var(--line-2)" stroke-width="5" /><circle cx="18" cy="18" r="15" fill="none" stroke={ctx.pct > 0.8 ? 'var(--warn)' : 'var(--accent)'} stroke-width="5" stroke-dasharray="{Math.max(1, ctx.pct * 94.2)} 94.2" transform="rotate(-90 18 18)" /></svg>
            {Math.round(ctx.pct * 100)}%
          </button>
          {#if ctxOpen}
            <div class="ctxpop" role="dialog" aria-label="Context usage">
              <b>Context: {fmtTokens(ctx.used)} / {fmtTokens(ctx.max)}</b>
              {#each ctx.cats as c (c.name)}<div class="cr"><span>{c.name}</span><span class="mono">{fmtTokens(c.tokens)}</span></div>{/each}
              {#if ctx.compactAt}<div class="muted small">Compacts automatically at {fmtTokens(ctx.compactAt)}. Type /compact to do it now.</div>{/if}
            </div>
          {/if}
        </span>
      {/if}
      {#if bud?.limit}
        <span class="meter mono" title="Today's budget for this session">
          <span class="mbar"><span class="fill {bud.level}" style="width: {Math.min(100, bud.pct * 100)}%"></span></span>{fmtTokens(bud.used)} / {fmtTokens(bud.limit)}
        </span>
      {/if}
      <span class="spacer"></span>
      {#if chat?.busy}
        <button class="btn small danger-o" onclick={() => interruptTab(tab)}><Icon name="stop" size={11} /> Stop</button>
      {/if}
      <button class="btn small primary send" disabled={(!draft.text.trim() && !draft.files.length) || tab.exited || tab.blocked} onclick={() => send()}><Icon name="send" size={12} /> Send</button>
    </div>
  </div>
</div>

<style>
  .orca-chat {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    --term-bg: var(--chat-bg); /* chats follow a light theme; terminals stay dark */
    background: var(--chat-bg);
    container-type: inline-size;
    color: var(--fg);
  }
  .hit {
    outline: 2px solid var(--warn);
    outline-offset: 4px;
    border-radius: 8px;
  }
  .find {
    position: absolute;
    top: 8px;
    right: 14px;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px 4px 10px;
    border-radius: 9px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
  }
  .find input {
    width: 200px;
    border: none;
    outline: none;
    background: transparent;
    font-size: 12.5px;
  }
  .act {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    color: var(--muted);
    font-size: 12px;
  }
  .act:hover {
    background: var(--surface-3);
    color: var(--fg);
  }
  .acts {
    display: flex;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.12s;
  }
  .you:hover .acts,
  .acts:focus-within {
    opacity: 1;
  }
  .ai {
    position: relative;
  }
  .ai-acts {
    display: flex;
    gap: 2px;
    margin-top: -3px;
    opacity: 0;
    transition: opacity 0.12s;
  }
  .ai:hover .ai-acts,
  .ai-acts:focus-within {
    opacity: 1;
  }
  .copy-ai {
    width: auto;
    padding: 0 7px;
    gap: 4px;
    font-size: 11.5px;
  }
  /* Code blocks and tool output: a Copy button inside the block's top right corner. Bar and block share one
     grid cell, so the button can ride down a long block while you scroll but never leaves it. */
  .ai :global(.codeblk) {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    margin: 8px 0;
  }
  .ai :global(.codeblk > *) {
    grid-area: 1 / 1;
    min-width: 0;
  }
  .ai :global(.codeblk > pre) {
    margin: 0;
  }
  .ai :global(.md .codeblk > pre) {
    padding-right: 72px; /* a line never runs under the button */
  }
  .ai :global(.out-blk) {
    margin: 0;
  }
  .ai :global(.code-bar) {
    z-index: 1;
    display: flex;
    justify-content: flex-end;
    align-items: flex-start;
    padding: 9px 8px;
    pointer-events: none;
  }
  .ai :global(.code-copy) {
    position: sticky;
    top: 8px;
    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 9px;
    border-radius: 6px;
    border: 1px solid var(--line-2);
    background: var(--surface-3);
    color: var(--fg-2);
    font: 500 11px/1 var(--sans);
    white-space: nowrap;
    cursor: pointer;
  }
  .ai :global(.code-copy:hover),
  .ai :global(.code-copy:focus-visible) {
    color: var(--fg);
    border-color: color-mix(in srgb, var(--accent) 60%, var(--line-2));
  }
  .ai :global(.out-blk .code-bar) {
    padding-right: 14px; /* clear of the output's own scrollbar */
  }
  .edit-box {
    width: min(560px, 70cqw);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .edit-box textarea {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--accent);
    background: var(--surface);
    font: 13.5px/1.5 var(--sans);
  }
  .eb {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .eb .btn {
    flex: none;
  }
  .edit-box .small {
    font-size: 11px;
  }
  .tool {
    position: relative;
  }
  .open-f {
    position: absolute;
    right: 6px;
    top: 5px;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--muted);
    background: var(--surface);
  }
  .open-f:hover {
    color: var(--fg);
    background: var(--surface-3);
  }
  .md :global(code) {
    cursor: text;
  }
  .latest {
    position: absolute;
    left: 50%;
    bottom: 128px;
    transform: translateX(-50%);
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 5px 12px;
    border-radius: 16px;
    font-size: 12px;
    background: var(--surface);
    border: 1px solid color-mix(in srgb, var(--accent) 55%, var(--line-2));
    box-shadow: var(--shadow);
  }
  .composer {
    position: relative;
  }
  .menu {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: calc(100% + 6px);
    z-index: 20;
    max-height: 320px;
    overflow: auto;
    padding: 4px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    display: flex;
    flex-direction: column;
  }
  .mi {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 5px 9px;
    border-radius: 7px;
    text-align: left;
    min-width: 0;
  }
  .mi.cur {
    background: var(--surface-3);
  }
  .mn {
    font-size: 12.5px;
    color: var(--accent-fg);
    flex: none;
    max-width: 100%;
  }
  .md2 {
    font-size: 11.5px;
    color: var(--muted);
    min-width: 0;
    flex: 1;
  }
  .mh {
    font-size: 10.5px;
    padding: 4px 9px 2px;
  }
  .todos {
    border-radius: 9px;
    border: 1px solid var(--line-2);
    background: var(--surface-2, var(--surface));
    padding: 4px 8px;
    font-size: 12px;
  }
  .tt {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
  }
  .todos ul {
    list-style: none;
    margin: 4px 0 2px;
    padding: 0 0 0 4px;
    max-height: 140px;
    overflow: auto;
  }
  .todos li {
    display: flex;
    gap: 7px;
    padding: 1px 0;
    color: var(--fg-2);
  }
  .todos li.completed {
    color: var(--muted);
    text-decoration: line-through;
  }
  .todos li.in_progress {
    color: var(--fg);
    font-weight: 600;
  }
  .ck {
    width: 12px;
    flex: none;
    color: var(--accent-fg);
  }
  .sugg {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .sg {
    padding: 4px 11px;
    border-radius: 14px;
    font-size: 12px;
    color: var(--accent-fg);
    border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--line-2));
    background: color-mix(in srgb, var(--accent) 8%, transparent);
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sg:hover {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .fname {
    min-width: 0;
    text-align: left;
    font: inherit;
  }
  .fname:hover {
    text-decoration: underline;
  }
  .ctxw {
    position: relative;
    flex: none;
  }
  .ctx {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--muted);
    padding: 2px 4px;
    border-radius: 6px;
  }
  .ctx:hover {
    background: var(--surface-3);
    color: var(--fg);
  }
  .ctxpop {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 20;
    width: 260px;
    padding: 9px 11px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
  }
  .cr {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    color: var(--fg-2);
  }
  .orca-chat.dropping {
    outline: 2px dashed var(--accent);
    outline-offset: -6px;
    background: color-mix(in srgb, var(--accent) 6%, var(--term-bg));
  }
  .feed {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 0 8px;
  }
  .col {
    max-width: 860px;
    margin: 0 auto;
    padding: 0 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .center {
    text-align: center;
  }
  .empty {
    margin: 40px auto;
    text-align: center;
    color: var(--muted);
    max-width: 360px;
  }
  .orca-card {
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--line-2));
    background: linear-gradient(160deg, color-mix(in srgb, var(--accent) 9%, var(--surface)), var(--surface) 60%);
    padding: 7px 11px;
    font-size: 12.5px;
  }
  .orca-card summary {
    display: flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
    list-style: none;
    white-space: nowrap;
  }
  .orca-card pre {
    margin: 8px 0 2px;
    white-space: pre-wrap;
    word-break: break-word;
    font: 12px/1.5 var(--sans);
    color: var(--fg-2);
    max-height: 320px;
    overflow: auto;
  }
  .you {
    align-self: flex-end;
    max-width: 78%;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
  }
  .you .bubble {
    padding: 8px 12px;
    border-radius: 12px 12px 4px 12px;
    background: color-mix(in srgb, var(--accent) 18%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
    white-space: pre-wrap;
    word-break: break-word;
    line-height: 1.5;
  }
  .you.queued .bubble {
    opacity: 0.6;
  }
  .thumbs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .thumbs img {
    max-width: 180px;
    max-height: 120px;
    border-radius: 8px;
    border: 1px solid var(--line-2);
    object-fit: cover;
  }
  .meta {
    font: 10.5px var(--mono);
    color: var(--muted);
  }
  .ai {
    display: flex;
    gap: 10px;
    min-width: 0;
  }
  .av {
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 8px;
    display: grid;
    place-items: center;
    font: 700 10px var(--mono);
    color: var(--accent-fg);
    background: color-mix(in srgb, var(--accent) 16%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .av.ghost {
    visibility: hidden;
  }
  .ai-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .md {
    line-height: 1.6;
    font-size: 13.5px;
    word-break: break-word;
    min-width: 0;
  }
  .md :global(p) {
    margin: 0 0 8px;
  }
  .md :global(p:last-child) {
    margin-bottom: 0;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3),
  .md :global(h4) {
    margin: 10px 0 6px;
    font-size: 14px;
    color: var(--accent-fg);
  }
  .md :global(ul),
  .md :global(ol) {
    margin: 4px 0 8px;
    padding-left: 22px;
  }
  .md :global(code) {
    font: 12px var(--mono);
    background: var(--surface-3);
    padding: 1px 5px;
    border-radius: 4px;
  }
  .md :global(pre) {
    background: var(--surface);
    border: 1px solid var(--line-2);
    border-radius: 8px;
    padding: 9px 11px;
    overflow: auto hidden;
  }
  .md :global(pre code) {
    background: none;
    padding: 0;
  }
  .md :global(table) {
    border-collapse: collapse;
    font-size: 12.5px;
    margin: 6px 0;
    display: block;
    overflow-x: auto;
  }
  .md :global(th),
  .md :global(td) {
    border: 1px solid var(--line-2);
    padding: 4px 8px;
    text-align: left;
  }
  .md :global(a) {
    color: var(--accent-fg);
  }
  .md :global(blockquote) {
    margin: 4px 0;
    padding-left: 10px;
    border-left: 2px solid var(--line-2);
    color: var(--fg-2);
  }
  .caret {
    display: inline-block;
    width: 7px;
    height: 14px;
    margin-left: 2px;
    vertical-align: -2px;
    background: var(--accent);
    animation: blink 1s steps(1) infinite;
  }
  .tool {
    border-radius: 9px;
    border: 1px solid var(--line-2);
    background: var(--surface);
    overflow: hidden;
    min-width: 0;
  }
  .tool.running {
    border-color: color-mix(in srgb, var(--ok) 55%, var(--line-2));
  }
  .tool.err {
    border-color: color-mix(in srgb, var(--err) 55%, var(--line-2));
  }
  .th {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 32px;
    padding: 0 10px;
    text-align: left;
    color: var(--muted);
    min-width: 0;
  }
  .th:hover {
    background: var(--surface-3);
  }
  .tn {
    font: 600 11.5px var(--mono);
    flex: none;
  }
  .read .tn {
    color: var(--t-read);
  }
  .edit .tn {
    color: var(--accent-fg);
  }
  .bash .tn {
    color: var(--t-bash);
  }
  .other .tn {
    color: var(--t-other);
  }
  .ts {
    flex: 1;
    font: 12px var(--mono);
    color: var(--fg-2);
  }
  .dc {
    font: 11.5px var(--mono);
    flex: none;
  }
  .plus {
    color: var(--ok);
  }
  .minus {
    color: var(--err);
  }
  .bad {
    font-size: 11.5px;
    color: var(--err);
    flex: none;
  }
  .spin {
    width: 11px;
    height: 11px;
    flex: none;
    border-radius: 50%;
    border: 2px solid var(--ok);
    border-right-color: transparent;
    animation: spin 0.9s linear infinite;
  }
  .diff {
    font: 12px/1.55 var(--mono);
    padding: 6px 0;
    border-top: 1px solid var(--line);
    max-height: 340px;
    overflow: auto;
  }
  .diff.small {
    max-height: 200px;
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .dl {
    white-space: pre;
    padding: 0 12px;
    color: var(--muted);
  }
  .dl.add {
    color: var(--t-add);
    background: color-mix(in srgb, var(--ok) 10%, transparent);
  }
  .dl.del {
    color: var(--t-del);
    background: color-mix(in srgb, var(--err) 10%, transparent);
  }
  .dl.more {
    font-style: italic;
  }
  .out {
    margin: 0;
    padding: 8px 12px;
    border-top: 1px solid var(--line);
    font: 11.5px/1.5 var(--mono);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 300px;
    overflow: auto;
    color: var(--fg-2);
    background: var(--term-bg);
  }
  .note {
    margin: 0;
    text-align: center;
    font-size: 12px;
    color: var(--muted);
    white-space: pre-wrap;
  }
  .note.error {
    color: var(--err);
  }
  .working {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12.5px;
    padding-left: 38px;
  }
  .dots {
    display: inline-flex;
    gap: 3px;
  }
  .dots i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ok);
    animation: pulse 1.2s infinite ease-in-out;
  }
  .dots i:nth-child(2) {
    animation-delay: 0.2s;
  }
  .dots i:nth-child(3) {
    animation-delay: 0.4s;
  }
  .perm {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 11px 13px;
    border-radius: 12px;
    border: 1px solid var(--warn);
    background: color-mix(in srgb, var(--warn) 8%, var(--surface));
    box-shadow: 0 0 20px color-mix(in srgb, var(--warn) 18%, transparent);
  }
  .ph {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    color: var(--warn);
  }
  .ph b {
    color: var(--fg);
  }
  .cmd {
    display: block;
    max-height: 200px;
    overflow: auto;
    font: 12.5px var(--mono);
    padding: 7px 10px;
    border-radius: 8px;
    background: var(--term-bg);
    border: 1px solid var(--line-2);
    white-space: pre-wrap;
    word-break: break-all;
  }
  .plan {
    max-height: 260px;
    overflow: auto;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--term-bg);
    border: 1px solid var(--line-2);
  }
  .pa {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }
  .q {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .opts {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .danger-o {
    border: 1px solid color-mix(in srgb, var(--err) 55%, transparent) !important;
    color: var(--err);
  }
  .spacer {
    flex: 1;
  }
  .grow {
    flex: 1;
    min-width: 120px;
  }
  .small {
    font-size: 11.5px;
  }
  .ended {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--muted);
    font-size: 12.5px;
  }
  .composer {
    flex: none;
    margin: 4px auto 12px;
    width: min(860px, calc(100% - 24px));
    box-sizing: border-box;
    border-radius: 13px;
    border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--line-2));
    background: var(--surface);
    box-shadow: 0 0 22px color-mix(in srgb, var(--accent) 12%, transparent);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .composer.off {
    opacity: 0.6;
  }
  .composer textarea {
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    padding: 2px 2px;
    font: 13.5px/1.5 var(--sans);
    min-height: 40px;
    max-height: 220px;
    overflow-y: auto;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip-f {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 240px;
    padding: 3px 6px 3px 8px;
    border-radius: 7px;
    background: var(--surface-3);
    border: 1px solid var(--line-2);
    font: 11.5px var(--mono);
  }
  .chip-f button {
    color: var(--muted);
    display: grid;
    place-items: center;
  }
  .send {
    margin-left: auto;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex-wrap: wrap;
    row-gap: 5px;
  }
  .meter {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
  }
  .mbar {
    width: 60px;
    height: 5px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes blink {
    50% {
      opacity: 0;
    }
  }
  @keyframes pulse {
    0%,
    80%,
    100% {
      opacity: 0.25;
    }
    40% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin,
    .caret,
    .dots i {
      animation: none;
    }
  }
  /* split panes */
  @container (max-width: 760px) {
    .meter .mbar {
      display: none;
    }
    .col {
      padding: 0 14px;
    }
  }
  /* small windows on the Board / tiles */
  @container (max-width: 520px) {
    .col {
      padding: 0 10px;
      gap: 8px;
    }
    .av,
    .rate,
    .meter .mbar,
    .ctx svg {
      display: none;
    }
    .bar {
      flex-wrap: wrap;
      row-gap: 4px;
    }
    .latest {
      bottom: 110px;
    }
    .you {
      max-width: 92%;
    }
    .composer {
      width: calc(100% - 14px);
      margin: 2px auto 7px;
      padding: 6px 8px;
    }
    .composer textarea {
      min-height: 22px;
    }
    .md {
      font-size: 12.5px;
    }
  }
</style>
