<script>
  // Talk: what a project's sessions say to each other — handoffs between roles and team-channel posts.
  // Timeline (default): one list, who asked whom, in order. Lanes: swimlanes (one column per role, time going
  // down, handoffs as arrows) beside the same messages in full; the two follow each other. Narrow window: a
  // Lanes | Chat switch.
  import {
    app, currentProject, loadConversation, postToTeam, addNote, roleStatus, sessionStatus, teamMemberIds,
    linksOf, selectRole, openSession, pref, setPref,
    projectLook, setSetting,
  } from './state.svelte.js';
  import { isTeam, memberName, ago, miniMarkdown, flowOrder, laneOrder, cardTitle, isLongNote } from './logic.js';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';
  import { slide } from './motion.js';
  import AutoTalkBar from './AutoTalkBar.svelte';

  const project = $derived(currentProject());
  const look = $derived(projectLook(project));
  let filter = $state('all'); // 'all' | 'handoffs' | nodeId
  let target = $state('');
  let text = $state('');
  let chatEl = $state(null);
  let lanesEl = $state(null);
  let mainW = $state(1200);
  let narrowView = $state(pref('talkNarrowView', 'lanes'));
  let stick = true;
  let expanded = $state({});
  let selected = $state(null); // key clicked in the lanes
  let inView = $state(null); // key at the top of the chat

  // live: re-read while the view is open
  $effect(() => {
    const pid = project?.id;
    if (!pid) return;
    loadConversation(pid);
    const iv = setInterval(() => loadConversation(pid), app.pollMs);
    return () => clearInterval(iv);
  });

  const items = $derived(app.conversation?.projectId === project?.id ? app.conversation.items : []);
  const shown = $derived(
    items.filter((i) =>
      filter === 'all' ? true : filter === 'handoffs' ? i.kind === 'handoff' : i.kind === 'team' ? i.role === filter : i.from === filter || i.to === filter,
    ),
  );
  const label = (id) => project?.nodes.find((n) => n.id === id)?.label ?? id;
  const links = $derived(app.graph?.projectId === project?.id ? app.graph.links : []);
  const lanes = $derived(project ? laneOrder(flowOrder(project.nodes.map((n) => n.id), links), items) : []);
  const col = (id) => lanes.indexOf(id) + 1;
  const narrow = $derived(mainW < 1080);
  const timeline = $derived(app.talkView !== 'lanes');
  const showLanes = $derived(!timeline && (!narrow || narrowView === 'lanes'));
  const showChat = $derived(timeline || !narrow || narrowView === 'chat');
  function setNarrow(v) {
    narrowView = v;
    setPref('talkNarrowView', v);
  }

  // follow new messages when you're at the bottom
  $effect(() => {
    shown.length;
    if (stick)
      queueMicrotask(() => {
        if (chatEl) chatEl.scrollTop = chatEl.scrollHeight;
        if (lanesEl) lanesEl.scrollTop = lanesEl.scrollHeight;
      });
  });

  // chat → lanes: the message at the top of the chat lights up its card
  function onChatScroll() {
    stick = chatEl.scrollHeight - chatEl.scrollTop - chatEl.clientHeight < 80;
    const top = chatEl.getBoundingClientRect().top + 60;
    let best = null;
    for (const m of chatEl.querySelectorAll('[data-key]')) {
      if (m.getBoundingClientRect().bottom > top) {
        best = m.dataset.key;
        break;
      }
    }
    if (best && best !== inView) {
      inView = best;
      lanesEl?.querySelector(`[data-card="${CSS.escape(best)}"]`)?.scrollIntoView({ block: 'nearest' });
    }
  }
  // lanes → chat: click a card, the chat jumps to it and flashes it
  function pick(key) {
    selected = key;
    stick = false;
    if (narrow) setNarrow('chat');
    queueMicrotask(() => {
      const m = chatEl?.querySelector(`[data-key="${CSS.escape(key)}"]`);
      m?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    });
    setTimeout(() => selected === key && (selected = null), 2200);
  }

  // who's talking right now
  const working = $derived.by(() => {
    if (!project) return [];
    const out = [];
    for (const n of project.nodes) {
      if (isTeam(n)) teamMemberIds(n).forEach((sid, i) => sessionStatus(n, sid) === 'working' && out.push(memberName(n, i)));
      else if (roleStatus(n) === 'working') out.push(n.label);
    }
    return out;
  });

  // where you can write: every team channel and every link
  const targets = $derived.by(() => {
    if (!project) return [];
    return [
      ...project.nodes.filter(isTeam).map((n) => ({ key: `t:${n.id}`, name: `${n.label} team channel` })),
      ...linksOf(project.id).map((l) => ({ key: `l:${l.id}`, name: `Handoff ${label(l.from)} → ${label(l.to)}` })),
    ];
  });
  $effect(() => {
    if (targets.length && !targets.some((t) => t.key === target)) target = targets[0].key;
  });

  async function send() {
    const t = text.trim();
    if (!t || !target) return;
    const [kind, id] = [target.slice(0, 1), target.slice(2)];
    try {
      if (kind === 't') await postToTeam(project.id, id, t);
      else await addNote(project.id, id, t);
      text = '';
      stick = true;
      loadConversation(project.id);
    } catch {}
  }

  const roleOfAuthor = (it) => (it.kind === 'handoff' ? it.from : it.role);
  // "asked", or "answered" when the last handoff between these two went the other way
  const answers = $derived.by(() => {
    const last = {};
    const out = new Set();
    for (const it of items) {
      if (it.kind !== 'handoff' || isYou(it.author)) continue;
      const pair = [it.from, it.to].sort().join('|');
      if (last[pair] && last[pair] !== it.from) out.add(it.key);
      last[pair] = it.from;
    }
    return out;
  });
  const isYou = (a) => /^you\b/i.test(a ?? '');
  // shown time: the time the agent wrote in its heading when readable, else when Yeacrew first saw it
  const shownAt = (it) => (it.live ? it.at : it.stamp ?? it.at);
  const clock = (at) => (at ? new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '');
  const when = (at) => (at ? `${clock(at)} · ${ago(at)}` : '');
  const LONG = 16;
  const isLong = (b) => b.split('\n').length > LONG || b.length > 1400;
  const clip = (b) => b.split('\n').slice(0, LONG).join('\n').slice(0, 1400);
  function jump(it) {
    const node = project.nodes.find((n) => n.id === roleOfAuthor(it));
    if (!node) return;
    if (isTeam(node)) {
      const ids = teamMemberIds(node);
      const i = ids.findIndex((_, k) => memberName(node, k).toLowerCase() === it.author.toLowerCase());
      if (ids[i]) return openSession(ids[i], node.launchCwd);
    }
    selectRole(project, node, { open: true });
  }
