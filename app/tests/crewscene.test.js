import test from 'node:test';
import assert from 'node:assert/strict';
import { seats, startJobs, step, phase, flight, DONE, FLY } from '../src/lib/crewscene.js';

test('the desk always has a crew and nobody sits outside it', () => {
  for (const w of [200, 460, 900, 1400, 4000]) {
    const s = seats(w);
    assert.ok(s.length >= 3 && s.length <= 9);
    assert.ok(s.every((p) => p.x > 0 && p.x < w));
  }
});

test('a job is worked on, ticked off, passed on and lands with someone else', () => {
  const jobs = startJobs(5, 0, () => 0);
  const [j] = jobs;
  const { at, work } = j;
  assert.equal(phase(j, 10), 'work');
  assert.equal(phase(j, work + 1), 'done');
  step(jobs, 5, work + DONE + 1, () => 0);
  assert.notEqual(j.to, null);
  const to = j.to;
  assert.ok(flight(j, work + DONE + 1 + FLY / 2) > 0.4);
  step(jobs, 5, work + DONE + 1 + FLY + 1, () => 0);
  assert.equal(j.at, to);
  assert.notEqual(j.at, at);
  assert.equal(j.to, null);
});

test('over a long time nobody ever holds two jobs and every seat exists', () => {
  let s = 7;
  const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
  for (const n of [3, 5, 9]) {
    const jobs = startJobs(n, 0, rnd);
    for (let t = 0; t < 600000; t += 50) {
      step(jobs, n, t, rnd);
      const held = jobs.flatMap((j) => (j.to === null ? [j.at] : [j.at, j.to]));
      assert.equal(new Set(held).size, held.length);
      assert.ok(held.every((i) => i >= 0 && i < n));
    }
  }
});
