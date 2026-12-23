<script>
  // Talk: what a project's sessions say to each other — handoffs between roles and team-channel posts.
  // Left: swimlanes (one column per role, time going down, handoffs as arrows across lanes) for the flow.
  // Right: the same messages as a chat, in full. The two follow each other: click a card → the chat jumps
  // there; scroll the chat → its card lights up in the lanes. Narrow window: a Lanes | Chat switch.
  import {
    app, currentProject, loadConversation, postToTeam, addNote, roleStatus, sessionStatus, teamMemberIds,
    linksOf, selectRole, openSession, pref, setPref,
    projectLook,
  } from './state.svelte.js';
  import { isTeam, memberName, ago, miniMarkdown, flowOrder, laneOrder, cardTitle, isLongNote } from './logic.js';
  import Icon from './Icon.svelte';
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
  const showLanes = $derived(!narrow || narrowView === 'lanes');
  const showChat = $derived(!narrow || narrowView === 'chat');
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

  const hue = (id) => [...(id ?? '')].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7);
  const roleOfAuthor = (it) => (it.kind === 'handoff' ? it.from : it.role);
  const isYou = (a) => /^you\b/i.test(a ?? '');
  const initials = (name) => (name || '?').replace(/\(.*\)/, '').trim().split(/\s+/).map((w) => w[0]).join('').slice(0, 2).toUpperCase();
  // shown time: the time the agent wrote in its heading when readable, else when ORCA first saw it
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
    <aside class="filters" aria-label="Filter">
      <span class="cap pad">Show</span>
      <button class="f" class:on={filter === 'all'} onclick={() => (filter = 'all')}><Icon name="chat" size={14} /> <span class="grow ellipsis">Everything</span> <span class="n">{items.length}</span></button>
      <button class="f" class:on={filter === 'handoffs'} onclick={() => (filter = 'handoffs')}><Icon name="flow" size={14} /> <span class="grow ellipsis">Handoffs only</span></button>
      <span class="cap pad top">Roles</span>
      {#each project.nodes as n (n.id)}
        <button class="f" class:on={filter === n.id} onclick={() => (filter = n.id)} title={n.label}>
          <span class="dot {roleStatus(n)}"></span>
          <span class="grow ellipsis">{n.label}</span>
          {#if isTeam(n)}<span class="chip">team {n.team}</span>{/if}
        </button>
      {/each}
    </aside>

    <div class="main" bind:clientWidth={mainW}>
      <div class="topbar">
        {#if narrow}
          <div class="seg" role="group" aria-label="Talk layout">
            <button class:on={narrowView === 'lanes'} onclick={() => setNarrow('lanes')}><Icon name="flow" size={13} /> Lanes</button>
            <button class:on={narrowView === 'chat'} onclick={() => setNarrow('chat')}><Icon name="chat" size={13} /> Chat</button>
          </div>
        {/if}
        <div class="atwrap"><AutoTalkBar {project} /></div>
      </div>

      <div class="split" class:one={narrow}>
        {#if showLanes}
          <!-- ===== swimlanes ===== -->
          <div class="lanes" bind:this={lanesEl} aria-label="Swimlanes">
            <div class="lgrid" style="width: max(100%, {lanes.length * 210}px); grid-template-columns: repeat({lanes.length}, minmax(0, 1fr)); grid-template-rows: 40px repeat({Math.max(1, shown.length)}, auto)">
              {#each lanes as id, i (id)}
                {@const n = project.nodes.find((x) => x.id === id)}
                <div class="lhead" style="grid-column: {i + 1}; --h: {hue(id)}" title={label(id)}>
                  <span class="dot {n ? roleStatus(n) : 'off'}"></span>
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
                      <b>{it.fromLabel} <span class="chev">›››</span> {it.toLabel}</b>
                      <span class="ellipsis t">{cardTitle(it.body)}</span>
                      <span class="meta">{clock(shownAt(it))}{#if !it.delivered} · not delivered{/if}{#if isLongNote(it.body)} · <span class="long">long</span>{/if}</span>
                    </span>
                  </button>
                {:else}
                  <button
                    class="card"
                    class:on
                    class:you={isYou(it.author)}
                    data-card={it.key}
                    style="grid-column: {col(it.role)}; grid-row: {r + 2}; --h: {hue(it.role)}"
                    title="{it.author}: {cardTitle(it.body, 200)}"
                    onclick={() => pick(it.key)}
                  >
                    <span class="who"><span class="av">{isYou(it.author) ? 'YOU' : initials(it.author)}</span><span class="ellipsis">{it.author}</span></span>
                    <span class="ellipsis t">{cardTitle(it.body)}</span>
                    <span class="meta">{clock(shownAt(it))}{#if isLongNote(it.body)} · <span class="long">long</span>{/if}</span>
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
              {@const h = hue(roleOfAuthor(it))}
              <article class="msg" data-key={it.key} class:handoff={it.kind === 'handoff'} class:you={isYou(it.author)} class:flash={it.key === selected} class:here={it.key === inView} style="--h: {h}">
                <button class="avatar" title="Open {it.author}'s session" onclick={() => jump(it)}>{isYou(it.author) ? 'YOU' : initials(it.author)}</button>
                <div class="bubble">
                  <header>
                    <b class="ellipsis author">{it.author}</b>
                    {#if it.kind === 'handoff'}
                      <span class="route"><span class="chev">›››</span> {it.toLabel}</span>
                      <span class="chip">handoff</span>
                      {#if !it.delivered}<span class="chip new">not delivered yet</span>{/if}
                    {:else}
                      <span class="route muted">in {it.roleLabel} team</span>
                    {/if}
                    {#if isLongNote(it.body)}<span class="chip long" title="Over 40 lines: only the first part is delivered, plus where to read the rest">long</span>{/if}
                    <span class="spacer"></span>
                    <span class="time mono" title={it.time}>{when(shownAt(it))}</span>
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
                <Icon name="chat" size={30} stroke={1.2} />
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
          <button class="btn primary" disabled={!text.trim()} onclick={send}><Icon name="send" size={13} /> Send</button>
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
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    background: var(--bg);
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 14px 8px;
    border-right: 1px solid var(--line);
    background: var(--surface);
    overflow-y: auto;
    min-width: 0;
  }
  .pad {
    padding: 0 8px 6px;
  }
  .top {
    margin-top: 12px;
  }
  .f {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 8px;
    border-radius: 7px;
    color: var(--fg-2);
    text-align: left;
    min-width: 0;
    white-space: nowrap;
  }
  .f:hover {
    background: var(--surface-3);
  }
  .f.on {
    background: color-mix(in srgb, var(--accent) 16%, var(--surface-3));
    color: var(--fg);
  }
  .n {
    font: 11px var(--mono);
    color: var(--muted);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .main {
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
    padding: 8px 14px;
    border-bottom: 1px solid var(--line);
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
    font: 600 11.5px var(--mono);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
    box-shadow: inset 0 -2px 0 hsl(var(--h) 60% 55% / 0.6);
  }
  .lbg {
    grid-row-start: 2;
    border-radius: 10px;
    background: linear-gradient(180deg, color-mix(in srgb, var(--surface) 70%, transparent), transparent);
    border: 1px solid color-mix(in srgb, var(--line) 70%, transparent);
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
    border-radius: 9px;
    background: var(--surface);
    border: 1px solid hsl(var(--h) 50% 45% / 0.45);
    font-size: 12px;
  }
  .card.you {
    border-color: var(--accent);
  }
  .card:hover,
  .arrow:hover .acard {
    border-color: var(--accent);
  }
  .card.on,
  .arrow.on .acard {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent), 0 0 18px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-weight: 600;
    font-size: 11.5px;
    color: hsl(var(--h) var(--who-tone));
  }
  .av {
    flex: none;
    font: 700 9px var(--mono);
    padding: 1px 4px;
    border-radius: 4px;
    background: hsl(var(--h) 45% 22%);
    color: hsl(var(--h) 80% 82%);
  }
  .t {
    color: var(--fg-2);
  }
  .meta {
    font: 10.5px var(--mono);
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
    background: linear-gradient(90deg, transparent, var(--accent) 15%, var(--accent) 85%, transparent);
    box-shadow: 0 0 10px var(--accent);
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
    background: repeating-linear-gradient(90deg, var(--warn) 0 8px, transparent 8px 14px);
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
    border-radius: 9px;
    font-size: 12px;
    background: color-mix(in srgb, var(--surface) 96%, var(--accent));
    border: 1px solid color-mix(in srgb, var(--accent) 60%, var(--line-2));
  }
  .acard b {
    font-size: 11.5px;
    white-space: nowrap;
  }
  .chev {
    font: 600 11px var(--mono);
    letter-spacing: -0.12em;
    color: var(--accent);
  }
  .small-empty {
    position: absolute;
    inset: 60px 0 auto;
    text-align: center;
    color: var(--muted);
    font-size: 12.5px;
  }

  /* ---- chat ---- */
  .feed {
    overflow-y: auto;
    padding: 16px 18px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  .msg {
    display: flex;
    gap: 10px;
    width: 100%;
    max-width: 880px;
    margin: 0 auto;
  }
  .avatar {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    font: 700 11px var(--mono);
    color: hsl(var(--h) 80% 82%);
    background: hsl(var(--h) 45% 22%);
    border: 1px solid hsl(var(--h) 60% 45% / 0.6);
  }
  .msg.you .avatar {
    color: var(--accent-fg);
    background: color-mix(in srgb, var(--accent) 22%, var(--surface));
    border-color: var(--accent);
    font-size: 9px;
  }
  .bubble {
    flex: 1;
    min-width: 0;
    padding: 9px 12px 10px;
    border-radius: 4px 12px 12px 12px;
    background: var(--surface);
    border: 1px solid var(--line-2);
    transition: box-shadow 0.3s, border-color 0.3s;
  }
  .msg.handoff .bubble {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--line-2));
    background: linear-gradient(160deg, color-mix(in srgb, var(--accent) 10%, var(--surface)), var(--surface) 60%);
  }
  .msg.here .bubble {
    border-left: 3px solid var(--accent);
  }
  .msg.flash .bubble {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent), 0 0 24px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 5px;
    font-size: 12.5px;
    min-width: 0;
  }
  .author {
    min-width: 0;
    flex: 0 1 auto;
  }
  .route {
    color: var(--fg-2);
    white-space: nowrap;
  }
  .chip.new,
  .chip.long {
    color: var(--warn);
    border-color: color-mix(in srgb, var(--warn) 50%, transparent);
  }
  .spacer {
    flex: 1;
  }
  .time {
    font-size: 10.5px;
    color: var(--muted);
    white-space: nowrap;
  }
  pre {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    font: 12.5px/1.55 var(--sans);
    color: var(--fg);
  }
  pre :global(code) {
    font: 11.5px var(--mono);
    padding: 0 4px;
    border-radius: 4px;
    background: var(--surface-3);
  }
  pre :global(b.h) {
    display: inline-block;
    margin-top: 4px;
    color: var(--accent-fg);
  }
  .more {
    margin-top: 6px;
    font-size: 12px;
    color: var(--accent-fg);
  }
  .typing {
    width: 100%;
    max-width: 880px;
    margin: 0 auto;
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12px;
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
    animation: blink 1.2s infinite ease-in-out;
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
    border-top: 1px solid var(--line);
    background: var(--surface);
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
    font-size: 12px;
  }
</style>
