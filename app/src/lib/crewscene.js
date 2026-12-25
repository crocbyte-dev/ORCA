// The crew at work under Home's message box: who sits where and what they do at a given moment. Pure and tested;
// CrewScene.svelte only draws it. A job travels along the desk: someone works on it, ticks it off and passes a
// note to the next one, as the roles in a project do.

export const LOOKS = ['hat', 'glasses', 'plain', 'headset', 'robot'];
export const COLOURS = ['#8d80d8', '#d97b5f', '#4ba594'];
const SPACE = 150; // wanted room per person
const WORK = [4200, 7200]; // how long a job stays with one person
export const DONE = 900; // the tick shows
export const FLY = 1100; // the note is in the air

/** Seats for a desk this wide: always at least 3, at most 9, evenly spread. */
export function seats(width) {
  const n = Math.max(3, Math.min(9, Math.floor(width / SPACE)));
  return Array.from({ length: n }, (_, i) => ({ x: (width * (i + 0.5)) / n, look: LOOKS[i % LOOKS.length], colour: COLOURS[i % COLOURS.length], beat: 210 + ((i * 53) % 90) }));
}

/** One job more for every four people, never two on one person. */
export function startJobs(n, now, rnd = Math.random) {
  const count = Math.max(1, Math.floor(n / 4));
  return Array.from({ length: count }, (_, k) => ({ at: Math.floor((k * n) / count), to: null, since: now, work: WORK[0] + rnd() * (WORK[1] - WORK[0]) }));
}

/** 'work' → 'done' → 'fly' */
export function phase(job, now) {
  const t = now - job.since;
  return t < job.work ? 'work' : t < job.work + DONE ? 'done' : 'fly';
}

/** Move the jobs on; picks the next person (a near one, not busy) when a note takes off. */
export function step(jobs, n, now, rnd = Math.random) {
  for (const j of jobs) {
    const p = phase(j, now);
    if (p === 'fly' && j.to === null) {
      const taken = new Set(jobs.flatMap((o) => [o.at, o.to]));
      const free = [-2, -1, 1, 2].map((d) => j.at + d).filter((i) => i >= 0 && i < n && !taken.has(i));
      if (!free.length) {
        Object.assign(j, { since: now, work: WORK[0] }); // nobody free: carry on
        continue;
      }
      Object.assign(j, { to: free[Math.floor(rnd() * free.length) % free.length], since: now - j.work - DONE });
    } else if (j.to !== null && now - j.since >= j.work + DONE + FLY) {
      Object.assign(j, { at: j.to, to: null, since: now, work: WORK[0] + rnd() * (WORK[1] - WORK[0]) });
    }
  }
  return jobs;
}

/** How far the note is on its way (0–1), or null. */
export const flight = (job, now) => (job.to === null ? null : Math.min(1, Math.max(0, (now - job.since - job.work - DONE) / FLY)));

/** Eyes closed for a moment every few seconds, each person at another time. */
export const blinks = (i, now) => (now + i * 1370) % (4300 + i * 310) < 140;
