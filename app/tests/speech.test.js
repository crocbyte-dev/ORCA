import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cleanSpeech, insertSpoken, clock } from '../src/lib/speech.js';

test('sounds that are not words go, with their commas', () => {
  assert.equal(cleanSpeech('Um, I want to, uh, change the colour.'), 'I want to, change the colour.');
  assert.equal(cleanSpeech('Hmm. So let us start.'), 'So let us start.');
  assert.equal(cleanSpeech('make it bigger hmmm and uhh blue'), 'Make it bigger and blue');
  assert.equal(cleanSpeech('It works. Uh, but it is slow.'), 'It works. But it is slow.');
  assert.equal(cleanSpeech('That is all, um.'), 'That is all.');
  assert.equal(cleanSpeech('Uh.'), '');
});

test('repeated words and restarts', () => {
  assert.equal(cleanSpeech('I I think the the button is wrong'), 'I think the button is wrong');
  assert.equal(cleanSpeech('I want, I want to add a page'), 'I want to add a page');
  assert.equal(cleanSpeech('It is very very good, no no, really'), 'It is very very good, no no, really');
});

test('real words stay', () => {
  for (const t of ['The umbrella is in the summer house.', 'Her error was in the hummus.', "I'm here, aren't I?", 'Use the er-diagram and the UH-60.', 'Version 1.12 of the app'])
    assert.equal(cleanSpeech(t), t);
  assert.equal(cleanSpeech('Ich komme um fünf und er ist nicht da, äh, vielleicht.'), 'Ich komme um fünf und er ist nicht da, vielleicht.');
  assert.equal(cleanSpeech('Um, hello', false), 'Um, hello', 'tidy off = untouched');
});

test('spoken text lands at the cursor with the right spaces', () => {
  assert.deepEqual(insertSpoken('', 'Hello.'), { text: 'Hello.', pos: 6 });
  assert.deepEqual(insertSpoken('Hello.', 'More.'), { text: 'Hello. More.', pos: 12 });
  assert.deepEqual(insertSpoken('fix now', 'the bug', 4), { text: 'fix the bug now', pos: 12 });
  assert.equal(clock(65), '1:05');
});
