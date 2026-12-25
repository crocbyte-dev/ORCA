// Crews as data: what a crew is, the ones to start from, crew files, and how a crew becomes a project's roles.
// A crew: { name, description, roles: [{ label, does, instructions, model, face, agents, skills }], links: [{ from, to }] }
// (links by role name; the first role is the lead). Pure, tested. Anything from outside goes through cleanCrew.
import { AGENT_PRESETS, NODE_MODELS, TOOLS, validAgentName, NODE_H, CHATS_SHOWN, CHAT_H } from './logic.js';
import { FACES, faceFor } from './faces.js';

export const MAX_ROLES = 8;

/** How a crew works. mode = Claude Code's permission mode for its chats; auto = notes are passed on by themselves. */
export const WAYS = [
  { value: 'alone', label: 'Works alone until it needs you', mode: 'auto', auto: true, hint: 'Roles pass work on by themselves. Claude’s safety check allows routine steps and asks you for risky ones.' },
  { value: 'asks', label: 'Works, but asks before changes', mode: 'default', auto: true, hint: 'Roles pass work on by themselves. Every file change and command waits for your yes.' },
  { value: 'steps', label: 'Step by step with you', mode: 'default', auto: false, hint: 'You send each note on yourself.' },
];
export const wayOf = (v) => WAYS.find((w) => w.value === v) ?? WAYS[0];

export const DAILY = [100_000, 300_000, 600_000, 1_000_000, 0];

const presets = (names) => names.map((n) => AGENT_PRESETS.find((p) => p.name === n)).map((p) => ({ ...p, tools: [...p.tools] }));
const role = (label, face, model, does, instructions, agents = []) => ({ label, face, model, does, instructions, agents: presets(agents), skills: [] });
const links = (...pairs) => pairs.map(([from, to]) => ({ from, to }));

