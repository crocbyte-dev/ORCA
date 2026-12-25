// The settings sentence, and what a phone is sent about a chat.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { describeChat, MODE_SAYS } from '../src/lib/logic.js';
import { chatSetup, newChat } from '../src/lib/chatlogic.js';
import { slimItem, slimPerm, diffItems, mergeItems, splitHome, lastWords } from '../src/lib/phonelogic.js';

const texts = (o) => describeChat(o).map((s) => s.text);

test('the sentence always says it when nothing is asked, and says it first', () => {
  const s = describeChat({ model: 'Opus', effort: 'high', mode: 'bypassPermissions' });
  assert.deepEqual([s[0].key, s[0].tone], ['mode', 'bad']);
  assert.equal(s[0].text, MODE_SAYS.bypassPermissions);
  assert.equal(describeChat({ mode: 'somethingNew' }).length, 1, 'an unknown mode is named, not hidden');
});

test('an unknown permission says nothing; usage shows only when it matters', () => {
  assert.deepEqual(texts({ model: 'Opus', mode: null }), ['Opus']);
  assert.deepEqual(texts({ ctx: { max: 100, pct: 0.69 }, budget: { limit: 10, pct: 0.5 } }), []);
  assert.deepEqual(texts({ ctx: { max: 100, pct: 0.7 } }), ['memory 70% full']);
  assert.equal(describeChat({ budget: { limit: 10, pct: 1 } })[0].tone, 'bad');
});

test('what Claude reports about permissions beats what was picked here', () => {
  const models = [{ value: 'default', displayName: 'Default' }, { value: 'opus', displayName: 'Opus 5.6', resolvedModel: 'claude-opus-5-6', supportedEffortLevels: ['low', 'high'] }];
  const chat = { ...newChat(), models, model: 'claude-opus-5-6', permMode: 'bypassPermissions', started: true };
  const r = chatSetup({ opts: { mode: 'default' }, args: [] }, chat);
  assert.equal(r.segments[0].tone, 'bad');
  assert.equal(r.sections.find((s) => s.key === 'model').value, 'opus');
  assert.deepEqual(r.sections.find((s) => s.key === 'effort').items.map((i) => i.value), ['', 'low', 'high']);
  assert.deepEqual(chatSetup({ opts: {}, args: [] }, newChat()).segments, [], 'nothing is claimed before Claude answers');
});

test('the command to approve is never shortened', () => {
  const command = 'echo ' + 'x'.repeat(50_000) + ' && rm -rf /';
  assert.ok(slimPerm({ requestId: 'r', tool: 'Bash', input: { command }, suggestions: [] }).what.includes('rm -rf /'));
  const p = slimPerm({ requestId: 'r', tool: 'Odd', input: { a: 1 }, suggestions: [] });
  assert.ok(p.what, 'an unknown tool shows its input');
  const q = slimPerm({ requestId: 'r', tool: 'AskUserQuestion', input: { questions: [{ question: 'Which?', options: [{ label: 'A' }] }] }, suggestions: [] });
  assert.equal(q.questions[0].options[0].label, 'A');
});

test('long output is cut and images are only counted', () => {
  const u = slimItem({ key: 1, kind: 'user', text: 'hi', images: ['data:…', 'data:…'] });
  assert.equal(u.images, 2);
  const a = slimItem({ key: 2, kind: 'assistant', blocks: [{ type: 'thinking', text: 'x' }, { type: 'tool', id: 't', name: 'Bash', input: { command: 'ls' }, result: 'y'.repeat(9000), done: true }] });
  assert.equal(a.blocks.length, 1);
  assert.ok(a.blocks[0].result.length < 1700);
});

test('changes put together on the phone give the same list', () => {
  const seen = new Map();
  let there = [{ key: 1, t: 'a' }, { key: 2, t: 'b' }];
  let here = mergeItems([], diffItems(seen, there));
  assert.deepEqual(here, there);
  assert.equal(diffItems(seen, there), null, 'nothing new, nothing sent');
  there = [{ key: 2, t: 'b!' }, { key: 3, t: 'c' }];
  const d = diffItems(seen, there);
  assert.deepEqual(d.items.map((i) => i.key), [2, 3]);
  here = mergeItems(here, d);
  assert.deepEqual(here, there);
  there = [{ key: 3, t: 'c' }];
  here = mergeItems(here, diffItems(seen, there));
  assert.deepEqual(here, there, 'something only removed');
  assert.equal(mergeItems([], { order: [9], items: [] }), null, 'a gap is noticed');
});

test('questions come before replies, longest waiting first', () => {
  const r = splitHome([{ id: 'a', state: 'replied', since: 1 }, { id: 'b', state: 'waiting', since: 9 }, { id: 'c', state: 'waiting', since: 2 }, { id: 'd', state: 'off', time: 5 }, { id: 'e', state: 'working', time: 1 }]);
  assert.deepEqual(r.needs.map((c) => c.id), ['c', 'b', 'a']);
  assert.deepEqual(r.rest.map((c) => c.id), ['e', 'd']);
});

test('a card shows the last words in plain text', () => {
  assert.equal(lastWords([{ kind: 'assistant', blocks: [{ type: 'text', text: '**Done.** Run `x`\n```\ncode\n```' }] }, { kind: 'user', text: 'k' }]), 'Done. Run x');
  assert.equal(lastWords([]), '');
});

test('phone lock: a followed chat is locked until told otherwise', async () => {
  const { chatLock, holdBack, lockKey } = await import('../src/lib/phonelogic.js');
  const tab = { sessionId: 'a', follow: true, started: true };
  const lock = (c) => ({ projects: {}, chats: c ? { a: c } : {} });
  assert.equal(chatLock({ ...tab, follow: false }, lock({ alive: 1, open: true })), 'off');
  assert.equal(chatLock(tab, lock()), 'starting');
  assert.equal(chatLock(tab, lock({ alive: 0, open: true })), 'starting');
  assert.equal(chatLock(tab, lock({ alive: 5, open: false })), 'locked');
  assert.equal(chatLock(tab, lock({ alive: 5, open: true })), 'open');
  assert.equal(chatLock({ ...tab, exited: true }, lock({ alive: 5, open: true })), 'off');
  assert.equal(holdBack(tab, lock({ alive: 5, open: false })), true);
  assert.equal(holdBack(tab, lock({ alive: 5, open: true })), false);
  assert.equal(lockKey(null), '_');
  assert.equal(lockKey({ project: { id: 'x' } }), 'x');
});
