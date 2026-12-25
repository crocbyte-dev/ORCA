// Yeacrew 1.4 chat logic: control answers, replay ids (edit), suggestions, / and @ menus, file paths.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  newChat, applyEvent, fromHistory, addOwnMessage, contextOf, slashQuery, filterCommands, mentionAt, filterFiles,
  suggestReplies, editPoint, itemText, filePathOf, modelLine, modeLine, effortLine, initLine,
} from '../src/lib/chatlogic.js';

test('initialize answer fills models, commands (minus hidden ones) and the mode', () => {
  const c = newChat();
  const hint = applyEvent(c, { type: 'control_response', response: { subtype: 'success', request_id: 'init-1', response: { models: [{ value: 'opus' }], commands: [{ name: 'compact' }, { name: 'clear' }, { name: 'exit' }], current_permission_mode: 'acceptEdits' } } });
  assert.equal(hint, 'init-done');
  assert.deepEqual(c.models, [{ value: 'opus' }]);
  assert.deepEqual(c.commands.map((x) => x.name), ['compact']);
  assert.equal(c.permMode, 'acceptEdits');
});

test('model / mode answers, status events and errors', () => {
  const c = newChat();
  applyEvent(c, { type: 'control_response', response: { subtype: 'success', request_id: 'model-2', response: { model: 'claude-sonnet-5-5' } } });
  assert.equal(c.model, 'claude-sonnet-5-5');
  applyEvent(c, { type: 'system', subtype: 'status', permissionMode: 'plan' });
  assert.equal(c.permMode, 'plan');
  applyEvent(c, { type: 'control_response', response: { subtype: 'error', request_id: 'mode-3', error: 'nope' } });
  assert.match(c.items.at(-1).text, /nope/);
  applyEvent(c, { type: 'control_response', response: { subtype: 'error', request_id: 'ctx-4', error: 'x' } });
  assert.equal(c.items.length, 1, 'context errors stay quiet');
});

test('control lines carry their kind in the id', () => {
  assert.match(JSON.parse(initLine()).request_id, /^init-/);
  assert.deepEqual(JSON.parse(modelLine('haiku')).request, { subtype: 'set_model', model: 'haiku' });
  assert.deepEqual(JSON.parse(modeLine('auto')).request, { subtype: 'set_permission_mode', mode: 'auto' });
  assert.deepEqual(JSON.parse(effortLine('')).request.settings, { effortLevel: null });
});

test('context usage → meter numbers without free space', () => {
  const x = contextOf({ totalTokens: 26000, maxTokens: 1e6, isAutoCompactEnabled: true, autoCompactThreshold: 967000, categories: [{ name: 'System prompt', tokens: 2800 }, { name: 'Free space', tokens: 9e5 }, { name: 'Autocompact buffer', tokens: 33000 }] });
  assert.equal(x.pct, 0.026);
  assert.equal(x.compactAt, 967000);
  assert.deepEqual(x.cats, [{ name: 'System prompt', tokens: 2800 }]);
  assert.equal(contextOf({}), null);
});

test('rate event keeps the 5h and weekly windows', () => {
  const c = newChat();
  assert.equal(applyEvent(c, { type: 'rate_limit_event', rate_limit_info: { unifiedWindows: { five_hour: { utilization: 0.48, resetsAt: 10 }, seven_day: { utilization: 0.41, resetsAt: 20 } } } }), 'rate');
  assert.deepEqual(c.rate, { util5h: 0.48, resetsAt: 10, util7d: 0.41, resets7d: 20 });
});

