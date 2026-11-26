/*
 * Interface sounds, synthesized with the Web Audio API (no audio files to ship).
 * Warm and muted on purpose: soft knocks on wood and notes struck on a wooden bar, in a
 * low register, through a gentle low-pass filter. They confirm an action; they never
 * call for attention.
 */

export type SoundName =
  | 'tap'
  | 'segment'
  | 'on'
  | 'off'
  | 'open'
  | 'close'
  | 'success'
  | 'pause'
  | 'check'
  | 'uncheck'
  | 'notice';

/** Volume from 0 (silent) to 100. */
export const DEFAULT_VOLUME = 70;
const STORAGE_KEY = 'volume';
/** Before the volume slider, sounds could only be switched off ("off"). */
const LEGACY_KEY = 'sound';

let volume = readVolume();

// Another window (the notification card) follows the volume chosen in Réglages.
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (event) => {
    if (event.key === STORAGE_KEY || event.key === null) volume = readVolume();
  });
}
let live: { context: AudioContext; output: GainNode } | null = null;

function readVolume(): number {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved !== null && saved.trim() !== '' && Number.isFinite(Number(saved))) return clampVolume(Number(saved));
    if (localStorage.getItem(LEGACY_KEY) === 'off') return 0;
  } catch {
    /* storage unavailable: default volume */
  }
  return DEFAULT_VOLUME;
}

export function clampVolume(value: number): number {
  return Math.round(Math.min(100, Math.max(0, value)));
}

/** Loudness grows roughly with the square of the slider, so every step is heard. */
function gainFor(value: number): number {
  return (value / 100) ** 2;
}

/**
 * Master chain: volume → low-pass (nothing shrill). The sounds peak below -3 dBFS at
 * 100 %, so no limiter is needed (Chromium's compressor also dulls the attack of short
 * sounds).
 */
function createOutput(context: BaseAudioContext, destination: AudioNode): GainNode {
  const level = context.createGain();
  const warmth = context.createBiquadFilter();
  warmth.type = 'lowpass';
  warmth.frequency.value = 2200;
  warmth.Q.value = 0.5;
  level.connect(warmth).connect(destination);
  return level;
}

function liveOutput(): { context: AudioContext; output: GainNode } | null {
  if (!live) {
    if (typeof AudioContext === 'undefined') return null;
    const context = new AudioContext();
    live = { context, output: createOutput(context, context.destination) };
  }
  if (live.context.state === 'suspended') void live.context.resume();
  live.output.gain.value = gainFor(volume);
  return live;
}

/* ---------- Instruments ---------- */

/** Where a sound plays: its context, the master chain, and its start time. */
interface Voice {
  ctx: BaseAudioContext;
  out: AudioNode;
  t: number;
}

const noiseBuffers = new WeakMap<BaseAudioContext, AudioBuffer>();

