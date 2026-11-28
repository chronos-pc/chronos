<script lang="ts">
  /*
   * "Évolution": screen time over time as curves: the total, the total without the
   * activities left out of the goal, and each activity in its color. The time axis steps by
   * second … year, the values read in seconds … months, per step or added up ("Cumulé").
   * Zoom with the wheel or the buttons; move by dragging the chart or its axes, or with the
   * two sliders (time under the chart, values beside it). The window is kept in step
   * numbers (src/lib/timeline.ts), so the figures can reload under it.
   */
  import { fade } from 'svelte/transition';
  import Icon from './Icon.svelte';
  import RangeSlider from './RangeSlider.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { fetchTimeline } from '../lib/api';
  import { categoryList } from '../lib/categories.svelte';
  import { formatHour } from '../lib/format';
  import { dateLocale, locale, t, type Lang } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';
  import {
    DEFAULT_STEPS,
    MIN_STEPS,
    SPAN_STEPS,
    decimals,
    isTick,
    niceStep,
    niceTop,
    smooth,
    squeeze,
    stepNumber,
    stepStart,
    tickEvery,
  } from '../lib/timeline';
  import type { Timeline, TimeUnit } from '../lib/types';

  type ValueUnit = Exclude<TimeUnit, 'year'>;

  const X_UNITS: TimeUnit[] = ['second', 'minute', 'hour', 'day', 'week', 'month', 'year'];
  const Y_UNITS: ValueUnit[] = ['second', 'minute', 'hour', 'day', 'week', 'month'];
  /* Unit names stay here rather than in `t`: French "Mois" is already the "Month" period. */
  const NAMES: Record<Lang, Record<TimeUnit, string>> = {
    fr: { second: 'Secondes', minute: 'Minutes', hour: 'Heures', day: 'Jours', week: 'Semaines', month: 'Mois', year: 'Années' },
    en: { second: 'Seconds', minute: 'Minutes', hour: 'Hours', day: 'Days', week: 'Weeks', month: 'Months', year: 'Years' },
  };
  const SHORT: Record<Lang, Record<ValueUnit, string>> = {
    fr: { second: 's', minute: 'min', hour: 'h', day: 'j', week: 'sem.', month: 'mois' },
    en: { second: 's', minute: 'min', hour: 'h', day: 'd', week: 'wk', month: 'mo' },
  };
  const Y_SECONDS: Record<ValueUnit, number> = {
    second: 1,
    minute: 60,
    hour: 3600,
    day: 86_400,
    week: 604_800,
    month: 2_629_746,
  };
  /** The figures follow the present this often (when the loaded steps reach it). */
  const REFRESH: Record<TimeUnit, number> = {
    second: 2000,
    minute: 15_000,
    hour: 60_000,
    day: 120_000,
    week: 120_000,
    month: 120_000,
    year: 120_000,
  };
  const HEIGHT = 320;
  const PAD = { right: 40, top: 16, bottom: 30 };
  /** Value zoom: the narrowest part of the full height that can be shown. */
  const MIN_VALUES = 0.02;
  /** Zoom of one button press. */
  const ZOOM_STEP = 1.6;

  function saved<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
    try {
      const value = localStorage.getItem(key) as T | null;
      return value && allowed.includes(value) ? value : fallback;
    } catch {
      return fallback;
    }
  }
  function remember(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      /* the choice lasts until the app closes */
    }
  }

  let xUnit = $state<TimeUnit>(saved('trends-x', X_UNITS, 'day'));
  let yUnit = $state<ValueUnit>(saved('trends-y', Y_UNITS, 'hour'));
  let cumulative = $state(saved('trends-cumulative', ['on', 'off'], 'off') === 'on');
  let hidden = $state<string[]>(
    (() => {
      try {
        return JSON.parse(localStorage.getItem('trends-hidden') ?? '[]') as string[];
      } catch {
        return [];
      }
    })(),
  );

  /** End of the loaded steps (unix seconds); null keeps them up to the present. */
  let spanEnd = $state<number | null>(null);
  let data = $state<Timeline | null>(null);
  /** Step of the figures on screen (the next ones may still be loading). */
  let shownUnit = $state<TimeUnit>('day');
  /** Window on screen, in step numbers; null until the first figures arrive. */
  let view = $state<{ from: number; to: number } | null>(null);
  /** The window keeps the present at its right edge as time goes by. */
  let follow = $state(true);
  /** Where to put the window once the figures asked for arrive. */
  let pending: { from: number; width: number } | { atEnd: true; width: number } | null = null;
  /** Value zoom: the part of the full height shown, from 0 (bottom) to 1 (top). */
  let yLo = $state(0);
  let yHi = $state(1);
  let width = $state(800);
  let hover = $state<number | null>(null);
  let grabbing = $state(false);

  $effect(() => remember('trends-x', xUnit));
  $effect(() => remember('trends-y', yUnit));
  $effect(() => remember('trends-cumulative', cumulative ? 'on' : 'off'));
  $effect(() => remember('trends-hidden', JSON.stringify(hidden)));

  let request = 0;
  async function load(unit: TimeUnit, end: number | null) {
    const id = ++request;
    try {
      const next = await fetchTimeline(unit, end, SPAN_STEPS[unit]);
      if (id !== request) return;
      data = next;
      shownUnit = unit;
      place();
    } catch (error) {
      console.error('Évolution indisponible', error);
    }
  }

  // Load when the step or the loaded stretch changes; follow the present when it is loaded.
  $effect(() => {
    const unit = xUnit;
    const end = spanEnd;
    void load(unit, end);
    if (end !== null) return;
    const timer = setInterval(() => void load(unit, null), REFRESH[unit]);
    return () => clearInterval(timer);
  });

  // ---- What is loaded, in step numbers
  const steps = $derived(data ? data.total.length : 0);
  const base = $derived(data ? stepNumber(shownUnit, data.edges[0]) : 0);
  const lastNum = $derived(base + Math.max(0, steps - 1));
  /** Last step that has begun: the curves stop there. */
  const lastStep = $derived(data ? Math.max(0, data.edges.slice(0, -1).filter((edge) => edge <= data!.now).length - 1) : 0);
  /** First step worth showing: the first one recorded, or enough for the opening window. */
  const startNum = $derived.by(() => {
    if (!data) return 0;
    const first = data.first === null ? lastNum : stepNumber(shownUnit, data.first);
    return Math.max(base, Math.min(first, lastNum - DEFAULT_STEPS[shownUnit] + 1));
  });
  const reach = $derived(Math.max(0, lastNum - startNum));
  /** Widest window: everything loaded, one step per pixel at most. */
  const maxWidth = $derived(
    Math.min(reach, Math.max(MIN_STEPS - 1, DEFAULT_STEPS[shownUnit] - 1, Math.floor(width - 110))),
  );
  const minWidth = $derived(Math.min(MIN_STEPS - 1, reach));

  // ---- Moving the window
  /** The window moved inside the loaded steps and brought within the zoom limits. */
  function fit(from: number, to: number): { from: number; to: number } {
    const wide = Math.min(Math.max(to - from, minWidth), maxWidth);
    const start = Math.min(Math.max(from, startNum), lastNum - wide);
    return { from: start, to: start + wide };
  }

  function setView(from: number, to: number) {
    if (!data) return;
    const next = fit(from, to);
    view = next;
    follow = spanEnd === null && next.to >= lastNum - 1e-6;
  }

  /** After loading: where it was asked, at the present when following, else where it was. */
  function place() {
    const wanted = pending;
    pending = null;
    if (wanted && 'atEnd' in wanted) return setView(lastNum - wanted.width, lastNum);
    if (wanted) return setView(wanted.from, wanted.from + wanted.width);
    if (!view) return setView(lastNum - (DEFAULT_STEPS[shownUnit] - 1), lastNum);
    if (follow) return setView(lastNum - (view.to - view.from), lastNum);
    setView(view.from, view.to);
  }

  let frame = 0;
  /** End of the glide in progress: quick presses add up from there. */
  let heading: { from: number; to: number } | null = null;
  /** Glide to a window (and a value zoom) instead of jumping. */
  function glide(target: { from: number; to: number }, lo = yLo, hi = yHi) {
    cancelAnimationFrame(frame);
    if (!view) return;
    const goal = fit(target.from, target.to);
    heading = goal;
    const stick = spanEnd === null && goal.to >= lastNum - 1e-6;
    const start = { from: view.from, to: view.to, lo: yLo, hi: yHi };
    const began = performance.now();
    const tick = (time: number) => {
      const progress = Math.min(1, (time - began) / 260);
      const eased = 1 - (1 - progress) ** 3;
      view = { from: start.from + (goal.from - start.from) * eased, to: start.to + (goal.to - start.to) * eased };
      yLo = start.lo + (lo - start.lo) * eased;
      yHi = start.hi + (hi - start.hi) * eased;
      if (progress < 1) return void (frame = requestAnimationFrame(tick));
      heading = null;
      if (stick) setView(lastNum - (goal.to - goal.from), lastNum);
      else setView(goal.from, goal.to);
    };
    frame = requestAnimationFrame(tick);
  }
  function still() {
    cancelAnimationFrame(frame);
    heading = null;
  }
  $effect(() => () => cancelAnimationFrame(frame));

  /** Zoom the time axis by `factor` (above 1: zoom out), keeping step `anchor` in place. */
  function zoomTime(factor: number, anchor: number, gently = false, around = view) {
    if (!around) return;
    const wide = around.to - around.from;
    const next = Math.min(Math.max(wide * factor, minWidth), maxWidth);
    const from = anchor - (anchor - around.from) * (wide > 0 ? next / wide : 1);
    if (gently) glide({ from, to: from + next });
    else setView(from, from + next);
  }

  /** Zoom the value axis by `factor`, keeping the place `anchor` (0 bottom, 1 top) in place. */
  function zoomValues(factor: number, anchor: number) {
    const span = yHi - yLo;
    const next = Math.min(1, Math.max(MIN_VALUES, span * factor));
    if (next >= 0.999) return setValues(0, 1);
    const lo = anchor - (anchor - yLo) * (next / span);
    setValues(lo, lo + next);
  }

  function setValues(lo: number, hi: number) {
    const span = Math.min(1, Math.max(MIN_VALUES, hi - lo));
    if (span >= 0.999) {
      yLo = 0;
      yHi = 1;
      return;
    }
    yLo = Math.min(Math.max(lo, 0), 1 - span);
    yHi = yLo + span;
  }

  /** Buttons: zoom around the middle, or around the present when following it. */
  function zoomStep(factor: number) {
    const around = heading ?? view;
    if (!around) return;
    const present = spanEnd === null && around.to >= lastNum - 1e-6;
    zoomTime(factor, present ? around.to : (around.from + around.to) / 2, true, around);
    play('segment');
  }

  const isOrigin = $derived(
    !!view &&
      spanEnd === null &&
      follow &&
      Math.abs(view.to - view.from - Math.min(DEFAULT_STEPS[shownUnit] - 1, maxWidth)) < 1e-6 &&
      yLo === 0 &&
      yHi === 1,
  );

  /** Back to the opening window: the present, the usual width, every value. */
  function reset() {
    if (!view) return;
    still();
    const wide = DEFAULT_STEPS[shownUnit] - 1;
    if (spanEnd !== null) {
      pending = { atEnd: true, width: wide };
      spanEnd = null;
      setValues(0, 1);
    } else glide({ from: lastNum - wide, to: lastNum }, 0, 1);
    play('segment');
  }

  /** The present at the right edge, same zoom. */
  function goNow() {
    if (!view) return;
    still();
    const wide = view.to - view.from;
    if (spanEnd !== null) {
      pending = { atEnd: true, width: wide };
      spanEnd = null;
    } else glide({ from: lastNum - wide, to: lastNum });
    play('segment');
  }

  const canGoBack = $derived(!!view && !!data && (view.from > startNum + 1e-6 || (startNum === base && data.hasEarlier)));
  const canGoOn = $derived(!!view && (view.to < lastNum - 1e-6 || spanEnd !== null));

  /** ‹ ›: one window earlier or later, loading more steps past the loaded ones. */
  function page(direction: -1 | 1) {
    const at = heading ?? view;
    if (!at || !data) return;
    still();
    hover = null;
    const wide = at.to - at.from;
    if (direction < 0) {
      if (at.from - wide >= startNum - 1e-6 || !(startNum === base && data.hasEarlier)) {
        glide({ from: at.from - wide, to: at.to - wide });
      } else {
        const end = Math.floor(at.from);
        pending = { from: end - wide, width: wide };
        loadUntil(end);
      }
    } else if (at.to + wide <= lastNum + 1e-6 || spanEnd === null) {
      glide({ from: at.from + wide, to: at.to + wide });
    } else {
      const start = Math.ceil(at.to);
      pending = { from: start, width: wide };
      loadUntil(start + SPAN_STEPS[shownUnit] - 1);
    }
    play('segment');
  }

  /** Load the steps ending with step `last`; up to the present (and following it) if it's reached. */
  function loadUntil(last: number) {
    spanEnd = last >= stepNumber(shownUnit, Date.now() / 1000) ? null : stepStart(shownUnit, last);
  }

  function chooseX(event: Event) {
    still();
    xUnit = (event.currentTarget as HTMLSelectElement).value as TimeUnit;
    spanEnd = null;
    view = null;
    pending = null;
    follow = true;
    setValues(0, 1);
    hover = null;
    play('segment');
  }
  function chooseY(event: Event) {
    yUnit = (event.currentTarget as HTMLSelectElement).value as ValueUnit;
    play('segment');
  }
  function toggle(id: string) {
    hidden = hidden.includes(id) ? hidden.filter((h) => h !== id) : [...hidden, id];
    play(hidden.includes(id) ? 'off' : 'on');
  }

  // ---- Data → curves
  interface Curve {
    id: string;
    label: string;
    color: string;
    dashed: boolean;
    raw: number[];
  }

  const curves = $derived.by((): Curve[] => {
    if (!data) return [];
    const list: Curve[] = [
      { id: 'total', label: t('Temps total'), color: 'var(--fg)', dashed: false, raw: data.total },
      { id: 'counted', label: t('Sans les activités décochées'), color: 'var(--fg-2)', dashed: true, raw: data.counted },
    ];
    for (const category of categoryList()) {
      const found = data.activities.find((activity) => activity.id === category.id);
      if (found) list.push({ id: category.id, label: category.label, color: category.color, dashed: false, raw: found.seconds });
    }
    return list;
  });

  // Step indexes (into the loaded figures) of the window's edges.
  const fromIdx = $derived(view ? view.from - base : 0);
  const toIdx = $derived(view ? view.to - base : 0);
  /** Steps drawn: the visible ones and one more on each side, so curves reach the edges. */
  const sliceLo = $derived(Math.max(0, startNum - base, Math.floor(fromIdx) - 1));
  const sliceHi = $derived(Math.max(sliceLo, Math.min(lastStep, Math.ceil(toIdx) + 1)));
  /** Steps fully on screen. */
  const visLo = $derived(Math.max(sliceLo, Math.ceil(fromIdx - 1e-9)));
  const visHi = $derived(Math.min(sliceHi, Math.floor(toIdx + 1e-9)));

  /** Values of the drawn steps, in the chosen unit; added up from the window's left edge. */
  function convert(raw: number[]): number[] {
    const out: number[] = [];
    const first = Math.max(sliceLo, Math.floor(fromIdx + 1e-9));
    let sum = 0;
    for (let i = sliceLo; i <= sliceHi; i++) {
      if (!cumulative) out.push((raw[i] ?? 0) / Y_SECONDS[yUnit]);
      else {
        if (i >= first) sum += raw[i] ?? 0;
        out.push(sum / Y_SECONDS[yUnit]);
      }
    }
    return out;
  }

  const plotted = $derived(
    view ? curves.filter((curve) => !hidden.includes(curve.id)).map((curve) => ({ ...curve, values: convert(curve.raw) })) : [],
  );
  const valueOf = (values: number[], i: number) => values[i - sliceLo] ?? 0;
  const empty = $derived(!data || !view || data.total.slice(visLo, visHi + 1).every((seconds) => seconds === 0));

  // ---- Value axis
  const visibleMax = $derived(
    Math.max(0, ...plotted.flatMap((curve) => curve.values.slice(visLo - sliceLo, visHi - sliceLo + 1))),
  );
  const fullTop = $derived(niceTop(visibleMax));
  const vLo = $derived(yLo * fullTop);
  const vHi = $derived(yHi * fullTop);
  const yStep = $derived(niceStep(vHi - vLo));
  const yTicks = $derived.by(() => {
    const ticks: number[] = [];
    // "+ 0" turns -0 into 0 (written "-0" otherwise).
    for (let k = Math.ceil(vLo / yStep - 1e-9); k * yStep <= vHi * (1 + 1e-9) + 1e-12; k++) ticks.push(k * yStep + 0);
    return ticks;
  });
  const tickDigits = $derived(decimals(yStep));
  const unitShort = $derived(SHORT[locale.lang][yUnit]);

  const numberFormats = new Map<string, Intl.NumberFormat>();
  function formatNumber(value: number, digits: number): string {
    const key = `${dateLocale()}|${digits}`;
    let format = numberFormats.get(key);
    if (!format) numberFormats.set(key, (format = new Intl.NumberFormat(dateLocale(), { maximumFractionDigits: digits })));
    return format.format(value);
  }
  function formatTick(value: number): string {
    return `${formatNumber(value, tickDigits)} ${unitShort}`;
  }
  function formatValue(value: number): string {
    return `${formatNumber(value, value === 0 ? 0 : value < 10 ? 2 : value < 100 ? 1 : 0)} ${unitShort}`;
  }

  // ---- Scales
  /** Room for the value labels ("300 000 s" needs more than "2 h"). */
  const left = $derived(Math.round(16 + 6.2 * Math.max(4, ...yTicks.map((tick) => formatTick(tick).length))));
  const plotWidth = $derived(Math.max(10, width - left - PAD.right));
  const plotHeight = HEIGHT - PAD.top - PAD.bottom;
  const xAt = (i: number) => left + (toIdx > fromIdx ? ((i - fromIdx) / (toIdx - fromIdx)) * plotWidth : plotWidth / 2);
  const yAt = (value: number) => PAD.top + plotHeight * (1 - (value - vLo) / (vHi - vLo || 1));

  const paths = $derived(
    plotted.map((curve) => {
      const points = curve.values.map((value, k): [number, number] => [xAt(sliceLo + k), yAt(value)]);
      const d = smooth(points);
      const bottom = PAD.top + plotHeight;
      const area =
        points.length > 1 ? `${d} L${points[points.length - 1][0].toFixed(1)},${bottom} L${points[0][0].toFixed(1)},${bottom} Z` : '';
      return { ...curve, d, area };
    }),
  );

  // ---- Time labels
  const dateFormats = new Map<string, Intl.DateTimeFormat>();
  function short(options: Intl.DateTimeFormatOptions, ts: number): string {
    const key = `${dateLocale()}|${JSON.stringify(options)}`;
    let format = dateFormats.get(key);
    if (!format) dateFormats.set(key, (format = new Intl.DateTimeFormat(dateLocale(), options)));
    return format.format(new Date(ts * 1000));
  }
  /** "jeu. 26" / "Thu 26" (English dates would say "26 Thu"). */
  function dayLabel(ts: number): string {
    return `${short({ weekday: 'short' }, ts)} ${new Date(ts * 1000).getDate()}`;
  }
  function tickLabel(ts: number, every: number): string {
    const date = new Date(ts * 1000);
    switch (shownUnit) {
      case 'second':
        return every >= 60 ? short({ hour: '2-digit', minute: '2-digit' }, ts) : short({ hour: '2-digit', minute: '2-digit', second: '2-digit' }, ts);
      case 'minute':
        return date.getHours() === 0 && date.getMinutes() === 0
          ? dayLabel(ts)
          : short({ hour: '2-digit', minute: '2-digit' }, ts);
      case 'hour':
        return date.getHours() === 0 ? dayLabel(ts) : formatHour(date.getHours());
      case 'day':
        if (every >= 30) return date.getMonth() === 0 ? short({ month: 'short', year: 'numeric' }, ts) : short({ month: 'short' }, ts);
        return dayLabel(ts);
      case 'week':
        return short({ day: 'numeric', month: 'short' }, ts);
      case 'month':
        return date.getMonth() === 0 ? short({ month: 'short', year: 'numeric' }, ts) : short({ month: 'short' }, ts);
      case 'year':
        return String(date.getFullYear());
    }
  }
  function fullLabel(ts: number): string {
    switch (shownUnit) {
      case 'second':
        return short({ weekday: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit' }, ts);
      case 'minute':
        return short({ weekday: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }, ts);
      case 'hour':
        return `${short({ weekday: 'short', day: 'numeric', month: 'short' }, ts)} · ${formatHour(new Date(ts * 1000).getHours())}`;
      case 'day':
        return short({ weekday: 'long', day: 'numeric', month: 'long' }, ts);
      case 'week':
        return t('Semaine du {date}', { date: short({ day: 'numeric', month: 'long', year: 'numeric' }, ts) });
      case 'month':
        return short({ month: 'long', year: 'numeric' }, ts);
      case 'year':
        return String(new Date(ts * 1000).getFullYear());
    }
  }

  const xTicks = $derived.by(() => {
    if (!data || !view) return { every: 1, list: [] as number[] };
    const every = tickEvery(shownUnit, toIdx - fromIdx + 1, plotWidth);
    const list: number[] = [];
    for (let i = Math.max(0, Math.ceil(fromIdx - 1e-9)); i <= Math.min(steps - 1, Math.floor(toIdx + 1e-9)); i++) {
      if (isTick(shownUnit, data.edges[i], base + i, every)) list.push(i);
    }
    return { every, list };
  });
  const anchorAt = (x: number) => (x - left < 26 ? 'start' : left + plotWidth - x < 26 ? 'end' : 'middle');

  const range = $derived(
    view
      ? `${fullLabel(stepStart(shownUnit, Math.ceil(view.from - 1e-9)))} → ${fullLabel(stepStart(shownUnit, Math.floor(view.to + 1e-9)))}`
      : '',
  );

  // ---- Time slider: its overview of the loaded steps, and the window on it
  const overview = $derived.by(() => {
    if (!data) return { line: '', area: '' };
    const totals = squeeze(data.total.slice(startNum - base, lastStep + 1), Math.max(2, Math.floor(plotWidth / 3)));
    const top = Math.max(1, ...totals);
    const points = totals.map((value, k): [number, number] => [
      totals.length === 1 ? 500 : (k / (totals.length - 1)) * 1000,
      96 - (value / top) * 80,
    ]);
    const line = smooth(points);
    return { line, area: points.length > 1 ? `${line} L1000,100 L0,100 Z` : '' };
  });
  const navLo = $derived(view && reach > 0 ? (view.from - startNum) / reach : 0);
  const navHi = $derived(view && reach > 0 ? (view.to - startNum) / reach : 1);

  function setNavigator(lo: number, hi: number) {
    still();
    hover = null;
    setView(startNum + lo * reach, startNum + hi * reach);
  }

  // ---- Pointer and wheel on the chart
  let svg: SVGSVGElement;
  type Region = 'plot' | 'time' | 'values';

  function regionAt(x: number, y: number): Region | null {
    const bottom = PAD.top + plotHeight;
    if (x >= left && x <= left + plotWidth && y >= PAD.top - 6 && y <= bottom) return 'plot';
    if (x < left && y >= PAD.top - 6 && y <= bottom) return 'values';
    if (y > bottom && x >= left - 10 && x <= left + plotWidth + 10) return 'time';
    return null;
  }
  function local(event: MouseEvent) {
    const box = svg.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }
  /** Step number under x; place on the value axis (0 bottom, 1 top of the full height) under y. */
  const stepAtX = (x: number) => (view ? view.from + ((x - left) / plotWidth) * (view.to - view.from) : 0);
  const placeAtY = (y: number) => yLo + (1 - (y - PAD.top) / plotHeight) * (yHi - yLo);

  /** Wheel events that may be cancelled: zooming must not scroll the page. */
  function wheel(node: SVGSVGElement, handler: (event: WheelEvent) => void) {
    const listener = (event: WheelEvent) => handler(event);
    node.addEventListener('wheel', listener, { passive: false });
    return { destroy: () => node.removeEventListener('wheel', listener) };
  }

  function onwheel(event: WheelEvent) {
    if (!view) return;
    const { x, y } = local(event);
    const region = regionAt(x, y);
    if (!region) return;
    event.preventDefault();
    still();
    hover = null;
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? 400 : 1;
    const dx = event.deltaX * scale;
    const dy = event.deltaY * scale;
    if (region === 'values') return zoomValues(Math.exp(dy * 0.0025), placeAtY(y));
    if (event.shiftKey || Math.abs(dx) > Math.abs(dy)) {
      const shift = ((dx !== 0 ? dx : dy) / plotWidth) * (view.to - view.from);
      return setView(view.from + shift, view.to + shift);
    }
    zoomTime(Math.exp(dy * 0.0025), stepAtX(x));
  }

  let drag: { id: number; region: Region; x: number; y: number; from: number; to: number; lo: number; hi: number; moved: boolean } | null =
    null;
  let lastTap = { time: 0, x: 0, y: 0 };

  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0 || !view) return;
    const { x, y } = local(event);
    const region = regionAt(x, y);
    if (!region) return;
    still();
    drag = { id: event.pointerId, region, x: event.clientX, y: event.clientY, ...view, lo: yLo, hi: yHi, moved: false };
    svg.setPointerCapture(event.pointerId);
  }

  function onpointermove(event: PointerEvent) {
    if (drag && drag.id === event.pointerId) {
      const dx = event.clientX - drag.x;
      const dy = event.clientY - drag.y;
      if (!drag.moved && Math.hypot(dx, dy) < 4) return;
      drag.moved = true;
      grabbing = true;
      hover = null;
      if (drag.region !== 'values') {
        const shift = (-dx / plotWidth) * (drag.to - drag.from);
        setView(drag.from + shift, drag.to + shift);
      }
      const span = drag.hi - drag.lo;
      if (drag.region === 'values' || (drag.region === 'plot' && span < 1)) {
        const lo = drag.lo + (dy / plotHeight) * span;
        setValues(lo, lo + span);
      }
      return;
    }
    pointAt(event);
  }

  function onpointerup(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return;
    const tapped = !drag.moved;
    drag = null;
    grabbing = false;
    if (tapped) {
      // Two taps in a row: back to the opening window.
      const now = performance.now();
      if (now - lastTap.time < 350 && Math.hypot(event.clientX - lastTap.x, event.clientY - lastTap.y) < 8) {
        lastTap.time = 0;
        reset();
      } else lastTap = { time: now, x: event.clientX, y: event.clientY };
    }
    pointAt(event);
  }

  /** The step under the pointer, for the tooltip. */
  function pointAt(event: PointerEvent) {
    if (!view || !data || drag) return;
    const { x, y } = local(event);
    if (regionAt(x, y) !== 'plot') {
      hover = null;
      return;
    }
    const i = Math.round(fromIdx + ((x - left) / plotWidth) * (toIdx - fromIdx));
    hover = Math.max(visLo, Math.min(visHi, lastStep, i));
  }
