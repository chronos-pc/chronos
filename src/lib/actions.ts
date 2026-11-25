/** Svelte action: focuses a field as soon as it appears, its text selected. */
export function focusAndSelect(node: HTMLInputElement) {
  node.focus();
  node.select();
}

/** Svelte action: moves the glass highlight (.glass.spot::after) under the pointer. */
export function spotlight(node: HTMLElement) {
  const move = (event: PointerEvent) => {
    const rect = node.getBoundingClientRect();
    node.style.setProperty('--mx', `${event.clientX - rect.left}px`);
    node.style.setProperty('--my', `${event.clientY - rect.top}px`);
  };
  node.addEventListener('pointermove', move);
  return {
    destroy: () => node.removeEventListener('pointermove', move),
  };
}
