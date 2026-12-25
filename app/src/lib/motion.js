// Small movements shared by every control. All of it stops with Settings › Animations off (html[data-motion=off])
// or when the system asks for reduced motion.

/**
 * use:slide on a switch (.seg, .vs): the highlight behind the chosen button (.on) glides to the next one.
 * It is one extra element that follows the .on button; the buttons themselves stay as they are.
 */
export function slide(node) {
  const pill = document.createElement('i');
  pill.className = 'slide-pill';
  pill.setAttribute('aria-hidden', 'true');
  node.prepend(pill);
  node.classList.add('sliding');
  let frame = 0;
  let shown = false;
  function place() {
    frame = 0;
    if (pill.parentNode !== node) node.prepend(pill); // the list was redrawn
    const on = node.querySelector(':scope > .on');
    if (!on || !on.offsetWidth) {
      pill.style.opacity = '0';
      shown = false;
      return;
    }
    if (!shown) pill.style.transition = 'none'; // appears in place, only moves glide
    pill.style.width = `${on.offsetWidth}px`;
    pill.style.height = `${on.offsetHeight}px`;
    pill.style.transform = `translate(${on.offsetLeft}px, ${on.offsetTop}px)`;
    pill.style.opacity = '1';
    if (!shown) {
      pill.offsetWidth; // apply before the transition comes back
      pill.style.transition = '';
    }
    shown = true;
  }
  const soon = () => (frame ||= requestAnimationFrame(place));
  const mo = new MutationObserver((list) => list.some((m) => m.target !== pill) && soon());
  mo.observe(node, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['class'] });
  const ro = new ResizeObserver(soon);
  ro.observe(node);
  place();
  return {
    destroy() {
      cancelAnimationFrame(frame);
      mo.disconnect();
      ro.disconnect();
    },
  };
}
