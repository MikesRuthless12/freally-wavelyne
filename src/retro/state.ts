/**
 * ⛔⛔ **WAVELYNE RETRO RECORD'S PAGE STATE** — TASK-481–483. One store, so the indicator, the
 * panel, the menu and the key all read the same status, polled from the backend: five times a
 * second while anything is held or the panel is open, once a second otherwise.
 *
 * | State | What it means | The indicator |
 * |---|---|---|
 * | `off` | Capture off, nothing held | not drawn |
 * | `capturing` | ⛔ The input is being kept, now | lit, *Capturing* — it cannot be hidden |
 * | `waiting` | On, its mode holding it (stopped, nothing armed) | *Waiting* |
 * | `holding` | Off, still holding what it heard | *Holding* — until a save or the wipe |
 *
 * ⛔ **Nothing is captured before the producer says yes** (`consentRetro`), and capture never
 * starts by itself.
 */

import { create } from 'zustand';

import i18n from '../i18n';
import { chordFor } from '../lib/shortcuts';
import { projectChanged } from '../state/arrangement';
import type { RetroDestination } from '../bindings/RetroDestination';
import type { RetroSaved } from '../bindings/RetroSaved';
import type { RetroSettings } from '../bindings/RetroSettings';
import type { RetroStatus } from '../bindings/RetroStatus';
import type { RetroWave } from '../bindings/RetroWave';

import {
  retroCalibrate,
  retroCapture,
  retroLearn,
  retroSave,
  retroSet,
  retroStatus,
  retroTriggers,
  retroWave,
  retroWipe,
} from './api';

/** ⛔ The shortcut table's id for the in-app key. */
export const RETRO_KEY = 'transport.retroSave';

/** A selection on the waveform, in the store's frame numbers. */
export interface RetroSelection {
  readonly from: number;
  readonly to: number;
}

interface RetroStore {
  /** The panel is open. */
  readonly open: boolean;
  /** The last status, or `null` before the first (or with no backend). */
  readonly status: RetroStatus | null;
  /** The last waveform, while the panel is open. */
  readonly wave: RetroWave | null;
  /** The selection drawn on the waveform. */
  readonly selection: RetroSelection | null;
  /** ⛔ What the last command refused, in the producer's language. */
  readonly said: string | null;
  /** A save is running. */
  readonly saving: boolean;
}

const START: RetroStore = {
  open: false,
  status: null,
  wave: null,
  selection: null,
  said: null,
  saving: false,
};

export const useRetro = create<RetroStore>(() => START);

/** ⚠ Test seam: back to a fresh window's state. */
export function resetRetro(): void {
  useRetro.setState(START, true);
}

/** ⛔ Every refusal key the backend sends, and the catalogue's sentence for it. */
export const REFUSALS = [
  'notConsented',
  'nothingHeld',
  'nothingInRange',
  'overwritten',
  'noFolder',
  'notWritten',
  'notLanded',
  'unavailable',
  'noWorker',
  'rateChanged',
  'outOfMemory',
  'rate',
  'notRemembered',
  'hotkeyUnavailable',
  'hotkeyUnreadable',
  'hotkeyTaken',
  'trayUnavailable',
] as const;

/** ⛔ **A refusal as the producer reads it**: a `retro.*` key said, anything else as it came. */
export function refusalOf(error: string): string {
  if (!error.startsWith('retro.')) return error;
  const name = error.slice('retro.'.length);
  if (!(REFUSALS as readonly string[]).includes(name)) return error;
  return i18n.t(`retro.refused.${name}`);
}

/** ⛔ **A save as the producer reads it**, in the panel and the indicator alike: what, or why not. */
export function savedSaying(saved: RetroSaved): string {
  if (saved.problem) return refusalOf(saved.problem);
  return i18n.t(saved.notes > 0 ? 'retro.savedMidi' : 'retro.saved', {
    name: saved.name,
    clock: clock(saved.seconds),
  });
}

/** The status taken in, its refusal (if any) said. */
function took(status: RetroStatus | undefined, error: string | undefined): void {
  if (status !== undefined) useRetro.setState({ status });
  useRetro.setState({ said: error === undefined ? null : refusalOf(error) });
}

/** ⛔ The panel, open. */
export function openRetro(): void {
  useRetro.setState({ open: true });
  void refreshRetro();
}

/** The panel, closed (the selection with it). */
export function closeRetro(): void {
  useRetro.setState({ open: false, selection: null });
  void retroLearn(false);
}

/** The status, read again. */
export async function refreshRetro(): Promise<void> {
  const { value } = await retroStatus();
  if (value !== undefined) useRetro.setState({ status: value });
}

/** The widest waveform the backend draws (`retro::MAX_COLUMNS`). */
const MAX_COLUMNS = 4096;

/** The waveform, read again, in `columns`. */
export async function refreshWave(columns: number): Promise<void> {
  const { value } = await retroWave(Math.max(1, Math.min(MAX_COLUMNS, Math.round(columns))));
  if (value !== undefined) useRetro.setState({ wave: value });
}

/** ⛔ Capture on or off. */
export async function setCapture(on: boolean): Promise<void> {
  const { value, error } = await retroCapture(on);
  took(value, error);
}

