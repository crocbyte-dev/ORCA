<script>
  // The app's right-click menu. One listener for the whole window: menus.js decides what the click was on
  // (a chat, tab, project, role, text…). The web view's own menu (Back / Reload) never shows.
  import { onMount } from 'svelte';
  import { menuFor, rowOf } from './menus.js';
  import MenuList from './MenuList.svelte';

  let menu = $state.raw(null); // { build, at, seq, key }
  let seq = 0;
  let from = null; // what had the keyboard focus

  // the row the menu belongs to stays marked: the layer behind the menu takes its hover away
  let marked = null;
  function mark(el) {
    marked?.removeAttribute('data-menu-open');
    marked = el;
    marked?.setAttribute('data-menu-open', '');
  }

  const inMenu = (t) => !!t.closest?.('.ctx-back, .menu[role="menu"]');
  function show(target, x, y, key = false) {
    const build = menuFor(target);
    if (!menu) from = document.activeElement;
    menu = build ? { build, at: { x, y }, seq: ++seq, key } : null;
    mark(build ? rowOf(target) : null);
  }
  function close() {
    menu = null;
    mark(null);
    from?.focus?.({ preventScroll: true });
    from = null;
  }

  onMount(() => {
    const onCtx = (e) => {
      e.preventDefault();
      let t = e.target;
      let { clientX: x, clientY: y } = e;
      if (inMenu(t)) {
        // right-click elsewhere while a menu is open: open the one for what is underneath
        if (t.closest('.menu')) return;
        t.style.pointerEvents = 'none';
        const under = document.elementFromPoint(x, y);
        t.style.pointerEvents = '';
        if (!under) return close();
        t = under;
      }
      // the Menu key / Shift+F10 has no pointer position
      const key = !x && !y;
      if (key) {
        const r = t.getBoundingClientRect();
        x = r.left + Math.min(24, r.width / 2);
        y = r.top + Math.min(24, r.height);
      }
      show(t, x, y, key);
    };
    addEventListener('contextmenu', onCtx, true);
    addEventListener('blur', close);
    addEventListener('resize', close);
    return () => {
      removeEventListener('contextmenu', onCtx, true);
      removeEventListener('blur', close);
      removeEventListener('resize', close);
    };
  });
</script>

<svelte:window
  onkeydowncapture={(e) => {
    if (menu && e.key === 'Escape' && !inMenu(document.activeElement)) {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (menu && ['ArrowDown', 'ArrowUp'].includes(e.key) && !inMenu(document.activeElement)) {
      e.preventDefault();
      e.stopPropagation();
      document.querySelector('.menu[role="menu"] .mi:not(:disabled)')?.focus();
    }
  }}
/>

{#if menu}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="ctx-back" onpointerdown={(e) => e.button === 0 && (e.preventDefault(), close())} onwheel={close}></div>
  {#key menu.seq}
    <MenuList build={menu.build} at={menu.at} focus={menu.key} {close} />
  {/key}
{/if}

<style>
  .ctx-back {
    position: fixed;
    inset: 0;
    z-index: 120;
  }
</style>
