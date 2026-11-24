import type { IconName } from './icons';

/** The single toast shown at the top of the window. */
export const toast = $state({
  visible: false,
  text: '',
  icon: 'check' as IconName,
  color: 'var(--fg-2)',
});

let timer: ReturnType<typeof setTimeout> | undefined;

export function showToast(text: string, icon: IconName, color = 'var(--fg-2)'): void {
  toast.text = text;
  toast.icon = icon;
  toast.color = color;
  toast.visible = true;
  clearTimeout(timer);
  timer = setTimeout(() => (toast.visible = false), 2200);
}
