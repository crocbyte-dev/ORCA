<script>
  // Right panel for the selected project: everything about the selected role (instructions, model, subagents,
  // handoffs, budget), its tokens, the project's notes, and project settings. Replaces the old popups.
  import { untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { projectLook,
    app, currentProject, currentRole, roleStatus, saveAgents, saveBudget, overrideToday, reapplyLimit, setLinkAuto,
    deliverToNode, askForHandoff, renameNode, deleteNode, nodeBudget, nodeAgentUsage, cacheWeight, setPref,
    sendRoleToChat, refreshProjects, setBudgetAware, removeProject, toast, linksOf, setTeamSize, teamMemberIds,
    sessionStatus, sessionBudget, showMember, openNode, openSession, setLeadModel, setLook,
  } from './state.svelte.js';
  import {
    modelChoices, ACCENTS, fmtTokens, parseTokens, effective, shortModel, STATUS_LABEL, isTeam, teamSize,
    memberName, MAX_TEAM,
  } from './logic.js';
  import TokenChart from './TokenChart.svelte';
  import Icon from './Icon.svelte';
  import Face from './Face.svelte';
  import { FACES, FACE_IDS, faceFor, resolveFace } from './faces.js';
  import { slide } from './motion.js';

  const project = $derived(currentProject());
  const node = $derived(currentRole());
  const st = $derived(node ? roleStatus(node) : 'off');
  const bud = $derived(node ? nodeBudget(node) : null);
  const perAgent = $derived(node ? nodeAgentUsage(node) : []);
  const graphLinks = $derived(app.graph?.projectId === project?.id ? app.graph.links : []);
  const states = $derived(Object.fromEntries(linksOf(project?.id).map((l) => [l.id, l])));
  const label = (id) => project?.nodes.find((n) => n.id === id)?.label ?? id;
  const incoming = $derived(node ? graphLinks.filter((l) => l.to === node.id) : []);
  const outgoing = $derived(node ? graphLinks.filter((l) => l.from === node.id) : []);

  // ---- instructions (ROLE.md)
  let role = $state('');
  let roleSaved = $state('');
  const roleKey = $derived(project && node ? `${project.id}/${node.id}` : '');
  $effect(() => {
    const key = roleKey;
    if (!key) return;
    const [pid, nid] = key.split('/');
    invoke('get_role', { projectId: pid, nodeId: nid })
      .then((t) => {
        if (key === roleKey) role = roleSaved = t;
      })
      .catch((e) => toast(e, true));
  });
  async function saveRole() {
    await invoke('set_role', { projectId: project.id, nodeId: node.id, text: role }).catch((e) => toast(e, true));
    roleSaved = role;
    await refreshProjects();
    toast('Instructions saved — new sessions of this role get them.');
  }

  // ---- budget form
  let limitText = $state('');
  let mode = $state('warn');
  let limited = $state(false);
  $effect(() => {
    const n = node;
    if (!n) return;
    untrack(() => {
      limited = !!n.budget;
      limitText = n.budget ? fmtTokens(n.budget.dailyTokens) : '200k';
      mode = n.budget?.mode ?? 'warn';
    });
  });
  async function applyBudget() {
    const t = parseTokens(limitText);
    if (limited && !t) return toast('Type a budget like 200k or 1.5M.', true);
    await saveBudget(project, node, limited ? { dailyTokens: t, mode } : null);
  }
  let weight = $state(cacheWeight());

  // ---- notes
  let notes = $state('');
  let notesState = $state('');
  let timer;
  $effect(() => {
    const pid = project?.id;
    if (!pid || app.inspectorTab !== 'notes') return;
    invoke('get_notes', { projectId: pid }).then((t) => (notes = t)).catch(() => {});
  });
  function notesChanged() {
    notesState = '…';
    clearTimeout(timer);
    const pid = project.id;
    const value = notes;
    timer = setTimeout(() => {
      invoke('set_notes', { projectId: pid, text: value })
        .then(() => (notesState = 'saved'))
        .catch((e) => toast(e, true));
    }, 600);
  }

  // ---- the role's character: one of the eight, or your own picture (shrunk to 128 px and kept in Yeacrew's settings)
  const savedFace = $derived(node ? app.looks[`r:${node.id}`]?.face ?? null : null);
  const ownPicture = $derived(!!savedFace && !!resolveFace(savedFace).src);
  let picker = $state(null);
  const setFace = (face) => setLook('role', node.id, { face });
  async function pickPicture(e) {
    const file = e.currentTarget.files?.[0];
    const id = node.id;
    e.currentTarget.value = '';
    if (!file) return;
    const url = URL.createObjectURL(file);
    try {
      const img = new Image();
      img.src = url;
      await img.decode();
      const c = document.createElement('canvas');
      c.width = c.height = 128;
      const side = Math.min(img.naturalWidth, img.naturalHeight);
      c.getContext('2d').drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, 128, 128);
      setLook('role', id, { face: c.toDataURL('image/png') });
    } catch {
      toast('That file could not be read as a picture.', true);
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  // ---- project settings
  let pname = $state('');
  $effect(() => {
    const p = project;
    if (p) untrack(() => (pname = p.name));
  });
  async function renameProject() {
    if (!pname.trim() || pname.trim() === project.name) return;
    await invoke('rename_project', { projectId: project.id, name: pname }).catch((e) => toast(e, true));
    await refreshProjects();
  }
  async function setAccent(c) {
    await invoke('set_project_accent', { projectId: project.id, accent: c }).catch((e) => toast(e, true));
    await refreshProjects();
  }

  const tabs = [
    ['role', 'Role'],
    ['tokens', 'Tokens'],
    ['notes', 'Notes'],
    ['project', 'Project'],
  ];
</script>

{#if project}
  <aside class="insp" style="--accent: {projectLook(project).colour}" aria-label="Inspector">
    <div class="seg tabs" use:slide role="tablist">
      {#each tabs as [id, name] (id)}
        <button role="tab" aria-selected={app.inspectorTab === id} class:on={app.inspectorTab === id} onclick={() => (app.inspectorTab = id)}>{name}</button>
      {/each}
    </div>

    <div class="scroll">
      {#if app.inspectorTab === 'project'}
        <section>
          <span class="cap">Name</span>
          <input bind:value={pname} onblur={renameProject} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
          <span class="muted small mono ellipsis" title={project.root}>{project.root}</span>
        </section>
        <section>
          <span class="cap">Colour</span>
          <div class="swatches" role="radiogroup" aria-label="Project colour">
            <button role="radio" aria-checked={!project.accent} aria-label="Theme colour" title="Theme colour (follows the theme)" class="sw theme" class:on={!project.accent} onclick={() => setAccent(null)}></button>
            {#each ACCENTS as c, i (c)}
              <button role="radio" aria-checked={project.accent === c} aria-label="Colour {i + 1}" class="sw" class:on={project.accent === c} style="background: {c}" onclick={() => setAccent(c)}></button>
            {/each}
          </div>
          <span class="muted small">Used for this project's dot, tab line, main button and characters. The first one follows the theme.</span>
        </section>
        <section>
          <label class="check"><input type="checkbox" checked={!!project.budgetAware} onchange={(e) => setBudgetAware(project, e.currentTarget.checked)} /> Budget-aware roles</label>
          <span class="muted small">Roles with a daily budget are told about it and get check messages at 50 / 80 / 95 %.</span>
        </section>
        <section class="actions">
          <button class="btn" onclick={() => (app.templatePick = project)}><Icon name="sparkle" size={14} /> Add a crew…</button>
          <button class="btn danger" onclick={() => removeProject(project)}>Remove from Yeacrew</button>
        </section>
      {:else if app.inspectorTab === 'notes'}
        <section class="grow">
          <div class="between"><span class="cap">Project notes</span><span class="muted small">{notesState}</span></div>
          <textarea class="notes" bind:value={notes} oninput={notesChanged} placeholder={'Status, decisions, next steps…'}></textarea>
          <span class="muted small mono ellipsis">.sandbox/NOTES.md</span>
        </section>
      {:else if !node}
        <p class="empty">Pick a role (sidebar or Board) to see its details here.</p>
      {:else if app.inspectorTab === 'role'}
        <div class="who">
          <Face label={node.label} id={node.id} status={st} size={44} />
          <span class="nm"><span class="name" title={node.label}>{node.label}</span><span class="muted small nowrap">{STATUS_LABEL[st]}</span></span>
          <span class="spacer"></span>
          <button class="icon sm" title="Rename role" aria-label="Rename role" onclick={() => renameNode(project, node)}><Icon name="edit" size={13} /></button>
          <button class="icon sm" title="Delete role (sessions are kept)" aria-label="Delete role" onclick={() => deleteNode(project, node)}><Icon name="trash" size={13} /></button>
        </div>

        <section>
          <span class="cap">Character</span>
          <div class="pick" role="radiogroup" aria-label="Character of {node.label}">
            {#each FACE_IDS as id (id)}
              {@const on = !ownPicture && resolveFace(savedFace, node.label).id === id}
              <button role="radio" aria-checked={on} class:on title="{FACES[id].name}{faceFor(node.label) === id ? ' (automatic)' : ''}" aria-label={FACES[id].name} onclick={() => setFace(faceFor(node.label) === id ? null : id)}><Face show={id} size={28} /></button>
            {/each}
            {#if ownPicture}<button role="radio" aria-checked="true" class="on" title="Your picture" aria-label="Your picture"><Face show={savedFace} size={28} /></button>{/if}
          </div>
          <div class="row-btns">
            <button class="btn small" onclick={() => picker.click()}>Own picture…</button>
            {#if savedFace}<button class="btn small ghost" onclick={() => setFace(null)}>Back to automatic</button>{/if}
          </div>
          <input class="hide" type="file" accept="image/png,image/jpeg,image/webp" bind:this={picker} onchange={pickPicture} tabindex="-1" aria-hidden="true" />
        </section>

        <section>
          <span class="cap">Instructions</span>
          <textarea class="role" bind:value={role} placeholder="e.g. You are the TEST session. Only write and run tests; report failures to Dev."></textarea>
          <div class="row-btns">
            <button class="btn small primary" disabled={role === roleSaved} onclick={saveRole}>Save</button>
            <button class="btn small" disabled={!role.trim()} onclick={() => sendRoleToChat(project, node, role)} title="Type these instructions into the role's current session"><Icon name="send" size={12} /> Send to session</button>
          </div>
        </section>

        <section>
          <div class="between">
            <span class="cap">Team</span>
            <div class="seg" use:slide role="group" aria-label="Sessions in this role">
              {#each Array.from({ length: MAX_TEAM }) as _, i (i)}
                <button class:on={teamSize(node) === i + 1} onclick={() => setTeamSize(project, node, i + 1)} title={i ? `${i + 1} sessions work together` : 'One session'}>{i + 1}</button>
              {/each}
            </div>
          </div>
          {#if isTeam(node)}
            {@const ids = teamMemberIds(node)}
            {#each Array.from({ length: teamSize(node) }) as _, i (i)}
              {@const sid = ids[i]}
              {@const mst = sid ? sessionStatus(node, sid) : 'off'}
              {@const mb = sid ? sessionBudget(node, sid) : null}
              <div class="item">
                <span class="dot {mst}"></span>
                <button class="grow ellipsis linkname" disabled={!sid} onclick={() => { showMember(node, sid); openSession(sid, node.launchCwd); }}>{memberName(node, i)}{i === 0 ? ' · lead' : ''}</button>
                {#if mb}<span class="mono small muted">{fmtTokens(mb.used)}{#if mb.limit}/{fmtTokens(mb.limit)}{/if}</span>{:else}<span class="muted small">not started</span>{/if}
              </div>
            {/each}
            <label class="between small">
              <span>Lead's model</span>
              <select value={node.leadModel ?? ''} onchange={(e) => setLeadModel(project, node, e.currentTarget.value)}>
                <option value="">Same as the role</option>
                {#each modelChoices(app.models, node.leadModel ?? '', { withDefault: false }) as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
              </select>
            </label>
            <span class="muted small">{node.label} 1 leads: it gets this role's handoffs, splits the work in the team channel, and writes the handoff when the team is done. Each member has the daily budget below for itself.</span>
            {#if ids.length < teamSize(node)}<button class="btn small" onclick={() => openNode(project, node, { navigate: false })}><Icon name="play" size={12} /> Start team</button>{/if}
          {:else}
            <span class="muted small">One session. Pick 2–4 to let several sessions work on this role together.</span>
          {/if}
        </section>

        <section>
          <span class="cap">Model</span>
          <select value={node.model ?? ''} onchange={(e) => saveAgents(project, node, e.currentTarget.value, node.agents ?? [])}>
            {#each modelChoices(app.models, node.model ?? '') as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
          </select>
        </section>

        <section>
          <div class="between"><span class="cap">Subagents</span><button class="btn small ghost" onclick={() => (app.agentsEdit = { project, node })}>Edit…</button></div>
          {#each node.agents ?? [] as a (a.name)}
            <div class="item"><span class="grow ellipsis">{a.name}</span><span class="chip">{a.model === 'inherit' ? 'same' : a.model}</span></div>
          {:else}
            <span class="muted small">None — add cheap helpers for searching, logs and tests.</span>
          {/each}
        </section>

        <section>
          <span class="cap">Handoffs</span>
          {#each [...incoming.map((l) => ({ l, dir: 'in' })), ...outgoing.map((l) => ({ l, dir: 'out' }))] as { l, dir } (l.id)}
            {@const s = states[l.id]}
            <div class="item">
              <span class="dir mono">{dir === 'in' ? '←' : '→'}</span>
              <button class="grow ellipsis linkname" onclick={() => (app.linkView = { projectId: project.id, linkId: l.id })} title="Read the handoffs on this link">
                {dir === 'in' ? `from ${label(l.from)}` : `to ${label(l.to)}`}
              </button>
              {#if s?.unread}<span class="badge">{s.unread}</span>{/if}
              <button class="icon sm" class:on={l.auto} title={l.auto ? 'Auto-talk link (click to make manual)' : 'Make this an auto-talk link'} aria-label="Toggle auto" onclick={() => setLinkAuto(project.id, l.id, !l.auto)}><Icon name="bolt" size={13} /></button>
              {#if dir === 'in' && s?.unread}
                <button class="btn small" onclick={() => deliverToNode(project, node)}>Deliver</button>
              {:else if dir === 'out'}
                <button class="btn small ghost" title="Ask {node.label} to write a handoff for {label(l.to)}" onclick={() => askForHandoff(project, l.id)}>Ask</button>
              {/if}
            </div>
          {:else}
            <span class="muted small">No links. On the Board, drag the arrow from one role onto another.</span>
          {/each}
        </section>

        <section>
          <span class="cap">Daily budget{isTeam(node) ? ' — per member' : ''}</span>
          <div class="meterrow">
            <span class="meter"><span class="fill {bud.level}" style="width: {Math.min(100, bud.pct * 100)}%"></span></span>
            <span class="mono small">{fmtTokens(bud.used)}{#if bud.limit} / {fmtTokens(bud.limit)}{/if}{isTeam(node) ? ' team' : ''}</span>
          </div>
          <label class="check"><input type="checkbox" bind:checked={limited} /> Limit per day{isTeam(node) ? ' (each member)' : ''}</label>
          {#if limited}
            <div class="row-btns">
              <input class="limit" bind:value={limitText} placeholder="200k" aria-label="Tokens per day" />
              <div class="seg" use:slide role="group" aria-label="At the limit">
                <button class:on={mode === 'warn'} onclick={() => (mode = 'warn')}>Warn</button>
                <button class:on={mode === 'block'} onclick={() => (mode = 'block')}>Block</button>
              </div>
            </div>
          {/if}
          <div class="row-btns">
            <button class="btn small" onclick={applyBudget}>Apply</button>
            {#if bud.blocked}<button class="btn small primary" onclick={() => overrideToday(project, node)}>Override for today</button>{/if}
            {#if bud.overridden}<button class="btn small" onclick={() => reapplyLimit(project, node)}>Re-apply limit</button>{/if}
          </div>
        </section>
      {:else if app.inspectorTab === 'tokens'}
        <div class="who"><span class="dot {st}"></span><span class="name">{node.label}</span><span class="muted small">today</span></div>
        <table class="tbl">
          <thead><tr><th></th><th>in</th><th>cache w</th><th>cache r</th><th>out</th><th>counts</th></tr></thead>
          <tbody>
            {#each [['own', bud.usage.main], ['subagents', bud.usage.sub]] as [k, t] (k)}
              <tr><td>{k}</td><td>{fmtTokens(t.input)}</td><td>{fmtTokens(t.cacheCreate)}</td><td>{fmtTokens(t.cacheRead)}</td><td>{fmtTokens(t.output)}</td><td><b>{fmtTokens(effective(t, weight))}</b></td></tr>
            {/each}
            {#each perAgent as a (a.agent)}
              <tr class="sub"><td>↳ {a.agent} {shortModel(a.model)}</td><td></td><td></td><td></td><td>{fmtTokens(a.tokens.output)}</td><td>{fmtTokens(effective(a.tokens, weight))}</td></tr>
            {/each}
          </tbody>
        </table>
        <TokenChart {node} />
        <label class="between small">
          <span>Cache reads count as</span>
          <select value={weight} onchange={(e) => { weight = Number(e.currentTarget.value); setPref('cacheReadWeight', weight); }}>
            <option value={0.1}>10%</option><option value={0.25}>25%</option><option value={1}>100%</option>
          </select>
        </label>
        <p class="muted small">Re-reading the cached conversation is far cheaper than new tokens, so it counts less. These are Yeacrew's own budgets; your subscription limit is shared by every session.</p>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .insp {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    background: var(--surface);
    border-left: 1px solid var(--line);
    min-width: 0;
  }
  .tabs {
    display: flex;
  }
  .tabs button {
    flex: 1;
    padding: 4px 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-right: 2px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  section.grow {
    flex: 1;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    font: var(--head-w) var(--t-m) var(--head);
  }
  .nm {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.3;
  }
  .nm .name {
    font-size: var(--t-l);
  }
  .pick {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .pick button {
    padding: 6px;
    border-radius: var(--r-m);
    border: 2px solid transparent;
    line-height: 0;
  }
  .pick button:hover {
    background: var(--hover);
  }
  .pick .on {
    border-color: var(--fg-2);
    background: var(--surface-2);
  }
  .hide {
    display: none;
  }
  .spacer,
  .grow {
    flex: 1;
    min-width: 0;
  }
  .small {
    font-size: var(--t-s);
  }
  textarea {
    resize: vertical;
    font: var(--t-m)/1.5 var(--mono);
  }
  textarea.role {
    min-height: 120px;
  }
  textarea.notes {
    flex: 1;
    min-height: 260px;
  }
  .actions {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 6px;
  }
  .row-btns {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .between {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 3px 4px 3px 9px;
    border-radius: var(--r-m);
    background: var(--surface-2);
    border: 1px solid var(--line);
  }
  .dir {
    color: var(--muted);
  }
  .linkname {
    text-align: left;
  }
  .linkname:hover {
    color: var(--accent-fg);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .limit {
    width: 90px;
  }
  .meterrow {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .meter {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .fill.ok {
    background: var(--ok);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
  .swatches {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sw {
    width: 26px;
    height: 26px;
    border-radius: 50%;
  }
  .sw.theme {
    background: conic-gradient(var(--theme-accent) 0 50%, var(--surface-3) 0);
  }
  .sw.on {
    outline: 2px solid var(--fg);
    outline-offset: 2px;
  }
  .tbl {
    width: 100%;
    border-collapse: collapse;
    font: var(--t-s) var(--mono);
    font-variant-numeric: tabular-nums;
  }
  .tbl th {
    font-weight: 400;
    color: var(--muted);
    text-align: right;
    padding: 2px 3px;
  }
  .tbl td {
    text-align: right;
    padding: 3px;
    border-top: 1px solid var(--line);
  }
  .tbl th:first-child,
  .tbl td:first-child {
    text-align: left;
  }
  .tbl tr.sub td {
    border-top: none;
    color: var(--muted);
  }
  .empty {
    padding: 8px 2px;
  }
</style>
