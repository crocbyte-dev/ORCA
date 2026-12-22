<script>
  // PDF pages with pdf.js. Only pages near the screen are drawn, and far-away pages are released again, so a
  // 1000-page PDF stays light. Canvas size is capped so a huge page can't run out of memory.
  import { onMount } from 'svelte';

  let { bytes, onerror } = $props();
  let box = $state(null);
  let pages = $state([]); // [{ n, w, h }] at scale 1 (estimated until drawn)
  let zoom = $state(1); // 1 = fit width
  let width = $state(800);
  let current = $state(1);
  let loading = $state(true);
  let doc = null;
  let loadingTask = null;
  let io = null;
  const drawn = new Map(); // n -> { canvas, task, scale }
  const MAX_DRAWN = 14;
  const MAX_PIXELS = 16_000_000;

  const scaleOf = (p) => (Math.max(200, width - 32) / p.w) * zoom;

  onMount(() => {
    let dead = false;
    (async () => {
      try {
        const pdfjs = await import('pdfjs-dist');
        const worker = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default;
        pdfjs.GlobalWorkerOptions.workerSrc = worker;
        loadingTask = pdfjs.getDocument({
          data: bytes,
          isEvalSupported: false,
          cMapUrl: '/pdfjs/cmaps/',
          cMapPacked: true,
          standardFontDataUrl: '/pdfjs/standard_fonts/',
          wasmUrl: '/pdfjs/wasm/',
        });
        doc = await loadingTask.promise;
        if (dead) return loadingTask.destroy?.();
        const first = (await doc.getPage(1)).getViewport({ scale: 1 });
        pages = Array.from({ length: doc.numPages }, (_, i) => ({ n: i + 1, w: first.width, h: first.height }));
        loading = false;
      } catch (e) {
        loading = false;
        onerror?.(`Couldn't open this PDF: ${e?.message ?? e}`);
      }
    })();
    const ro = new ResizeObserver(() => box && (width = box.clientWidth));
    if (box) ro.observe(box);
    return () => {
      dead = true;
      ro.disconnect();
      io?.disconnect();
      for (const d of drawn.values()) d.task?.cancel();
      drawn.clear();
      try {
        loadingTask?.destroy?.();
      } catch {}
    };
  });

  // which pages are near the screen
  $effect(() => {
    if (!pages.length || !box) return;
    io?.disconnect();
    io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const n = +e.target.dataset.n;
          if (e.isIntersecting) draw(n, e.target);
        }
        const vis = entries.filter((e) => e.isIntersecting && e.intersectionRatio > 0.3).map((e) => +e.target.dataset.n);
        if (vis.length) current = Math.min(...vis);
      },
      { root: box, rootMargin: '800px 0px', threshold: [0, 0.3] },
    );
    for (const el of box.querySelectorAll('.page')) io.observe(el);
    return () => io?.disconnect();
  });

  // zoom / resize: redraw what is drawn
  $effect(() => {
    zoom;
    width;
    const els = box ? [...box.querySelectorAll('.page')] : [];
    for (const [n, d] of drawn) {
      d.task?.cancel();
      d.canvas.remove();
      drawn.delete(n);
      const el = els[n - 1];
      if (el) io?.unobserve(el), io?.observe(el);
    }
  });

  async function draw(n, el) {
    if (!doc || drawn.has(n)) return;
    const entry = { canvas: document.createElement('canvas'), task: null };
    drawn.set(n, entry);
    try {
      const page = await doc.getPage(n);
      const base = page.getViewport({ scale: 1 });
      if (pages[n - 1] && (pages[n - 1].w !== base.width || pages[n - 1].h !== base.height)) pages[n - 1] = { n, w: base.width, h: base.height };
      const s = scaleOf({ w: base.width });
      let dpr = window.devicePixelRatio || 1;
      const vp = page.getViewport({ scale: s * dpr });
      if (vp.width * vp.height > MAX_PIXELS) dpr *= Math.sqrt(MAX_PIXELS / (vp.width * vp.height));
      const v = page.getViewport({ scale: s * dpr });
      const c = entry.canvas;
      c.width = Math.floor(v.width);
      c.height = Math.floor(v.height);
      c.style.width = '100%';
      c.style.height = '100%';
      el.replaceChildren(c);
      entry.task = page.render({ canvasContext: c.getContext('2d'), viewport: v, canvas: c });
      await entry.task.promise;
    } catch (e) {
      if (e?.name !== 'RenderingCancelledException') {
        el.textContent = `Page ${n} couldn't be drawn.`;
      }
    }
    // keep memory bounded: drop the pages furthest from the one you're on
    if (drawn.size > MAX_DRAWN) {
      const far = [...drawn.keys()].sort((a, b) => Math.abs(b - current) - Math.abs(a - current)).slice(0, drawn.size - MAX_DRAWN);
      for (const k of far) {
        const d = drawn.get(k);
        d.task?.cancel();
        d.canvas.remove();
        drawn.delete(k);
      }
    }
  }

  const z = (f) => (zoom = Math.min(4, Math.max(0.3, +(zoom * f).toFixed(2))));
  function goTo(n) {
    box?.querySelector(`.page[data-n="${n}"]`)?.scrollIntoView({ block: 'start' });
  }
</script>

<div class="pdf">
  <div class="tools">
    {#if pages.length}
      <span class="mono small">page <input class="pg mono" type="number" min="1" max={pages.length} value={current} onchange={(e) => goTo(Math.min(pages.length, Math.max(1, +e.currentTarget.value || 1)))} /> / {pages.length}</span>
    {/if}
    <span class="spacer"></span>
    <button class="btn small ghost" onclick={() => z(1 / 1.2)} aria-label="Zoom out">−</button>
    <button class="btn small ghost mono" onclick={() => (zoom = 1)} title="Fit width">{Math.round(zoom * 100)}%</button>
    <button class="btn small ghost" onclick={() => z(1.2)} aria-label="Zoom in">+</button>
  </div>
  <div class="scroll" bind:this={box}>
    {#if loading}<p class="muted center">Opening the PDF…</p>{/if}
    {#each pages as p (p.n)}
      <div class="page" data-n={p.n} style="width: {Math.round(scaleOf(p) * p.w)}px; height: {Math.round(scaleOf(p) * p.h)}px" aria-label="Page {p.n}"></div>
    {/each}
  </div>
</div>

<style>
  .pdf {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .pg {
    width: 54px;
    padding: 2px 4px;
  }
  .spacer {
    flex: 1;
  }
  .small {
    font-size: 11.5px;
    color: var(--muted);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 16px;
    background: color-mix(in srgb, var(--line) 60%, var(--term-bg));
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }
  .page {
    flex: none;
    background: #fff;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.35);
    color: #555;
    font-size: 12px;
    display: grid;
    place-items: center;
  }
  .page :global(canvas) {
    display: block;
  }
  .center {
    text-align: center;
  }
</style>
