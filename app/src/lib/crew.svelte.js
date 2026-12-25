// Crews, skills, agents and rules: everything the Crews page, the Skills & rules page and "Crew" on Home do.
import { invoke } from '@tauri-apps/api/core';
import * as K from './crews.js';
import { resolveFace } from './faces.js';
import { fmtTokens, plural, baseName, trimFolder } from './logic.js';
import {
  app, call, ask, toast, pref, setPref, refreshProjects, loadGraph, openProject, setLook, folderOk, newChatInNode, startLooseChat,
  setAutoTalkLimits, startAutoTalk, goProjects, crewOf, onKit, syncShare, saveAgents,
} from './state.svelte.js';

// ---------- skills, agents, rules ----------
export async function loadKit() {
  try {
    app.kit = await invoke('kit_list');
    noticeAgents();
  } catch (e) {
    toast(e, true);
  }
}
export async function loadPlugins() {
  app.plugins = await invoke('kit_plugins').catch(() => []);
}
onKit.add(() => {
  loadKit();
  loadCrews();
});

/** An agent file that was not there before (a plugin, a skill or Claude made it): ask, never add it by itself. */
function noticeAgents() {
  const names = app.kit.agents.map((a) => a.name);
  const seen = pref('agentsSeen', null);
  if (!seen) return setPref('agentsSeen', names); // the first look: these were yours already
  app.found = names.filter((n) => !seen.includes(n));
}
export function agentsSeen() {
  setPref('agentsSeen', app.kit?.agents.map((a) => a.name) ?? []);
  app.found = [];
}

const after = async () => {
  await loadKit();
  syncShare(); // so the other system has it right away
};

export async function setScope(name, scope) {
  await call('kit_scope', { name, scope });
  await after();
}
export const scopeOf = (name) => app.kit?.skills.find((s) => s.name === name)?.scope ?? null;

/** "Script · LoadTune" for a role key "<project>/<role>" */
export function roleName(key) {
  const [pid, nid] = key.split('/');
  const p = app.projects.find((x) => x.id === pid);
  const n = p?.nodes.find((x) => x.id === nid);
  return n ? `${n.label} · ${p.name}` : '';
}

export async function deleteItem(item) {
  const ok = await ask({
    kind: 'confirm',
    title: `Delete the ${item.kind} "${item.title}"?`,
    message: item.linked ? 'It is a link to a folder somewhere else. Only the link is removed; the folder stays.' : `It goes to the Trash${app.share.dir ? ', and is removed from your other system at its next start' : ''}. Open chats keep it until they restart.`,
    confirm: 'Delete',
  });
  if (!ok) return;
  await call('kit_delete', { kind: item.kind, name: item.kind === 'agent' ? item.rel : item.name });
  if (item.kind === 'agent') setPref('agentsSeen', pref('agentsSeen', []).filter((n) => n !== item.name));
  await after();
  toast('Deleted.');
}

/** Look at a folder, file or GitHub link; the sheet shows what is inside before anything is added. */
export async function lookAt(source) {
  try {
    app.stage = await invoke('kit_look', { source });
    return true;
  } catch (e) {
    toast(e, true);
    return false;
  }
}
export async function addStaged(rels) {
  const s = app.stage;
  const agents = s.items.filter((i) => i.kind === 'agent' && rels.includes(i.rel));
  const names = await call('kit_add', { id: s.id, source: s.source, rels });
  app.stage = null;
  setPref('agentsSeen', [...new Set([...pref('agentsSeen', []), ...agents.map((a) => a.name)])]); // you just added them yourself
  await after();
  toast(`Added: ${names.join(', ')}. New chats can use ${names.length === 1 ? 'it' : 'them'}.`);
  if (agents.length === 1 && rels.length === 1) app.agentAdd = app.kit.agents.find((a) => a.name === agents[0].name) ?? null;
}

