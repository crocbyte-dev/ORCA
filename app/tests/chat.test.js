// Chat view logic: stream-json events → chat items, and the lines Yeacrew sends back.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  newChat, applyEvent, fromHistory, addOwnMessage, ownMessage, toolSummary, toolDiff, resultText, userLine, permLine,
  answerLine, interruptLine, alwaysLabel, filesNote, isImagePath, unwrapPaste,
} from '../src/lib/chatlogic.js';

const asst = (id, content) => ({ type: 'assistant', message: { id, model: 'claude-haiku-5-5', content } });

test('a turn: own message, streaming text, tool call + result, final text, result', () => {
  const c = newChat();
  applyEvent(c, { type: 'system', subtype: 'init', model: 'claude-opus-5-5', session_id: 's1' });
  assert.equal(c.model, 'claude-opus-5-5');
  addOwnMessage(c, 'run ls');
  assert.ok(c.busy);
  applyEvent(c, { type: 'stream_event', event: { type: 'message_start', message: { id: 'm1' } } });
  applyEvent(c, { type: 'stream_event', event: { type: 'content_block_start', index: 0, content_block: { type: 'text' } } });
  applyEvent(c, { type: 'stream_event', event: { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'Listing' } } });
  applyEvent(c, { type: 'stream_event', event: { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: ' files.' } } });
  assert.equal(c.live.blocks[0].text, 'Listing files.');
  applyEvent(c, asst('m1', [{ type: 'text', text: 'Listing files.' }]));
  applyEvent(c, { type: 'stream_event', event: { type: 'content_block_stop', index: 0 } });
  applyEvent(c, asst('m1', [{ type: 'tool_use', id: 't1', name: 'Bash', input: { command: 'ls' } }]));
  assert.equal(c.items.length, 2, 'one user + one assistant (blocks merged by message id)');
  assert.equal(c.items[1].blocks.length, 2);
  applyEvent(c, { type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't1', content: 'a.txt\nb.txt' }] } });
  const tool = c.items[1].blocks[1];
  assert.deepEqual([tool.done, tool.result, tool.isError], [true, 'a.txt\nb.txt', false]);
  applyEvent(c, asst('m2', [{ type: 'text', text: 'done' }]));
  assert.equal(applyEvent(c, { type: 'result', subtype: 'success', usage: { output_tokens: 5 } }), 'done');
  assert.ok(!c.busy);
  assert.equal(c.items.at(-1).blocks[0].text, 'done');
  assert.equal(c.live, null);
});

test('permission requests queue up and are answered with control responses', () => {
  const c = newChat();
  const hint = applyEvent(c, {
    type: 'control_request',
    request_id: 'r1',
    request: {
      subtype: 'can_use_tool', tool_name: 'Bash', input: { command: 'touch x' }, description: 'make x',
      permission_suggestions: [{ type: 'addRules', rules: [{ toolName: 'Bash', ruleContent: 'touch x' }], behavior: 'allow', destination: 'localSettings' }, { type: 'setMode', mode: 'acceptEdits' }],
    },
  });
  assert.equal(hint, 'perm');
  const p = c.perms[0];
  assert.equal(alwaysLabel(p), 'Bash(touch x)');
  const allow = JSON.parse(permLine(p, 'allow'));
  assert.deepEqual(allow, { type: 'control_response', response: { subtype: 'success', request_id: 'r1', response: { behavior: 'allow', updatedInput: { command: 'touch x' } } } });
  const always = JSON.parse(permLine(p, 'always')).response.response;
  assert.equal(always.updatedPermissions.length, 1, 'only the rule, not the mode change');
  const deny = JSON.parse(permLine(p, 'deny', 'use the gradle task')).response.response;
  assert.deepEqual(deny, { behavior: 'deny', message: 'use the gradle task' });
  assert.match(JSON.parse(permLine(p, 'deny')).response.response.message, /denied/);
  const ans = JSON.parse(answerLine({ requestId: 'q', input: { questions: [] } }, { 'Pick?': 'A' })).response.response;
  assert.deepEqual(ans.updatedInput.answers, { 'Pick?': 'A' });
});

test('history: tool results attach to their calls; meta plumbing and empty turns skipped', () => {
  const c = fromHistory(newChat(), [
    { type: 'user', message: { role: 'user', content: 'Fix the ring' } },
    asst('m1', [{ type: 'thinking', thinking: '' }]),
    asst('m1', [{ type: 'tool_use', id: 't1', name: 'Edit', input: { file_path: '/a.kt', old_string: 'a', new_string: 'b\nc' } }]),
    { type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't1', content: [{ type: 'text', text: 'ok' }], is_error: false }] } },
    { type: 'user', message: { role: 'user', content: '<command-name>/clear</command-name>' } },
    asst('m2', [{ type: 'text', text: '   ' }]),
    { type: 'user', message: { role: 'user', content: 'Handoff notes for you ("Dev") from other nodes in this project:\n\n…\n\n(Time now: 2026-12-19 00:07 UTC — use it in "## …" headings.)' } },
  ]);
  assert.deepEqual(c.items.map((i) => i.kind), ['user', 'assistant', 'user']);
  const tool = c.items[1].blocks.find((b) => b.type === 'tool');
  assert.deepEqual([tool.result, tool.done], ['ok', true]);
  assert.equal(c.items[2].yeacrew.title, 'Handoff delivered');
  assert.ok(!c.items[2].yeacrew.body.includes('Time now'), 'the time line is hidden');
});

