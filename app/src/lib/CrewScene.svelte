<script>
  // The logo's crew at a long desk, working (Settings › Home). A canvas strip at 20 frames a second, and only
  // while Home is on screen.
  import { seats, startJobs, step, phase, flight, blinks } from './crewscene.js';

  const H = 104; // height of the strip
  const DESK = 88;
  const INK = '#14151a';
  let canvas = $state(null);

  $effect(() => {
    if (!canvas) return;
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const ctx = canvas.getContext('2d');
    const box = (x, y, w, h, r, fill) => {
      ctx.beginPath();
      ctx.roundRect(x, y, w, h, r);
      ctx.fillStyle = fill;
      ctx.fill();
    };
    const line = (pts, colour, width) => {
      ctx.beginPath();
      pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
      ctx.strokeStyle = colour;
      ctx.lineWidth = width;
      ctx.stroke();
    };
    let w = 0, crew = [], jobs = [], raf = 0, last = 0;
    let col = {};
    function setup() {
      const cs = getComputedStyle(canvas);
      const v = (n, d) => cs.getPropertyValue(n).trim() || d;
      col = { bg: v('--bg', '#141416'), desk: v('--line-2', '#444'), lid: v('--fg', '#f1efe9'), mark: v('--bg', '#141416'), base: v('--muted', '#8b909c'), amber: '#f5ae2e' };
      const dpr = Math.min(2, devicePixelRatio || 1);
      const width = canvas.clientWidth;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(H * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.lineCap = ctx.lineJoin = 'round';
      if (width === w) return;
      w = width;
      const n = crew.length;
      crew = seats(w);
      if (crew.length !== n) jobs = startJobs(crew.length, performance.now());
    }

    function person(p, i, now) {
      const job = jobs.find((j) => j.at === i && j.to === null);
      const doing = still ? 'work' : job ? phase(job, now) : 'calm';
      const sends = jobs.find((j) => j.at === i && j.to !== null);
      const gets = jobs.find((j) => j.to === i);
      const typing = doing === 'work' && !still;
      const dy = typing ? Math.floor(now / p.beat) % 2 : 0;
      // eyes: on the screen while typing, after the note while it flies
      const note = sends ?? gets;
      const ex = note ? Math.sign(crew[note.at === i ? note.to : note.at].x - p.x) * 2.5 : typing ? (Math.floor(now / 700 + i) % 3) - 1 : 0;
      const ey = note ? -2 : typing ? 1 : 0;
      ctx.save();
      ctx.translate(p.x, dy);
      if (p.look === 'robot') {
        line([[0, 32], [0, 22]], col.base, 3);
        box(-4, 15, 8, 8, 4, col.amber);
      }
      box(-22, 30, 44, 56, p.look === 'robot' ? 9 : 16, p.colour);
      if (p.look === 'robot') {
        box(-17, 39, 34, 12, 4, INK);
        if (!blinks(i, now)) for (const d of [-1, 1]) box(d * 7 - 3 + ex, 43 + ey / 2, 6, 4, 1, col.amber);
      } else {
        for (const d of [-1, 1]) {
          if (p.look === 'glasses') box(d * 9.5 - 7.5, 39, 15, 12, 3.5, '#f1efe9');
          if (blinks(i, now)) line([[d * 9 - 3 + ex, 46], [d * 9 + 3 + ex, 46]], INK, 2);
          else box(d * 9 - 3.2 + ex, 42.300 + ey, 6.4, 6.4, 3.2, INK);
          if (p.look === 'glasses') {
            ctx.beginPath();
            ctx.roundRect(d * 9.5 - 7.5, 39, 15, 12, 3.5);
            ctx.strokeStyle = INK;
            ctx.lineWidth = 2;
            ctx.stroke();
          } else if (p.look !== 'hat') line([[d * 9 - 5, 38 - (note ? 2 : 0)], [d * 9 + 5, 37.5 - (note ? 2 : 0)]], INK, 2.4);
        }
      }
      if (p.look === 'hat') {
        ctx.beginPath();
        ctx.arc(0, 35, 21, Math.PI, 0);
        ctx.fillStyle = col.amber;
        ctx.fill();
        box(-27, 32, 54, 6, 3, col.amber);
      }
      if (p.look === 'headset') {
        ctx.beginPath();
        ctx.arc(0, 46, 24, Math.PI * 1.02, Math.PI * 1.98);
        ctx.strokeStyle = col.base;
        ctx.lineWidth = 3.5;
        ctx.stroke();
        for (const d of [-1, 1]) box(d * 24 - 4, 41, 8, 14, 4, col.base);
      }
      ctx.restore();
      // the laptop stands still on the desk, with a gap around it as in the logo
      box(p.x - 31, 55, 62, 34, 8, col.bg);
      box(p.x - 28, 58, 56, 29, 5, col.lid);
      line([[p.x - 6, 65], [p.x, 73], [p.x + 6, 65]], col.mark, 3.2);
      line([[p.x, 73], [p.x, 80]], col.mark, 3.2);
      if (doing === 'done') tick(p.x + 30, 24);
    }
    function tick(x, y) {
      box(x - 9, y - 9, 18, 18, 6, col.amber);
      line([[x - 4, y], [x - 1, y + 3.5], [x + 4.5, y - 3.5]], INK, 2.4);
    }
    function paper(j, now) {
      const f = flight(j, now);
      if (f === null || f >= 1) return;
      const e = f * f * (3 - 2 * f);
      const a = crew[j.at].x, b = crew[j.to].x;
      ctx.save();
      ctx.translate(a + (b - a) * e, 44 - Math.sin(f * Math.PI) * 32);
      ctx.rotate(Math.sin(f * Math.PI * 2) * 0.22 * Math.sign(b - a));
      box(-9, -11, 18, 22, 3, col.bg);
      box(-7.5, -9.5, 15, 19, 2, col.lid);
      for (const y of [-4.5, 0, 4.5]) line([[-4, y], [y > 4 ? 1 : 4, y]], col.mark, 1.6);
      ctx.restore();
    }
    function draw(now) {
      ctx.clearRect(0, 0, w, H);
      crew.forEach((p, i) => person(p, i, now));
      box(0, DESK, w, 4, 0, col.desk);
      for (const j of jobs) paper(j, now);
    }
    function frame(now) {
      raf = requestAnimationFrame(frame);
      if (now - last < 48) return;
      last = now;
      step(jobs, crew.length, now);
      draw(now);
    }
    const run = () => {
      cancelAnimationFrame(raf);
      raf = 0;
      if (still) draw(0);
      else if (!document.hidden) raf = requestAnimationFrame(frame);
    };
    setup();
    run();
    const again = () => (setup(), still && draw(0));
    const ro = new ResizeObserver(again);
    ro.observe(canvas);
    const mo = new MutationObserver(again); // another theme
    mo.observe(document.documentElement, { attributes: true, subtree: true, attributeFilter: ['data-theme'] });
    document.addEventListener('visibilitychange', run);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      mo.disconnect();
      document.removeEventListener('visibilitychange', run);
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas {
    display: block;
    width: 100%;
    height: 104px;
    pointer-events: none;
  }
</style>
