// UI logic tests: `npm test` (Node's built-in runner, no extra packages).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  nodeStatus, findLink, suggestProject, resumeArgs, newChatArgs, rolePaste, connectEdge,
  graphFromFlow, flowFromGraph, autoPos, nextTabIndex, ago, bytes,
  projectSummary, overviewPos, CHATS_SHOWN, NODE_H,
  paste, handoffInfo, deliveryMessage, askHandoffMessage, unreadFor, unreadTotal,
  effective, dayKey, lastDays, chatUsage, nodeUsage, budgetState, fmtTokens, parseTokens, addTokens,
  nodeLaunchArgs, agentUsage, shortModel, validAgentName, AGENT_PRESETS,
  fuzzyScore, rankItems, shortcutFor, SHORTCUTS, TEMPLATES, templatePositions, templateAgents, autoDeliverLinks,
  budgetPrompt, nudgeLevel, budgetNudge, NUDGE_AT, stripAnsi, isHomeTrustPrompt, TRUST_YES_KEYS,
  trustPromptKind, inProject, trustDecision, migrateTrustMode, yesSelected,
  ACCENTS, accentOf, boardStatus, flowOrder, tilePage, exitPoint, linkGeometry, boardPos, looksLikeQuestion,
  autoTalkGate, shouldAskForHandoff, AUTOTALK,
  THEME_ACCENT, THEMES, migrateTheme, resolveTheme, isTeam, teamSize, memberName, teamMembers, activeSessionId, memberOf,
  teamPrompt, miniMarkdown, parseEntries, BRIEF_HOW, FILES_HOW, deliverableEntries, routeLinks, simplifyPath, roundedPath, midOfPath, utcStamp, withNow, budgetLeftLine, clipNote, isLongNote, NOTE_MAX_LINES, uriListToPaths, attachText, cardTitle, laneOrder, parseStamp, teamDue, teamDeliveryMessage, askTeamPostMessage, askLeadMessage, conversationItems,
} from '../src/lib/logic.js';

const node = (id, sessionIds) => ({ id, label: id, sessions: sessionIds.map((s) => ({ id: s, cwd: '/x' })) });
const live = (map) => (id) => (id in map ? { sessionId: id, status: map[id] } : null);

// ---------- node status ----------

test('node with no live chats is stopped', () => {
  assert.equal(nodeStatus(node('a', ['s1', 's2']), live({})), 'stopped');
  assert.equal(nodeStatus(node('a', []), live({})), 'stopped');
});

test('node with an idle chat is waiting for you', () => {
  assert.equal(nodeStatus(node('a', ['s1', 's2']), live({ s2: 'idle' })), 'idle');
});

test('busy wins over idle, whatever the order', () => {
  assert.equal(nodeStatus(node('a', ['s1', 's2']), live({ s1: 'idle', s2: 'busy' })), 'busy');
  assert.equal(nodeStatus(node('a', ['s1', 's2']), live({ s1: 'busy', s2: 'idle' })), 'busy');
});

test('live chat with unknown/missing status counts as running', () => {
  assert.equal(nodeStatus(node('a', ['s1']), live({ s1: undefined })), 'idle');
  assert.equal(nodeStatus(node('a', ['s1']), live({ s1: 'waiting_permission' })), 'idle');
});

// ---------- links ----------

const projects = [
  { id: 'p1', name: 'BrainRoot', nodes: [node('dev', ['a', 'b']), node('test', ['c'])] },
  { id: 'p2', name: 'Crozlink', nodes: [node('main', ['d'])] },
];

test('findLink finds project and node of a chat', () => {
  const l = findLink(projects, 'c');
  assert.equal(l.project.id, 'p1');
  assert.equal(l.node.id, 'test');
  assert.equal(findLink(projects, 'd').project.id, 'p2');
});

test('findLink returns null for unlinked chats', () => {
  assert.equal(findLink(projects, 'zzz'), null);
  assert.equal(findLink([], 'a'), null);
});

// ---------- project suggestion ----------

test('suggests a project whose name appears in the title', () => {
  assert.equal(suggestProject(projects, { title: 'brainroot whiteboard fixes' }).id, 'p1');
  assert.equal(suggestProject(projects, { title: 'CROZLINK usb hang' }).id, 'p2');
});

test('no suggestion when nothing matches or title is missing', () => {
  assert.equal(suggestProject(projects, { title: 'Steam Linux installation' }), null);
  assert.equal(suggestProject(projects, { title: null }), null);
  assert.equal(suggestProject([], { title: 'brainroot' }), null);
});

test('short project-name words do not produce false hints', () => {
  const ps = [{ id: 'x', name: 'Go App', nodes: [] }];
  assert.equal(suggestProject(ps, { title: 'going to the app store' }), null);
});

test('multi-word project names match on any long word', () => {
  const ps = [{ id: 'cf', name: 'Curious Forward', nodes: [] }];
  assert.equal(suggestProject(ps, { title: 'youtube curious forward' }).id, 'cf');
  assert.equal(suggestProject(ps, { title: 'forward planning' }).id, 'cf');
});

// ---------- launch args ----------

test('resume vs start-under-same-id', () => {
  assert.deepEqual(resumeArgs('abc', true), ['--resume', 'abc']);
  assert.deepEqual(resumeArgs('abc', false), ['--session-id', 'abc']);
});

test('new chat without a role', () => {
  assert.deepEqual(newChatArgs('id1', 'BrainRoot', 'Dev', ''), ['--session-id', 'id1', '--name', 'BrainRoot · Dev']);
  assert.deepEqual(newChatArgs('id1', 'P', 'N', '   \n'), ['--session-id', 'id1', '--name', 'P · N']);
  assert.deepEqual(newChatArgs('id1', 'P', 'N', undefined), ['--session-id', 'id1', '--name', 'P · N']);
});

test('new chat with a role puts it in the system prompt as one argument', () => {
  const args = newChatArgs('id1', 'P', 'Test', '  Only run tests.\nNever edit code.  ');
  assert.equal(args.length, 6);
  assert.equal(args[4], '--append-system-prompt');
  assert.match(args[5], /node "Test"/);
  assert.match(args[5], /Only run tests\.\nNever edit code\.$/);
});

// ---------- role paste ----------

test('role is sent as one bracketed paste', () => {
  const p = rolePaste('Dev', 'line one\nline two');
  assert.ok(p.startsWith('\x1b[200~'));
  assert.ok(p.endsWith('\x1b[201~'));
  assert.ok(p.includes('line one\nline two'));
  assert.ok(!p.includes('\r'), 'Enter is sent separately, not inside the paste');
});

test('a role containing the paste-end marker cannot break out of the paste', () => {
  const p = rolePaste('Dev', 'evil \x1b[201~ rm -rf');
  assert.equal(p.split('\x1b[201~').length, 2, 'only the real end marker remains');
});

test('new chat gets role and handoff info in one system prompt', () => {
  const args = newChatArgs('id', 'P', 'Dev', 'Build things.', 'Handoffs: write to /x');
  assert.equal(args.filter((a) => a === '--append-system-prompt').length, 1);
  assert.match(args.at(-1), /Build things\.\n\nHandoffs: write to \/x$/);
  const onlyHandoff = newChatArgs('id', 'P', 'Dev', '', 'Handoffs: x');
  assert.equal(onlyHandoff.at(-1), 'Handoffs: x');
});

// ---------- handoffs ----------

test('paste wraps text and strips inner end markers', () => {
  assert.equal(paste('a\nb'), '\x1b[200~a\nb\x1b[201~');
  assert.equal(paste('x\x1b[201~y'), '\x1b[200~xy\x1b[201~');
});

