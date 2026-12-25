<script>
  // A node's main model and its own subagents (passed to its chats with `claude --model / --agents`).
  import { untrack } from 'svelte';
  import { app, saveAgents, nodeAgentUsage, cacheWeight, toast } from './state.svelte.js';
  import { modelChoices, AGENT_MODELS, TOOLS, AGENT_PRESETS, validAgentName, fmtTokens, effective, shortModel } from './logic.js';

  const r = $derived(app.agentsEdit);
  const node = $derived(r && (app.projects.find((p) => p.id === r.project.id)?.nodes.find((n) => n.id === r.node.id) ?? r.node));

  const agentModels = (cur) => [AGENT_MODELS[0], ...modelChoices(app.models, cur === 'inherit' ? '' : cur, { withDefault: false })];
  let model = $state('');
  let agents = $state([]); // editable copies: { name, description, prompt, tools: string[] | null, model }
  let open = $state(0); // index of the expanded subagent
  let busy = $state(false);

  // Load the saved setup once per opening. Only `r` may trigger this: reading `agents` here would
  // re-run it on every edit and throw the edit away.
  $effect(() => {
    const target = r;
    if (!target) return;
    untrack(() => {
      const list = (target.node.agents ?? []).map((a) => ({ ...a, tools: a.tools ? [...a.tools] : null }));
      model = target.node.model ?? '';
      agents = list;
      open = list.length ? 0 : -1;
    });
  });

  const usage = $derived(node ? nodeAgentUsage(node) : []);
  const close = () => (app.agentsEdit = null);

  function uniqueName(base) {
    let n = base;
    for (let i = 2; agents.some((a) => a.name === n); i++) n = `${base}-${i}`;
    return n;
  }

  function addPreset(p) {
    agents.push({ ...p, name: uniqueName(p.name), tools: [...p.tools] });
    open = agents.length - 1;
  }

  function addBlank() {
    agents.push({ name: uniqueName('helper'), description: '', prompt: '', tools: null, model: 'haiku' });
    open = agents.length - 1;
  }

  function toggleTool(a, t) {
    const set = new Set(a.tools ?? []);
    set.has(t) ? set.delete(t) : set.add(t);
    a.tools = TOOLS.filter((x) => set.has(x));
  }

  function problem(a) {
    if (!validAgentName(a.name)) return 'name: lowercase letters, digits, dashes';
    if (agents.filter((b) => b.name === a.name).length > 1) return 'name used twice';
    if (!a.description.trim()) return 'needs a description';
    if (!a.prompt.trim()) return 'needs a prompt';
    if (a.tools && !a.tools.length) return 'pick a tool or "all tools"';
    return null;
  }

  async function save() {
    const bad = agents.findIndex(problem);
    if (bad >= 0) {
      open = bad;
      return toast(`${agents[bad].name}: ${problem(agents[bad])}`, true);
    }
    busy = true;
    try {
      const clean = agents.map((a) => ({ ...a, description: a.description.trim(), prompt: a.prompt.trim() }));
      // capture before closing: closing clears `r`, and `node` is derived from it
      const project = r.project;
      const target = node;
      const chosen = model;
      close();
      await saveAgents(project, target, chosen, clean);
    } catch {
    } finally {
      busy = false;
    }
  }

  function key(e) {
    if (e.key === 'Escape') close();
  }
</script>

