import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FACES, FACE_IDS, faceFor, resolveFace, moodOf, lettersOf } from '../src/lib/faces.js';
import { ACCENTS, THEMES, FONTS, fontOf, accentShade, contrast, modernAccent, isDark, resolveLook } from '../src/lib/logic.js';

test('a role gets the character of its job, and keeps it', () => {
  assert.equal(faceFor('Tests'), 'inspector');
  assert.equal(faceFor('Main'), 'robot');
  assert.equal(faceFor('UI Design'), 'artist');
  assert.equal(faceFor('docs'), 'writer');
  assert.equal(faceFor('Dev'), 'builder');
  assert.equal(faceFor('Zyx'), faceFor('Zyx'));
  assert.ok(FACE_IDS.includes(faceFor('Zyx')));
  assert.equal(faceFor(''), 'robot');
});

test('saved characters: a known one, an own picture, anything else falls back', () => {
  assert.deepEqual(resolveFace('cat', 'Dev'), { id: 'cat' });
  assert.deepEqual(resolveFace(null, 'Dev'), { id: 'builder' });
  assert.deepEqual(resolveFace('dragon', 'Dev'), { id: 'builder' });
  const png = 'data:image/png;base64,iVBORw0KGgo=';
  assert.deepEqual(resolveFace(png, 'Dev'), { src: png });
  assert.deepEqual(resolveFace('data:image/svg+xml;base64,PHN2Zz4=', 'Dev'), { id: 'builder' });
  assert.deepEqual(resolveFace('https://example.com/a.png', 'Dev'), { id: 'builder' });
});

test('every character has every part', () => {
  for (const f of Object.values(FACES)) for (const k of ['name', 'job', 'body', 'eyes', 'shut', 'front']) assert.ok(f[k], k);
});

test('status to mood, and letters', () => {
  assert.equal(moodOf('busy'), 'working');
  assert.equal(moodOf('waiting'), 'need');
  assert.equal(moodOf('attention'), 'need');
  assert.equal(moodOf('idle'), 'idle');
  assert.equal(moodOf('off'), 'off');
  assert.equal(lettersOf('UI design'), 'UD');
  assert.equal(lettersOf(''), 'C');
});

test('project colours stay readable on every theme, also old and custom ones', () => {
  for (const t of THEMES)
    for (const c of [...ACCENTS, '#a78bfa', '#ffff00', '#000080'])
      assert.ok(contrast(accentShade(c, isDark(t.id)), t.swatch[0]) >= 3, `${c} on ${t.id}: ${contrast(accentShade(c, isDark(t.id)), t.swatch[0])}`);
  for (const c of ACCENTS) assert.equal(modernAccent(c), c);
});

test('fonts: known ids, unknown falls back to the first', () => {
  assert.equal(new Set(FONTS.map((f) => f.id)).size, FONTS.length);
  assert.equal(fontOf('nope'), FONTS[0]);
  assert.equal(fontOf('inter').id, 'inter');
});

test('a character does not change a look', () => {
  assert.deepEqual(resolveLook([{ face: 'cat' }, { accent: ACCENTS[1] }]), resolveLook([null, { accent: ACCENTS[1] }]));
});
