<script>
  // Skills & rules: what every Claude chat should know, in one place and the same on both systems.
  import { invoke } from '@tauri-apps/api/core';
  import { app, ask, toast, openSettings, syncShare, openFile } from './state.svelte.js';
  import { loadKit, loadPlugins, setScope, deleteItem, lookAt, makeWithClaude, setPlugin, roleName } from './crew.svelte.js';
  import { scopeLabel, cautions, ruleLines, addRuleLine, dropRuleLine } from './crews.js';
  import { baseName, plural } from './logic.js';
  import Icon from './Icon.svelte';
  import Pick from './Pick.svelte';

  loadKit();
  loadPlugins();

  // ---------- rules
  let whose = $state(''); // '' = every chat, else a project id
  let rules = $state('');
  let editing = $state(false);
  let draft = $state('');
  async function readRules() {
    try {
      rules = await invoke('rules_get', { projectId: whose || null });
    } catch (e) {
      toast(e, true);
    }
  }
  $effect(() => {
    whose;
    app.kit; // also after something arrived from the other system
    editing = false;
    readRules();
  });
  async function saveRules(text) {
    try {
      await invoke('rules_set', { projectId: whose || null, text, was: rules });
      editing = false;
      if (!whose) syncShare();
      toast('Saved. New chats know it from their start.');
    } catch (e) {
      toast(e, true);
    }
    await readRules();
  }
  async function addRule() {
    const r = await ask({ kind: 'input', title: 'New rule', placeholder: 'e.g. Ask before deleting anything.', confirm: 'Add' });
    if (r) await saveRules(addRuleLine(rules, r));
  }
  const list = $derived(ruleLines(rules));
  const whoseItems = $derived([{ value: '', label: 'Every chat' }, ...app.projects.filter((p) => !p.error).map((p) => ({ value: p.id, label: `Only ${p.name}` }))]);

  // ---------- skills
  const other = (s) => (s === 'linux' ? 'Linux' : s === 'windows' ? 'Windows' : 'macOS');
  const mine = $derived(other(app.kit?.os));
  const systems = $derived([...new Set([app.kit?.os, ...app.share.systems])].filter(Boolean).map(other).sort());
  const where = (s) => (!s.scope.on ? 'Off' : s.linked ? `${mine} only` : s.scope.system ? `${other(s.scope.system)} only` : app.share.dir && systems.length > 1 ? systems.join(' · ') : mine);
  let adding = $state(false);
  let link = $state('');
  let busy = $state('');
  async function from(kind) {
    let src = link.trim();
    if (kind === 'folder') src = await invoke('pick_folder');
    if (kind === 'file') src = (await invoke('pick_files'))?.[0];
    if (!src) return;
    busy = kind;
    if (await lookAt(src)) (link = ''), (adding = false);
    busy = '';
  }
  let showSynced = $state(false);
  const path = (i) => (i.kind === 'skill' ? `${app.kit.folder}/skills/${i.name}/SKILL.md` : `${app.kit.folder}/agents/${i.rel}`);
  const nice = (s) => s.replace(/[-_]+/g, ' ').replace(/^./, (c) => c.toUpperCase());
</script>