{#if r && node}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={close}>
    <div class="dialog" onclick={(e) => e.stopPropagation()} onkeydown={key} role="dialog" tabindex="-1">
      <h3>Model & subagents · {node.label} <span class="muted">({r.project.name})</span></h3>

      <div class="row">
        <span>Role model</span>
        <select bind:value={model}>
          {#each modelChoices(app.models, model) as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
        </select>
        <span class="muted small">for this role's own sessions</span>
      </div>

      <p class="note">
        Subagents are helpers this role's Claude can hand work to. They run in their own context and only report back a
        summary, so give grunt work (searching, reading logs, running tests) to a cheap model like <b>Haiku</b>. Claude
        decides when to use one from its <b>description</b>. They belong to this role only.
      </p>

      <div class="list">
        {#each agents as a, i (i)}
          {@const err = problem(a)}
          <div class="agent" class:open={open === i}>
            <button class="agent-head" onclick={() => (open = open === i ? -1 : i)}>
              <span class="caret">{open === i ? '▾' : '▸'}</span>
              <span class="aname">{a.name}</span>
              <span class="tag">{agentModels(a.model).find((m) => m.value === a.model)?.label ?? a.model}</span>
              <span class="muted small">{a.tools ? a.tools.join(', ') : 'all tools'}</span>
              {#if err}<span class="err small">· {err}</span>{/if}
            </button>
            {#if open === i}
              <div class="agent-body">
                <label>Name <input bind:value={a.name} /></label>
                <label>Model
                  <select bind:value={a.model}>
                    {#each agentModels(a.model) as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
                  </select>
                </label>
                <label class="block">When to use it (description)
                  <input bind:value={a.description} placeholder="Use for finding files and code in the repo. Read-only." />
                </label>
                <div class="tools">
                  <label class="tool"><input type="checkbox" checked={!a.tools} onchange={() => (a.tools = a.tools ? null : ['Read', 'Grep', 'Glob'])} /> all tools</label>
                  {#if a.tools}
                    {#each TOOLS as t (t)}
                      <label class="tool"><input type="checkbox" checked={a.tools.includes(t)} onchange={() => toggleTool(a, t)} /> {t}</label>
                    {/each}
                  {/if}
                </div>
                <label class="block">Instructions (its system prompt)
                  <textarea bind:value={a.prompt}></textarea>
                </label>
                <button class="btn small danger" onclick={() => { agents.splice(i, 1); open = -1; }}>Remove</button>
              </div>
            {/if}
          </div>
        {/each}
        {#if !agents.length}<p class="muted small">No subagents yet. Make your own, or start from a recommended one below.</p>{/if}
      </div>

      <div class="add">
        <button class="btn small primary" onclick={addBlank} title="Start an empty subagent: your own name, model, tools and instructions">＋ Your own subagent</button>
      </div>
      <div class="add recommended">
        <span class="muted small">Recommended starters — suggestions only; after adding, rename it and change the model, tools or instructions to fit your work:</span>
        {#each AGENT_PRESETS as p (p.name)}
          <button class="btn small" onclick={() => addPreset(p)} title={`Recommended: ${p.description}`}>{p.name} <span class="muted">· {p.model}</span></button>
        {/each}
      </div>

      {#if usage.length}
        <table class="usage">
          <thead><tr><th>Subagents today</th><th>model</th><th>output</th><th>counts as</th></tr></thead>
          <tbody>
            {#each usage as u (u.agent)}
              <tr><td>{u.agent}</td><td>{shortModel(u.model)}</td><td>{fmtTokens(u.tokens.output)}</td><td><b>{fmtTokens(effective(u.tokens, cacheWeight()))}</b></td></tr>
            {/each}
          </tbody>
        </table>
      {/if}

      <div class="buttons">
        <span class="muted small path">{r.project.root}/.sandbox/nodes/{node.id}/agents.json</span>
        <button class="btn" onclick={close}>Cancel</button>
        <button class="btn primary" disabled={busy} onclick={save}>Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    display: grid;
    place-items: center;
    z-index: 50;
  }
  .dialog {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--r-m);
    padding: 16px 18px;
    width: min(640px, calc(100vw - 32px));
    max-height: calc(100vh - 40px);
    overflow-y: auto;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.4);
  }
  h3 {
    margin: 0 0 10px;
    font-size: var(--t-l);
  }
  .muted {
    color: var(--muted);
    font-weight: 400;
  }
  .small {
    font-size: var(--t-s);
  }
  .err {
    color: var(--err);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }
  .note {
    font-size: var(--t-s);
    color: var(--muted);
    line-height: 1.45;
    margin: 4px 0 10px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .agent {
    border: 1px solid var(--line);
    border-radius: var(--r-m);
  }
  .agent.open {
    border-color: var(--muted);
  }
  .agent-head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
  }
  .caret {
    color: var(--muted);
    font-size: var(--t-xs);
  }
  .aname {
    font-weight: 600;
  }
  .tag {
    font-size: var(--t-xs);
    border: 1px solid var(--line);
    border-radius: var(--r-s);
    padding: 0 5px;
  }
  .agent-body {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 12px;
    padding: 4px 10px 10px;
  }
  .agent-body label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--t-s);
    color: var(--muted);
  }
  .agent-body .block,
  .tools {
    grid-column: 1 / -1;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
  }
  .agent-body .tool {
    flex-direction: row;
    align-items: center;
    gap: 4px;
    color: var(--fg);
  }
  textarea {
    height: 90px;
    resize: vertical;
    font: var(--t-m)/1.45 'JetBrains Mono', 'DejaVu Sans Mono', monospace;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--r-s);
    padding: 6px 8px;
  }
  .danger {
    justify-self: start;
    color: var(--err);
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 10px 0 4px;
  }
  .add.recommended {
    margin: 4px 0 10px;
    padding: 6px 8px;
    border: 1px dashed var(--line);
    border-radius: var(--r-s);
  }
  .add.recommended > span {
    flex-basis: 100%;
  }
  .btn.small {
    padding: 2px 8px;
    font-size: var(--t-s);
  }
  .usage {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--t-s);
    font-variant-numeric: tabular-nums;
    margin-top: 6px;
  }
  .usage th {
    font-weight: 400;
    color: var(--muted);
    text-align: right;
    padding: 2px 4px;
  }
  .usage td {
    text-align: right;
    padding: 3px 4px;
    border-top: 1px solid var(--line);
  }
  .usage th:first-child,
  .usage td:first-child {
    text-align: left;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
  .path {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .btn:disabled {
    opacity: 0.5;
  }
</style>