/** Crews to start from. Not only for programming: they show what a crew can be. */
export const STARTERS = [
  {
    id: 'build-test',
    name: 'Build & test',
    description: 'One decides, one builds, one only tests.',
    roles: [
      role('Main', 'robot', 'opus', 'Plans, decides and checks the results.', 'You are the lead of this project: you plan, make decisions and review results. You do not write code yourself. Split the work into concrete tasks and hand them to Dev one at a time, with what "done" means for each. When Test reports back, decide what happens next.'),
      role('Dev', 'builder', 'opus', 'Builds what Main asks for.', 'You build what Main asks. Keep to the task and to the style of the code that is there. When a task is done, hand over to Test: what changed, which files, and what to test. Fix what Test reports. Do not commit or publish anything.', ['searcher']),
      role('Test', 'inspector', 'sonnet', 'Tests every change. Never edits the app.', 'You only write and run tests and report results. Never edit the app’s own code. Report failures to Dev with the exact steps and messages, and a short summary to Main when everything passes.', ['test-runner', 'log-reader']),
    ],
    links: links(['Main', 'Dev'], ['Dev', 'Test'], ['Test', 'Dev'], ['Test', 'Main']),
  },
  {
    id: 'study',
    name: 'Study & thesis',
    description: 'Finds papers, explains them and checks your writing.',
    roles: [
      role('Research', 'cat', 'opus', 'Finds papers and explains them in simple words.', 'You help someone study or write a thesis. Find good sources (papers, books, official pages), explain them in simple words, and keep a list in SOURCES.md with the link and what each source really says. Mark what you could not check. Never invent a source. You do not write the thesis: the owner does. When the owner has written something to check, hand it to Writing coach with the sources that belong to it.'),
      role('Writing coach', 'writer', 'opus', 'Checks your text: clear, correct, well sourced.', 'You check the owner’s writing. Say what is unclear, what is missing, and which claims have no source in SOURCES.md. Suggest better sentences as suggestions; never rewrite whole parts, the text must stay the owner’s. Put your comments in COMMENTS.md. If a claim needs a source, ask Research for it.'),
    ],
    links: links(['Research', 'Writing coach'], ['Writing coach', 'Research']),
  },
  {
    id: 'videos',
    name: 'Short videos',
    description: 'Research, script and fact check for one-minute videos.',
    roles: [
      role('Lead', 'robot', 'opus', 'Picks the topic, keeps the plan, tells you what is ready.', 'You lead a small video crew. Agree on the topic with the owner, keep PLAN.md (ideas, what is in progress, what is ready), and hand one topic at a time to Research. When Check says a script is good, tell the owner it is ready and what they have to record or draw.'),
      role('Research', 'cat', 'sonnet', 'Finds the facts and their sources. Never writes the script.', 'You find the facts for one video topic. Write them to research/<topic>.md: at most ten facts, each with a link, plus the one surprising thing that makes people watch. Prefer first-hand sources. You never write the script. Then hand over to Script.'),
      role('Script', 'writer', 'opus', 'Turns the facts into a 60-second script.', 'You turn the research into a spoken script of about 150 words in scripts/<topic>.md: a hook in the first sentence, one idea, a clear ending, and a note for each shot. Use only facts from the research file. Then hand over to Check.'),
      role('Check', 'inspector', 'sonnet', 'Checks every claim before you see it.', 'You check the script against the research file and its sources, claim by claim. You do not rewrite it. If something is wrong or has no source, send it back to Script with the exact sentence. If it is good, tell Lead.'),
    ],
    links: links(['Lead', 'Research'], ['Research', 'Script'], ['Script', 'Check'], ['Check', 'Script'], ['Check', 'Lead']),
  },
  {
    id: 'business',
    name: 'Small business',
    description: 'Texts, numbers and customer answers.',
    roles: [
      role('Office', 'robot', 'opus', 'Takes your wishes and keeps the to-do list.', 'You run the office of a small business. Take what the owner wants, keep TODO.md, and hand each task to Texts or Numbers. Bring the finished work back to the owner with one line on what they need to decide. Nothing is ever sent, published or paid by the crew: the owner does that.'),
      role('Texts', 'writer', 'opus', 'Writes offers, posts and customer answers.', 'You write for a small business: offers, product texts, posts, answers to customers. Friendly, clear and honest; no promises the owner did not make. Look at earlier texts in the folder and keep their tone. Save drafts in texts/. Ask Office when a price, date or fact is missing instead of guessing.'),
      role('Numbers', 'inspector', 'sonnet', 'Sorts invoices and checks the sums.', 'You work with the numbers: invoices, costs, simple overviews. Read files from the folder, never change the originals, and put results in numbers/. Show how you got each sum. Point out what does not add up. You are not a tax adviser: say when a professional should look.'),
    ],
    links: links(['Office', 'Texts'], ['Office', 'Numbers'], ['Texts', 'Office'], ['Numbers', 'Office']),
  },
  {
    id: 'build-review',
    name: 'Builder + reviewer',
    description: 'One builds, the other looks for mistakes.',
    roles: [
      role('Dev', 'builder', 'opus', 'Builds and fixes.', 'You build what the owner asks and fix what Review reports. After each change, hand over to Review with the files you changed and why. Do not commit or publish anything.', ['searcher']),
      role('Review', 'inspector', 'opus', 'Reads every change and reports real mistakes.', 'You read changes and report real mistakes with file, line and why it is wrong. No remarks about style. You never edit files. Send your findings to Dev; say clearly when there is nothing left to fix.'),
    ],
    links: links(['Dev', 'Review'], ['Review', 'Dev']),
  },
  {
    id: 'research-write',
    name: 'Research & write',
    description: 'One gathers facts, one writes the text.',
    roles: [
      role('Research', 'cat', 'sonnet', 'Finds facts and checks their sources.', 'You find facts and sources, check them, and hand a clear summary (each claim with its source) to Writer. You do not write the final text.'),
      role('Writer', 'writer', 'opus', 'Turns the facts into the final text.', 'You turn the research you receive into the final text for the owner. Use only what is in the research. Ask Research when something is missing. Show the owner the finished text and stop.'),
    ],
    links: links(['Research', 'Writer'], ['Writer', 'Research']),
  },
];

// ---------- from outside ----------
const str = (v, max) => (typeof v === 'string' ? v.replaceAll('\r\n', '\n').trim().slice(0, max) : '');
const line = (v, max) => str(v, max * 2).replace(/\s+/g, ' ').slice(0, max);
const SKILL = /^[A-Za-z0-9_][A-Za-z0-9_.-]{0,63}$/;
const models = NODE_MODELS.map((m) => m.value);
const modelOk = (m) => (typeof m === 'string' && (models.includes(m) || /^claude-[a-z0-9.-]{1,52}$/i.test(m)) ? m : '');