test('edit: own messages get their transcript id from the replay; parent = the line before', () => {
  const c = newChat();
  fromHistory(c, [
    { type: 'user', uuid: 'u1', parentUuid: null, message: { role: 'user', content: 'first' } },
    { type: 'assistant', uuid: 'a1', message: { id: 'm1', content: [{ type: 'text', text: 'one' }] } },
  ]);
  assert.equal(editPoint(c.items[0]), null, 'the first message starts the conversation');
  assert.equal(c.lastUuid, 'a1');
  addOwnMessage(c, 'second');
  assert.equal(editPoint(c.items.at(-1)), null, 'not yet confirmed');
  applyEvent(c, { type: 'user', isReplay: true, uuid: 'u2', message: { role: 'user', content: [{ type: 'text', text: 'second' }] } });
  const own = c.items.at(-1);
  assert.equal(own.uuid, 'u2');
  assert.equal(editPoint(own), 'a1');
  applyEvent(c, { type: 'assistant', uuid: 'a2', message: { id: 'm2', content: [{ type: 'text', text: 'two' }] } });
  assert.equal(c.lastUuid, 'a2');
  assert.equal(c.items.filter((i) => i.kind === 'user').length, 2, 'the replay does not add a second bubble');
});

test('history keeps parentUuid for editing; subagent lines are skipped live', () => {
  const c = newChat();
  fromHistory(c, [{ type: 'user', uuid: 'u5', parentUuid: 'x4', message: { role: 'user', content: 'hey' } }]);
  assert.equal(editPoint(c.items[0]), 'x4');
  applyEvent(c, { type: 'user', parent_tool_use_id: 't1', message: { role: 'user', content: 'inner' } });
  assert.equal(c.items.length, 1);
});

test('TodoWrite updates the to-do list; prompt_suggestion is kept and cleared on send', () => {
  const c = newChat();
  applyEvent(c, { type: 'assistant', message: { id: 'm', content: [{ type: 'tool_use', id: 't', name: 'TodoWrite', input: { todos: [{ content: 'a', status: 'pending' }] } }] } });
  assert.equal(c.todos.length, 1);
  applyEvent(c, { type: 'prompt_suggestion', suggestion: ' run the tests ' });
  assert.equal(c.suggestion, 'run the tests');
  addOwnMessage(c, 'x');
  assert.equal(c.suggestion, '');
});

test('slash and @ menus', () => {
  assert.equal(slashQuery('/com'), 'com');
  assert.equal(slashQuery('/'), '');
  assert.equal(slashQuery('/compact now'), null);
  assert.equal(slashQuery('hi /x'), null);
  const cmds = [{ name: 'compact', description: '' }, { name: 'context', description: '' }, { name: 'review', description: 'compact review' }];
  assert.deepEqual(filterCommands(cmds, 'co').map((c) => c.name), ['compact', 'context'], 'short queries match names only');
  assert.deepEqual(filterCommands(cmds, 'compact').map((c) => c.name), ['compact', 'review']);
  assert.deepEqual(mentionAt('look at @src/Ap', 15), { start: 8, q: 'src/ap' });
  assert.equal(mentionAt('mail me@x', 9), null);
  assert.deepEqual(filterFiles(['src/lib/App.svelte', 'App.svelte', 'docs/app-notes.md', 'x.js'], 'app'), ['App.svelte', 'docs/app-notes.md', 'src/lib/App.svelte']);
});

test('suggested replies: options, yes/no, nothing for statements', () => {
  const opts = suggestReplies('Two ways:\n\n1. Rewrite the parser\n2. Patch the lexer\n\nWhich one do you prefer?');
  assert.deepEqual(opts.map((o) => o.send), ['1', '2']);
  assert.deepEqual(suggestReplies('All set up.\n\nShould I start the build?').map((o) => o.label), ['Yes, go ahead', 'Not yet — wait']);
  assert.deepEqual(suggestReplies('Done. The tests pass.'), []);
  assert.equal(suggestReplies('Done.', 'Commit the change')[0].send, 'Commit the change');
});

test('item text and file paths', () => {
  assert.equal(itemText({ kind: 'assistant', blocks: [{ type: 'text', text: 'hi' }, { type: 'tool', name: 'Read', input: { file_path: '/a.md' } }] }), 'hi\nRead /a.md');
  assert.equal(filePathOf('/home/x/PLAN.md'), '/home/x/PLAN.md');
  assert.equal(filePathOf('file:///home/x/a%20b.pdf'), '/home/x/a b.pdf');
  assert.equal(filePathOf('/src/app.js:12'), '/src/app.js');
  assert.equal(filePathOf('https://x.com/a.md'), null);
  assert.equal(filePathOf('npm run build'), null);
});