/** ⛔⛔ **The producer's yes**, once — and capture on. */
export async function consentRetro(): Promise<void> {
  const settings = useRetro.getState().status?.settings;
  if (settings === undefined) return;
  const { error } = await retroSet({ ...settings, consented: true });
  if (error !== undefined) {
    took(undefined, error);
    return;
  }
  await setCapture(true);
}

/** ⛔ The panic wipe. */
export async function wipeRetro(): Promise<void> {
  const { value, error } = await retroWipe();
  useRetro.setState({ selection: null, wave: null });
  took(value, error);
}

/** The gate measures the room. */
export async function calibrateRetro(): Promise<void> {
  const { value, error } = await retroCalibrate();
  took(value, error);
}

/** The foot-switch learns, or stops learning. */
export async function learnFootswitch(on: boolean): Promise<void> {
  const { value, error } = await retroLearn(on);
  took(value, error);
}

/** ⛔ Settings changed — one field or several. */
export async function changeRetro(patch: Partial<RetroSettings>): Promise<void> {
  const settings = useRetro.getState().status?.settings;
  if (settings === undefined) return;
  const { value, error } = await retroSet({ ...settings, ...patch });
  took(value, error);
}

/** The selection on the waveform, or none. */
export function selectRetro(selection: RetroSelection | null): void {
  useRetro.setState({ selection });
}

/** What a save asks for, as the page writes it (the binding's `RetroSaveAsk`, its blanks left out). */
export interface RetroAsk {
  /** `all`, `last`, `selection`, or anything else for what one press saves. */
  readonly range: string;
  readonly seconds?: number;
  readonly from?: number;
  readonly to?: number;
  readonly destination?: RetroDestination;
  /** What pressed it: `key`, `panel`. */
  readonly by?: string;
}

/** ⛔⛔ **A save** — the range asked for; the seam absorbed when it landed as clips. */
export async function saveRetro(ask: RetroAsk): Promise<RetroSaved | null> {
  useRetro.setState({ saving: true });
  try {
    const { value, error } = await retroSave({
      range: ask.range,
      seconds: ask.seconds ?? null,
      from: ask.from ?? null,
      to: ask.to ?? null,
      destination: ask.destination ?? null,
      by: ask.by ?? 'panel',
    });
    if (value?.seam) await projectChanged(value.seam);
    useRetro.setState({ said: error === undefined ? null : refusalOf(error) });
    await refreshRetro();
    return value?.saved ?? null;
  } finally {
    useRetro.setState({ saving: false });
  }
}

/**
 * ⛔⛔ **THE IN-APP KEY** (`transport.retroSave`): the selection, when the panel shows one; what one
 * press saves, otherwise. ⚠ With nothing held, the panel opens instead — a key that did nothing
 * would teach the producer it is broken.
 */
export async function saveRetroByKey(): Promise<void> {
  const { status, selection, open } = useRetro.getState();
  const held = status !== null && status.state !== 'off' && status.heldSeconds > 0;
  if (!held) {
    openRetro();
    return;
  }
  if (open && selection !== null) {
    await saveRetro({ range: 'selection', from: selection.from, to: selection.to, by: 'key' });
    return;
  }
  await saveRetro({ range: 'key', by: 'key' });
}

/**
 * ⛔⛔ **THE OPT-IN TRIGGERS** — the global hotkey (on the in-app key's own chord, from the one
 * table) and the tray, in this window's language. Off by default; on only while each switch is.
 */
export async function applyRetroTriggers(hotkey: boolean, tray: boolean): Promise<void> {
  const { value, error } = await retroTriggers(hotkey, tray, chordFor(RETRO_KEY), {
    tooltip: i18n.t('retro.tray.tooltip'),
    save: i18n.t('retro.tray.save'),
    show: i18n.t('retro.tray.show'),
  });
  took(value, error);
}

/** Whether anything is held or captured: the poll runs faster, and the indicator shows. */
export function isLive(status: RetroStatus | null): boolean {
  return status !== null && status.state !== 'off';
}

/**
 * ⛔ **`ask` now, and again `wait()` ms after each answer**, until the stop it returns (for the
 * effect that started it) — never two asks in flight, and none after the stop.
 */
export function pollEvery(ask: () => Promise<void>, wait: () => number): () => void {
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tick = async () => {
    if (stopped) return;
    await ask();
    if (stopped) return;
    timer = setTimeout(() => void tick(), wait());
  };
  void tick();
  return () => {
    stopped = true;
    if (timer !== undefined) clearTimeout(timer);
  };
}

/**
 * ⛔ **The poll** — the status five times a second while anything is held or the panel is open,
 * once a second otherwise. Its stop, for the effect that started it.
 */
export function startRetroPolling(): () => void {
  return pollEvery(refreshRetro, () => {
    const { status, open } = useRetro.getState();
    return isLive(status) || open ? 200 : 1000;
  });
}

/** ⛔ How long, as the panel and the indicator write it: `m:ss` (or `h:mm:ss`). */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const rest = String(whole % 60).padStart(2, '0');
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}` : `${minutes}:${rest}`;
}

/** ⛔ Memory, as the panel writes it: MB to one decimal (GB past a thousand). */
export function memory(bytes: number): string {
  const megabytes = bytes / 1_000_000;
  return megabytes >= 1000 ? `${(megabytes / 1000).toFixed(2)} GB` : `${megabytes.toFixed(1)} MB`;
}