/** Any object → a crew that is safe to show and use. Throws when it is not a crew. Unknown fields are dropped. */
export function cleanCrew(v) {
  if (!v || typeof v !== 'object' || !Array.isArray(v.roles)) throw new Error('This is not a crew.');
  const seen = new Set();
  const roles = v.roles.slice(0, MAX_ROLES).map((r, i) => {
    const base = line(r?.label, 40) || `Role ${i + 1}`;
    let label = base;
    for (let k = 2; seen.has(label.toLowerCase()); k++) label = `${base} ${k}`;
    seen.add(label.toLowerCase());
    const agents = (Array.isArray(r?.agents) ? r.agents : [])
      .filter((a, j, all) => a && validAgentName(a.name ?? '') && str(a.description, 1) && str(a.prompt, 1) && all.findIndex((b) => b?.name === a.name) === j)
      .slice(0, 12)
      .map((a) => {
        const tools = Array.isArray(a.tools) ? TOOLS.filter((t) => a.tools.includes(t)) : null;
        return { name: a.name, description: str(a.description, 600), prompt: str(a.prompt, 8000), tools: tools?.length ? tools : a.tools ? ['Read'] : null, model: modelOk(a.model) || 'inherit' };
      });
    return {
      label,
      does: line(r?.does, 200),
      instructions: str(r?.instructions, 20_000),
      model: modelOk(r?.model),
      face: FACES[r?.face] ? r.face : faceFor(label),
      agents,
      skills: [...new Set((Array.isArray(r?.skills) ? r.skills : []).filter((s) => typeof s === 'string' && SKILL.test(s)))].slice(0, 20),
    };
  });
  if (!roles.length) throw new Error('This crew has no roles.');
  const name = (t) => roles.find((r) => r.label.toLowerCase() === line(t, 60).toLowerCase())?.label;
  const ways = new Set();
  const out = [];
  for (const l of Array.isArray(v.links) ? v.links : []) {
    const [from, to] = [name(l?.from), name(l?.to)];
    if (!from || !to || from === to || ways.has(`${from}\n${to}`)) continue;
    ways.add(`${from}\n${to}`);
    out.push({ from, to });
  }
  return { name: line(v.name, 60) || 'Crew', description: line(v.description, 300), roles, links: out };
}

/** The main way work goes: from the lead to the next role that was not there yet. */
export function flowOf(crew) {
  const path = [];
  let at = crew.roles[0]?.label;
  while (at && !path.includes(at)) {
    path.push(at);
    at = crew.links.find((l) => l.from === at && !path.includes(l.to))?.to;
  }
  return path;
}

/** Roles nobody hands work to (except the lead): they would wait forever. */
export const lonely = (crew) => crew.roles.slice(1).filter((r) => !crew.links.some((l) => l.to === r.label)).map((r) => r.label);

/** What stops a crew from starting, in words, or ''. */
export function crewProblem(crew) {
  if (!crew.roles.length) return 'A crew needs at least one role.';
  const names = crew.roles.map((r) => r.label.trim().toLowerCase());
  if (names.some((n) => !n)) return 'Every role needs a name.';
  if (new Set(names).size !== names.length) return 'Two roles have the same name.';
  const empty = crew.roles.find((r) => !r.instructions.trim());
  if (empty) return `${empty.label} has no instructions yet.`;
  return '';
}

// ---------- editing ----------
export function renameRole(crew, i, label) {
  const old = crew.roles[i].label;
  crew.roles[i].label = label;
  for (const l of crew.links) {
    if (l.from === old) l.from = label;
    if (l.to === old) l.to = label;
  }
}
export function removeRole(crew, i) {
  const { label } = crew.roles[i];
  crew.roles.splice(i, 1);
  crew.links = crew.links.filter((l) => l.from !== label && l.to !== label);
}
export function toggleLink(crew, from, to) {
  const at = crew.links.findIndex((l) => l.from === from && l.to === to);
  if (at >= 0) crew.links.splice(at, 1);
  else crew.links.push({ from, to });
}
export function addRole(crew) {
  let label = 'New role';
  for (let k = 2; crew.roles.some((r) => r.label === label); k++) label = `New role ${k}`;
  crew.roles.push({ label, does: '', instructions: '', model: '', face: 'ghost', agents: [], skills: [] });
}