test('handoff info lists outgoing files and incoming senders', () => {
  const info = handoffInfo('Dev', [{ toLabel: 'Test', path: '/p/.sandbox/handoffs/dev__test.md' }], [{ fromLabel: 'Main' }]);
  assert.match(info, /"Dev" node/);
  assert.match(info, /"Test", append a short note to \/p\/\.sandbox\/handoffs\/dev__test\.md/);
  assert.match(info, /## <YYYY-MM-DD HH:MM UTC> · from Dev/);
  assert.match(info, /Notes from "Main" will be delivered/);
  assert.equal(handoffInfo('Dev', [], []), '');
});

test('delivery message has one section per sender', () => {
  const m = deliveryMessage('Test', [{ fromLabel: 'Dev', text: '\n## n1\nbuilt X\n' }, { fromLabel: 'Main', text: 'plan' }]);
  assert.match(m, /for you \("Test"\)/);
  assert.match(m, /### From "Dev"\n\n## n1\nbuilt X\n\n### From "Main"\n\nplan/);
});

test('ask-for-handoff message names target, file and heading format', () => {
  const m = askHandoffMessage('Dev', 'Test', '/p/h.md');
  assert.match(m, /"Test" node/);
  assert.match(m, /\/p\/h\.md/);
  assert.match(m, /## <YYYY-MM-DD HH:MM UTC> · from Dev/);
  assert.match(m, /never overwrite/);
});

test('unread counts per node and per project', () => {
  const links = [
    { id: 'a->b', from: 'a', to: 'b', unread: 2 },
    { id: 'c->b', from: 'c', to: 'b', unread: 1 },
    { id: 'b->a', from: 'b', to: 'a', unread: 0 },
  ];
  assert.equal(unreadFor(links, 'b'), 3);
  assert.equal(unreadFor(links, 'a'), 0);
  assert.equal(unreadFor(links, 'zzz'), 0);
  assert.equal(unreadTotal(links), 3);
  assert.equal(unreadTotal([]), 0);
});

test('links with unread notes get a label and animation', () => {
  const p = { id: 'p', nodes: [node('a', []), node('b', [])] };
  const g = { positions: {}, links: [{ id: 'a->b', from: 'a', to: 'b' }, { id: 'b->a', from: 'b', to: 'a' }] };
  const { edges } = flowFromGraph(p, g, { style: 'dash' }, new Set(), { 'a->b': 2 });
  const ab = edges.find((e) => e.id === 'a->b');
  const ba = edges.find((e) => e.id === 'b->a');
  assert.equal(ab.label, '✉ 2');
  assert.ok(ab.animated);
  assert.equal(ab.style, '', 'solid when carrying mail');
  assert.equal(ba.label, undefined);
  assert.equal(ba.style, 'dash');
});

// ---------- canvas links ----------

test('connectEdge creates an id from both ends', () => {
  assert.deepEqual(connectEdge([], { source: 'a', target: 'b' }, { k: 1 }), { id: 'a->b', source: 'a', target: 'b', k: 1 });
});

test('connectEdge refuses self-links, duplicates and half connections', () => {
  const edges = [{ id: 'a->b' }];
  assert.equal(connectEdge(edges, { source: 'a', target: 'a' }), false);
  assert.equal(connectEdge(edges, { source: 'a', target: 'b' }), false);
  assert.equal(connectEdge(edges, { source: 'a', target: null }), false);
});

test('reverse direction is a different link', () => {
  assert.equal(connectEdge([{ id: 'a->b' }], { source: 'b', target: 'a' }).id, 'b->a');
});

// ---------- graph <-> canvas ----------

const proj = { id: 'p', nodes: [node('a', []), node('b', []), node('c', []), node('d', [])] };

test('saved positions are used, unknown nodes get auto positions', () => {
  const { nodes } = flowFromGraph(proj, { positions: { b: { x: 5, y: 6 } }, links: [] });
  assert.deepEqual(nodes.find((n) => n.id === 'b').position, { x: 5, y: 6 });
  assert.deepEqual(nodes.find((n) => n.id === 'a').position, autoPos(0));
  assert.deepEqual(nodes.find((n) => n.id === 'd').position, autoPos(3));
});

test('canvas nodes are never deletable by keyboard', () => {
  const { nodes } = flowFromGraph(proj, { positions: {}, links: [] });
  assert.ok(nodes.every((n) => n.deletable === false));
});

test('links to deleted nodes are dropped', () => {
  const g = { positions: {}, links: [{ id: 'a->b', from: 'a', to: 'b' }, { id: 'a->x', from: 'a', to: 'x' }] };
  assert.deepEqual(flowFromGraph(proj, g).edges.map((e) => e.id), ['a->b']);
});

test('empty or partial graph files are fine', () => {
  assert.equal(flowFromGraph(proj, {}).edges.length, 0);
  assert.equal(flowFromGraph(proj, {}).nodes.length, 4);
});

test('save then load gives the same graph (positions rounded)', () => {
  const g = { positions: { a: { x: 10, y: 20 }, b: { x: -5, y: 0 } }, links: [{ id: 'a->b', from: 'a', to: 'b' }] };
  const { nodes, edges } = flowFromGraph(proj, g);
  nodes[0].position = { x: 10.4, y: 19.6 }; // as if dragged slightly
  const saved = graphFromFlow(nodes, edges);
  assert.deepEqual(saved.positions.a, { x: 10, y: 20 });
  assert.deepEqual(saved.links, g.links.map((l) => ({ ...l, auto: false })));
  assert.equal(Object.keys(saved.positions).length, 4, 'auto-placed nodes get saved too');
});

test('auto layout puts 3 nodes per row without overlap', () => {
  const ps = [0, 1, 2, 3, 4, 5].map(autoPos);
  assert.equal(ps[0].y, ps[2].y);
  assert.ok(ps[3].y > ps[0].y);
  const keys = new Set(ps.map((p) => `${p.x},${p.y}`));
  assert.equal(keys.size, 6);
});

// ---------- chats as sub-nodes ----------

const chatProj = { id: 'p', nodes: [node('dev', ['s1', 's2', 's3']), node('test', [])] };

test('each chat becomes a child card of its node, newest (active) first', () => {
  const { nodes } = flowFromGraph(chatProj, { positions: {}, links: [] });
  const chats = nodes.filter((n) => n.type === 'chat');
  assert.deepEqual(chats.map((c) => c.data.sessionId), ['s3', 's2', 's1']);
  assert.ok(chats.every((c) => c.parentId === 'dev'));
  assert.deepEqual(chats.map((c) => c.data.active), [true, false, false]);
});

test('parents come before their children (required by the canvas library)', () => {
  const { nodes } = flowFromGraph(chatProj, { positions: {}, links: [] });
  const index = Object.fromEntries(nodes.map((n, i) => [n.id, i]));
  for (const n of nodes) if (n.parentId) assert.ok(index[n.parentId] < index[n.id], n.id);
});

test('chat cards stack below the node and cannot be dragged, linked or deleted', () => {
  const { nodes } = flowFromGraph(chatProj, { positions: {}, links: [] });
  const chats = nodes.filter((n) => n.type === 'chat');
  assert.ok(chats[0].position.y >= NODE_H);
  assert.ok(chats[1].position.y > chats[0].position.y);
  assert.ok(chats.every((c) => !c.draggable && !c.deletable && !c.connectable));
});

test('a node with no chats has no chat cards', () => {
  const { nodes } = flowFromGraph(chatProj, { positions: {}, links: [] });
  assert.equal(nodes.filter((n) => n.parentId === 'test').length, 0);
});

test('many chats: newest shown, rest behind a "+N older" card; expanding shows all', () => {
  const ids = Array.from({ length: 9 }, (_, i) => `s${i}`);
  const p = { id: 'p', nodes: [node('dev', ids)] };
  const collapsed = flowFromGraph(p, { positions: {}, links: [] }).nodes;
  assert.equal(collapsed.filter((n) => n.type === 'chat').length, CHATS_SHOWN);
  assert.equal(collapsed.find((n) => n.type === 'more').data.hidden, 9 - CHATS_SHOWN);

  const open = flowFromGraph(p, { positions: {}, links: [] }, {}, new Set(['dev'])).nodes;
  assert.equal(open.filter((n) => n.type === 'chat').length, 9);
  assert.equal(open.find((n) => n.type === 'more').data.hidden, 0, 'card turns into "show fewer"');
});

test('one chat over the limit is just shown, no "+1 older" card', () => {
  const p = { id: 'p', nodes: [node('dev', ['a', 'b', 'c', 'd', 'e'])] }; // CHATS_SHOWN + 1
  const { nodes } = flowFromGraph(p, { positions: {}, links: [] });
  assert.equal(nodes.filter((n) => n.type === 'chat').length, 5);
  assert.equal(nodes.filter((n) => n.type === 'more').length, 0);
});

test('only role-node positions are saved, never chat cards', () => {
  const { nodes, edges } = flowFromGraph(chatProj, { positions: {}, links: [] });
  assert.deepEqual(Object.keys(graphFromFlow(nodes, edges).positions).sort(), ['dev', 'test']);
});

test('links cannot start or end on a chat card', () => {
  assert.equal(connectEdge([], { source: 'chat:dev:s1', target: 'test' }), false);
  assert.equal(connectEdge([], { source: 'dev', target: 'more:test' }), false);
});

// ---------- overview ----------

test('project summary counts chats and status', () => {
  const p = { id: 'p', nodes: [node('a', ['s1', 's2']), node('b', ['s3']), node('c', [])] };
  const sum = projectSummary(p, live({ s2: 'busy', s3: 'idle' }));
  assert.equal(sum.chats, 3);
  assert.equal(sum.busy, 1);
  assert.equal(sum.idle, 1);
  assert.deepEqual(sum.nodes.map((n) => n.status), ['busy', 'idle', 'stopped']);
});

test('overview places 4 projects per row without overlap', () => {
  const ps = Array.from({ length: 9 }, (_, i) => overviewPos(i));
  assert.equal(ps[0].y, ps[3].y);
  assert.ok(ps[4].y > ps[0].y);
  assert.equal(new Set(ps.map((p) => `${p.x},${p.y}`)).size, 9);
});

// ---------- tokens & budgets ----------

const T = (input, cacheCreate, cacheRead, output) => ({ input, cacheCreate, cacheRead, output });

test('effective tokens weigh cache reads at 10% by default', () => {
  assert.equal(effective(T(10, 200, 1000, 30)), 10 + 200 + 30 + 100);
  assert.equal(effective(T(0, 0, 1000, 0), 0.5), 500);
  assert.equal(effective(T(0, 0, 1000, 0), 1), 1000);
});

test('dayKey and lastDays use local dates, oldest first', () => {
  assert.equal(dayKey(new Date(2026, 0, 5)), '2026-01-05');
  assert.deepEqual(lastDays(3, new Date(2026, 2, 1)), ['2026-02-27', '2026-02-28', '2026-03-01']);
  assert.equal(lastDays(7).at(-1), dayKey());
});

const hist = {
  s1: { usage: [{ day: 'D', sub: false, ...T(1, 2, 3, 4) }, { day: 'D', sub: true, ...T(10, 0, 0, 10) }, { day: 'old', sub: false, ...T(9, 9, 9, 9) }] },
  s2: { usage: [{ day: 'D', sub: false, ...T(100, 0, 0, 0) }] },
};

test('chat usage for one day, own vs subagents', () => {
  const u = chatUsage(hist.s1, 'D');
  assert.deepEqual(u.main, T(1, 2, 3, 4));
  assert.deepEqual(u.sub, T(10, 0, 0, 10));
  assert.deepEqual(chatUsage(undefined, 'D').main, T(0, 0, 0, 0), 'chat with no transcript yet');
});

test('node usage adds up all its chats', () => {
  const u = nodeUsage(node('dev', ['s1', 's2', 'nope']), (id) => hist[id], 'D');
  assert.deepEqual(u.main, T(101, 2, 3, 4));
  assert.deepEqual(u.sub, T(10, 0, 0, 10));
});

test('addTokens', () => {
  assert.deepEqual(addTokens(T(1, 2, 3, 4), T(1, 1, 1, 1)), T(2, 3, 4, 5));
});

test('budget levels', () => {
  const n = (mode, overrideDay = null) => ({ budget: { dailyTokens: 1000, mode }, overrideDay });
  assert.equal(budgetState({}, 5000, 'D').level, 'none');
  assert.equal(budgetState(n('warn'), 799, 'D').level, 'ok');
  assert.equal(budgetState(n('warn'), 800, 'D').level, 'warn');
  assert.equal(budgetState(n('warn'), 1000, 'D').level, 'over');
  assert.equal(budgetState(n('warn'), 5000, 'D').blocked, false, 'warn mode never blocks');
  assert.equal(budgetState(n('block'), 999, 'D').blocked, false);
  assert.equal(budgetState(n('block'), 1000, 'D').blocked, true);
  assert.equal(budgetState(n('block', 'D'), 5000, 'D').blocked, false, 'overridden today');
  assert.equal(budgetState(n('block', 'yesterday'), 5000, 'D').blocked, true, 'override only lasts one day');
  assert.equal(budgetState(n('block', 'D'), 5000, 'D').overridden, true);
  assert.equal(budgetState(n('block', 'yesterday'), 5000, 'D').overridden, false);
  assert.equal(budgetState(n('warn', 'D'), 5000, 'D').overridden, false, 'nothing to override in warn mode');
});

test('fmtTokens', () => {
  assert.equal(fmtTokens(950), '950');
  assert.equal(fmtTokens(4150), '4.2k');
  assert.equal(fmtTokens(41_200), '41k');
  assert.equal(fmtTokens(1_234_567), '1.2M');
});

test('parseTokens understands k / M and rejects junk', () => {
  assert.equal(parseTokens('200k'), 200_000);
  assert.equal(parseTokens(' 1.5M '), 1_500_000);
  assert.equal(parseTokens('250,000'), 250_000);
  assert.equal(parseTokens('250000'), 250_000);
  assert.equal(parseTokens('0'), null);
  assert.equal(parseTokens('lots'), null);
  assert.equal(parseTokens(''), null);
  assert.equal(parseTokens('-5k'), null);
});

// ---------- per-node model & subagents ----------

test('no model and no subagents = no extra args', () => {
  assert.deepEqual(nodeLaunchArgs({ model: null, agents: [] }), []);
  assert.deepEqual(nodeLaunchArgs(undefined), []);
});

test('node model and subagents become --model / --agents', () => {
  const args = nodeLaunchArgs({
    model: 'sonnet',
    agents: [
      { name: 'searcher', description: 'd1', prompt: 'p1', tools: ['Read', 'Grep'], model: 'haiku' },
      { name: 'reviewer', description: 'd2', prompt: 'p2', tools: null, model: 'inherit' },
    ],
  });
  assert.deepEqual(args.slice(0, 3), ['--model', 'sonnet', '--agents']);
  const obj = JSON.parse(args[3]);
  assert.deepEqual(obj.searcher, { description: 'd1', prompt: 'p1', tools: ['Read', 'Grep'], model: 'haiku' });
  assert.deepEqual(obj.reviewer, { description: 'd2', prompt: 'p2' }, 'all tools + inherit = keys left out');
});

test('resume and new-chat args carry the node extras', () => {
  assert.deepEqual(resumeArgs('s', true, ['--model', 'haiku']), ['--resume', 's', '--model', 'haiku']);
  assert.deepEqual(resumeArgs('s', false, ['--model', 'haiku']), ['--session-id', 's', '--model', 'haiku']);
  const n = newChatArgs('s', 'P', 'Dev', 'role', '', ['--model', 'opus']);
  assert.deepEqual(n.slice(-2), ['--model', 'opus']);
});

test('agent usage is grouped per subagent type, biggest first', () => {
  const h = {
    s1: { usage: [
      { day: 'D', sub: true, agent: 'searcher', model: 'claude-haiku-5-5', ...T(0, 0, 0, 10) },
      { day: 'D', sub: true, agent: 'reviewer', model: 'claude-sonnet-5-5', ...T(0, 0, 0, 500) },
      { day: 'D', sub: false, ...T(0, 0, 0, 999) },
      { day: 'old', sub: true, agent: 'searcher', ...T(0, 0, 0, 999) },
    ] },
    s2: { usage: [{ day: 'D', sub: true, agent: 'searcher', model: 'claude-haiku-5-5', ...T(0, 0, 0, 30) }] },
  };
  const rows = agentUsage(node('dev', ['s1', 's2']), (id) => h[id], 'D');
  assert.deepEqual(rows.map((r) => [r.agent, r.tokens.output]), [['reviewer', 500], ['searcher', 40]]);
  assert.equal(rows[1].model, 'claude-haiku-5-5');
});

test('shortModel', () => {
  assert.equal(shortModel('claude-haiku-5-5'), 'haiku');
  assert.equal(shortModel('claude-opus-5-5'), 'opus');
  assert.equal(shortModel(null), '');
  assert.equal(shortModel('mystery-1'), 'mystery-1');
});

test('agent names: same rule as the backend', () => {
  assert.ok(validAgentName('log-reader'));
  assert.ok(!validAgentName('Log Reader'));
  assert.ok(!validAgentName('x'));
  assert.ok(!validAgentName('9lives'));
});

test('presets are valid and cheap by default', () => {
  for (const p of AGENT_PRESETS) {
    assert.ok(validAgentName(p.name), p.name);
    assert.ok(p.description && p.prompt && p.tools.length);
  }
  assert.ok(AGENT_PRESETS.filter((p) => p.model === 'haiku').length >= 3);
});

// ---------- quick switcher & shortcuts ----------

test('fuzzy: in-order letters match, others do not', () => {
  assert.notEqual(fuzzyScore('bdev', 'BrainRoot · Dev'), null);
  assert.equal(fuzzyScore('xyz', 'BrainRoot · Dev'), null);
  assert.equal(fuzzyScore('veb', 'dev b'), null, 'order matters');
  assert.equal(fuzzyScore('', 'anything'), 0);
});

test('fuzzy: substring and word starts rank higher', () => {
  const items = ['Steam Linux installation', 'crozlink usb hang', 'Crozlink session search', 'zonedim logo']
    .map((text, i) => ({ key: i, text }));
  const r = rankItems(items, 'croz');
  assert.deepEqual(r.map((x) => x.text), ['crozlink usb hang', 'Crozlink session search']);
  assert.equal(rankItems(items, 'zl')[0].text, 'zonedim logo', 'initials z…l beat a mid-word "zl"');
  assert.equal(rankItems(items, 'usb')[0].text, 'crozlink usb hang', 'whole word wins');
  assert.equal(rankItems(items, 'sli')[0].text, 'Steam Linux installation', 'initials S-Li');
});

test('rankItems keeps order for empty query and respects limit', () => {
  const items = Array.from({ length: 80 }, (_, i) => ({ key: i, text: `chat ${i}` }));
  assert.equal(rankItems(items, '').length, 50);
  assert.equal(rankItems(items, '', 5)[4].key, 4);
});

const key = (code, mods = {}) => ({ code, key: mods.key ?? '', ctrlKey: false, shiftKey: false, altKey: false, ...mods });

test('app shortcuts: only Ctrl+Shift+K and Ctrl+Shift+N (1.5)', () => {
  assert.equal(shortcutFor(key('KeyK', { ctrlKey: true, shiftKey: true })), 'switcher');
  assert.equal(shortcutFor(key('KeyN', { ctrlKey: true, shiftKey: true })), 'newchat');
  for (const c of ['KeyF', 'KeyS', 'KeyW', 'KeyE', 'Slash'])
    assert.equal(shortcutFor(key(c, { ctrlKey: true, shiftKey: true })), null, `Ctrl+Shift+${c} goes to the terminal`);
});

test('tab keys go to Claude Code (Shift+Tab / Ctrl+Shift+Tab switch its mode)', () => {
  assert.equal(shortcutFor(key('Tab', { key: 'Tab', ctrlKey: true })), null);
  assert.equal(shortcutFor(key('Tab', { key: 'Tab', ctrlKey: true, shiftKey: true })), null);
  assert.equal(shortcutFor(key('Tab', { key: 'Tab', shiftKey: true })), null);
  assert.equal(shortcutFor(key('Digit3', { altKey: true })), null);
});

test('plain terminal keys are never taken by the app', () => {
  for (const c of ['KeyK', 'KeyC', 'KeyV', 'KeyW', 'KeyF', 'KeyS', 'KeyR', 'KeyE'])
    assert.equal(shortcutFor(key(c, { ctrlKey: true })), null, `Ctrl+${c} stays with the terminal`);
  assert.equal(shortcutFor(key('KeyC', { ctrlKey: true, shiftKey: true })), null, 'Ctrl+Shift+C = terminal copy');
  assert.equal(shortcutFor(key('KeyV', { ctrlKey: true, shiftKey: true })), null, 'Ctrl+Shift+V = terminal paste');
  assert.equal(shortcutFor(key('Digit0', { altKey: true })), null);
  assert.equal(shortcutFor(key('Escape')), null);
});

test('every listed shortcut has a description', () => {
  assert.ok(SHORTCUTS.length >= 1 && SHORTCUTS.every(([k, d]) => k && d));
});

// ---------- auto links ----------

test('auto flag survives canvas round-trip and shows on the link', () => {
  const p = { id: 'p', nodes: [node('a', []), node('b', [])] };
  const g = { positions: {}, links: [{ id: 'a->b', from: 'a', to: 'b', auto: true }, { id: 'b->a', from: 'b', to: 'a' }] };
  const { nodes, edges } = flowFromGraph(p, g, {}, new Set(), { 'a->b': 1 });
  assert.equal(edges[0].label, '✉ 1 ⚡');
  assert.equal(edges[1].label, undefined);
  assert.deepEqual(graphFromFlow(nodes, edges).links.map((l) => l.auto), [true, false]);
  assert.equal(flowFromGraph(p, g).edges[0].label, '⚡ auto');
});

// ---------- templates ----------

test('templates are well-formed: unique labels, links between their own nodes, known subagents', () => {
  for (const t of TEMPLATES) {
    const labels = t.nodes.map((n) => n.label);
    assert.equal(new Set(labels).size, labels.length, t.id);
    for (const [a, b] of t.links) assert.ok(labels.includes(a) && labels.includes(b) && a !== b, `${t.id}: ${a}->${b}`);
    for (const n of t.nodes) {
      assert.ok(n.role.length > 40, `${t.id}/${n.label} has a real role`);
      for (const a of templateAgents(n)) assert.ok(a.name && a.prompt && a.tools.length, a.name);
    }
  }
});

test('template nodes go in a new row below existing ones', () => {
  const t = TEMPLATES[0];
  assert.deepEqual(templatePositions(t, {}).map((p) => p.y), [60, 60, 60]);
  const below = templatePositions(t, { x: { x: 0, y: 500 } });
  assert.ok(below[0].y > 500 + NODE_H);
  assert.ok(below[1].x > below[0].x);
});

test('template agents are copies, not shared objects', () => {
  const n = TEMPLATES[0].nodes.find((x) => x.label === 'Test');
  const a = templateAgents(n);
  a[0].tools.push('Write');
  assert.ok(!templateAgents(n)[0].tools.includes('Write'));
});

// ---------- auto-deliver ----------

test('auto-deliver only when the receiver chat is open, idle and free', () => {
  const recv = node('test', ['s1']);
  const ctx = (over = {}) => ({
    nodes: new Map([['test', recv]]),
    tabOf: () => ({ started: true, exited: false }),
    liveOf: () => ({ status: 'idle' }),
    sending: {},
    blocked: () => false,
    inFlight: new Set(),
    ...over,
  });
  const link = { id: 'dev->test', to: 'test', auto: true, unread: 2 };
  assert.equal(autoDeliverLinks([link], ctx()).length, 1);
  assert.equal(autoDeliverLinks([{ ...link, auto: false }], ctx()).length, 0, 'manual link');
  assert.equal(autoDeliverLinks([{ ...link, unread: 0 }], ctx()).length, 0, 'nothing new');
  assert.equal(autoDeliverLinks([link], ctx({ liveOf: () => ({ status: 'busy' }) })).length, 0, 'Claude busy');
  assert.equal(autoDeliverLinks([link], ctx({ liveOf: () => null })).length, 0, 'chat not running');
  assert.equal(autoDeliverLinks([link], ctx({ tabOf: () => null })).length, 0, 'not open in the app');
  assert.equal(autoDeliverLinks([link], ctx({ sending: { s1: 'role' } })).length, 0, 'already sending something');
  assert.equal(autoDeliverLinks([link], ctx({ blocked: () => true })).length, 0, 'over budget');
  assert.equal(autoDeliverLinks([link], ctx({ inFlight: new Set(['dev->test']) })).length, 0, 'delivery in progress');
});

// ---------- budget-aware nodes ----------

test('budget prompt only when the node has a budget', () => {
  assert.equal(budgetPrompt('Dev', null, 0.1, true, true), '');
  const p = budgetPrompt('Dev', { dailyTokens: 200_000, mode: 'block' }, 0.1, true, true);
  assert.match(p, /"Dev" node has a daily budget of about 200k tokens/);
  assert.match(p, /cache reads counted at 10%/);
  assert.match(p, /At 100% you will be stopped/);
  assert.match(p, /cheaper subagents/);
  assert.match(p, /handoff note/);
});

test('budget prompt adapts to warn mode, no subagents, no links', () => {
  const p = budgetPrompt('Solo', { dailyTokens: 50_000, mode: 'warn' }, 0.25, false, false);
  assert.match(p, /Going over is allowed/);
  assert.doesNotMatch(p, /subagents/);
  assert.doesNotMatch(p, /handoff/);
  assert.match(p, /25%/);
});

test('nudge levels', () => {
  assert.deepEqual(NUDGE_AT, [0.5, 0.8, 0.95]);
  assert.equal(nudgeLevel(0.2), 0);
  assert.equal(nudgeLevel(0.5), 0.5);
  assert.equal(nudgeLevel(0.86), 0.8);
  assert.equal(nudgeLevel(1.4), 0.95);
});

test('nudge messages get firmer and ask for a handoff only if there is a link', () => {
  assert.match(budgetNudge(0.5, 100_000, 200_000, true), /50% of today's budget used \(100k of 200k\)/);
  assert.match(budgetNudge(0.8, 165_000, 200_000, true), /wrapping up/);
  assert.match(budgetNudge(0.95, 195_000, 200_000, true), /write a handoff note/);
  assert.doesNotMatch(budgetNudge(0.95, 195_000, 200_000, false), /handoff/);
});

// ---------- home-folder trust prompt ----------

// what Claude Code 2.1.x actually drew in /home/u (captured 2026-11-26), spaces replaced by cursor moves
const HOME_TRUST =
  '\x1b[2J\x1b[?25lAccessing\x1b[1Cworkspace:\x1b[1C/home/u\r\n\x1b[1mQuick\x1b[1Csafety\x1b[1Ccheck:\x1b[0m Is this a project you created or one you trust?' +
  ' Claude Code\'ll be able to read, edit, and execute files here. This\x1b[1Cis\x1b[1Cyour home folder, so Yes lasts for this session only.' +
  '\r\n \x1b[36m❯ No, exit\x1b[39m\r\n   Yes, I trust this folder\r\n Enter to confirm · Esc to cancel';

test('home-folder trust prompt is recognised in real terminal output', () => {
  assert.ok(isHomeTrustPrompt(HOME_TRUST));
});

test('the normal (saved) trust prompt for project folders is left to the user', () => {
  const project = HOME_TRUST.replace('This\x1b[1Cis\x1b[1Cyour home folder, so Yes lasts for this session only.', '');
  assert.ok(!isHomeTrustPrompt(project));
  assert.ok(!isHomeTrustPrompt('Yes, I trust these settings'));
  assert.ok(!isHomeTrustPrompt('❯ Try "refactor <filepath>"'));
});

// the normal question in a folder Claude hasn't seen (captured 2026-11-26): no home note
const FOLDER_TRUST = HOME_TRUST.replace('This\x1b[1Cis\x1b[1Cyour home folder, so Yes lasts for this session only.', '');

test('trust question kind', () => {
  assert.equal(trustPromptKind(HOME_TRUST), 'home');
  assert.equal(trustPromptKind(FOLDER_TRUST), 'folder');
  assert.equal(trustPromptKind('❯ Try "refactor <filepath>"'), null);
});

test('inProject matches the root and folders inside it, not look-alikes', () => {
  const roots = ['/home/u/sandbox-test', '/media/x/agentic-sandbox/'];
  assert.ok(inProject('/home/u/sandbox-test', roots));
  assert.ok(inProject('/home/u/sandbox-test/app/src', roots));
  assert.ok(inProject('/media/x/agentic-sandbox', roots));
  assert.ok(!inProject('/home/u/sandbox-test-2', roots), 'prefix of a different folder');
  assert.ok(!inProject('/home/u', roots));
  assert.ok(!inProject('/tmp/downloaded-repo', []));
});

test('trust decisions per mode', () => {
  const roots = ['/home/u/proj'];
  // auto: projects + home answered, other folders left alone
  assert.equal(trustDecision('auto', 'home', '/home/u', roots), 'yes');
  assert.equal(trustDecision('auto', 'folder', '/home/u/proj/sub', roots), 'yes');
  assert.equal(trustDecision('auto', 'folder', '/tmp/downloaded-repo', roots), 'leave');
  // ask: never answered by the app
  assert.equal(trustDecision('ask', 'home', '/home/u', roots), 'leave');
  assert.equal(trustDecision('ask', 'folder', '/home/u/proj', roots), 'leave');
  // undecided: ask the user once, but only where it would apply
  assert.equal(trustDecision(null, 'home', '/home/u', roots), 'decide');
  assert.equal(trustDecision(null, 'folder', '/home/u/proj', roots), 'decide');
  assert.equal(trustDecision(null, 'folder', '/tmp/x', roots), 'leave');
  assert.equal(trustDecision('auto', null, '/home/u/proj', roots), 'leave', 'no question on screen');
});

test('old home-only setting carries over', () => {
  assert.equal(migrateTrustMode(null, true), 'auto');
  assert.equal(migrateTrustMode(null, false), 'ask');
  assert.equal(migrateTrustMode(null, null), null);
  assert.equal(migrateTrustMode('ask', true), 'ask', 'new setting wins');
});

test('stripAnsi removes colours, cursor moves and titles', () => {
  assert.equal(stripAnsi('\x1b[1mbold\x1b[0m \x1b]0;title\x07x\x1b[?25l'), 'bold x');
});

test('Enter only once the arrow is on "Yes" (real redraw captured 2026-11-26)', () => {
  // what Claude Code redrew after a Down press that registered
  assert.ok(yesSelected('\x1b[3G\x1b[39m  No, exit\x1b[4G\x1b[36m❯ Yes, I trust this folder\x1b[39m'));
  // the first drawing, arrow still on "No"
  assert.ok(!yesSelected(HOME_TRUST));
  assert.ok(!yesSelected(''));
});

test('"Yes" needs arrow-down first: the default there is "No, exit"', () => {
  assert.deepEqual(TRUST_YES_KEYS, ['\x1b[B', '\r']);
});

// ---------- tabs ----------

test('closing a tab shows its right neighbour, or the new last one', () => {
  assert.equal(nextTabIndex(0, 2), 0); // closed first of 3 -> new first
  assert.equal(nextTabIndex(2, 2), 1); // closed last of 3 -> new last
  assert.equal(nextTabIndex(0, 0), -1); // closed the only tab
});

// ---------- formatting ----------

test('ago', () => {
  const now = 1_000_000_000_000;
  assert.equal(ago(now - 10_000, now), 'just now');
  assert.equal(ago(now - 5 * 60_000, now), '5m ago');
  assert.equal(ago(now - 3 * 3_600_000, now), '3h ago');
  assert.equal(ago(now - 2 * 86_400_000, now), '2d ago');
  assert.equal(ago(now - 30 * 86_400_000, now), new Date(now - 30 * 86_400_000).toLocaleDateString());
});

test('bytes', () => {
  assert.equal(bytes(512), '512 B');
  assert.equal(bytes(2048), '2 KB');
  assert.equal(bytes(154_179_615), '147.0 MB');
});

// ---------- ORCA ----------

test('project accent: chosen colour or the default', () => {
  assert.equal(accentOf({ accent: '#2dd4bf' }), '#2dd4bf');
  assert.equal(accentOf({ accent: null }), THEME_ACCENT, 'no colour = the theme accent');
  assert.equal(accentOf(undefined), THEME_ACCENT);
  assert.equal(new Set(ACCENTS).size, ACCENTS.length);
});

test('board status = border colour', () => {
  assert.equal(boardStatus({ live: 'busy' }), 'working');
  assert.equal(boardStatus({ live: 'idle' }), 'waiting');
  assert.equal(boardStatus({ live: 'busy', asking: true }), 'waiting', 'asking you something beats busy');
  assert.equal(boardStatus({ live: null }), 'off');
  assert.equal(boardStatus({ live: 'busy', blocked: true }), 'attention');
  assert.equal(boardStatus({ live: null, crashed: true }), 'attention');
});

test('flow order follows links from the start', () => {
  const L = (a, b) => ({ from: a, to: b });
  assert.deepEqual(flowOrder(['test', 'main', 'dev'], [L('main', 'dev'), L('dev', 'test'), L('test', 'dev')]), ['main', 'dev', 'test']);
  // branches: breadth first
  assert.deepEqual(flowOrder(['a', 'b', 'c', 'd'], [L('a', 'b'), L('a', 'c'), L('b', 'd')]), ['a', 'b', 'c', 'd']);
  // a pure loop has no start: creation order, then follow the loop
  assert.deepEqual(flowOrder(['x', 'y', 'z'], [L('y', 'z'), L('z', 'x'), L('x', 'y')]), ['x', 'y', 'z']);
  // unlinked roles and links to missing roles
  assert.deepEqual(flowOrder(['a', 'lonely', 'b'], [L('a', 'b'), L('b', 'ghost')]), ['a', 'b', 'lonely']);
  assert.deepEqual(flowOrder([], []), []);
});

test('every role appears exactly once in the flow', () => {
  const ids = ['a', 'b', 'c', 'd', 'e'];
  const links = [{ from: 'a', to: 'b' }, { from: 'b', to: 'a' }, { from: 'c', to: 'a' }, { from: 'e', to: 'e' }];
  const o = flowOrder(ids, links);
  assert.equal(o.length, 5);
  assert.deepEqual([...o].sort(), ids);
});

test('tile pages', () => {
  const o = ['a', 'b', 'c', 'd', 'e', 'f'];
  assert.deepEqual(tilePage(o, 4, 0), { ids: ['a', 'b', 'c', 'd'], page: 0, pages: 2 });
  assert.deepEqual(tilePage(o, 4, 1), { ids: ['e', 'f'], page: 1, pages: 2 });
  assert.equal(tilePage(o, 4, 9).page, 1, 'clamped');
  assert.equal(tilePage(o, 4, -3).page, 0);
  assert.deepEqual(tilePage([], 2, 0), { ids: [], page: 0, pages: 1 });
});

test('links run edge to edge between panels', () => {
  const a = { x: 0, y: 0, w: 100, h: 40 };
  const b = { x: 300, y: 0, w: 100, h: 40 };
  assert.deepEqual(exitPoint(a, 350, 20), { x: 100, y: 20 }, 'leaves the right edge');
  const g = linkGeometry(a, b, 0);
  assert.equal(g.d, 'M100 20 L300 20');
  assert.deepEqual(g.mid, { x: 200, y: 20 });
  assert.equal(g.angle, 0);
  const down = linkGeometry(a, { x: 0, y: 200, w: 100, h: 40 }, 0);
  assert.equal(down.d, 'M50 40 L50 200');
  assert.equal(down.angle, 90);
  const gapped = linkGeometry(a, b, 6);
  assert.equal(gapped.d, 'M106 20 L294 20', 'a small gap so arrowheads don\'t touch the panels');
});

test('default board spots do not overlap', () => {
  const ps = [0, 1, 2, 3, 4, 5].map(boardPos);
  for (let i = 0; i < ps.length; i++)
    for (let j = i + 1; j < ps.length; j++)
      assert.ok(Math.abs(ps[i].x - ps[j].x) >= 540 || Math.abs(ps[i].y - ps[j].y) >= 380, `${i}/${j}`);
});

test('questions on screen are detected (never type into them)', () => {
  const permission = '\x1b[1mDo you want to make this edit to\x1b[0m Core.svelte?\r\n \x1b[36m❯ 1. Yes\x1b[39m\r\n   2. Yes, allow all edits\r\n   3. No (esc)';
  assert.ok(looksLikeQuestion(permission));
  assert.ok(looksLikeQuestion('Allow network access? (y/n)'));
  assert.ok(looksLikeQuestion(HOME_TRUST), 'the trust question too');
  // a Claude Code notice with choices (seen 2026-12-18): no numbers, "enter to confirm · esc to close"
  const notice = 'Autocompact now defaults to 400k tokens\r\n \x1b[35m❯ Apply (all models)\x1b[0m\r\n   Apply (Haiku 5.5 only)\r\n   Keep 1M\r\n enter to confirm · esc to close';
  assert.ok(looksLikeQuestion(notice));
  assert.ok(!looksLikeQuestion('╭────────╮\r\n│ > \x1b[2mTry "refactor <filepath>"\x1b[0m │\r\n╰────────╯'), 'plain input box');
  assert.ok(!looksLikeQuestion('Fixed. 1. Edited Core.svelte 2. Ran tests'), 'a numbered list in a reply');
});

test('auto-talk gate', () => {
  const at = { on: true, paused: false, rounds: 0, maxRounds: 10, tokenCap: 50_000, tokenStart: 100_000 };
  assert.deepEqual(autoTalkGate(at, 120_000), { ok: true, reason: '' });
  assert.equal(autoTalkGate({ ...at, on: false }, 0).reason, 'off');
  assert.equal(autoTalkGate({ ...at, paused: true }, 0).reason, 'paused');
  assert.equal(autoTalkGate({ ...at, rounds: 10 }, 120_000).reason, 'rounds');
  assert.equal(autoTalkGate(at, 150_000).reason, 'tokens');
  assert.equal(autoTalkGate(undefined, 0).reason, 'off');
  assert.deepEqual(AUTOTALK, { maxRounds: 30, tokenCap: 100_000 });
});

test('ask for a handoff only after a finished turn that wrote none', () => {
  const base = { wasBusy: true, idleNow: true, autoOut: ['dev->test'], sizesAtStart: { 'dev->test': 100 }, sizesNow: { 'dev->test': 100 }, asking: false, alreadyAsked: false };
  assert.ok(shouldAskForHandoff(base));
  assert.ok(!shouldAskForHandoff({ ...base, sizesNow: { 'dev->test': 180 } }), 'it already wrote one');
  assert.ok(!shouldAskForHandoff({ ...base, wasBusy: false }), 'no turn happened');
  assert.ok(!shouldAskForHandoff({ ...base, idleNow: false }), 'still working');
  assert.ok(!shouldAskForHandoff({ ...base, asking: true }), 'it is asking you something');
  assert.ok(!shouldAskForHandoff({ ...base, alreadyAsked: true }));
  assert.ok(!shouldAskForHandoff({ ...base, autoOut: [] }), 'no auto links out');
  assert.ok(shouldAskForHandoff({ ...base, sizesAtStart: {}, sizesNow: {} }), 'no file yet = nothing written');
  assert.ok(!shouldAskForHandoff({ ...base, afterAsk: true }), 'never ask twice in a row');
});

// ---------- ORCA 1.1: themes, teams, conversation ----------

test('themes: five, old names migrate, system follows the OS', () => {
  assert.deepEqual(THEMES.map((t) => t.id), ['midnight', 'graphite', 'abyss', 'nebula', 'daylight']);
  assert.equal(migrateTheme('dark'), 'midnight');
  assert.equal(migrateTheme('light'), 'daylight');
  assert.equal(migrateTheme('abyss'), 'abyss');
  assert.equal(migrateTheme('bogus'), 'system');
  assert.equal(resolveTheme('system', true), 'daylight');
  assert.equal(resolveTheme('system', false), 'midnight');
  assert.equal(resolveTheme('nebula', true), 'nebula');
});

const teamNode = { id: 'creative', label: 'Creative', team: 3, members: ['a', 'b', 'c'], sessions: [] };

test('team basics: names, members, lead speaks for the role', () => {
  assert.ok(isTeam(teamNode));
  assert.ok(!isTeam({ team: 1 }) && !isTeam({}));
  assert.equal(teamSize({}), 1);
  assert.equal(memberName(teamNode, 0), 'Creative 1');
  assert.deepEqual(teamMembers(teamNode, ['c', 'a', 'x']), ['a', 'c'], 'lead first, only visible');
  assert.equal(activeSessionId(teamNode, ['c', 'a', 'b']), 'a', 'the lead');
  assert.equal(activeSessionId(teamNode, ['x', 'y']), 'y', 'no members left: newest session');
  assert.equal(activeSessionId({ label: 'Dev' }, ['x', 'y']), 'y');
  assert.equal(activeSessionId({ label: 'Dev' }, []), null);
  assert.deepEqual(memberOf(teamNode, 'b'), { index: 1, name: 'Creative 2', lead: false });
  assert.equal(memberOf(teamNode, 'zz'), null);
  assert.equal(memberOf({ label: 'Dev', members: ['a'] }, 'a'), null, 'not a team');
});

test('team prompt: lead coordinates and hands off, members post to the channel', () => {
  const lead = teamPrompt(teamNode, 0, '/p/.sandbox/nodes/creative/TEAM.md');
  assert.match(lead, /team of 3 Claude sessions: Creative 1, Creative 2, Creative 3/);
  assert.match(lead, /You are Creative 1, the team lead/);
  assert.match(lead, /Only you talk to other roles/);
  assert.match(lead, /## <YYYY-MM-DD HH:MM UTC> · from Creative 1/);
  const m = teamPrompt(teamNode, 2, '/p/TEAM.md');
  assert.match(m, /You are Creative 3; Creative 1 leads/);
  assert.match(m, /Do not write handoffs/);
  assert.match(m, /append to \/p\/TEAM.md/);
});

test('parseEntries: "· from" headings start entries, inner ## headings stay in the body, byte offsets', () => {
  const text = '## 2026-12-18 10:00 UTC · from Creative 1\n\nIdeas?\n\n## 2026-12-18 10:05 UTC · from Creative 2\n\n## Idea\nHabit garden ✓\n';
  const e = parseEntries(text);
  assert.equal(e.length, 2);
  assert.deepEqual([e[0].author, e[0].time, e[0].body], ['Creative 1', '2026-12-18 10:00 UTC', 'Ideas?']);
  assert.equal(e[1].body, '## Idea\nHabit garden ✓');
  assert.equal(e[0].offset, 0);
  assert.equal(e[1].offset, new TextEncoder().encode('## 2026-12-18 10:00 UTC · from Creative 1\n\nIdeas?\n\n').length);
  assert.equal(e[1].end, new TextEncoder().encode(text).length, 'end in bytes (✓ is 3 bytes)');
  assert.deepEqual(parseEntries(''), []);
  // older files without "· from": every ## starts a note; text before any heading is its own entry
  const old = parseEntries('loose\n## a\nx\n## b\ny');
  assert.deepEqual(old.map((x) => x.body), ['loose', 'x', 'y']);
});

test('parseStamp reads common heading times', () => {
  assert.equal(parseStamp('2026-12-18 10:05 UTC'), Date.UTC(2026, 11, 18, 10, 5));
  assert.equal(parseStamp('2026-12-18T10:05:30Z'), Date.UTC(2026, 11, 18, 10, 5, 30));
  assert.equal(parseStamp('2026-12-18 12:05 +02:00'), Date.UTC(2026, 11, 18, 10, 5));
  assert.equal(parseStamp('2026-12-18 9:05 +0200'), Date.UTC(2026, 11, 18, 7, 5));
  assert.equal(parseStamp('2026-12-18 10:05'), Date.UTC(2026, 11, 18, 10, 5), 'no zone = UTC (agents use date -u)');
  assert.equal(parseStamp('yesterday'), null);
  assert.equal(parseStamp(''), null);
});

test('teamDue: lead woken by anyone, members only by the lead or you, own posts never echoed', () => {
  const entries = parseEntries(
    '## t · from Creative 1\nTasks\n## t · from Creative 2\nDone A\n## t · from Creative 3\nDone B\n',
  );
  // lead has read nothing yet → wakes for 2 and 3, not its own post
  const lead = teamDue(entries, 0, teamNode, 0);
  assert.ok(lead.due);
  assert.deepEqual(lead.entries.map((e) => e.author), ['Creative 2', 'Creative 3']);
  // member 2 from start: lead's post wakes it; it gets 3's post as context; not its own
  const m2 = teamDue(entries, 0, teamNode, 1);
  assert.ok(m2.due);
  assert.deepEqual(m2.entries.map((e) => e.author), ['Creative 1', 'Creative 3']);
  // member 2 after the lead's post: only a peer's post → no wake
  const m2later = teamDue(entries, entries[1].offset, teamNode, 1);
  assert.ok(!m2later.due);
  // you can wake anyone
  const you = parseEntries('## t · from you (written in ORCA)\nHi team\n');
  assert.ok(teamDue(you, 0, teamNode, 2).due);
  assert.ok(!teamDue(entries, 9999, teamNode, 0).due);
});

test('team messages', () => {
  const e = parseEntries('## 10:00 · from Creative 1\nDo X\n');
  const msg = teamDeliveryMessage('Creative 2', e);
  assert.match(msg, /New posts in your team channel, Creative 2/);
  assert.match(msg, /### Creative 1 \(10:00\)\n\nDo X/);
  assert.match(askTeamPostMessage('Creative 2', '/p/TEAM.md'), /append to \/p\/TEAM.md an entry starting "## <YYYY-MM-DD HH:MM UTC> · from Creative 2"/);
  const lead = askLeadMessage('Creative 1', '/p/TEAM.md', [{ toLabel: 'Dev', path: '/p/h.md' }]);
  assert.match(lead, /post the next tasks/);
  assert.match(lead, /write the handoff for "Dev" \(append to \/p\/h.md\)/);
  assert.match(askLeadMessage('Test 1', '/p/TEAM.md', []), /summarise the result/);
});

test('conversationItems: ordered by when ORCA saw them, heading time within one read', () => {
  const conv = {
    links: [{ id: 'product->creative', from: 'product', to: 'creative', text: '## 2026-12-18 10:10 UTC · from Product 1\nBuild a habit app\n', delivered: 999 }],
    teams: [
      { nodeId: 'creative', text: '## 2026-12-18 10:20 UTC · from Creative 1\nIdeas?\n## sometime · from Creative 2\nA garden\n' },
      { nodeId: 'product', text: '## 2026-12-18 10:00 UTC · from Product 2\nProblem: people forget water\n' },
    ],
  };
  const label = (id) => id[0].toUpperCase() + id.slice(1);
  // first read: all seen at once → heading times decide, unknown times last
  const once = conversationItems(conv, label, () => 1000);
  assert.deepEqual(once.map((i) => i.author), ['Product 2', 'Product 1', 'Creative 1', 'Creative 2']);
  assert.equal(once[1].kind, 'handoff');
  assert.equal(once[1].toLabel, 'Creative');
  assert.ok(once[1].delivered);
  assert.equal(once[0].roleLabel, 'Product');
  // a post seen later comes later even if its heading claims an earlier (wrong-zone) time
  const later = conversationItems(conv, label, (key) => (key.startsWith('t:product') ? 2000 : 1000));
  assert.equal(later.at(-1).author, 'Product 2');
  // no seen times at all: heading times
  assert.equal(conversationItems(conv, label)[0].author, 'Product 2');
  assert.equal(conversationItems(null, label).length, 0);
});

test('lead model applies to the team lead only', () => {
  const n = { label: 'Dev', team: 2, model: 'sonnet', leadModel: 'opus', agents: [] };
  assert.deepEqual(nodeLaunchArgs(n, 0), ['--model', 'opus']);
  assert.deepEqual(nodeLaunchArgs(n, 1), ['--model', 'sonnet']);
  assert.deepEqual(nodeLaunchArgs(n), ['--model', 'sonnet']);
  assert.deepEqual(nodeLaunchArgs({ ...n, team: 1 }, 0), ['--model', 'sonnet'], 'not a team');
  assert.deepEqual(nodeLaunchArgs({ ...n, leadModel: null }, 0), ['--model', 'sonnet']);
});

test('miniMarkdown escapes HTML and renders bold, code, headings, bullets', () => {
  assert.equal(miniMarkdown('<script>x</script>'), '&lt;script&gt;x&lt;/script&gt;');
  assert.equal(miniMarkdown('**What I did:** `npm test`'), '<b>What I did:</b> <code>npm test</code>');
  assert.equal(miniMarkdown('## Plan'), '<b class="h">Plan</b>');
  assert.equal(miniMarkdown('- one\n  * two'), '• one\n  • two');
  assert.equal(miniMarkdown('a "q" & b'), 'a &quot;q&quot; &amp; b');
  assert.equal(miniMarkdown(null), '');
});

test('linkGeometry: a reverse pair is drawn side by side', () => {
  const a = { x: 0, y: 0, w: 100, h: 40 }, b = { x: 300, y: 0, w: 100, h: 40 };
  const ab = linkGeometry(a, b, 0, 7), ba = linkGeometry(b, a, 0, 7);
  assert.equal(ab.start.y, 27, 'A→B shifted to one side');
  assert.equal(ba.start.y, 13, 'B→A to the other');
  assert.equal(linkGeometry(a, b, 0).start.y, 20, 'single link stays centred');
});

test('every append instruction steers agents away from shell heredocs (they hit permission prompts)', () => {
  const team = { id: 'creative', label: 'Creative', team: 2, members: ['a', 'b'] };
  for (const text of [
    teamPrompt(team, 0, '/p/TEAM.md'),
    teamPrompt(team, 1, '/p/TEAM.md'),
    handoffInfo('Dev', [{ toLabel: 'Test', path: '/p/h.md' }], []),
    askHandoffMessage('Dev', 'Test', '/p/h.md'),
    askTeamPostMessage('Creative 2', '/p/TEAM.md'),
    askLeadMessage('Creative 1', '/p/TEAM.md', []),
  ])
    assert.match(text, /never with a shell heredoc/);
  assert.ok(!/heredoc/.test(handoffInfo('Test', [], [{ fromLabel: 'Dev' }])), 'nothing to append, no hint');
});

test('auto-delivery never types into a session Claude Code marks as waiting (permission prompt)', () => {
  const links = [{ id: 'a->b', from: 'a', to: 'b', unread: 1, auto: true }];
  const ctx = (status) => ({
    nodes: new Map([['b', { id: 'b', sessions: [{ id: 's' }] }]]),
    tabOf: () => ({ started: true, exited: false }),
    liveOf: () => ({ status }),
    sending: {},
    blocked: () => false,
    inFlight: new Set(),
  });
  assert.equal(autoDeliverLinks(links, ctx('idle')).length, 1);
  assert.equal(autoDeliverLinks(links, ctx('waiting')).length, 0);
  assert.equal(autoDeliverLinks(links, ctx('busy')).length, 0);
});

// ---------- ORCA 1.2 ----------
test('notes and posts must be brief and point to .md files', () => {
  const team = { id: 'c', label: 'Creative', team: 2, members: ['a', 'b'] };
  for (const text of [
    teamPrompt(team, 0, '/p/TEAM.md'),
    teamPrompt(team, 1, '/p/TEAM.md'),
    handoffInfo('Dev', [{ toLabel: 'Test', path: '/p/h.md' }], []),
    askHandoffMessage('Dev', 'Test', '/p/h.md'),
    askTeamPostMessage('Creative 2', '/p/TEAM.md'),
    askLeadMessage('Creative 1', '/p/TEAM.md', []),
  ]) {
    assert.ok(text.includes(BRIEF_HOW));
    assert.match(text, /about 10 lines/);
    assert.match(text, /\.md file/);
  }
});

test('budget left is said when asking for a note', () => {
  assert.equal(budgetLeftLine({ limit: 80_000, used: 62_000 }), 'You have about 18k tokens left today — be brief.');
  assert.equal(budgetLeftLine({ limit: 50_000, used: 70_000 }), 'You have about 0 tokens left today — be brief.');
  assert.equal(budgetLeftLine({ limit: 0 }), '');
  assert.equal(budgetLeftLine(null), '');
  const left = budgetLeftLine({ limit: 80_000, used: 62_000 });
  assert.ok(askHandoffMessage('Dev', 'Test', '/p/h.md', left).startsWith(left));
  assert.ok(askTeamPostMessage('C2', '/p/T.md', left).startsWith(left));
  assert.ok(askLeadMessage('C1', '/p/T.md', [], left).startsWith(left));
});

test('long notes are clipped on delivery with a pointer to the file', () => {
  const short = 'a\nb';
  assert.deepEqual(clipNote(short), { text: 'a\nb', clipped: false });
  const long = Array.from({ length: 55 }, (_, i) => `line ${i + 1}`).join('\n');
  const c = clipNote(long, '/p/h.md');
  assert.ok(c.clipped);
  assert.match(c.text, /line 40\n\n\[… 15 more lines — the full note is in \/p\/h\.md/);
  assert.ok(!c.text.includes('line 41'));
  assert.ok(isLongNote(long) && !isLongNote(short));
  assert.equal(NOTE_MAX_LINES, 40);
  // delivery messages use it
  assert.match(deliveryMessage('Test', [{ fromLabel: 'Dev', text: long, path: '/p/h.md' }]), /15 more lines/);
  assert.match(teamDeliveryMessage('C2', [{ author: 'C1', time: '', body: long }], '/p/T.md'), /full note is in \/p\/T\.md/);
});

test('copied / dropped file URIs become paths', () => {
  assert.deepEqual(uriListToPaths('file:///home/u/a%20b.png\r\nfile:///tmp/x.txt\n'), ['/home/u/a b.png', '/tmp/x.txt']);
  assert.deepEqual(uriListToPaths('# comment\nfile:///a'), ['/a']);
  assert.equal(uriListToPaths('hello world'), null);
  assert.equal(uriListToPaths('file:///a\nhttp://b'), null, 'mixed text stays text');
  assert.equal(uriListToPaths(''), null);
});

test('attachText quotes only when needed', () => {
  assert.equal(attachText(['/home/u/shot.png']), '/home/u/shot.png ');
  assert.equal(attachText(['/a b/c.png', '/d.txt']), "'/a b/c.png' /d.txt ");
  assert.equal(attachText(["/it's.png"]), "'/it'\\''s.png' ");
  assert.equal(attachText([]), '');
});

test('lane cards and lane order', () => {
  assert.equal(cardTitle('\n## **Pick: B** (meds)\nmore'), 'Pick: B (meds)');
  assert.equal(cardTitle('- `PRODUCT.md` written'), 'PRODUCT.md written');
  assert.equal(cardTitle('x'.repeat(200)).length, 90);
  assert.equal(cardTitle(''), '');
  assert.deepEqual(laneOrder(['p', 'c'], [{ from: 'c', to: 'd' }, { role: 'x' }]), ['p', 'c', 'd', 'x']);
});

test('conversation: time never goes backwards inside one file; agents get the exact heading format', () => {
  const conv = { links: [], teams: [{ nodeId: 'p', text: '## 2026-12-18 19:20 UTC · from A\nx\n## 2026-12-18 09:00 · from B\ny\n' }] };
  const items = conversationItems(conv, (x) => x, () => 1);
  assert.deepEqual(items.map((i) => i.author), ['A', 'B']);
  assert.equal(items[1].stamp, Date.UTC(2026, 11, 18, 19, 20), 'clamped to the entry before it');
  assert.match(askHandoffMessage('Dev', 'Test', '/p'), /## <YYYY-MM-DD HH:MM UTC> · from Dev/);
  assert.match(teamPrompt({ label: 'C', team: 2, members: [] }, 1, '/t'), /## <YYYY-MM-DD HH:MM UTC> · from C 2/);
});

test('protocol messages carry the current UTC time', () => {
  const d = new Date(Date.UTC(2026, 11, 19, 0, 7));
  assert.equal(utcStamp(d), '2026-12-19 00:07 UTC');
  assert.match(withNow('hi', d), /^hi\n\n\(Time now: 2026-12-19 00:07 UTC/);
});

// ---------- right-angled link routing ----------
const orth = (pts) => pts.every((p, i) => i === 0 || p.x === pts[i - 1].x || p.y === pts[i - 1].y);
const cuts = (pts, r) =>
  pts.slice(1).some((b, i) => {
    const a = pts[i];
    if (a.y === b.y) return a.y > r.y && a.y < r.y + r.h && Math.max(a.x, b.x) > r.x && Math.min(a.x, b.x) < r.x + r.w;
    return a.x > r.x && a.x < r.x + r.w && Math.max(a.y, b.y) > r.y && Math.min(a.y, b.y) < r.y + r.h;
  });

test('router: a clear line between two windows in a row is straight', () => {
  const r = routeLinks({ a: { x: 0, y: 0, w: 200, h: 40 }, b: { x: 400, y: 0, w: 200, h: 40 } }, [{ id: 'ab', from: 'a', to: 'b' }]);
  assert.deepEqual(r.ab.pts, [{ x: 200, y: 20 }, { x: 400, y: 20 }]);
  assert.equal(r.ab.angle, 0);
  assert.deepEqual(r.ab.mid, { x: 300, y: 20 });
});

test('router: goes around a window in the way, right angles only', () => {
  const rects = { a: { x: 0, y: 0, w: 200, h: 40 }, b: { x: 700, y: 0, w: 200, h: 40 }, c: { x: 300, y: -80, w: 260, h: 200 } };
  const r = routeLinks(rects, [{ id: 'ab', from: 'a', to: 'b' }]);
  assert.ok(orth(r.ab.pts), 'only horizontal and vertical segments');
  assert.ok(!cuts(r.ab.pts, rects.c), 'never through the window in between');
  assert.ok(r.ab.pts.length <= 6, 'few bends');
  assert.match(r.ab.d, /^M[\d.-]+ [\d.-]+ (L[\d.-]+ [\d.-]+ Q[\d. -]+ )*L[\d.-]+ [\d.-]+$/);
});

test('router: a pair of opposite links get separate tracks', () => {
  const rects = { a: { x: 0, y: 0, w: 200, h: 120 }, b: { x: 500, y: 300, w: 200, h: 120 } };
  const r = routeLinks(rects, [{ id: 'ab', from: 'a', to: 'b' }, { id: 'ba', from: 'b', to: 'a' }]);
  const segs = (pts) => pts.slice(1).map((b, i) => [pts[i], b]);
  for (const [a1, b1] of segs(r.ab.pts))
    for (const [a2, b2] of segs(r.ba.pts)) {
      const sameH = a1.y === b1.y && a2.y === b2.y && a1.y === a2.y;
      const sameV = a1.x === b1.x && a2.x === b2.x && a1.x === a2.x;
      if (sameH) assert.ok(Math.min(Math.max(a1.x, b1.x), Math.max(a2.x, b2.x)) - Math.max(Math.min(a1.x, b1.x), Math.min(a2.x, b2.x)) <= 4, 'no shared horizontal run');
      if (sameV) assert.ok(Math.min(Math.max(a1.y, b1.y), Math.max(a2.y, b2.y)) - Math.max(Math.min(a1.y, b1.y), Math.min(a2.y, b2.y)) <= 4, 'no shared vertical run');
    }
  assert.ok(orth(r.ab.pts) && orth(r.ba.pts));
});

test('router: fast enough to re-route while dragging', () => {
  const rects = {};
  const links = [];
  for (let i = 0; i < 8; i++) rects[`n${i}`] = { x: (i % 4) * 520, y: Math.floor(i / 4) * 460, w: i % 2 ? 260 : 460, h: i % 2 ? 40 : 330 };
  for (let i = 0; i < 7; i++) links.push({ id: `l${i}`, from: `n${i}`, to: `n${i + 1}` });
  links.push({ id: 'back', from: 'n7', to: 'n0' });
  const t0 = performance.now();
  const r = routeLinks(rects, links);
  const ms = performance.now() - t0;
  assert.equal(Object.keys(r).length, 8);
  for (const l of links) for (const [id, box] of Object.entries(rects)) if (id !== l.from && id !== l.to) assert.ok(!cuts(r[l.id].pts, box), `${l.id} avoids ${id}`);
  assert.ok(ms < 250, `routing took ${ms.toFixed(0)} ms`);
});

test('path helpers', () => {
  assert.deepEqual(simplifyPath([{ x: 0, y: 0 }, { x: 0, y: 0 }, { x: 5, y: 0 }, { x: 9, y: 0 }, { x: 9, y: 4 }]), [{ x: 0, y: 0 }, { x: 9, y: 0 }, { x: 9, y: 4 }]);
  assert.equal(roundedPath([{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 50 }]), 'M0 0 L90 0 Q100 0 100 10 L100 50');
  assert.deepEqual(midOfPath([{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }]), { x: 10, y: 0 });
});

// ---------- ORCA 1.3.1 fixes ----------
test('every agent prompt says to write files with the file tools, not the shell', () => {
  const team = { id: 'd', label: 'Dev', team: 2, members: ['a', 'b'] };
  for (const t of [teamPrompt(team, 0, '/T'), teamPrompt(team, 1, '/T'), handoffInfo('Test', [], [{ fromLabel: 'Dev' }]), handoffInfo('Dev', [{ toLabel: 'Test', path: '/h' }], [])])
    assert.ok(t.includes(FILES_HOW));
  assert.match(FILES_HOW, /Write and Edit tools/);
  assert.match(FILES_HOW, /python/);
});

test('reopening a finished team: only posts since auto-talk started (and yours) are delivered', () => {
  const text = '## t · from Creative 2\nAck, done.\n## t · from you (written in ORCA)\nNew brief\n## t · from Creative 2\nNew idea\n';
  const all = parseEntries(text);
  const base = all[2].offset; // auto-talk started after "you"'s post
  const d = deliverableEntries(all, base);
  assert.deepEqual(d.map((e) => e.author), ['you (written in ORCA)', 'Creative 2']);
  assert.equal(deliverableEntries(all, 0).length, 3, 'no mark: everything');
  // the lead (Creative 1) is not woken by the old ack alone
  const onlyOld = deliverableEntries(parseEntries('## t · from Creative 2\nAck\n'), 999);
  assert.ok(!teamDue(onlyOld, 0, { label: 'Creative', team: 2, members: ['a', 'b'] }, 0).due);
});

test('conversation items carry whether ORCA saw them arrive live', () => {
  const conv = { links: [], teams: [{ nodeId: 'dev', text: '## 2026-12-19 17:33 UTC · from Test\nAPPROVED\n' }] };
  const [it] = conversationItems(conv, (x) => x, () => 5, () => true);
  assert.equal(it.live, true);
  assert.equal(conversationItems(conv, (x) => x)[0].live, false);
});

// ---------- 1.4 ----------
import { optArgs, cleanSplit, fillPanes, splitForDrop, paneCount, resetLabel, untilLabel } from '../src/lib/logic.js';

test('chat box options become CLI args; the default mode comes from Settings', () => {
  assert.deepEqual(optArgs({}, 'default'), []);
  assert.deepEqual(optArgs({}, 'auto'), ['--permission-mode', 'auto']);
  assert.deepEqual(optArgs({ model: 'haiku', effort: 'low', mode: 'plan' }, 'auto'), ['--model', 'haiku', '--effort', 'low', '--permission-mode', 'plan']);
  assert.deepEqual(optArgs({ mode: 'default' }, 'auto'), [], 'a chat set back to Ask stays Ask');
});

test('split: saved state is cleaned; panes are filled', () => {
  assert.deepEqual(cleanSplit(null), { layout: 'one', panes: [null], active: 0 });
  assert.deepEqual(cleanSplit({ layout: 'grid', panes: ['a', 3], active: 9 }), { layout: 'grid', panes: ['a', null, null, null], active: 3 });
  assert.equal(paneCount('rows'), 2);
  assert.deepEqual(fillPanes(['b'], 2, 'a', ['a', 'b', 'c']), ['a', 'b']);
  assert.deepEqual(fillPanes([], 4, 'a', ['a', 'c']), ['a', 'c', null, null]);
});

test('split: dropping a tab on an edge', () => {
  assert.deepEqual(splitForDrop(null, 'a', 'b', 'right'), { layout: 'cols', panes: ['a', 'b'], active: 1 });
  assert.deepEqual(splitForDrop(null, 'a', 'b', 'top'), { layout: 'rows', panes: ['b', 'a'], active: 0 });
  assert.deepEqual(splitForDrop(null, null, 'b', 'left'), { layout: 'cols', panes: ['b', null], active: 0 });
  assert.deepEqual(splitForDrop({ layout: 'cols', panes: ['a', 'b'] }, 'a', 'c', 'bottom'), { layout: 'grid', panes: ['a', 'b', 'c', null], active: 2 });
  assert.deepEqual(splitForDrop({ layout: 'rows', panes: ['a', 'b'] }, 'a', 'c', 'right'), { layout: 'grid', panes: ['a', 'c', 'b', null], active: 1 });
  assert.deepEqual(splitForDrop({ layout: 'grid', panes: ['a', 'b', 'c', 'd'] }, 'a', 'e', 'right'), { layout: 'grid', panes: ['a', 'e', 'c', 'd'], active: 1 });
  assert.deepEqual(splitForDrop({ layout: 'cols', panes: ['a', 'b'] }, 'a', 'b', 'bottom').panes, ['a', null, 'b', null], 'moving a shown one');
});

test('reset labels', () => {
  const now = new Date(2026, 11, 20, 10, 0).getTime();
  const at = new Date(2026, 11, 20, 14, 5).getTime() / 1000;
  assert.equal(resetLabel(at, now), '14:05');
  assert.equal(untilLabel(at, now), 'in 4h 5m');
  assert.match(resetLabel(at + 86400, now), /\w+ 14:05/);
});

// ---------- 1.5: New chat (no project) ----------
import { looseChatArgs, recentFolders, folderNeedsOk, tildePath, optArgs as optArgs15, shortcutFor as shortcutFor15 } from '../src/lib/logic.js';

test('looseChatArgs: new session id, optional name / instructions, then the picked options', () => {
  assert.deepEqual(looseChatArgs('S'), ['--session-id', 'S']);
  assert.deepEqual(
    looseChatArgs('S', { name: ' Tax ', system: ' Be brief ', opts: { model: 'haiku', effort: 'low', mode: 'plan', addDirs: ['/a', '/b'] } }),
    ['--session-id', 'S', '--name', 'Tax', '--append-system-prompt', 'Be brief', '--model', 'haiku', '--effort', 'low', '--permission-mode', 'plan', '--add-dir', '/a', '--add-dir', '/b'],
  );
  assert.deepEqual(looseChatArgs('S', { name: '  ', system: '' }, 'acceptEdits'), ['--session-id', 'S', '--permission-mode', 'acceptEdits']);
});

test('optArgs keeps extra folders on restart', () => {
  assert.deepEqual(optArgs15({ addDirs: ['/x', ''] }), ['--add-dir', '/x']);
});

test('recentFolders: saved first, then newest sessions, then home; no duplicates, capped', () => {
  const hist = [
    { cwd: '/p/old', mtime: 1 },
    { cwd: '/p/new/', mtime: 9 },
    { cwd: '/saved', mtime: 5 },
    { cwd: null, mtime: 10 },
  ];
  assert.deepEqual(recentFolders(['/saved'], hist, '/home/u'), ['/saved', '/p/new', '/p/old', '/home/u']);
  assert.equal(recentFolders([], hist, '/home/u', 2).length, 2);
});

test('folderNeedsOk: only folders that are neither home, a project, nor okayed before', () => {
  assert.equal(folderNeedsOk('/home/u', '/home/u', []), false);
  assert.equal(folderNeedsOk('/proj/sub', '/home/u', ['/proj']), false);
  assert.equal(folderNeedsOk('/tmp/x', '/home/u', ['/proj']), true);
  assert.equal(folderNeedsOk('/tmp/x/', '/home/u', [], ['/tmp/x']), false);
  assert.equal(folderNeedsOk('/home/u/docs', '/home/u', []), true, 'inside home is still asked (home itself only)');
});

test('tildePath and the New chat shortcut', () => {
  assert.equal(tildePath('/home/u/a', '/home/u'), '~/a');
  assert.equal(tildePath('/home/user2', '/home/u'), '/home/user2');
  assert.equal(shortcutFor15({ ctrlKey: true, shiftKey: true, altKey: false, code: 'KeyN' }), 'newchat');
});

// ---------- 1.6 ----------
import { greeting, paceOf, setupItems, FIVE_H } from '../src/lib/logic.js';

test('greeting by hour', () => {
  assert.equal(greeting(8), 'Morning thoughts');
  assert.equal(greeting(14), 'Afternoon thoughts');
  assert.equal(greeting(20), 'Evening thoughts');
  assert.equal(greeting(2), 'Late-night thoughts');
});

test('paceOf: tick position and on / ahead / under pace', () => {
  const now = 1_000_000_000_000;
  const resets = (now + FIVE_H / 2) / 1000; // halfway through the window
  assert.equal(paceOf(0.5, resets, FIVE_H, now).tag, 'on');
  assert.equal(paceOf(0.9, resets, FIVE_H, now).tag, 'ahead');
  assert.equal(paceOf(0.1, resets, FIVE_H, now).tag, 'under');
  assert.ok(Math.abs(paceOf(0.5, resets, FIVE_H, now).elapsed - 0.5) < 1e-9);
  assert.equal(paceOf(0.5, (now - 1) / 1000, FIVE_H, now), null, 'window over');
  assert.equal(paceOf(null, resets, FIVE_H, now), null);
});

test('setupItems: falls back without Claude\'s list; Auto only when supported', () => {
  const s = setupItems([], '');
  assert.ok(s.models.length >= 4 && s.modelLabel === 'Default');
  const m = [{ value: 'default', displayName: 'Opus 5.5', supportedEffortLevels: ['low', 'high'], supportsAutoMode: false }];
  const t = setupItems(m, '');
  assert.deepEqual(t.efforts.map((e) => e.value), ['', 'low', 'high']);
  assert.ok(!t.modes.some((x) => x.value === 'auto'));
  assert.equal(t.modelLabel, 'Opus 5.5');
});

// ---------- 1.7 ----------
import { groupChats, shownChats } from '../src/lib/logic.js';

test('groupChats by folder: newest group first, home labelled, filter on title/folder', () => {
  const now = new Date(2026, 11, 22, 15).getTime();
  const h = (id, cwd, ageH, title = id) => ({ id, cwd, title, mtime: now - ageH * 3600_000 });
  const chats = [h('a', '/home/u', 5), h('b', '/p/x', 1), h('c', '/home/u', 2), h('d', null, 9)];
  const g = groupChats(chats, 'folder', { home: '/home/u', now });
  assert.deepEqual(g.map((x) => x.label), ['x', '~ (home)', 'No folder']);
  assert.deepEqual(g[1].items.map((x) => x.id), ['c', 'a'], 'newest first inside a group');
  assert.deepEqual(groupChats(chats, 'folder', { home: '/home/u', now, query: 'X' }).map((x) => x.label), ['x'], 'folder name matches');
  assert.equal(groupChats(chats, 'folder', { home: '/home/u', now, query: 'zzz' }).length, 0);
});

test('groupChats by date: Today / Yesterday / This week / Older', () => {
  const now = new Date(2026, 11, 22, 15).getTime();
  const day = (n) => now - n * 86400_000;
  const chats = [{ id: 't', mtime: now - 3600_000 }, { id: 'y', mtime: day(1) }, { id: 'w', mtime: day(4) }, { id: 'o', mtime: day(20) }];
  assert.deepEqual(groupChats(chats, 'date', { now }).map((g) => g.label), ['Today', 'Yesterday', 'This week', 'Older']);
});

test('shownChats caps a long group until it is expanded', () => {
  const items = Array.from({ length: 12 }, (_, i) => i);
  assert.equal(shownChats(items, false).length, 8);
  assert.equal(shownChats(items, true).length, 12);
});

// ---------- 1.8 ----------
import { modelChoices, backgroundAgents, providerModels, PROVIDER_PRESETS } from '../src/lib/logic.js';

test('modelChoices uses the live list, maps default to "", and keeps a saved value that is no longer listed', () => {
  const live = [{ value: 'default', displayName: 'Default (Opus)' }, { value: 'sonnet', displayName: 'Sonnet' }];
  assert.deepEqual(modelChoices(live), [{ value: '', label: 'Default (Opus)' }, { value: 'sonnet', label: 'Sonnet' }]);
  assert.ok(modelChoices(live, 'old-model').some((m) => m.value === 'old-model'));
  assert.deepEqual(modelChoices(live, '', { withDefault: false }).map((m) => m.value), ['sonnet']);
  assert.equal(modelChoices([]).find((m) => m.value === 'opus')?.label, 'Opus', 'falls back to the built-in list');
});

test('backgroundAgents keeps only background sessions, newest first', () => {
  const live = [{ pid: 1, kind: 'interactive' }, { pid: 2, kind: 'background', startedAt: 5 }, { pid: 3, kind: 'background', startedAt: 9 }];
  assert.deepEqual(backgroundAgents(live).map((l) => l.pid), [3, 2]);
  assert.deepEqual(backgroundAgents(null), []);
});

test('provider presets are complete and provider models carry no auto mode', () => {
  for (const p of PROVIDER_PRESETS) assert.ok(p.kind && p.name && 'baseUrl' in p);
  assert.ok(PROVIDER_PRESETS.some((p) => p.kind === 'ollama' && p.baseUrl === 'http://localhost:11434'));
  const m = providerModels({ models: ['a', 'b'] });
  assert.deepEqual(m.map((x) => x.value), ['a', 'b']);
  assert.equal(m[0].supportsAutoMode, false);
  assert.deepEqual(providerModels(null), []);
});

import { versionOf, isNewer } from '../src/lib/logic.js';
test('claude version compare: numeric per part, unknown is never "newer"', () => {
  assert.equal(versionOf('2.1.355 (Claude Code)'), '2.1.355');
  assert.equal(versionOf(''), '');
  assert.ok(isNewer('2.1.355', '2.1.353'));
  assert.ok(isNewer('2.1.1000', '2.1.999'), 'numbers, not text');
  assert.ok(isNewer('2.2.0', '2.1.999'));
  assert.ok(!isNewer('2.1.355', '2.1.355 (Claude Code)'));
  assert.ok(!isNewer('2.1.3', '2.1.355'));
  assert.ok(!isNewer('', '2.1.3') && !isNewer('2.1.3', ''));
});

// ---------- 1.9 ----------
import { resolveLook, lookColour, patchLook } from '../src/lib/logic.js';
test('resolveLook: nearest theme and colour win; a theme hides colours set further out', () => {
  const chat = { accent: null, theme: 'abyss' };
  const project = { accent: '#ff0000', theme: 'nebula' };
  assert.deepEqual(resolveLook([null, project]), { theme: 'nebula', accent: '#ff0000' });
  assert.deepEqual(resolveLook([chat, project]), { theme: 'abyss', accent: null }, 'the theme brings its own colour');
  assert.deepEqual(resolveLook([{ accent: '#00ff00' }, project]), { theme: 'nebula', accent: '#00ff00' }, 'only a colour: the project theme stays');
  assert.deepEqual(resolveLook([{ theme: 'gone' }, null]), { theme: null, accent: null }, 'unknown theme ignored');
});
test('lookColour and patchLook', () => {
  assert.equal(lookColour({ theme: 'abyss', accent: null }), '#2dd4bf');
  assert.equal(lookColour({ theme: 'abyss', accent: '#123456' }), '#123456');
  assert.match(lookColour({ theme: null, accent: null }), /^var\(/);
  let l = patchLook({}, 's:1', { theme: 'abyss' });
  l = patchLook(l, 's:1', { accent: '#111111' });
  assert.deepEqual(l, { 's:1': { theme: 'abyss', accent: '#111111' } });
  assert.deepEqual(patchLook(l, 's:1', { theme: null, accent: null }), {}, 'empty entries are dropped');
});
