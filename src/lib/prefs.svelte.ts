import { DEFAULT_VOLUME, play, setSoundVolume, soundVolume } from './sound';
import { applyTheme, saveTheme, savedTheme, type ThemeId } from './theme';

/** Preferences shared by the header and the settings page. */
export const prefs = $state({ volume: soundVolume(), theme: savedTheme() });

/** Volume brought back when the header's button switches the sounds on again. */
let lastVolume = prefs.volume > 0 ? prefs.volume : DEFAULT_VOLUME;

/** Sound volume from 0 (silent) to 100. */
export function setVolume(value: number): void {
  setSoundVolume(value);
  prefs.volume = soundVolume();
  if (prefs.volume > 0) lastVolume = prefs.volume;
}

/** The header's button: silence, or back to the last volume. */
export function toggleMute(): void {
  if (prefs.volume > 0) {
    setVolume(0);
  } else {
    setVolume(lastVolume);
    play('on');
  }
}

export function setTheme(id: ThemeId): void {
  if (id === prefs.theme) return;
  prefs.theme = id;
  applyTheme(id, true);
  saveTheme(id);
}