{#snippet flags(i)}
  {#each cautions(i).filter((c) => c.bad) as c (c.text)}<span class="can" title={c.list.join(', ')}><Icon name="bolt" size={12} /> {c.text}{c.list.length === 1 && c.list[0].length < 50 ? `: ${c.list[0]}` : ''}</span>{/each}
{/snippet}

<div class="page">
  <div class="in">
    {#if app.share.dir}
      {#if app.share.connected}
        <p class="bar ok"><b>Same on both systems</b> Kept in {baseName(app.share.dir)}, next to your shared chats. What you change here, your other system has the next time you open Yeacrew there.</p>
      {:else}
        <p class="bar"><b>Not in step right now</b> The shared folder is not there. Is the drive connected?</p>
      {/if}
    {:else}
      <p class="bar"><b>Only on this computer</b> <span class="grow">Do you use both Windows and Linux? Choose a shared folder once, and all of this is the same on both.</span> <button class="btn small" onclick={() => openSettings('share')}>Set it up</button></p>
    {/if}

    <div class="two">
      <section class="rules">
        <div class="row"><h2>Rules</h2><span class="sp"></span>{#if !editing}<button class="btn small" onclick={() => ((draft = rules), (editing = true))}>Edit</button>{/if}</div>
        <div class="who"><Pick down label={whoseItems.find((w) => w.value === whose)?.label ?? 'Every chat'} title="Whose rules" items={whoseItems} value={whose} onpick={(v) => (whose = v)} /></div>
        {#if editing}
          <textarea bind:value={draft} rows="14" aria-label="Rules" placeholder="- Use short, simple English."></textarea>
          <div class="row end"><button class="btn small" onclick={() => (editing = false)}>Cancel</button><button class="btn small primary" onclick={() => saveRules(draft)}>Save</button></div>
        {:else}
          {#if list.items.length}
            <ul>{#each list.items as r, i (i)}<li><span>{r}</span><button class="icon sm" title="Take out this rule" aria-label="Take out: {r}" onclick={() => saveRules(dropRuleLine(rules, r))}><Icon name="close" size={12} /></button></li>{/each}</ul>
          {:else if !rules.trim()}
            <p class="empty">No rules yet. Things like “Use simple English” or “Ask before deleting anything”: {whose ? 'every chat in this project' : 'every chat'} reads them when it starts.</p>
          {/if}
          {#if list.other}<p class="muted">There is more text in this file. “Edit” shows all of it.</p>{/if}
          <button class="btn small" onclick={addRule}><Icon name="plus" size={13} /> Add a rule</button>
        {/if}
      </section>

      <div class="right">
        <div class="row head"><h2>Skills</h2><span class="sp"></span>
          <button class="btn small" aria-expanded={adding} onclick={() => (adding = !adding)}>Add from a link, folder or file</button>
          <button class="btn small primary" onclick={() => makeWithClaude('skill')}>Make one with Claude</button>
        </div>
        {#if adding}
          <div class="add">
            <form class="row" onsubmit={(e) => (e.preventDefault(), from('link'))}>
              <input class="grow" bind:value={link} placeholder="https://github.com/name/project" aria-label="GitHub link" spellcheck="false" />
              <button class="btn small primary" disabled={!link.trim() || !!busy}>{busy === 'link' ? 'Getting it…' : 'Look at it'}</button>
            </form>
            <div class="row"><span class="muted">or from this computer:</span><button class="btn small" disabled={!!busy} onclick={() => from('folder')}>A folder</button><button class="btn small" disabled={!!busy} onclick={() => from('file')}>A file (.md, .zip, .skill)</button></div>
            <p class="muted">Works for skills and agents. You see everything that is inside first; nothing is added by itself.</p>
          </div>
        {/if}
        {#each app.kit?.skills ?? [] as s (s.name)}
          <div class="item" class:off={!s.scope.on}>
            <input type="checkbox" checked={s.scope.on} aria-label="{s.title} on" onchange={(e) => setScope(s.name, { ...$state.snapshot(s.scope), on: e.currentTarget.checked }).catch(loadKit)} />
            <div class="grow">
              <button class="ttl" title="Read it" onclick={() => openFile(path(s))}>{nice(s.title)}</button>
              <p class="desc">{s.description}</p>
              {@render flags(s)}
            </div>
            <button class="btn small" title="Choose where it is used" disabled={!s.scope.on} onclick={() => (app.scopeEdit = s)}>{scopeLabel(s.scope, (k) => roleName(k).split(' · ')[0])}</button>
            <span class="sys" class:dim={!s.scope.on}>{where(s)}</span>
            <button class="icon sm" title="Delete" aria-label="Delete {s.title}" onclick={() => deleteItem(s)}><Icon name="trash" size={15} /></button>
          </div>
        {:else}
          {#if app.kit}<p class="empty">No skills yet. A skill is a small folder with instructions Claude uses when they fit, like your steps before a release.</p>{/if}
        {/each}
        {#if app.kit?.synced.length}
          <button class="fold" aria-expanded={showSynced} onclick={() => (showSynced = !showSynced)}><Icon name={showSynced ? 'down' : 'right'} size={13} /> {plural(app.kit.synced.length, 'skill')} from your Claude account</button>
          {#if showSynced}<p class="muted sync">{app.kit.synced.map((s) => s.title).join(', ')}. Switch these on and off on claude.ai.</p>{/if}
        {/if}

        <div class="row head"><h2>Agents</h2><span class="sp"></span><button class="btn small" onclick={() => makeWithClaude('agent')}>Make one with Claude</button></div>
        {#each app.kit?.agents ?? [] as a (a.rel)}
          <div class="item">
            <div class="grow">
              <span class="ttl"><button onclick={() => openFile(path(a))} title="Read it">{nice(a.title)}</button>{#if app.found.includes(a.name)}<span class="chip new">New</span>{/if}</span>
              <p class="desc">{a.description}</p>
              {@render flags(a)}
            </div>
            <button class="btn small" onclick={() => (app.agentAdd = a)}>Add to a crew</button>
            <button class="icon sm" title="Delete" aria-label="Delete {a.title}" onclick={() => deleteItem(a)}><Icon name="trash" size={15} /></button>
          </div>
        {:else}
          {#if app.kit}<p class="empty">No agents yet. An agent is a ready-made way of working, for example one that gives short answers, one step at a time. You can give it a place in a crew.</p>{/if}
        {/each}

        {#if app.plugins?.length}
          <div class="row head"><h2>Plugins</h2></div>
          {#each app.plugins as p (p.id)}
            <div class="item" class:off={!p.on}>
              <input type="checkbox" checked={p.on} aria-label="{p.id} on" onchange={(e) => setPlugin(p, e.currentTarget.checked)} />
              <div class="grow">
                <span class="ttl">{nice(p.id.split('@')[0])} <span class="muted ver">{p.version}</span></span>
                <p class="desc">
                  Brings {[p.skills.length && `skills: ${p.skills.map((s) => s.title).join(', ')}`, p.commands.length && `commands: ${p.commands.map((c) => `/${c}`).join(', ')}`, p.agents.length && `agents: ${p.agents.map((a) => a.title).join(', ')}`, p.lsp && 'a language server', p.mcp && 'a tool server', p.hooks && 'programs that run at certain moments'].filter(Boolean).join(' · ') || 'nothing Yeacrew knows'}
                </p>
                {#if p.agents.length}<div class="row wrap">{#each p.agents as a (a.name)}<button class="btn small" onclick={() => (app.agentAdd = a)}>{nice(a.title)}: add to a crew</button>{/each}</div>{/if}
              </div>
            </div>
          {/each}
          <p class="muted sync">A plugin is on or off as a whole; Claude Code has no switch for its parts. Plugins are kept by Claude Code on each system separately.</p>
        {/if}
      </div>
    </div>
    <p class="muted end">Chats that are open notice changes when they start again.</p>
  </div>
</div>

<style>
  .page {
    height: 100%;
    overflow-y: auto;
    background: var(--bg);
  }
  .in {
    max-width: 1180px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }
  .bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin: 0 0 18px;
    padding: 11px 15px;
    border-radius: var(--r-m);
    background: var(--surface-2);
    color: var(--fg-2);
  }
  .bar.ok {
    background: color-mix(in srgb, var(--ok) 13%, var(--bg));
  }
  .bar.ok b {
    color: var(--ok);
  }
  .two {
    display: grid;
    grid-template-columns: minmax(260px, 370px) minmax(0, 1fr);
    gap: 24px;
    align-items: start;
  }
  @media (max-width: 1080px) {
    .two {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  h2 {
    margin: 0;
    font-size: var(--t-xl);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .wrap {
    flex-wrap: wrap;
    margin-top: 7px;
  }
  .end {
    justify-content: flex-end;
    margin-top: 9px;
  }
  .sp,
  .grow {
    flex: 1;
    min-width: 0;
  }
  .rules {
    padding: 16px;
    border-radius: var(--r-l);
    background: var(--surface-2);
  }
  .who {
    margin: 10px 0 12px;
  }
  .rules ul {
    margin: 0 0 12px;
    padding: 0;
    list-style: none;
  }
  .rules li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 5px 0;
    color: var(--fg-2);
  }
  .rules li span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .rules li button {
    opacity: 0;
  }
  .rules li:hover button,
  .rules li button:focus-visible {
    opacity: 1;
  }
  .rules textarea {
    width: 100%;
    resize: vertical;
    background: var(--bg);
    line-height: 1.5;
  }
  .right > .head {
    flex-wrap: wrap;
    margin: 0 0 11px;
  }
  .right > .head:not(:first-child) {
    margin-top: 26px;
  }
  .add {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 14px;
    margin-bottom: 9px;
    border-radius: var(--r-m);
    border: 1px solid var(--line-2);
  }
  .add p {
    margin: 0;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 12px 14px;
    margin-bottom: 8px;
    border-radius: var(--r-m);
    background: var(--surface-2);
  }
  .item.off .grow {
    opacity: 0.6;
  }
  .ttl {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-weight: 650;
    text-align: left;
  }
  .ttl button {
    font-weight: 650;
  }
  button.ttl:hover,
  .ttl button:hover {
    color: var(--accent-fg);
  }
  .ver {
    font-weight: 400;
    font-size: var(--t-s);
  }
  .desc {
    margin: 2px 0 0;
    color: var(--fg-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .can {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin: 4px 12px 0 0;
    font-size: var(--t-s);
    color: var(--warn);
  }
  .sys {
    width: 108px;
    text-align: right;
    font-size: var(--t-s);
    color: var(--ok);
  }
  .sys.dim {
    color: var(--muted);
  }
  .fold {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
    color: var(--muted);
    font-weight: 600;
  }
  .sync {
    margin: 4px 0 0;
    font-size: var(--t-s);
  }
  .new {
    background: var(--selected);
  }
  p.end {
    font-size: var(--t-s);
    text-align: right;
  }
</style>
