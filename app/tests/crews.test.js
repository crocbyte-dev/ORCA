import test from 'node:test';
import assert from 'node:assert/strict';
import * as K from '../src/lib/crews.js';

const crew = () => K.cleanCrew({ name: 'A', roles: [{ label: 'Lead', instructions: 'x' }, { label: 'Script', instructions: 'y' }, { label: 'Check', instructions: 'z' }], links: [{ from: 'Lead', to: 'Script' }, { from: 'Script', to: 'Check' }, { from: 'Check', to: 'Lead' }] });

test('every starter is a complete crew that survives cleaning unchanged', () => {
  for (const s of K.STARTERS) {
    const { id, ...c } = s;
    assert.deepEqual(K.cleanCrew(c), c, id);
    assert.equal(K.crewProblem(c), '', id);
    assert.deepEqual(K.lonely(c), [], id);
    assert.ok(K.flowOf(c).length >= 2, id);
    assert.ok(c.roles.every((r) => r.does && r.face), id);
  }
  assert.equal(new Set(K.STARTERS.map((s) => s.id)).size, K.STARTERS.length);
});

test('testers in the starter crew cannot write', () => {
  const a = K.STARTERS[0].roles.find((r) => r.label === 'Test').agents;
  assert.ok(a.length && !a[0].tools.includes('Write'));
});

test('a strange crew is cleaned, never trusted', () => {
  const c = K.cleanCrew({
    name: ' My\n crew ', mode: 'bypassPermissions', roles: [
      { label: 'Dev', instructions: 'a\r\nb', model: 'gpt', face: '<svg>', agents: [{ name: 'Bad Name', description: 'd', prompt: 'p' }, { name: 'ok', description: 'd', prompt: 'p', tools: ['Read', 'Nuke'], model: 'x' }, { name: 'odd', description: 'd', prompt: 'p', tools: ['Nuke'] }], skills: ['good', '../bad', 5, 'good'] },
      { label: 'dev' }, null,
    ],
    links: [{ from: 'dev', to: 'DEV 2' }, { from: 'Dev', to: 'Dev' }, { from: 'Dev', to: 'nobody' }, { from: 'Dev', to: 'dev 2' }],
  });
  assert.equal(c.name, 'My crew');
  assert.equal(c.mode, undefined);
  assert.deepEqual(c.roles.map((r) => r.label), ['Dev', 'dev 2', 'Role 3']);
  assert.deepEqual([c.roles[0].instructions, c.roles[0].model, c.roles[0].face], ['a\nb', '', 'builder']);
  assert.deepEqual(c.roles[0].agents.map((a) => [a.name, a.tools, a.model]), [['ok', ['Read'], 'inherit'], ['odd', ['Read'], 'inherit']], 'unknown tools never turn into all tools');
  assert.deepEqual(c.roles[0].skills, ['good']);
  assert.deepEqual(c.links, [{ from: 'Dev', to: 'dev 2' }]);
  for (const bad of [null, 5, {}, { roles: [] }, { roles: 'x' }]) assert.throws(() => K.cleanCrew(bad));
});

test('the flow follows the work from the lead and stops at the end', () => {
  assert.deepEqual(K.flowOf(crew()), ['Lead', 'Script', 'Check']);
  assert.deepEqual(K.flowOf({ roles: [{ label: 'A' }, { label: 'B' }], links: [] }), ['A']);
});

test('editing keeps the links right', () => {
  const c = crew();
  K.renameRole(c, 1, 'Writer');
  assert.deepEqual(K.flowOf(c), ['Lead', 'Writer', 'Check']);
  K.removeRole(c, 1);
  assert.deepEqual(c.links, [{ from: 'Check', to: 'Lead' }]);
  assert.deepEqual(K.lonely(c), ['Check']);
  K.toggleLink(c, 'Lead', 'Check');
  assert.deepEqual(K.lonely(c), []);
  K.toggleLink(c, 'Lead', 'Check');
  assert.equal(c.links.length, 1);
  K.addRole(c);
  K.addRole(c);
  assert.deepEqual(c.roles.slice(-2).map((r) => r.label), ['New role', 'New role 2']);
  assert.match(K.crewProblem(c), /New role has no instructions/);
  c.roles[1].label = 'lead';
  assert.match(K.crewProblem(c), /same name/);
});

test('the way of working is added once and taken off again', () => {
  const t = K.roleText({ instructions: ' Do it. ' }, 'alone', true);
  assert.match(t, /^Do it\.\n\nHow this crew works:/);
  assert.match(t, /You are the lead/);
  assert.doesNotMatch(K.roleText({ instructions: 'x' }, 'alone', false), /You are the lead/);
  assert.equal(K.ownText(t), 'Do it.');
  assert.equal(K.ownText(null), '');
});