// ---------- into a project ----------
/** Said to every role, after its own instructions. Visible and editable in the role like the rest. */
export function workRules(way, lead) {
  const w = wayOf(way);
  const out = ['How this crew works:'];
  if (w.auto) {
    out.push('- Notes between roles are delivered by themselves. Do your part, hand over, and stop; do not wait for the owner between steps.');
    out.push('- Make normal decisions yourself and write them down. Ask the owner, and wait, only when a decision is really theirs, when you are missing something only they have, or before anything that can’t be undone.');
  } else out.push('- The owner passes your notes on. Do your part, write your note, and stop.');
  out.push('- Hand over only by writing your note into the file named under "Handoffs". Other ways to message the other roles do not reach them.');
  out.push('- Never publish, send, buy or delete anything that is not yours without the owner’s yes.');
  if (lead) out.push('- You are the lead. When the goal is reached, tell the owner in a few lines what is ready and where it is, and stop handing out work.');
  return out.join('\n');
}
export const roleText = (r, way, lead) => `${r.instructions.trim()}\n\n${workRules(way, lead)}`;
/** The instructions without the lines above, for saving a project as a crew. */
export const ownText = (text) => String(text ?? '').split(/\n+How this crew works:\n/)[0].trim();

/** Where the roles go on a board that may already have some: a new row below them. */
export function crewPositions(crew, existing) {
  const ys = Object.values(existing ?? {}).map((p) => p.y);
  const top = ys.length ? Math.max(...ys) + NODE_H + 40 + (CHATS_SHOWN + 1) * CHAT_H : 60;
  return crew.roles.map((_, i) => ({ x: 40 + i * 300, y: top }));
}

/** A project's roles as a crew. texts: node id → instructions; faces: node id → saved face; scopes: skill → where it is used. */
export function crewFromProject(project, { texts = {}, links: ls = [], faces = {}, scopes = {} } = {}) {
  const label = (id) => project.nodes.find((n) => n.id === id)?.label;
  const first = (t) => (ownText(t).split(/(?<=[.!?])\s/)[0] ?? '').replace(/\s+/g, ' ').slice(0, 140);
  return cleanCrew({
    name: project.name,
    description: '',
    roles: project.nodes.map((n) => ({
      label: n.label,
      does: first(texts[n.id]),
      instructions: ownText(texts[n.id]),
      model: n.model ?? '',
      face: faces[n.id],
      agents: n.agents ?? [],
      skills: Object.entries(scopes).filter(([, s]) => s.on && (s.roles?.includes(`${project.id}/${n.id}`) || s.projects?.includes(project.id))).map(([k]) => k),
    })),
    links: ls.map((l) => ({ from: label(l.from), to: label(l.to) })),
  });
}

// ---------- crew files ----------
/** One file with everything: the crew and the files of the skills it brings ({ name: [{ path, data }] }). */
export const crewFile = (crew, packed = {}) => JSON.stringify({ yeacrew: 1, ...cleanCrew(crew), skillFiles: packed }, null, 1);

export function readCrewFile(text) {
  let v;
  try {
    v = JSON.parse(text);
  } catch {
    throw new Error('This is not a crew file.');
  }
  if (!v || typeof v !== 'object' || !v.yeacrew) throw new Error('This is not a crew file.');
  if (v.yeacrew > 1) throw new Error('This crew file was made with a newer Yeacrew. Update Yeacrew to open it.');
  const crew = cleanCrew(v);
  const used = new Set(crew.roles.flatMap((r) => r.skills));
  const packed = {};
  for (const [k, files] of Object.entries(v.skillFiles ?? {}))
    if (used.has(k) && Array.isArray(files)) packed[k] = files.filter((f) => typeof f?.path === 'string' && typeof f?.data === 'string').map(({ path, data }) => ({ path, data }));
  return { crew, packed };
}