export async function makeWithClaude(kind) {
  const what = await ask({ kind: 'input', title: kind === 'skill' ? 'What should Claude know how to do?' : 'What should this agent be good at?', placeholder: kind === 'skill' ? 'e.g. my steps before I publish an app' : 'e.g. short answers, one step at a time', confirm: 'Start' });
  if (!what) return;
  const at = `${app.kit?.folder ?? '~/.claude'}/${kind === 'skill' ? 'skills/<short-name>/SKILL.md' : 'agents/<short-name>.md'}`;
  const first =
    kind === 'skill'
      ? `Help me make a skill for Claude Code: ${what}\n\nAsk me at most three short questions first if something important is unclear. Then write it to ${at} (a header with name and description, where the description says when to use it, then short clear steps). Use only lowercase letters, digits and dashes in the folder name. Show me the text at the end.`
      : `Help me make an agent for Claude Code: ${what}\n\nAsk me at most three short questions first if something important is unclear. Then write it to ${at} (a header with name, description and, if it should be limited, tools; then its instructions). Use only lowercase letters, digits and dashes in the name. Show me the text at the end.`;
  await startLooseChat({ cwd: app.home, name: `New ${kind}`, first, view: 'chat', where: 'tab', opts: {} });
}

export async function setPlugin(p, on) {
  try {
    await invoke('kit_plugin_set', { id: p.id, on });
  } catch (e) {
    toast(e, true);
  }
  await loadPlugins();
}

// ---------- your crews ----------
export async function loadCrews() {
  const list = await invoke('crews_list').catch(() => []);
  app.crews = list.flatMap((c) => {
    try {
      return [{ ...K.cleanCrew(c), id: c.id }];
    } catch {
      return [];
    }
  });
}

export async function saveCrew(crew, id = null) {
  const clean = K.cleanCrew($state.snapshot(crew));
  await call('crew_save', { id: id ?? K.crewId(clean.name, app.crews.map((c) => c.id)), crew: clean });
  await loadCrews();
  syncShare();
}

export async function deleteCrew(c) {
  if (!(await ask({ kind: 'confirm', title: `Delete the crew "${c.name}"?`, message: 'It goes to the Trash. Projects that were started with it stay as they are.', confirm: 'Delete' }))) return;
  await call('crew_delete', { id: c.id });
  await loadCrews();
  syncShare();
}

/** Look inside / edit one of your crews. */
export function editCrew(c) {
  app.crewEdit = { crew: K.cleanCrew($state.snapshot(c)), title: 'Look inside', label: 'Save', save: (x) => saveCrew(x, c.id) };
}
export function newCrew() {
  app.crewEdit = {
    crew: K.cleanCrew({ name: 'My crew', roles: [{ label: 'Lead', face: 'robot', instructions: '' }, { label: 'Helper', face: 'builder', instructions: '' }], links: [{ from: 'Lead', to: 'Helper' }, { from: 'Helper', to: 'Lead' }] }),
    title: 'New crew', label: 'Save', save: (x) => saveCrew(x),
  };
}

export async function crewOfProject(project) {
  const texts = {};
  for (const n of project.nodes) texts[n.id] = await call('get_role', { projectId: project.id, nodeId: n.id });
  const g = await call('get_graph', { projectId: project.id });
  const faces = Object.fromEntries(project.nodes.map((n) => [n.id, app.looks[`r:${n.id}`]?.face]));
  if (!app.kit) await loadKit();
  const scopes = Object.fromEntries((app.kit?.skills ?? []).map((s) => [s.name, $state.snapshot(s.scope)]));
  return K.crewFromProject($state.snapshot(project), { texts, links: g.links, faces, scopes });
}
export async function saveProjectAsCrew(project) {
  if (!project.nodes.length) return toast(`${project.name} has no roles yet.`, true);
  const crew = await crewOfProject(project);
  app.crewEdit = { crew, title: `Save "${project.name}" as a crew`, note: 'Only the roles and their instructions are saved: no chats, no files. Take out anything that is only about this project.', label: 'Save the crew', save: (x) => saveCrew(x) };
}

