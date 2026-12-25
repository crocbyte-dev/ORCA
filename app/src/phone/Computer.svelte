<script>
  // The computer itself: project files for any paired phone; the rest of the disk and terminals with the admin password.
  import { s, act, on, toast } from './link.svelte.js';
  import { bytes } from '../lib/logic.js';
  import Icon from '../lib/Icon.svelte';
  import Shell from './Shell.svelte';

  let { online } = $props();
  let places = $state(null);
  let dir = $state(null); // { path, up, entries, more }
  let file = $state(null); // { path, text, hash, image, root }
  let edit = $state(null);
  let password = $state('');
  let asking = $state(false);
  let checking = $state(false);
  let term = $state(null); // { id?, root }
  let terms = $state([]);
  let now = $state(Date.now());

  const visit = $derived(s.admin.visit?.device === s.me ? s.admin.visit : null);
  const other = $derived(s.admin.visit && !visit ? s.admin.visit : null); // open on another phone
  const left = $derived(visit ? Math.max(0, Math.round((visit.until - now - s.skew) / 1000)) : 0);
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  async function load() {
    const r = await act('fs.places');
    if (r.ok) places = r.value;
    terms = visit ? ((await act('term.list')).value ?? []) : [];
  }
  // what can be opened changes when a visit begins or ends
  let was = null;
  $effect(() => {
    const v = visit?.until ?? 0;
    if (!online || v === was) return;
    if (was && !v) {
      term = null;
      if (file?.root || places?.system.length) dir = file = edit = null;
    }
    was = v;
    load();
  });
  $effect(() => on('term-end', load));

  async function open(e) {
    e.preventDefault();
    checking = true;
    const r = await act('admin.open', { password });
    password = '';
    checking = false;
    if (r.ok) asking = false;
  }
  async function go(path) {
    const r = await act('fs.list', { path });
    if (r.ok) {
      dir = r.value;
      file = edit = null;
    } else if (r.why === 'admin') asking = true;
  }
  const join = (d, n) => (/[\\/]$/.test(d) ? d + n : d + (d.includes('\\') ? '\\' : '/') + n);
  async function read(name) {
    const r = await act('fs.read', { path: join(dir.path, name) });
    if (r.ok) file = r.value;
    else if (r.why === 'admin') asking = true;
  }
  async function save() {
    const crlf = file.text.includes('\r\n'); // the text box turns every line end into \n
    const text = crlf ? edit.replace(/\r?\n/g, '\r\n') : edit;
    const r = await act('fs.write', { path: file.path, text, hash: file.hash });
    if (r.why === 'admin') return void (asking = true); // what you typed stays
    if (!r.ok) return;
    file = { ...file, text, hash: r.value.hash };
    edit = null;
    toast('Saved. The version before is kept as a copy on the computer.');
  }
  const leave = () => {
    if (edit !== null && edit !== file.text.replace(/\r\n/g, '\n') && !confirm('Leave without saving?')) return;
    file = edit = null;
  };
</script>

