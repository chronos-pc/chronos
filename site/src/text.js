/*
 * Headings that appear as scrambled signs before settling, letter by letter, from left to
 * right. Each letter keeps its width while it changes, so the lines never move.
 */

const GLYPHS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#%&*+=<>/';

/** Wraps every letter of `element` in a span (words stay unbreakable). */
export function prepareScramble(element) {
  if (element.dataset.scramble === 'ready') return;
  element.dataset.scramble = 'ready';
  element.setAttribute('aria-label', element.textContent.replace(/\s+/g, ' ').trim());
  const letters = [];
  const walk = (node) => {
    for (const child of [...node.childNodes]) {
      if (child.nodeType === Node.TEXT_NODE) {
        const fragment = document.createDocumentFragment();
        for (const part of child.textContent.split(/(\s+)/)) {
          if (!part) continue;
          if (/^\s+$/.test(part)) {
            fragment.append(document.createTextNode(' '));
            continue;
          }
          const word = document.createElement('span');
          word.className = 'sc-w';
          word.setAttribute('aria-hidden', 'true');
          for (const ch of part) {
            const letter = document.createElement('span');
            letter.className = 'sc-c is-wait';
            letter.textContent = ch;
            word.append(letter);
            letters.push({ el: letter, ch });
          }
          fragment.append(word);
        }
        child.replaceWith(fragment);
      } else if (child.nodeType === Node.ELEMENT_NODE && child.tagName !== 'BR') {
        walk(child);
      }
    }
  };
  walk(element);
  element._letters = letters;
}

/** Plays the effect once; resolves when every letter is in place. */
export function playScramble(element, duration = 1100) {
  prepareScramble(element);
  const letters = element._letters;
  if (element.dataset.played) return Promise.resolve();
  element.dataset.played = '1';
  // Fix each letter's width while it changes.
  for (const letter of letters) letter.el.style.width = `${letter.el.getBoundingClientRect().width}px`;
  const n = letters.length;
  const plan = letters.map((letter, i) => {
    const start = (i / n) * duration * 0.55 + Math.random() * duration * 0.15;
    return { ...letter, start, end: start + duration * 0.25 + Math.random() * duration * 0.12, done: false };
  });
  return new Promise((resolve) => {
    const t0 = performance.now();
    let lastSwap = 0;
    const tick = (now) => {
      const t = now - t0;
      const swap = now - lastSwap > 50;
      if (swap) lastSwap = now;
      let done = 0;
      for (const p of plan) {
        if (p.done) {
          done++;
          continue;
        }
        if (t < p.start) continue;
        if (t >= p.end) {
          p.done = true;
          p.el.className = 'sc-c';
          p.el.textContent = p.ch;
          p.el.style.width = '';
          done++;
          continue;
        }
        if (p.el.classList.contains('is-wait')) p.el.className = 'sc-c is-glitch';
        if (swap) p.el.textContent = GLYPHS[(Math.random() * GLYPHS.length) | 0];
      }
      if (done < n) requestAnimationFrame(tick);
      else resolve();
    };
    requestAnimationFrame(tick);
  });
}

/** Shows the text at once (reduced motion). */
export function showScramble(element) {
  prepareScramble(element);
  element.dataset.played = '1';
  for (const letter of element._letters) letter.el.className = 'sc-c';
}