test('queued messages and stop', () => {
  const c = newChat();
  addOwnMessage(c, 'one');
  addOwnMessage(c, 'two');
  assert.equal(c.queued, 1);
  assert.ok(c.items[1].queued);
  applyEvent(c, { type: 'result', subtype: 'success' });
  assert.ok(c.busy, 'still busy with the queued message');
  assert.ok(!c.items[1].queued);
  applyEvent(c, { type: 'result', subtype: 'error_during_execution', is_error: true });
  assert.ok(!c.busy);
  assert.equal(c.items.at(-1).text, 'Stopped.');
});

test('rate limit window is kept', () => {
  const c = newChat();
  applyEvent(c, { type: 'rate_limit_event', rate_limit_info: { unifiedWindows: { five_hour: { utilization: 0.85, resetsAt: 9 } } } });
  assert.deepEqual(c.rate, { util5h: 0.85, resetsAt: 9, util7d: null, resets7d: null });
});

test('yeacrew messages are recognised', () => {
  assert.equal(ownMessage('Budget check: 50% of today').title, 'Budget check');
  assert.equal(ownMessage('New posts in your team channel, Dev 2:').title, 'Team posts delivered');
  assert.equal(ownMessage('You have about 18k tokens left today — be brief. Please write a handoff note for "Test"').title, 'Asked for a handoff');
  assert.equal(ownMessage('Dev 1: what\'s next for your team?').title, 'Team check');
  assert.equal(ownMessage('fix the bug please'), null);
});

test('tool summaries and diffs', () => {
  assert.equal(toolSummary('Bash', { command: './gradlew build' }), './gradlew build');
  assert.equal(toolSummary('Read', { file_path: '/a.md', offset: 40 }), '/a.md (from line 40)');
  assert.equal(toolSummary('Grep', { pattern: 'foo', path: 'src' }), 'foo  in src');
  assert.equal(toolSummary('TodoWrite', { todos: [1, 2] }), '2 to-dos');
  assert.equal(toolSummary('Task', { subagent_type: 'searcher', description: 'find x' }), 'searcher: find x');
  assert.equal(toolSummary('WebSearch', { query: 'compose' }), 'compose');
  const d = toolDiff('Edit', { old_string: 'a', new_string: 'b\nc' });
  assert.deepEqual(d.lines, [{ t: '-', s: 'a' }, { t: '+', s: 'b' }, { t: '+', s: 'c' }]);
  assert.deepEqual([d.added, d.removed, d.more], [2, 1, 0]);
  assert.equal(toolDiff('Write', { content: Array(100).fill('x').join('\n') }).more, 40);
  assert.equal(toolDiff('Bash', {}), null);
  assert.match(resultText('x'.repeat(7000)), /1000 more characters/);
  assert.equal(resultText([{ type: 'text', text: 'a' }, { type: 'image' }]), 'a\n[image]');
});

test('lines Yeacrew sends', () => {
  const u = JSON.parse(userLine('hi', [{ mediaType: 'image/png', data: 'AAA' }]));
  assert.deepEqual(u.message.content, [{ type: 'image', source: { type: 'base64', media_type: 'image/png', data: 'AAA' } }, { type: 'text', text: 'hi' }]);
  assert.ok(!userLine('a\nb').includes('\n'), 'one JSON line');
  assert.deepEqual(JSON.parse(interruptLine('i1')), { type: 'control_request', request_id: 'i1', request: { subtype: 'interrupt' } });
  assert.equal(filesNote([]), '');
  assert.match(filesNote(['/a.md']), /Attached files.*\n- \/a\.md/);
  assert.ok(isImagePath('/x/Shot.PNG') && !isImagePath('/x/a.md'));
});

test('messages typed into a terminal earlier lose their <pasted_content> wrapper', () => {
  assert.equal(unwrapPaste('<pasted_content id="4c66">\nNew posts in your team channel, Dev 1:\nhi\n</pasted_content id="4c66">'), 'New posts in your team channel, Dev 1:\nhi');
  assert.equal(unwrapPaste('plain'), 'plain');
  const c = fromHistory(newChat(), [{ type: 'user', message: { role: 'user', content: '\n\n<pasted_content id="84bd">\nHandoff notes for you ("Dev") from other nodes\n</pasted_content id="84bd">' } }]);
  assert.equal(c.items[0].yeacrew.title, 'Handoff delivered');
});