test('a project becomes a crew and back into a file', () => {
  const project = { id: 'p1', name: 'LoadTune', nodes: [{ id: 'main', label: 'Main', model: null, agents: [] }, { id: 'dev', label: 'Dev', model: 'opus' }] };
  const c = K.crewFromProject(project, {
    texts: { main: K.roleText({ instructions: 'You plan. Really.' }, 'alone', true), dev: 'You build.' },
    links: [{ from: 'main', to: 'dev' }], faces: { dev: 'cat', main: 'data:image/png;base64,AAAA' },
    scopes: { android: { on: true, projects: [], roles: ['p1/dev'] }, all: { on: true, projects: ['p1'], roles: [] }, off: { on: false, projects: ['p1'] }, other: { on: true, projects: ['p2'], roles: [] } },
  });
  assert.deepEqual(c.roles.map((r) => [r.label, r.does, r.instructions, r.model, r.face]), [['Main', 'You plan.', 'You plan. Really.', '', 'robot'], ['Dev', 'You build.', 'You build.', 'opus', 'cat']]);
  assert.deepEqual(c.roles.map((r) => r.skills), [['all'], ['android', 'all']]);
  const f = K.readCrewFile(K.crewFile(c, { android: [{ path: 'SKILL.md', data: 'eA==', x: 1 }], stranger: [{ path: 'a', data: '' }] }));
  assert.deepEqual(f.crew, c);
  assert.deepEqual(f.packed, { android: [{ path: 'SKILL.md', data: 'eA==' }] }, 'only skills a role uses');
  for (const bad of ['', '{}', '[]', 'null', '{"roles":[]}']) assert.throws(() => K.readCrewFile(bad), /not a crew file/);
  assert.throws(() => K.readCrewFile('{"yeacrew":2,"roles":[]}'), /newer/);
});

test('personal things are found before a crew is given away', () => {
  const c = crew();
  c.roles[0].instructions = 'Work in /home/anna/projects/app, write to anna@mail.com';
  c.roles[1].instructions = 'Use E:\\Work\\x and key ghp_abcdefghijklmnop1234';
  const b = K.personalBits(c, '/home/anna');
  assert.deepEqual(b.map((x) => x.text), ['anna@mail.com', '/home/anna/projects/app', 'E:\\Work\\x', 'ghp_abcdefghijklmnop1234']);
  assert.deepEqual(K.personalBits(crew(), '/home/anna'), []);
});

test('ids for files', () => {
  assert.equal(K.crewId('Science shorts!'), 'science-shorts');
  assert.equal(K.crewId('Science shorts!', ['science-shorts', 'science-shorts-2']), 'science-shorts-3');
  assert.equal(K.crewId('ಕ'), 'crew');
});

test('new roles go below the ones already on the board', () => {
  assert.deepEqual(K.crewPositions(crew(), {}).map((p) => [p.x, p.y]), [[40, 60], [340, 60], [640, 60]]);
  assert.ok(K.crewPositions(crew(), { a: { x: 0, y: 500 } })[0].y > 600);
});

test('an agent becomes a role that keeps its limits', () => {
  const r = K.roleFromAgent({ title: 'focus-helper', description: 'Short answers', prompt: 'Be brief.', tools: 'Read, Grep', model: 'inherit' });
  assert.equal(r.label, 'Focus helper');
  assert.match(r.instructions, /^Be brief\.\n\nThis agent was made to use only these tools: Read, Grep/);
  assert.equal(r.model, '');
  assert.equal(K.roleFromAgent({ title: 'x1', description: 'd', prompt: 'p', tools: '', model: 'haiku' }).instructions, 'p');
});

test('where a skill is used, in words', () => {
  assert.equal(K.scopeLabel({ projects: [], roles: [] }), 'Everywhere');
  assert.equal(K.scopeLabel({ projects: ['a'], roles: [] }), 'Only in 1 project');
  assert.equal(K.scopeLabel({ projects: [], roles: ['a/b'] }, () => 'Script'), 'Only for Script');
  assert.equal(K.scopeLabel({ projects: ['a', 'b'], roles: ['c/d'] }), '2 projects, 1 role');
});

test('what a skill can do by itself comes first', () => {
  assert.deepEqual(K.cautions({ runs: [], programs: [] }), []);
  assert.deepEqual(K.cautions({ runs: ['ls'], programs: ['a.py', 'b.py'], allowed: 'Bash', hooks: true }).map((c) => c.bad), [true, true, true, false]);
});

test('rules can be added and taken away without touching the rest', () => {
  assert.equal(K.addRuleLine('', ' be  short '), '- be short\n');
  assert.equal(K.addRuleLine('- a\n', 'b'), '- a\n- b\n');
  assert.equal(K.addRuleLine('# Me\ntext', '- b'), '# Me\ntext\n\n- b\n');
  assert.deepEqual(K.ruleLines('# Me\n- a\n* b\n'), { items: ['a', 'b'], other: true });
  assert.equal(K.dropRuleLine('x\n- a\n- b\n', 'a'), 'x\n- b\n');
  assert.equal(K.dropRuleLine('a\n- b\n', 'a'), 'a\n- b\n', 'only list lines');
});

test('a newcomer gets a face nobody in the crew has', () => {
  assert.equal(K.freeFace('writer', ['robot']), 'writer');
  assert.notEqual(K.freeFace('writer', ['writer', 'robot']), 'writer');
  assert.ok(!['writer', 'robot'].includes(K.freeFace('writer', ['writer', 'robot'])));
});