function noise(ctx: BaseAudioContext): AudioBuffer {
  let buffer = noiseBuffers.get(ctx);
  if (!buffer) {
    buffer = ctx.createBuffer(1, Math.floor(ctx.sampleRate * 0.5), ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    noiseBuffers.set(ctx, buffer);
  }
  return buffer;
}

/** A gain that rises to `peak` in `attack`, then fades out over `decay` (seconds). */
function envelope(v: Voice, start: number, peak: number, attack: number, decay: number): GainNode {
  const gain = v.ctx.createGain();
  gain.gain.setValueAtTime(0, start);
  gain.gain.linearRampToValueAtTime(peak, start + attack);
  gain.gain.exponentialRampToValueAtTime(0.0001, start + attack + decay);
  gain.connect(v.out);
  return gain;
}

/** The touch of a finger or a mallet: a few milliseconds of filtered noise. */
function strike(v: Voice, centre: number, start: number, peak: number, length: number) {
  const source = v.ctx.createBufferSource();
  source.buffer = noise(v.ctx);
  const filter = v.ctx.createBiquadFilter();
  filter.type = 'bandpass';
  filter.frequency.value = Math.min(centre, 1800);
  filter.Q.value = 1.2;
  source.connect(filter).connect(envelope(v, start, peak, 0.001, length));
  source.start(start);
  source.stop(start + length + 0.05);
}

/** A soft knock on wood: a short low note whose pitch settles quickly. */
function knock(v: Voice, freq: number, delay: number, peak: number, decay: number) {
  const start = v.t + delay;
  const osc = v.ctx.createOscillator();
  osc.frequency.setValueAtTime(freq * 1.4, start);
  osc.frequency.exponentialRampToValueAtTime(freq, start + 0.03);
  osc.connect(envelope(v, start, peak, 0.003, decay));
  osc.start(start);
  osc.stop(start + decay + 0.05);
  strike(v, freq * 3, start, peak * 0.3, 0.012);
}

/** Overtones of a wooden bar, like a marimba: ratio to the note, level, how fast they fade. */
const BAR: [number, number, number][] = [
  [1, 1, 1],
  [3.93, 0.16, 0.22],
  [9.36, 0.05, 0.07],
];

/** A note struck on a wooden bar: round, warm, quickly fading overtones. */
function mallet(v: Voice, freq: number, delay: number, peak: number, decay: number) {
  const start = v.t + delay;
  for (const [ratio, level, fade] of BAR) {
    const osc = v.ctx.createOscillator();
    osc.frequency.value = freq * ratio;
    osc.connect(envelope(v, start, peak * level, 0.004, decay * fade));
    osc.start(start);
    osc.stop(start + decay * fade + 0.05);
  }
  strike(v, freq * 2, start, peak * 0.22, 0.02);
}

/** A breath of low, filtered noise: a sheet opens (rising) or closes (falling). */
function whoosh(v: Voice, rising: boolean) {
  const length = 0.3;
  const source = v.ctx.createBufferSource();
  source.buffer = noise(v.ctx);
  const filter = v.ctx.createBiquadFilter();
  filter.type = 'lowpass';
  filter.Q.value = 0.8;
  filter.frequency.setValueAtTime(rising ? 180 : 1000, v.t);
  filter.frequency.exponentialRampToValueAtTime(rising ? 1000 : 180, v.t + length);
  source.connect(filter).connect(envelope(v, v.t, 1.4, 0.09, length - 0.09));
  source.start(v.t);
  source.stop(v.t + length + 0.05);
}

/* ---------- The sounds ---------- */

const SOUNDS: Record<SoundName, (v: Voice) => void> = {
  tap: (v) => knock(v, 300, 0, 0.55, 0.09),
  segment: (v) => knock(v, 250, 0, 0.55, 0.11),
  on: (v) => {
    mallet(v, 294, 0, 0.5, 0.25);
    mallet(v, 392, 0.07, 0.5, 0.35);
  },
  off: (v) => {
    mallet(v, 392, 0, 0.45, 0.25);
    mallet(v, 262, 0.07, 0.45, 0.35);
  },
  open: (v) => whoosh(v, true),
  close: (v) => whoosh(v, false),
  success: (v) => {
    mallet(v, 262, 0, 0.45, 0.6);
    mallet(v, 330, 0.08, 0.42, 0.6);
    mallet(v, 392, 0.16, 0.42, 0.9);
  },
  // Something was paused: two calm notes going down.
  pause: (v) => {
    mallet(v, 330, 0, 0.5, 0.5);
    mallet(v, 262, 0.16, 0.5, 0.8);
  },
  // A task is done: a small rising fifth.
  check: (v) => {
    mallet(v, 330, 0, 0.5, 0.35);
    mallet(v, 494, 0.07, 0.45, 0.55);
  },
  uncheck: (v) => knock(v, 220, 0, 0.5, 0.1),
  // A notification card appears: two soft notes, like a knock on the door.
  notice: (v) => {
    mallet(v, 294, 0, 0.42, 0.45);
    mallet(v, 440, 0.12, 0.38, 0.7);
  },
};

export function play(name: SoundName): void {
  if (volume <= 0) return;
  try {
    const target = liveOutput();
    if (target) SOUNDS[name]({ ctx: target.context, out: target.output, t: target.context.currentTime + 0.01 });
  } catch {
    /* audio unavailable: stay silent */
  }
}

/**
 * Renders a sound without speakers, to check its level and pitch (mono, 44.1 kHz).
 * In the development console: `(await import('/src/lib/sound.ts')).render('tap')`.
 */
export async function render(name: SoundName, level = volume): Promise<Float32Array> {
  const rate = 44_100;
  const context = new OfflineAudioContext(1, rate * 1.5, rate);
  const output = createOutput(context, context.destination);
  output.gain.value = gainFor(level);
  SOUNDS[name]({ ctx: context, out: output, t: 0.01 });
  return (await context.startRendering()).getChannelData(0);
}

export function soundVolume(): number {
  return volume;
}

export function setSoundVolume(value: number): void {
  volume = clampVolume(value);
  if (live) live.output.gain.value = gainFor(volume);
  try {
    localStorage.setItem(STORAGE_KEY, String(volume));
    localStorage.removeItem(LEGACY_KEY);
  } catch {
    /* storage unavailable: the choice lasts until the app closes */
  }
}
