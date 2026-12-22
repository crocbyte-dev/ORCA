<script>
  // Home hero: a calm animated sea, a time-of-day greeting, and a message box that starts a chat right here
  // (folder, model, effort and mode picked beside it), with your plan usage underneath.
  import { invoke } from '@tauri-apps/api/core';
  import { app, startLooseChat, newChatDefaults, recentFolders, openNewChat, toast } from './state.svelte.js';
  import { greeting, setupItems, providerModels, tildePath, resetLabel, untilLabel, paceOf, PACE_TEXT, FIVE_H, WEEK } from './logic.js';
  import Pick from './Pick.svelte';
  import Icon from './Icon.svelte';

  let { animate = true } = $props();

  // ---------- the box
  const d0 = newChatDefaults();
  let cwd = $state(d0.cwd || app.home);
  let model = $state(d0.model ?? '');
  let effort = $state(d0.effort ?? '');
  let mode = $state(d0.mode ?? '');
  let provider = $state(app.providers.some((p) => p.id === d0.provider) ? d0.provider : '');
  let text = $state('');
  let files = $state([]);
  let busy = $state(false);
  let input = $state(null);

  // a remembered folder that no longer exists (deleted, drive unplugged) → home
  (async () => {
    try {
      const i = await invoke('file_info', { path: cwd || '/' });
      if (!cwd || !(i.exists && i.isDir)) cwd = app.home || (await invoke('home_dir'));
    } catch {}
  })();

  const prov = $derived(app.providers.find((p) => p.id === provider) ?? null);
  const items = $derived(setupItems(prov ? providerModels(prov) : app.models, model));
  const provItems = $derived([{ value: '', label: 'Claude (your account)' }, ...app.providers.map((p) => ({ value: p.id, label: p.name, hint: p.kind }))]);
  function pickProvider(v) {
    provider = v;
    model = app.providers.find((p) => p.id === v)?.defaultModel ?? '';
    effort = '';
  }
  const modeLabel = $derived(items.modes.find((m) => m.value === mode)?.label ?? 'Ask');
  const modeTone = $derived(mode === 'bypassPermissions' ? 'bad' : mode === 'plan' ? 'warn' : mode ? 'good' : '');
  const folders = $derived.by(() => {
    const list = recentFolders();
    if (cwd && !list.includes(cwd)) list.unshift(cwd);
    return [...list.map((f) => ({ value: f, label: f === app.home ? '~ (home)' : tildePath(f, app.home), hint: f })), { value: '__browse', label: 'Choose another folder…' }];
  });
  const folderLabel = $derived(cwd === app.home ? '~ (home)' : (cwd.split('/').filter(Boolean).pop() ?? cwd));

  async function pickFolder(v) {
    if (v !== '__browse') return (cwd = v);
    const f = await invoke('pick_folder');
    if (f) cwd = f;
  }
  async function attach() {
    try {
      const f = await invoke('pick_files');
      files = [...files, ...f.filter((x) => !files.includes(x))];
    } catch (e) {
      toast(e, true);
    }
  }
  const canGo = $derived((text.trim() || files.length) && !busy);
  async function go() {
    if (!canGo) return;
    busy = true;
    try {
      const ok = await startLooseChat({ cwd, first: text, files, view: d0.view ?? app.sessionView, where: 'tab', opts: { model, effort: prov ? '' : effort, mode }, provider });
      if (ok) {
        text = '';
        files = [];
      }
    } catch (e) {
      toast(e, true);
    } finally {
      busy = false;
    }
  }
  function onKey(e) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      go();
    }
  }
  const more = () => openNewChat(cwd, { first: text, files, opts: { model, effort, mode, provider } });

  // ---------- usage (same numbers as the top bar, with a pace tick like the Claude app)
  let now = $state(Date.now());
  $effect(() => {
    const iv = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(iv);
  });
  const r = $derived(app.rate);
  const fiveOk = $derived(!!r?.resetsAt && r.resetsAt * 1000 > now && r.util5h != null);
  const weekOk = $derived(!!r?.resets7d && r.resets7d * 1000 > now && r.util7d != null);
  const p5 = $derived(fiveOk ? paceOf(r.util5h, r.resetsAt, FIVE_H, now) : null);
  const p7 = $derived(weekOk ? paceOf(r.util7d, r.resets7d, WEEK, now) : null);
  const lvl = (p) => (p >= 0.9 ? 'over' : p >= 0.7 ? 'warn' : 'ok');
  const hello = $derived(greeting(new Date(now).getHours()));

  // ---------- the sea
  let canvas = $state(null);
  let stage = $state(null);
  $effect(() => {
    if (!canvas || !stage || !animate) return;
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const ctx = canvas.getContext('2d');
    let w = 0, h = 0, raf = 0, last = 0, running = true;
    let col = { accent: '#8b5cf6', fg: '#c4b5fd', bg: '#0b0d14' };
    const readColors = () => {
      const cs = getComputedStyle(stage);
      col = { accent: cs.getPropertyValue('--accent').trim() || col.accent, fg: cs.getPropertyValue('--accent-fg').trim() || col.fg, bg: cs.getPropertyValue('--bg').trim() || col.bg };
    };
    const size = () => {
      const dpr = Math.min(2, devicePixelRatio || 1);
      w = stage.clientWidth;
      h = stage.clientHeight;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    // three wave layers, back to front: [amplitude, wavelength, speed, baseline (share of height), opacity]
    const layers = [
      [9, 560, 0.00035, 0.8, 0.12],
      [10, 400, -0.00045, 0.865, 0.18],
      [7, 300, 0.0006, 0.93, 0.26],
    ];
    const y = (l, x, t) => h * l[3] + Math.sin(x / l[1] * Math.PI * 2 + t * l[2]) * l[0] + Math.sin(x / (l[1] * 0.5) * Math.PI * 2 - t * l[2] * 1.3) * l[0] * 0.2;
    // an orca fin surfaces on the middle wave now and then and swims across
    let fin = { x: -100, on: false, next: 4000 };
    function draw(t) {
      ctx.clearRect(0, 0, w, h);
      layers.forEach((l, i) => {
        ctx.beginPath();
        ctx.moveTo(0, h);
        for (let x = 0; x <= w; x += 6) ctx.lineTo(x, y(l, x, t));
        ctx.lineTo(w, h);
        ctx.closePath();
        ctx.globalAlpha = l[4];
        ctx.fillStyle = col.accent;
        ctx.fill();
        ctx.globalAlpha = Math.min(0.5, l[4] * 2);
        ctx.strokeStyle = col.fg;
        ctx.lineWidth = 1;
        ctx.stroke();
        if (i === 1 && fin.on) drawFin(t, l);
      });
      ctx.globalAlpha = 1;
    }
    function drawFin(t, l) {
      const x = fin.x;
      const yy = y(l, x, t);
      const slope = (y(l, x + 4, t) - y(l, x - 4, t)) / 8;
      const rise = Math.sin(Math.min(1, Math.max(0, (x + 60) / (w + 120))) * Math.PI); // surfaces, then dives
      const hh = 26 * rise;
      if (hh < 2) return;
      ctx.save();
      ctx.translate(x, yy + 3);
      ctx.rotate(Math.atan(slope));
      ctx.globalAlpha = 0.95;
      ctx.fillStyle = col.bg;
      ctx.strokeStyle = col.fg;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(-9, 0);
      ctx.quadraticCurveTo(-4, -hh * 0.7, 4, -hh); // leading edge, curved
      ctx.quadraticCurveTo(6, -hh * 0.35, 10, 0); // trailing edge
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      // a small wake
      ctx.globalAlpha = 0.35 * rise;
      ctx.beginPath();
      ctx.moveTo(-12, 2);
      ctx.lineTo(-34, 4);
      ctx.moveTo(12, 2);
      ctx.lineTo(30, 4);
      ctx.stroke();
      ctx.restore();
    }
    function frame(ts) {
      if (!running) return;
      raf = requestAnimationFrame(frame);
      if (ts - last < 33) return; // ~30 fps is plenty for slow waves
      const dt = last ? ts - last : 33;
      last = ts;
      if (fin.on) {
        fin.x += dt * 0.035;
        if (fin.x > w + 60) fin = { x: -100, on: false, next: ts + 18000 + Math.random() * 14000 };
      } else if (ts > fin.next) fin = { x: -50, on: true, next: 0 };
      draw(ts);
    }
    const vis = () => {
      if (document.hidden) {
        cancelAnimationFrame(raf);
        raf = 0;
      } else if (!raf && !still) raf = requestAnimationFrame(frame);
    };
    readColors();
    size();
    const ro = new ResizeObserver(() => {
      size();
      readColors();
      if (still) draw(0);
    });
    ro.observe(stage);
    document.addEventListener('visibilitychange', vis);
    if (still) draw(0);
    else raf = requestAnimationFrame(frame);
    return () => {
      running = false;
      cancelAnimationFrame(raf);
      ro.disconnect();
      document.removeEventListener('visibilitychange', vis);
    };
  });
</script>

<section class="hero" bind:this={stage} aria-label="Start a chat">
  {#if animate}<canvas bind:this={canvas} aria-hidden="true"></canvas>{/if}
  <div class="inner">
    <h2><span class="mark" aria-hidden="true"></span>{hello}</h2>

    <div class="box">
      <label class="sr" for="home-msg">Message</label>
      <textarea id="home-msg" bind:this={input} bind:value={text} onkeydown={onKey} rows="2" placeholder="What do you want to work on?"></textarea>
      {#if files.length}
        <div class="files">
          {#each files as f (f)}
            <span class="chip mono" title={f}>{f.split('/').pop()}<button aria-label="Remove {f}" onclick={() => (files = files.filter((x) => x !== f))}><Icon name="close" size={9} stroke={2} /></button></span>
          {/each}
        </div>
      {/if}
      <div class="bar">
        <button class="icon sm" title="Attach files" aria-label="Attach files" onclick={attach}><Icon name="clip" size={14} /></button>
        <Pick down label={folderLabel} title={cwd} items={folders} value={cwd} onpick={pickFolder} />
        {#if app.providers.length}<Pick down label={prov ? prov.name : 'Claude'} title="Which AI runs this chat" items={provItems} value={provider} onpick={pickProvider} />{/if}
        <Pick down label={items.modelLabel} title="Model" items={items.models} value={model} onpick={(v) => (model = v)} />
        {#if !prov}<Pick down label={`Effort: ${effort || 'default'}`} title="Effort — how much it thinks" items={items.efforts} value={effort} onpick={(v) => (effort = v)} />{/if}
        <Pick down label={modeLabel} title="Permissions — what it may do without asking" items={items.modes} value={mode} tone={modeTone} onpick={(v) => (mode = v)} />
        <span class="spacer"></span>
        <button class="btn small ghost" onclick={more} title="Instructions, extra folders, name, Terminal view…">More…</button>
        <button class="btn small primary" disabled={!canGo} onclick={go} title="Start the chat (Enter)"><Icon name="send" size={12} /> Start</button>
      </div>
      <div class="use" aria-label="Plan usage">
        {#if fiveOk}
          <span class="k">5h</span>
          <span class="meter" title="Your plan's 5-hour window — the tick is how much of the window has passed">
            <span class="fill {lvl(r.util5h)}" style="width: {Math.min(100, r.util5h * 100)}%"></span>
            {#if p5}<span class="tick" style="left: {p5.elapsed * 100}%"></span>{/if}
          </span>
          <span class="mono v">{Math.round(r.util5h * 100)}%</span>
          {#if p5}<span class="pace {p5.tag}">{PACE_TEXT[p5.tag]}</span>{/if}
          <span class="mono muted">resets {resetLabel(r.resetsAt, now)} · {untilLabel(r.resetsAt, now)}</span>
        {:else}
          <span class="muted">Plan usage shows here after your first reply.</span>
        {/if}
        {#if weekOk}
          <span class="sep"></span>
          <span class="k">week</span>
          <span class="mono v">{Math.round(r.util7d * 100)}%</span>
          {#if p7}<span class="pace {p7.tag}">{PACE_TEXT[p7.tag]}</span>{/if}
        {/if}
      </div>
    </div>
  </div>
</section>

<style>
  .hero {
    position: relative;
    flex: none;
    overflow: hidden;
    border-bottom: 1px solid var(--line);
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 7%, var(--bg)), var(--bg) 85%);
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .inner {
    position: relative;
    max-width: 820px;
    margin: 0 auto;
    padding: 18px 20px 50px; /* the sea shows under the box */
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    font-weight: 500;
    font-size: 27px;
    letter-spacing: -0.01em;
    color: var(--fg);
  }
  .mark {
    width: 30px;
    height: 30px;
    background: url('/orca-mark.svg') center / contain no-repeat;
    filter: drop-shadow(0 0 8px color-mix(in srgb, var(--accent) 60%, transparent));
  }
  .box {
    width: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 10px 12px 9px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--line-2));
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25), 0 0 24px color-mix(in srgb, var(--accent) 10%, transparent);
    backdrop-filter: blur(6px);
  }
  textarea {
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    font: 14px/1.5 var(--sans);
    min-height: 44px;
    max-height: 160px;
    padding: 2px;
  }
  .bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 7px;
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 220px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11.5px;
    background: var(--surface-3);
    border: 1px solid var(--line-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip button {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .use {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
    font-size: 11.5px;
    color: var(--muted);
  }
  .k {
    font-size: 10.5px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .meter {
    position: relative;
    width: 150px;
    height: 6px;
    border-radius: 3px;
    background: var(--line-2);
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
  }
  .fill.ok {
    background: var(--accent);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.over {
    background: var(--err);
  }
  .tick {
    position: absolute;
    top: -3px;
    width: 2px;
    height: 12px;
    margin-left: -1px;
    border-radius: 1px;
    background: var(--fg);
    opacity: 0.85;
  }
  .v {
    color: var(--fg-2);
  }
  .muted {
    color: var(--muted);
  }
  .pace {
    font-weight: 600;
  }
  .pace.under,
  .pace.on {
    color: var(--ok);
  }
  .pace.ahead {
    color: var(--warn);
  }
  .sep {
    width: 1px;
    height: 12px;
    background: var(--line-2);
    margin: 0 4px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  @media (max-height: 760px) {
    h2 {
      font-size: 21px;
    }
    .inner {
      padding: 10px 20px 40px;
      gap: 8px;
    }
  }
</style>
