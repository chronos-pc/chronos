/*
 * Window controls for the custom title bar.
 * Outside Tauri (plain browser preview) they do nothing.
 */

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function current() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  return getCurrentWindow();
}

export async function minimizeWindow(): Promise<void> {
  if (isTauri) await (await current()).minimize();
}

export async function toggleMaximizeWindow(): Promise<void> {
  if (isTauri) await (await current()).toggleMaximize();
}

/** Hides the window to the tray (the Rust side turns "close" into "hide"). */
export async function closeWindow(): Promise<void> {
  if (isTauri) await (await current()).close();
}