</script>

<header class="header" data-tauri-drag-region>
  <div data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('Évolution')}</h1>
    <p class="sub" data-tauri-drag-region>{range}</p>
  </div>
  <div class="nav">
    {#if view && (spanEnd !== null || !follow)}
      <button class="now" onclick={goNow} transition:fade={{ duration: 150 }}>{t('Maintenant')}</button>
    {/if}
    <button class="round" aria-label={t('Plus tôt')} title={t('Plus tôt')} disabled={!canGoBack} onclick={() => page(-1)}>
      <Icon name="back" size={16} stroke={2.2} />
    </button>
    <button class="round" aria-label={t('Plus tard')} title={t('Plus tard')} disabled={!canGoOn} onclick={() => page(1)}>
      <Icon name="forward" size={16} stroke={2.2} />
    </button>
  </div>
</header>

<section class="card glass spot controls" use:spotlight>
  <label>
    <span>{t('Axe du temps')}</span>
    <select value={xUnit} onchange={chooseX}>
      {#each X_UNITS as unit (unit)}<option value={unit}>{NAMES[locale.lang][unit]}</option>{/each}
    </select>
  </label>
  <label>
    <span>{t("Temps d'écran en")}</span>
    <select value={yUnit} onchange={chooseY}>
      {#each Y_UNITS as unit (unit)}<option value={unit}>{NAMES[locale.lang][unit]}</option>{/each}
    </select>
  </label>
  <div class="cumul">
    <span>{t('Cumulé')}</span>
    <Switch
      checked={cumulative}
      label={t('Cumulé')}
      onchange={() => {
        cumulative = !cumulative;
        play(cumulative ? 'on' : 'off');
      }}
    />
  </div>
</section>

<section class="card glass spot chart-card" use:spotlight>
  <div class="toolbar">
    <p class="hint">{t("Molette : zoomer · Glisser : se déplacer · Double-clic : vue d'origine")}</p>
    <div class="tools">
      <button
        class="tool"
        aria-label={t('Dézoomer')}
        title={t('Dézoomer')}
        disabled={!view || view.to - view.from >= maxWidth - 1e-6}
        onclick={() => zoomStep(ZOOM_STEP)}
      >
        <Icon name="minimize" size={15} stroke={2.2} />
      </button>
      <button
        class="tool"
        aria-label={t('Zoomer')}
        title={t('Zoomer')}
        disabled={!view || view.to - view.from <= minWidth + 1e-6}
        onclick={() => zoomStep(1 / ZOOM_STEP)}
      >
        <Icon name="plus" size={15} stroke={2.2} />
      </button>
      <button class="tool" aria-label={t("Vue d'origine")} title={t("Vue d'origine")} disabled={!view || isOrigin} onclick={reset}>
        <Icon name="fit" size={15} stroke={2} />
      </button>
    </div>
  </div>

  <div class="chart" class:grabbing bind:clientWidth={width}>
    <svg
      bind:this={svg}
      viewBox="0 0 {width} {HEIGHT}"
      {width}
      height={HEIGHT}
      role="img"
      aria-label={t("Temps d'écran au fil du temps")}
      use:wheel={onwheel}
      onpointerdown={onpointerdown}
      onpointermove={onpointermove}
      onpointerup={onpointerup}
      onpointercancel={onpointerup}
      onpointerleave={() => {
        if (!drag) hover = null;
      }}
    >
      <defs>
        <linearGradient id="trend-area" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="var(--fg)" stop-opacity="0.12" />
          <stop offset="1" stop-color="var(--fg)" stop-opacity="0" />
        </linearGradient>
        <!-- The curves' glow: a blurred copy under them, in their own colors. -->
        <filter id="trend-glow" x="-2%" y="-10%" width="104%" height="120%">
          <feGaussianBlur in="SourceGraphic" stdDeviation="2.6" result="blur" />
          <feMerge>
            <feMergeNode in="blur" />
            <feMergeNode in="SourceGraphic" />
          </feMerge>
        </filter>
        <!-- Curves stay in the plot (a little glow may spill past an axis that isn't zoomed). -->
        <clipPath id="trend-clip">
          <rect
            x={left}
            y={PAD.top - (yHi < 1 ? 0 : 10)}
            width={plotWidth}
            height={plotHeight + (yHi < 1 ? 0 : 10) + (yLo > 0 ? 0 : 10)}
          />
        </clipPath>
      </defs>
      <rect class="hit values" x="0" y={PAD.top} width={left} height={plotHeight} />
      <rect class="hit time" x={left} y={PAD.top + plotHeight} width={plotWidth} height={PAD.bottom} />
      <rect class="hit plot" x={left} y={PAD.top} width={plotWidth} height={plotHeight} />
      {#each yTicks as tick (tick)}
        <line class="grid" x1={left} x2={left + plotWidth} y1={yAt(tick)} y2={yAt(tick)} />
        <text class="y-label" x={left - 10} y={yAt(tick)} dy="0.35em">{formatTick(tick)}</text>
      {/each}
      {#each xTicks.list as i (i)}
        <line class="grid upright" x1={xAt(i)} x2={xAt(i)} y1={PAD.top} y2={PAD.top + plotHeight} />
        <text class="x-label" x={xAt(i)} y={HEIGHT - 8} text-anchor={anchorAt(xAt(i))}>
          {data ? tickLabel(data.edges[i], xTicks.every) : ''}
        </text>
      {/each}
      <g clip-path="url(#trend-clip)">
        {#each paths as curve (curve.id)}
          {#if curve.id === 'total' && curve.area}
            <path class="area" d={curve.area} fill="url(#trend-area)" />
          {/if}
        {/each}
        <g filter="url(#trend-glow)">
          {#each [...paths].reverse() as curve (curve.id)}
            <path class="line" class:dashed={curve.dashed} d={curve.d} style:stroke={curve.color} />
          {/each}
        </g>
        {#if hover !== null}
          <line class="cursor" x1={xAt(hover)} x2={xAt(hover)} y1={PAD.top} y2={PAD.top + plotHeight} />
          {#each paths as curve (curve.id)}
            <circle cx={xAt(hover)} cy={yAt(valueOf(curve.values, hover))} r="4.5" style:fill={curve.color} class="dot" />
          {/each}
        {/if}
      </g>
    </svg>
    {#if empty && view}
      <p class="empty" style:--left="{left}px" transition:fade={{ duration: 200 }}>{t("Rien d'enregistré sur cette période.")}</p>
    {/if}
    {#if hover !== null && data}
      <div class="tip glass" class:left={xAt(hover) > width / 2} style:--x="{xAt(hover)}px">
        <p class="when">{fullLabel(data.edges[hover])}</p>
        {#each plotted as curve (curve.id)}
          <p class="row">
            <span class="swatch" class:dashed={curve.dashed} style:background={curve.color}></span>
            <span class="name">{curve.label}</span>
            <span class="value">{formatValue(valueOf(curve.values, hover))}</span>
          </p>
        {/each}
      </div>
    {/if}
    {#if view}
      <div class="values-slider" style:left="{left + plotWidth + 14}px" style:top="{PAD.top}px" style:height="{plotHeight}px">
        <RangeSlider
          vertical
          lo={yLo}
          hi={yHi}
          min={MIN_VALUES}
          labels={{ lo: t("Bas de l'axe des valeurs"), hi: t("Haut de l'axe des valeurs"), range: t('Valeurs affichées') }}
          describe={(at) => formatValue(at * fullTop)}
          onchange={(lo, hi) => {
            still();
            setValues(lo, hi);
          }}
        />
      </div>
    {/if}
  </div>

  {#if view}
    <div class="navigator" style:margin-left="{left}px" style:width="{plotWidth}px">
      <RangeSlider
        lo={navLo}
        hi={navHi}
        min={reach > 0 ? Math.min(1, minWidth / reach) : 1}
        max={reach > 0 ? Math.min(1, maxWidth / reach) : 1}
        labels={{ lo: t('Début de la période'), hi: t('Fin de la période'), range: t('Période affichée') }}
        describe={(at) => fullLabel(stepStart(shownUnit, Math.round(startNum + at * reach)))}
        onchange={setNavigator}
      >
        <svg class="mini" viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
          <path class="mini-area" d={overview.area} />
          <path class="mini-line" d={overview.line} />
        </svg>
      </RangeSlider>
    </div>
  {/if}

  <div class="legend">
    {#each curves as curve (curve.id)}
      <button
        class="chip"
        class:off={hidden.includes(curve.id)}
        aria-pressed={!hidden.includes(curve.id)}
        title={curve.id === 'counted' ? t('Les activités décochées dans Réglages → Activités ne comptent pas') : undefined}
        onclick={() => toggle(curve.id)}
      >
        <span class="swatch" class:dashed={curve.dashed} style:background={curve.color} style:color={curve.color}></span>
        {curve.label}
      </button>
    {/each}
  </div>
</section>

<style>
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 20px;
  }
  h1 {
    margin: 0;
    padding: 8px 0 2px;
    font-size: var(--fs-title);
    font-weight: 600;
    letter-spacing: -0.6px;
  }
  .sub {
    margin: 0;
    min-height: 1.4em;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .sub::first-letter {
    text-transform: uppercase;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .round {
    width: 38px;
    height: 38px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--fill-2);
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .round:active,
  .now:active,
  .tool:active {
    transform: scale(0.9);
  }
  .round:disabled,
  .tool:disabled {
    opacity: 0.3;
  }
  .now {
    height: 38px;
    padding: 0 16px;
    border-radius: 999px;
    background: var(--blue-soft);
    color: var(--blue);
    font-weight: 600;
    transition: transform 0.35s var(--spring);
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 16px 24px;
    height: auto;
    margin-bottom: 16px;
  }
  label {
    display: grid;
    gap: 6px;
    font-size: var(--fs-caption);
    color: var(--fg-2);
  }
  select {
    height: 40px;
    min-width: 160px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--r-tile);
    background: var(--fill-2);
    box-shadow: inset 0 0 0 0.5px var(--line);
    color: var(--fg);
    font: inherit;
    font-weight: 600;
  }
  select:focus-visible {
    outline: 2px solid var(--blue);
  }
  .cumul {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 40px;
    margin-left: auto;
    font-weight: 500;
  }
  .chart-card {
    height: auto;
  }
  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 6px;
  }
  .hint {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .tools {
    display: flex;
    gap: 6px;
  }
  .tool {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--fill-2);
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .chart {
    position: relative;
    width: 100%;
    user-select: none;
  }
  svg {
    display: block;
    overflow: visible;
    touch-action: none;
  }
  /* Only the invisible areas take the pointer: they set the cursor of each part. */
  svg > :not(.hit) {
    pointer-events: none;
  }
  .hit {
    fill: transparent;
  }
  .hit.plot {
    cursor: grab;
  }
  .hit.values {
    cursor: ns-resize;
  }
  .hit.time {
    cursor: ew-resize;
  }
  .grabbing .hit {
    cursor: grabbing;
  }
  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }
  .grid.upright {
    stroke-dasharray: 2 5;
    opacity: 0.7;
  }
  .y-label,
  .x-label {
    fill: var(--fg-3);
    font-size: 11px;
    font-family: var(--font);
  }
  .y-label {
    text-anchor: end;
  }
  .line {
    fill: none;
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .line.dashed {
    stroke-dasharray: 6 6;
    stroke-width: 2;
  }
  .cursor {
    stroke: var(--fg-3);
    stroke-width: 1;
    stroke-dasharray: 3 4;
  }
  .dot {
    stroke: var(--bg);
    stroke-width: 2;
  }
  .empty {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 30px;
    left: var(--left);
    display: grid;
    place-items: center;
    margin: 0;
    color: var(--fg-2);
    pointer-events: none;
  }
  .tip {
    position: absolute;
    top: 8px;
    left: calc(var(--x) + 14px);
    width: max-content;
    min-width: 200px;
    max-width: 320px;
    padding: 10px 12px;
    border-radius: 14px;
    /* Nearly opaque: the curves must not show through the figures. */
    background: color-mix(in srgb, var(--bg) 86%, transparent);
    pointer-events: none;
    font-size: var(--fs-label);
  }
  .tip.left {
    left: auto;
    right: calc(100% - var(--x) + 14px);
  }
  .when {
    margin: 0 0 6px;
    font-weight: 600;
  }
  .when::first-letter {
    text-transform: uppercase;
  }
  .row {
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    margin: 3px 0 0;
    color: var(--fg-2);
  }
  .row .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row .value {
    color: var(--fg);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .values-slider {
    position: absolute;
    width: 14px;
  }
  .navigator {
    height: 40px;
    margin-top: 6px;
  }
  .mini {
    display: block;
    width: 100%;
    height: 100%;
  }
  .mini-area {
    fill: color-mix(in srgb, var(--fg) 10%, transparent);
  }
  .mini-line {
    fill: none;
    stroke: var(--fg-2);
    stroke-width: 1.2;
    vector-effect: non-scaling-stroke;
  }
  .swatch {
    width: 12px;
    height: 3px;
    border-radius: 2px;
  }
  .swatch.dashed {
    background: repeating-linear-gradient(90deg, currentColor 0 3px, transparent 3px 5px) !important;
    color: var(--fg-2);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 16px;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 14px 0 12px;
    border-radius: 999px;
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    font-size: var(--fs-label);
    font-weight: 500;
    transition:
      opacity 0.2s,
      transform 0.35s var(--spring);
  }
  .chip .swatch {
    box-shadow: 0 0 8px currentColor;
  }
  .chip:active {
    transform: scale(0.95);
  }
  .chip.off {
    opacity: 0.4;
  }
</style>
