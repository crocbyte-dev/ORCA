// The agent characters: eight drawings, one per kind of job. Body in the project's colour, one prop each, so
// roles are told apart by shape and the screen needs no extra colours. 48 px grid. Pure data + lookup (tested).
const EYES = (y, a = 18, b = 30, r = 3) => `<circle class="ink" cx="${a}" cy="${y}" r="${r}"/><circle class="ink" cx="${b}" cy="${y}" r="${r}"/>`;
const SHUT = (y, a = 18, b = 30) => `<path class="st" d="M${a - 3.5} ${y + 0.5}q3.5 2.5 7 0M${b - 3.5} ${y + 0.5}q3.5 2.5 7 0"/>`;
const SMILE = '<path class="st" d="M21 34q3 2.5 6 0"/>';

/** id → { name, job, body (behind the eyes), eyes, shut (asleep), front (mouth, props over the eyes) } */
export const FACES = {
  robot: { name: 'Robot', job: 'leads', body: '<rect class="body" x="6" y="13" width="36" height="31" rx="13"/><path class="as" d="M24 13V7"/><circle class="ex" cx="24" cy="5" r="3.5"/>', eyes: EYES(27), shut: SHUT(27), front: SMILE },
  inspector: { name: 'Inspector', job: 'checks', body: '<circle class="body" cx="24" cy="26" r="19"/>', eyes: EYES(26, 17, 31), shut: SHUT(26, 17, 31), front: '<path class="st" d="M19 36h7"/><circle class="as" cx="31" cy="26" r="8"/><path class="as" d="M37 32l6 7"/>' },
  artist: { name: 'Artist', job: 'designs', body: '<path class="body" d="M24 9c12 0 19 9 19 20 0 10-8 15-19 15S5 39 5 29C5 18 12 9 24 9z"/><path class="ex" d="M7 17C8 8 19 4 29 6c8 1.5 13 6 12 11-9-4-24-4-34 0z"/><circle class="ex" cx="31" cy="4.5" r="2.2"/>', eyes: EYES(27), shut: SHUT(27), front: SMILE },
  writer: { name: 'Writer', job: 'writes', body: '<path class="body" d="M13 5h18l9 9v25a5 5 0 0 1-5 5H13a5 5 0 0 1-5-5V10a5 5 0 0 1 5-5z"/><path class="as" d="M31 5v9h9" style="stroke-width:2"/>', eyes: EYES(26, 17, 31, 2.5), shut: SHUT(25.5, 17, 31), front: '<g class="st" style="stroke-width:2.3"><circle cx="17" cy="26" r="6.5"/><circle cx="31" cy="26" r="6.5"/></g><path class="st" d="M21 38h6"/>' },
  cat: { name: 'Cat', job: 'explores', body: '<path class="body" d="M8 5l9 7a24 24 0 0 1 14 0l9-7 1.5 21C42 38 34 44 24 44S6 38 6.500 26z"/>', eyes: EYES(27), shut: SHUT(27), front: '<path class="st" d="M20 34q2 2.500 4 0q2 2.500 4 0"/><path class="as" d="M1.500 30h6M1.500 36l6-1.500M46.500 30h-6M46.500 36l-6-1.500" style="stroke-width:2"/>' },
  builder: { name: 'Builder', job: 'builds', body: '<rect class="body" x="7" y="15" width="34" height="29" rx="9"/><path class="ex" d="M9 17a15 13 0 0 1 30 0h3.500a2 2 0 0 1 0 4h-37a2 2 0 0 1 0-4z"/>', eyes: EYES(29), shut: SHUT(29), front: '<path class="st" d="M20 36q4 3 8 0"/>' },
  guard: { name: 'Guard', job: 'protects', body: '<path class="body" d="M24 4l18 6v14c0 11-8 17-18 21C14 41 6 35 6 24V10z"/>', eyes: EYES(24), shut: SHUT(24), front: '<path class="st" d="M13.500 17.500l6 2M34.500 17.500l-6 2M20.500 33h7"/>' },
  ghost: { name: 'Ghost', job: 'helps out', body: '<path class="body" d="M24 5c10 0 17 7 17 18v21l-5.700-4-5.700 4-5.600-4-5.600 4-5.700-4L7 44V23C7 12 14 5 24 5z"/>', eyes: '<ellipse class="ink" cx="18" cy="22" rx="2.800" ry="4"/><ellipse class="ink" cx="30" cy="22" rx="2.800" ry="4"/>', shut: SHUT(22), front: '<circle class="ink" cx="24" cy="31" r="2.200"/>' },
};
export const FACE_IDS = Object.keys(FACES);
/** Each character's own colour, where there is no project colour to wear (crews that have not started). */
export const FACE_COLOURS = { robot: '#9b8bee', inspector: '#edb04c', artist: '#e889b4', writer: '#e58d71', cat: '#4fb8a5', builder: '#e8a33a', guard: '#6f9fe8', ghost: '#a99cc4' };

// what a role's name says about its job; first match wins
const JOBS = [
  ['inspector', /\b(tests?|testing|tester|qa|verif\w*|check\w*|review\w*)\b/],
  ['guard', /\b(secur\w*|guards?|audit\w*|safety|admin)\b/],
  ['artist', /\b(design\w*|ui|ux|art|artist|style|brand\w*|creative|visual\w*|graphics?|video|animat\w*)\b/],
  ['writer', /\b(docs?|document\w*|writ\w*|notes?|content|copy|blog|scripts?|readme|thesis|paper)\b/],
  ['cat', /\b(research\w*|explor\w*|analy\w*|study|scout\w*|find\w*|data|ideas?)\b/],
  ['builder', /\b(build\w*|dev|develop\w*|cod(e|er|ing)|engineer\w*|backend|frontend|android|ios|release\w*|ship|publish\w*)\b/],
  ['robot', /\b(main|lead\w*|plan\w*|manag\w*|orchestrat\w*|boss|core)\b/],
  ['ghost', /\b(help\w*|assist\w*|misc|support)\b/],
];

/** The character a role gets when you have not picked one. Unknown names get a steady one of their own. */
export function faceFor(label = '') {
  const t = String(label).toLowerCase().replace(/[_-]+/g, ' ');
  const job = JOBS.find(([, rx]) => rx.test(t));
  if (job) return job[0];
  if (!t.trim()) return 'robot';
  return FACE_IDS[[...t].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7) % FACE_IDS.length];
}

/** What is saved for a role ('cat', or an own picture as a data: image) → { id } or { src }. Anything else is ignored. */
export function resolveFace(saved, label = '') {
  if (typeof saved === 'string' && /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(saved)) return { src: saved };
  return { id: FACES[saved] ? saved : faceFor(label) };
}

/** Role / session status → what the character does: 'working' | 'need' | 'idle' | 'off'. */
export const moodOf = (st) => (st === 'working' || st === 'busy' ? 'working' : ['waiting', 'replied', 'attention', 'asking'].includes(st) ? 'need' : st === 'idle' ? 'idle' : 'off');

/** One or two letters for the "Letters" setting. */
export const lettersOf = (label = '') => String(label).split(/[\s_-]+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase() || 'C';
