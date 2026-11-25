/*
 * Interface sounds, synthesized with the Web Audio API (no audio files to ship).
 * Keep them short and quiet: they confirm an action, they never call for attention.
 */

export type SoundName = 'tap' | 'segment' | 'on' | 'off' | 'open' | 'close' | 'success' | 'pause';

const STORAGE_KEY = 'sound';

let context: AudioContext | null = null;
let enabled = readPreference();

function readPreference(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== 'off';
  } catch {
    return true;
  }
}

function audio(): AudioContext | null {
  if (!context) {
    if (typeof AudioContext === 'undefined') return null;
    context = new AudioContext();
  }
  if (context.state === 'suspended') void context.resume();
  return context;
}

function tone(freq: number, duration: number, type: OscillatorType = 'sine', gain = 0.05, delay = 0) {
  const a = audio();
  if (!a) return;
  const t = a.currentTime + delay;
  const osc = a.createOscillator();
  const volume = a.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, t);
  volume.gain.setValueAtTime(0, t);
  volume.gain.linearRampToValueAtTime(gain, t + 0.006);
  volume.gain.exponentialRampToValueAtTime(0.0001, t + duration);
  osc.connect(volume).connect(a.destination);
  osc.start(t);
  osc.stop(t + duration + 0.03);
}

/** Filtered noise sweep: a soft "whoosh" for sheets opening and closing. */
function whoosh(rising: boolean) {
  const a = audio();
  if (!a) return;
  const t = a.currentTime;
  const length = 0.32;
  const buffer = a.createBuffer(1, Math.floor(a.sampleRate * length), a.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  const source = a.createBufferSource();
  source.buffer = buffer;
  const filter = a.createBiquadFilter();
  filter.type = 'bandpass';
  filter.Q.value = 1.2;
  filter.frequency.setValueAtTime(rising ? 400 : 1800, t);
  filter.frequency.exponentialRampToValueAtTime(rising ? 1800 : 400, t + length);
  const volume = a.createGain();
  volume.gain.setValueAtTime(0, t);
  volume.gain.linearRampToValueAtTime(0.05, t + 0.06);
  volume.gain.exponentialRampToValueAtTime(0.0001, t + length);
  source.connect(filter).connect(volume).connect(a.destination);
  source.start(t);
}

const SOUNDS: Record<SoundName, () => void> = {
  tap: () => tone(1500, 0.045, 'sine', 0.03),
  segment: () => {
    tone(900, 0.05, 'triangle', 0.035);
    tone(1350, 0.05, 'sine', 0.02, 0.02);
  },
  on: () => {
    tone(620, 0.09, 'sine', 0.05);
    tone(930, 0.12, 'sine', 0.05, 0.07);
  },
  off: () => {
    tone(930, 0.09, 'sine', 0.045);
    tone(560, 0.12, 'sine', 0.045, 0.07);
  },
  open: () => whoosh(true),
  close: () => whoosh(false),
  success: () => {
    tone(784, 0.14, 'sine', 0.045);
    tone(1047, 0.14, 'sine', 0.045, 0.09);
    tone(1568, 0.3, 'sine', 0.035, 0.18);
  },
  // Something was paused: a soft, descending pair of notes.
  pause: () => {
    tone(660, 0.22, 'sine', 0.045);
    tone(495, 0.36, 'sine', 0.04, 0.14);
  },
};

export function play(name: SoundName): void {
  if (!enabled) return;
  try {
    SOUNDS[name]();
  } catch {
    /* audio unavailable: stay silent */
  }
}

export function soundEnabled(): boolean {
  return enabled;
}

export function setSoundEnabled(value: boolean): void {
  enabled = value;
  try {
    localStorage.setItem(STORAGE_KEY, value ? 'on' : 'off');
  } catch {
    /* storage unavailable: the choice lasts until the app closes */
  }
}