/** Things in a crew that say something about you, to look at before giving it away: [{ role, text }] */
export function personalBits(crew, home = '') {
  const user = home.split(/[\\/]/).filter(Boolean).pop() ?? '';
  const rx = [/[\w.+-]+@[\w-]+\.[a-z]{2,}/gi, /(?:\/(?:home|Users|media|mnt)\/|[A-Z]:\\)[^\s"'`),;]+/g, /\b(?:sk|ghp|gho|github_pat|xox[bp])[-_][\w-]{12,}/g];
  if (user.length > 2) rx.push(new RegExp(`\\b${user.replace(/[^\w]/g, '\\$&')}\\b`, 'gi'));
  const out = [];
  const look = (role, t) => {
    for (const r of rx) for (const m of String(t).matchAll(r)) if (!out.some((o) => o.role === role && o.text.includes(m[0]))) out.push({ role, text: m[0] });
  };
  look('', `${crew.name} ${crew.description}`);
  for (const r of crew.roles) look(r.label, [r.label, r.does, r.instructions, ...r.agents.flatMap((a) => [a.description, a.prompt])].join('\n'));
  return out;
}

/** A file name / id from a crew's name. */
export function crewId(name, taken = []) {
  const base = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '') || 'crew';
  let id = base;
  for (let k = 2; taken.includes(id); k++) id = `${base}-${k}`;
  return id;
}

// ---------- agents and skills ----------
/** An agent (a file made for Claude Code) as a role of a crew. */
/** The face for a newcomer: the one that fits its name, or the first one nobody in the crew has yet. */
export const freeFace = (want, taken) => (taken.includes(want) ? Object.keys(FACES).find((id) => !taken.includes(id)) ?? want : want);

export function roleFromAgent(a) {
  const nice = a.title.replace(/[-_]+/g, ' ').trim();
  const label = (nice.charAt(0).toUpperCase() + nice.slice(1)).slice(0, 40);
  const limit = a.tools && !/^\s*(\*|all)\s*$/i.test(a.tools) ? `\n\nThis agent was made to use only these tools: ${a.tools}. Keep to them, except for writing your notes to the other roles.` : '';
  return cleanCrew({ name: label, roles: [{ label, does: a.description, instructions: a.prompt + limit, model: a.model === 'inherit' ? '' : a.model }] }).roles[0];
}

/** "Everywhere" / "Only in 2 projects" / "Only for Script" … nameOf: role key → role name */
export function scopeLabel(s, nameOf = () => '') {
  const [p, r] = [s?.projects?.length ?? 0, s?.roles?.length ?? 0];
  if (!p && !r) return 'Everywhere';
  if (!p && r === 1) return `Only for ${nameOf(s.roles[0]) || '1 role'}`;
  if (!p) return `Only for ${r} roles`;
  if (!r) return `Only in ${p} project${p === 1 ? '' : 's'}`;
  return `${p} project${p === 1 ? '' : 's'}, ${r} role${r === 1 ? '' : 's'}`;
}

/** What a skill or agent can do by itself, in words, worst first. Shown before it is added. */
export function cautions(i) {
  const out = [];
  if (i.runs?.length) out.push({ bad: true, text: 'Runs commands by itself when it is used', list: i.runs });
  if (i.hooks) out.push({ bad: true, text: 'Connects programs of its own (hooks or tool servers)', list: [] });
  if (i.allowed) out.push({ bad: true, text: 'May use without asking you', list: [i.allowed] });
  if (i.programs?.length) out.push({ bad: false, text: `Brings ${i.programs.length === 1 ? 'a program' : `${i.programs.length} programs`} that Claude can run`, list: i.programs });
  return out;
}

/** The rules file as a list, when it is one: [{ text }] and whether there is other text too. */
export function ruleLines(text) {
  const lines = String(text ?? '').split('\n');
  const items = lines.filter((l) => /^\s*[-*]\s+\S/.test(l)).map((l) => l.replace(/^\s*[-*]\s+/, '').trim());
  const other = lines.some((l) => l.trim() && !/^\s*[-*]\s+\S/.test(l));
  return { items, other };
}
export function addRuleLine(text, rule) {
  const t = String(text ?? '').replace(/\s+$/, '');
  const r = rule.replace(/\s+/g, ' ').trim().replace(/^[-*]\s+/, '');
  if (!r) return text;
  return `${t}${t ? (/^\s*[-*]\s/.test(t.split('\n').pop()) ? '\n' : '\n\n') : ''}- ${r}\n`;
}
export function dropRuleLine(text, rule) {
  const lines = String(text).split('\n');
  const at = lines.findIndex((l) => l.replace(/^\s*[-*]\s+/, '').trim() === rule && /^\s*[-*]\s/.test(l));
  if (at >= 0) lines.splice(at, 1);
  return lines.join('\n');
}
