import { play, setSoundEnabled, soundEnabled } from './sound';

/** Preferences shared by the header and the settings page. */
export const prefs = $state({ sound: soundEnabled() });

export function setSound(on: boolean): void {
  prefs.sound = on;
  setSoundEnabled(on);
  if (on) play('on');
}