</script>

{#if project}
  <section class="talk" data-theme={look.theme} style="--accent: {look.accent}">
    <div class="main" bind:clientWidth={mainW}>
      <div class="topbar">
        <div class="seg quiet" use:slide role="group" aria-label="Show messages as">
          <button class:on={timeline} aria-pressed={timeline} onclick={() => setSetting('talkView', 'time')}>Timeline</button>
          <button class:on={!timeline} aria-pressed={!timeline} onclick={() => setSetting('talkView', 'lanes')}>Lanes</button>
        </div>
        {#if !timeline && narrow}
          <div class="seg quiet" use:slide role="group" aria-label="Lanes layout">
            <button class:on={narrowView === 'lanes'} onclick={() => setNarrow('lanes')}>Flow</button>
            <button class:on={narrowView === 'chat'} onclick={() => setNarrow('chat')}>Messages</button>
          </div>
        {/if}
        <select class="flt" bind:value={filter} aria-label="Show">
          <option value="all">Everything ({items.length})</option>
          <option value="handoffs">Handoffs only</option>
          {#each project.nodes as n (n.id)}<option value={n.id}>{n.label}</option>{/each}
        </select>
        <div class="atwrap"><AutoTalkBar {project} /></div>
      </div>

      <div class="split" class:one={narrow || timeline}>
        {#if showLanes}
          <!-- ===== swimlanes ===== -->
          <div class="lanes" bind:this={lanesEl} aria-label="Swimlanes">
            <div class="lgrid" style="width: max(100%, {lanes.length * 210}px); grid-template-columns: repeat({lanes.length}, minmax(0, 1fr)); grid-template-rows: 40px repeat({Math.max(1, shown.length)}, auto)">
              {#each lanes as id, i (id)}
                {@const n = project.nodes.find((x) => x.id === id)}
                <div class="lhead" style="grid-column: {i + 1}" title={label(id)}>
                  <Face label={label(id)} {id} status={n ? roleStatus(n) : 'off'} size={26} />
                  <span class="ellipsis">{label(id)}</span>
                  {#if n && isTeam(n)}<span class="chip">×{n.team}</span>{/if}
                </div>
                <div class="lbg" style="grid-column: {i + 1}; grid-row: 2 / span {Math.max(1, shown.length)}"></div>
              {/each}
              {#each shown as it, r (it.key)}
                {@const on = it.key === inView || it.key === selected}
                {#if it.kind === 'handoff'}
                  {@const a = col(it.from)}
                  {@const b = col(it.to)}
                  <button
                    class="arrow"
                    class:on
                    class:back={b < a}
                    class:pending={!it.delivered}
                    data-card={it.key}
                    style="grid-column: {Math.min(a, b)} / {Math.max(a, b) + 1}; grid-row: {r + 2}"
                    title="{it.author} → {it.toLabel}: {cardTitle(it.body, 200)}"
                    onclick={() => pick(it.key)}
                  >
                    <span class="line" aria-hidden="true"></span>
                    <span class="acard">
                      <b>{it.fromLabel} → {it.toLabel}</b>
                      <span class="ellipsis t">{cardTitle(it.body)}</span>
                      <span class="meta">{clock(shownAt(it))}{#if !it.delivered}{' · '}not delivered{/if}{#if isLongNote(it.body)}{' · '}<span class="long">long</span>{/if}</span>
                    </span>
                  </button>
                {:else}
                  <button
                    class="card"
                    class:on
                    class:you={isYou(it.author)}
                    data-card={it.key}
                    style="grid-column: {col(it.role)}; grid-row: {r + 2}"
                    title="{it.author}: {cardTitle(it.body, 200)}"
                    onclick={() => pick(it.key)}
                  >
                    <span class="who"><span class="ellipsis">{it.author}</span></span>
                    <span class="ellipsis t">{cardTitle(it.body)}</span>
                    <span class="meta">{clock(shownAt(it))}{#if isLongNote(it.body)}{' · '}<span class="long">long</span>{/if}</span>
                  </button>
                {/if}
              {/each}
            </div>
            {#if !shown.length}
              <div class="small-empty">Lanes fill up as roles hand work to each other and teams post.</div>
            {/if}
          </div>
        {/if}

        {#if showChat}
          <!-- ===== chat ===== -->
          <div class="feed" bind:this={chatEl} onscroll={onChatScroll} aria-label="Messages">
            {#each shown as it (it.key)}
              <article class="msg" data-key={it.key} class:handoff={it.kind === 'handoff'} class:you={isYou(it.author)} class:flash={it.key === selected} class:here={it.key === inView}>
                {#if isYou(it.author)}<span class="avatar me">You</span>{:else}<button class="avatar" title="Open {it.author}'s session" aria-label="Open {it.author}'s session" onclick={() => jump(it)}><Face label={label(roleOfAuthor(it))} id={roleOfAuthor(it)} size={38} /></button>{/if}
                <div class="bubble">
                  <header>
                    <b class="ellipsis author">{isYou(it.author) ? 'You' : it.author}</b>
                    {#if it.kind === 'handoff'}
                      <span class="route">{isYou(it.author) ? 'wrote to' : answers.has(it.key) ? 'answered' : 'asked'} <b>{it.toLabel}</b></span>
                      {#if !it.delivered}<span class="new">not delivered yet</span>{/if}
                    {:else}
                      <span class="route muted">in {it.roleLabel} team</span>
                    {/if}
                    {#if isLongNote(it.body)}<span class="chip long" title="Over 40 lines: only the first part is delivered, plus where to read the rest">long</span>{/if}
                    <span class="spacer"></span>
                    <span class="time" title={it.time}>{when(shownAt(it))}</span>
                  </header>
                  <!-- miniMarkdown escapes all HTML first -->
                  <pre>{@html miniMarkdown(expanded[it.key] || !isLong(it.body) ? it.body : clip(it.body) + '\n…')}</pre>
                  {#if isLong(it.body)}
                    <button class="more" onclick={() => (expanded = { ...expanded, [it.key]: !expanded[it.key] })}>{expanded[it.key] ? 'Show less' : 'Show all'}</button>
                  {/if}
                </div>
              </article>
            {:else}
              <div class="empty">
                <Icon name="talk" size={32} />
                <h3>No messages yet</h3>
                <p>When roles hand work to each other, or team members post in their team channel, it shows up here live.</p>
              </div>
            {/each}
            {#if working.length}
              <div class="typing" role="status"><span class="dots"><i></i><i></i><i></i></span> <span class="ellipsis">{working.join(', ')} {working.length === 1 ? 'is' : 'are'} working…</span></div>
            {/if}
          </div>
        {/if}
      </div>

      <footer class="compose">
        {#if targets.length}
          <select bind:value={target} aria-label="Write to">
            {#each targets as t (t.key)}<option value={t.key}>{t.name}</option>{/each}
          </select>
          <textarea bind:value={text} placeholder="Write as you… (Ctrl+Enter sends)" onkeydown={(e) => e.key === 'Enter' && e.ctrlKey && send()}></textarea>
          <button class="btn primary" disabled={!text.trim()} onclick={send}><Icon name="send" size={15} /> Send</button>
        {:else}
          <span class="muted small">Link roles on the Board or make a role a team (Inspector › Team) to talk here.</span>
        {/if}
      </footer>
    </div>
  </section>
{/if}

<style>
  .talk {
    height: 100%;
    background: var(--bg);
    --behind: var(--bg);
  }
  .flt {
    flex: none;
    width: 170px;
  }
  .main {
    height: 100%;
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }
  .topbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 62px;
    padding: 8px 20px;
  }
  .atwrap {
    position: relative;
    flex: 1;
    min-width: 0;
    height: 46px;
  }
  .atwrap :global(.bar) {
    position: absolute;
    inset: 0;
    transform: none;
    width: auto;
  }
  .atwrap :global(.limits) {
    top: 54px;
    bottom: auto;
    z-index: 30;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(340px, 1fr);
  }
  .split.one {
    grid-template-columns: minmax(0, 1fr);
  }

  /* ---- lanes ---- */
  .lanes {
    position: relative;
    overflow: auto;
    border-right: 1px solid var(--line);
    min-width: 0;
  }
  .lgrid {
    display: grid;
    row-gap: 8px;
    column-gap: 10px;
    padding: 0 12px 16px;
    min-height: 100%;
  }
  .lhead {
    position: sticky;
    top: 0;
    z-index: 3;
    grid-row: 1;
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    padding: 0 10px;
    font: var(--head-w) var(--t-m) var(--head);
    white-space: nowrap;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
  }
  .lbg {
    grid-row-start: 2;
    border-radius: var(--r-m);
    background: var(--surface);
    pointer-events: none;
  }
  .card,
  .arrow {
    position: relative;
    z-index: 1;
    min-width: 0;
    text-align: left;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin: 0 6px;
    padding: 7px 9px;
    border-radius: var(--r-m);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    font-size: var(--t-s);
  }
  .card:hover,
  .arrow:hover .acard {
    border-color: var(--muted);
  }
  .card.on,
  .arrow.on .acard {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-weight: 600;
    font-size: var(--t-s);
  }
  .t {
    color: var(--fg-2);
  }
  .meta {
    font-size: var(--t-xs);
    color: var(--muted);
    white-space: nowrap;
  }
  .long {
    color: var(--warn);
  }
  .arrow {
    display: grid;
    align-items: center;
    padding: 4px 0;
  }
  .line {
    grid-area: 1 / 1;
    height: 2px;
    margin: 0 18px;
    background: var(--accent);
  }
  .arrow::after {
    content: '';
    position: absolute;
    right: 10px;
    top: 50%;
    width: 9px;
    height: 9px;
    border-top: 2px solid var(--accent);
    border-right: 2px solid var(--accent);
    transform: translateY(-50%) rotate(45deg);
  }
  .arrow.back::after {
    right: auto;
    left: 10px;
    transform: translateY(-50%) rotate(-135deg);
  }
  .arrow.pending .line {
    background: repeating-linear-gradient(90deg, var(--attn) 0 8px, transparent 8px 14px);
    box-shadow: none;
  }
  .acard {
    grid-area: 1 / 1;
    justify-self: center;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: min(420px, 86%);
    min-width: 0;
    padding: 6px 10px;
    border-radius: var(--r-m);
    font-size: var(--t-s);
    background: var(--surface-2);
    border: 1px solid var(--line-2);
  }
  .acard b {
    font-size: var(--t-s);
    white-space: nowrap;
  }
  .small-empty {
    position: absolute;
    inset: 60px 0 auto;
    text-align: center;
    color: var(--muted);
    font-size: var(--t-m);
  }

  /* ---- chat ---- */
  .feed {
    overflow-y: auto;
    padding: 10px 24px 20px;
    display: flex;
    flex-direction: column;
    gap: 22px;
    min-width: 0;
  }
  .msg {
    display: flex;
    gap: 14px;
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
  }
  .avatar {
    flex: none;
    width: 38px;
    height: 38px;
  }
  .avatar.me {
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: var(--t-xs);
    font-weight: 600;
    background: var(--surface-3);
  }
  .bubble {
    flex: 1;
    min-width: 0;
    padding: 2px 0 0;
    border-radius: var(--r-s);
    transition: background 0.3s, box-shadow 0.3s;
  }
  .msg.flash .bubble {
    background: var(--surface-2);
    box-shadow: 0 0 0 10px var(--surface-2);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 8px;
    margin-bottom: 5px;
    font-size: var(--t-m);
    min-width: 0;
  }
  .author,
  .route b {
    font: var(--head-w) var(--t-l)/1.3 var(--head);
    color: var(--fg);
  }
  .author {
    min-width: 0;
    flex: 0 1 auto;
  }
  .route {
    color: var(--fg-2);
    white-space: nowrap;
  }
  .new {
    font-size: var(--t-s);
    color: var(--attn);
    white-space: nowrap;
  }
  .spacer {
    flex: 1;
  }
  .time {
    font-size: var(--t-xs);
    color: var(--muted);
    white-space: nowrap;
  }
  pre {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    font: var(--t-m)/1.55 var(--sans);
    color: var(--fg);
  }
  pre :global(code) {
    font: var(--t-s) var(--mono);
    padding: 0 4px;
    border-radius: var(--r-s);
    background: var(--surface-3);
  }
  pre :global(b.h) {
    display: inline-block;
    margin-top: 4px;
  }
  .more {
    margin-top: 6px;
    font-size: var(--t-s);
    color: var(--accent-fg);
  }
  .typing {
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: var(--t-s);
    min-width: 0;
  }
  .dots {
    display: inline-flex;
    gap: 3px;
    flex: none;
  }
  .dots i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ok);
    animation: blink 1.2s infinite steps(3);
  }
  .dots i:nth-child(2) {
    animation-delay: 0.2s;
  }
  .dots i:nth-child(3) {
    animation-delay: 0.4s;
  }
  @keyframes blink {
    0%, 80%, 100% { opacity: 0.25; }
    40% { opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .dots i { animation: none; }
    .bubble { transition: none; }
  }
  .empty {
    margin: auto;
    text-align: center;
    color: var(--muted);
    max-width: 380px;
  }
  .empty h3 {
    color: var(--fg);
    margin: 8px 0 4px;
  }
  .compose {
    flex: none;
    display: flex;
    gap: 8px;
    align-items: flex-end;
    padding: 10px 18px 14px;
    min-width: 0;
  }
  .compose select {
    width: 220px;
    flex: none;
  }
  .compose textarea {
    flex: 1;
    min-width: 0;
    height: 38px;
    min-height: 38px;
    max-height: 160px;
    resize: vertical;
  }
  .small {
    font-size: var(--t-s);
  }
</style>