/** Save a crew as one file for someone else, with the skills its roles need. */
export async function shareCrew(crew) {
  const c = K.cleanCrew($state.snapshot(crew));
  const bits = K.personalBits(c, app.home);
  if (bits.length) {
    const list = bits.slice(0, 6).map((b) => `${b.role ? `${b.role}: ` : ''}${b.text}`).join('\n');
    if (!(await ask({ kind: 'confirm', title: 'Something personal is in this crew', message: `Anyone who gets the file can read this:\n\n${list}${bits.length > 6 ? `\n… and ${bits.length - 6} more` : ''}\n\nYou can take it out under "Look inside" first.`, confirm: 'Share it anyway' }))) return;
  }
  const have = new Set((app.kit?.skills ?? []).map((s) => s.name));
  const names = [...new Set(c.roles.flatMap((r) => r.skills))];
  const packed = {};
  try {
    for (const n of names.filter((x) => have.has(x))) packed[n] = await invoke('kit_pack', { name: n });
    const at = await invoke('crew_export', { name: `${c.name}.crew`.replace(/[\\/:*?"<>|]/g, '-'), text: K.crewFile(c, packed) });
    if (at) toast(`Saved: ${at}`);
  } catch (e) {
    toast(e, true);
  }
}

/** Open a crew file: everything in it is shown first, and only "Add" keeps it. */
export async function openCrewFile() {
  try {
    const text = await invoke('crew_open');
    if (text == null) return;
    const { crew, packed } = K.readCrewFile(text);
    const stage = Object.keys(packed).length ? await invoke('kit_look_packed', { skills: packed, source: `crew file "${crew.name}"` }) : null;
    app.crewEdit = {
      crew, stage, title: `From a file: "${crew.name}"`, label: 'Add to your crews', look: true,
      note: 'Read what its roles are told before you use it. A crew can never bring permissions: how freely it works is always your choice when you start it.',
      save: async (x, rels) => {
        if (stage && rels.length) {
          const names = await call('kit_add', { id: stage.id, source: stage.source, rels });
          // a stranger's skill is not for every chat: it is switched on for the roles of this crew when it starts
          for (const n of names) await call('kit_scope', { name: n, scope: { on: false, projects: [], roles: [], system: null, from: stage.source } });
          await loadKit();
        }
        await saveCrew(x);
      },
    };
  } catch (e) {
    toast(e instanceof Error ? e.message : e, true);
  }
}

// ---------- using a crew ----------
/** Show a crew under the box on Home, where you say what to do and in which folder. */
export function useCrew(crew) {
  app.crewDraft = { crew: K.cleanCrew($state.snapshot(crew)), ...pref('crewWay', { way: 'alone', daily: 300_000 }), from: 'crew' };
  setPref('homeKind', 'crew');
  goProjects();
}

/** Add a crew's roles to a project. Returns their ids by role name. */
export async function addRoles(project, crew, way = 'asks') {
  const g = await call('get_graph', { projectId: project.id });
  const pos = K.crewPositions(crew, g.positions);
  const ids = {};
  for (const [i, r] of crew.roles.entries()) {
    const n = await call('add_node', { projectId: project.id, label: r.label, launchCwd: null });
    ids[r.label] = n.id;
    await call('set_role', { projectId: project.id, nodeId: n.id, text: K.roleText(r, way, i === 0) });
    if (r.agents.length) await call('set_agents', { projectId: project.id, nodeId: n.id, agents: r.agents });
    if (r.model) await call('set_node_model', { projectId: project.id, nodeId: n.id, model: r.model });
    await setLook('role', n.id, { face: r.face });
    g.positions[n.id] = pos[i];
  }
  const auto = K.wayOf(way).auto;
  for (const l of crew.links) g.links.push({ id: `${ids[l.from]}->${ids[l.to]}`, from: ids[l.from], to: ids[l.to], auto });
  await call('save_graph', { projectId: project.id, graph: { positions: g.positions, links: g.links, windows: g.windows ?? {} } });
  // skills that belong to a role: on for that role (one that is everywhere already stays everywhere)
  for (const r of crew.roles)
    for (const name of r.skills) {
      const s = scopeOf(name);
      if (!s || (s.on && !s.projects.length && !s.roles.length)) continue;
      const roles = [...new Set([...(s.on ? s.roles : []), `${project.id}/${ids[r.label]}`])];
      await call('kit_scope', { name, scope: { ...$state.snapshot(s), on: true, projects: s.on ? [...s.projects] : [], roles } });
      await loadKit();
    }
  await refreshProjects();
  if (app.selectedProject === project.id) await loadGraph();
  return ids;
}

/** "Add a crew…" on a project's board: only the roles; nothing starts. */
export async function addCrewTo(project, crew) {
  if (!app.kit) await loadKit();
  await addRoles(project, crew, 'steps');
  toast(`Added "${crew.name}": ${plural(crew.roles.length, 'role')} with instructions and links. Change anything you like.`);
}

export async function planCrew(text, cwd) {
  const crew = K.cleanCrew(await invoke('crew_plan', { description: text, cwd }));
  return { crew, ...pref('crewWay', { way: 'alone', daily: 300_000 }), from: 'plan' };
}
export const stopPlanning = () => invoke('crew_plan_stop').catch(() => {});

/** The one yes: make the project, add the roles, and give the lead its task. */
export async function startCrew({ crew, way, daily }, { text, files = [], cwd }) {
  const root = trimFolder(cwd.trim());
  const clean = K.cleanCrew($state.snapshot(crew));
  const bad = K.crewProblem(clean);
  if (bad) return toast(bad, true), false;
  if (!(await folderOk(root))) return false;
  if (!app.kit) await loadKit();
  const missing = [...new Set(clean.roles.flatMap((r) => r.skills))].filter((n) => !scopeOf(n));
  const meta = await call('add_project', { root, name: null });
  await refreshProjects();
  const project = app.projects.find((p) => p.id === meta.id);
  const ids = await addRoles(project, clean, way);
  setPref(`crew:${meta.id}`, { way, nodes: [...new Set([...(crewOf(meta.id)?.nodes ?? []), ...Object.values(ids)])] });
  setPref('crewWay', { way, daily });
  if (K.wayOf(way).auto) {
    setAutoTalkLimits(meta.id, 60, daily || 5_000_000, daily);
    startAutoTalk(meta.id);
  }
  const fresh = app.projects.find((p) => p.id === meta.id);
  const lead = fresh.nodes.find((n) => n.id === ids[clean.roles[0].label]);
  await openProject(meta.id, 'focus');
  app.selectedRole = lead.id;
  const sid = await newChatInNode(fresh, lead, { view: 'chat', first: { text, files: [...files] } });
  app.crewDraft = null;
  toast(missing.length ? `The crew started. These skills are not on this computer: ${missing.join(', ')}.` : `${clean.name} started in ${baseName(root)}.${daily && K.wayOf(way).auto ? ` It stops passing work on at ${fmtTokens(daily)} tokens a day.` : ''}`);
  return !!sid;
}

/** An agent becomes a role. withId: role that hands work to it and gets its notes back. */
/** Which faces a project's roles show now. */
export const facesIn = (project) => (project?.nodes ?? []).map((n) => resolveFace(app.looks[`r:${n.id}`]?.face, n.label).id);
export async function addAgentTo(project, agent, { label, withId }) {
  const made = K.roleFromAgent($state.snapshot(agent));
  const role = { ...made, label: label.trim(), face: K.freeFace(made.face, facesIn(project)) };
  const crew = K.cleanCrew({ name: project.name, roles: [role], links: [] });
  const way = crewOf(project.id)?.way ?? 'steps';
  const g0 = await call('get_graph', { projectId: project.id });
  const auto = K.wayOf(way).auto && g0.links.some((l) => l.auto);
  const id = Object.values(await addRoles(project, crew, way))[0];
  // it joins, it does not lead
  await call('set_role', { projectId: project.id, nodeId: id, text: K.roleText(crew.roles[0], way, false) });
  if (withId) {
    const g = await call('get_graph', { projectId: project.id });
    g.links.push({ id: `${withId}->${id}`, from: withId, to: id, auto }, { id: `${id}->${withId}`, from: id, to: withId, auto });
    await call('save_graph', { projectId: project.id, graph: g });
  }
  const c = crewOf(project.id);
  if (c) setPref(`crew:${project.id}`, { ...c, nodes: [...c.nodes, id] });
  await refreshProjects();
  agentsSeen();
  await openProject(project.id, 'board');
  toast(`${crew.roles[0].label} joined ${project.name}.${withId ? ' Chats that are open learn about it when they start again.' : ''}`);
}

/** Let one role of a project use an agent as its helper (Claude Code calls it a subagent). */
export async function addAgentAsHelper(project, node, agent) {
  const a = $state.snapshot(agent);
  const name = a.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^[^a-z]+|-+$/g, '').slice(0, 40) || 'helper';
  const clean = K.cleanCrew({ roles: [{ label: 'x', agents: [{ name, description: a.description, prompt: a.prompt, model: a.model, tools: a.tools ? a.tools.split(/[,\s]+/).filter(Boolean) : null }] }] }).roles[0].agents;
  if (!clean.length) return toast('This agent has no instructions.', true);
  await saveAgents(project, node, node.model ?? '', [...(node.agents ?? []).filter((x) => x.name !== name).map((x) => $state.snapshot(x)), ...clean]);
  agentsSeen();
}