{#if term}
  <Shell id={term.id} root={term.root} tail={term.tail} onclose={() => ((term = null), load())} />
{/if}

<h1>Computer</h1>
{#if visit}
  <div class="visit">
    <Icon name="lock" size={18} />
    <span class="ct"><b>Admin access open</b><span class="small">{Math.floor(left / 60)}:{String(left % 60).padStart(2, '0')} left</span></span>
    <button class="btn small" onclick={() => (asking = true)}>More time</button>
    <button class="btn small" onclick={() => act('admin.end')}>End</button>
  </div>
{/if}
{#if other}
  <div class="visit"><Icon name="lock" size={18} /><span class="ct"><b>Admin access is open on {other.name}</b><span class="small">Not you? End it, then remove that phone in Yeacrew’s settings.</span></span><button class="btn small" onclick={() => act('admin.end')}>End</button></div>
{/if}
{#if asking || (!visit && s.admin.ready && !dir)}
  <form class="card" onsubmit={open}>
    <b>{visit ? 'Ten more minutes' : 'Admin access'}</b>
    <span class="quiet small">{s.admin.root ? 'System files, the root folder and a root terminal' : 'All files and a terminal'}, for ten minutes.</span>
    {#if s.admin.locked}<span class="err">Locked after too many wrong passwords. Unlock it in Yeacrew on the computer.</span>
    {:else if !s.admin.ready}<span>Set an admin password first: in Yeacrew on the computer, Settings › Phone & admin.</span>
    {:else}<div class="two"><input type="password" bind:value={password} placeholder="Yeacrew admin password" aria-label="Yeacrew admin password" autocomplete="current-password" /><button class="btn primary" disabled={!online || checking || !password}>{checking ? 'Checking…' : 'Open'}</button></div>{/if}
    {#if asking}<button type="button" class="btn small ghost" onclick={() => (asking = false)}>Not now</button>{/if}
  </form>
{/if}

{#if file}
  <div class="bar"><button class="icon big" aria-label="Back to the folder" onclick={leave}><Icon name="left" size={20} /></button><b class="ellipsis">{file.path.split(/[\\/]/).pop()}</b>
    {#if file.text !== undefined}{#if edit === null}<button class="btn small" onclick={() => (edit = file.text.replace(/\r\n/g, '\n'))}>Edit</button>{:else}<button class="btn small primary" disabled={!online} onclick={save}>Save</button>{/if}{/if}
  </div>
  {#if file.root}<span class="quiet small">System file, opened as root</span>{/if}
  {#if file.image}<img src={file.image} alt="" />
  {:else if edit === null}<pre>{file.text || '(empty)'}</pre>
  {:else}<textarea class="ed" bind:value={edit} spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="File text"></textarea>{/if}
{:else if dir}
  <div class="bar"><button class="icon big" aria-label={dir.up ? 'Up one folder' : 'Back'} onclick={() => (dir.up ? go(dir.up) : (dir = null))}><Icon name="left" size={20} /></button><span class="ellipsis mono small path"><bdi>{dir.path}</bdi></span><button class="btn small ghost" onclick={() => (dir = null)}>Close</button></div>
  {#each dir.entries as e (e.name)}
    <button class="row" onclick={() => (e.dir ? go(join(dir.path, e.name)) : read(e.name))}><Icon name={e.dir ? 'folder' : 'note'} size={18} /><span class="ellipsis nm">{e.name}{e.link ? ' ↗' : ''}</span>{#if !e.dir}<span class="quiet small">{bytes(e.size)}</span>{/if}</button>
  {:else}<p class="quiet">This folder is empty.</p>{/each}
  {#if dir.more}<p class="quiet small">{dir.more} more are not shown.</p>{/if}
{:else}
  {#if visit && places?.system.length}
    <h2>Terminal</h2>
    {#each terms as t (t.id)}<button class="row" onclick={() => (term = t)}><Icon name="terminal" size={18} /><span class="nm">Open {t.root ? 'root terminal' : 'terminal'}</span></button>{/each}
    <button class="row" onclick={() => (term = { root: false })}><Icon name="plus" size={18} /><span class="nm">New terminal</span></button>
    {#if s.admin.root}<button class="row" onclick={() => (term = { root: true })}><Icon name="plus" size={18} /><span class="nm">New root terminal</span></button>{/if}
    <h2>System</h2>
    {#each places.system as p (p)}<button class="row" onclick={() => go(p)}><Icon name="disk" size={18} /><span class="ellipsis nm mono">{p}</span></button>{/each}
  {/if}
  <h2>Project files</h2>
  {#each places?.projects ?? [] as p (p.path)}<button class="row" onclick={() => go(p.path)}><Icon name="folder" size={18} /><span class="ellipsis nm">{p.name}</span></button>{:else}<p class="quiet">No projects yet.</p>{/each}
  <button class="btn small ghost forget" onclick={() => confirm('Sign this phone out of Yeacrew? You need a new code to come back.') && act('device.forget')}>Sign this phone out</button>
{/if}

<style>
  h1 { margin: 6px 2px 8px; font-size: 24px; font-weight: 650; }
  h2 { margin: 14px 2px 2px; font-size: 13px; font-weight: 600; color: var(--muted); }
  .card, .visit, .bar, .row, .forget { flex: none; }
  .card { display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 14px; background: var(--surface); border: 1px solid var(--line-2); }
  .two { display: flex; gap: 8px; }
  .two input { flex: 1; min-width: 0; height: 46px; padding: 0 14px; }
  .visit { position: sticky; top: -14px; z-index: 3; display: flex; align-items: center; gap: 9px; padding: 10px 12px; border-radius: 14px; border: 1px solid var(--attn); background: color-mix(in srgb, var(--attn) 14%, var(--surface)); }
  .ct { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .bar { display: flex; align-items: center; gap: 4px; }
  .bar b, .path { flex: 1; }
  .path { direction: rtl; text-align: left; } /* cut at the front: the end is what tells folders apart */
  .big { width: 44px; height: 44px; }
  .row { display: flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 10px; border-radius: 10px; text-align: left; color: var(--fg-2); }
  .nm { flex: 1; color: var(--fg); }
  .err { color: var(--err); }
  pre, .ed { margin: 0; padding: 12px; border-radius: 10px; background: var(--surface); border: 1px solid var(--line); font: 13px/1.5 var(--mono); overflow: auto; }
  .ed { flex: 1; min-height: 55dvh; font-size: 16px; white-space: pre; resize: none; }
  img { max-width: 100%; border-radius: 10px; }
  .forget { align-self: center; margin-top: 18px; }
</style>
