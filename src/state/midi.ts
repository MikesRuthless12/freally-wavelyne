/**
 * ⛔⛔ **THE HARDWARE MIDI INPUT, AS SETTINGS ▸ MIDI SEES IT** — TASK-034.
 *
 * ▶ Nothing in the product ever opened a MIDI port. The Rust side
 * (`wavelyne_app::midiin`) now opens the chosen one, watches for it to be
 * unplugged and plugged back in, and remembers it in `midi.json`; this is the
 * page's view of that — the ports, the choice, and what became of it.
 *
 * ⚠ **Polled, and only while the section is open.** The status is cheap (no
 * MIDI stack is asked) and is read five times a second, because the activity
 * dot has to light while a key is being played. The port LIST asks the MIDI
 * stack, so it is read every two seconds — which is the hot-plug refresh the
 * section promises — and on the Refresh button.
 *
 * ⛔ **A reply from before a choice is dropped.** A status poll already in
 * flight when the producer picks a port would otherwise land after the
 * choice's own answer and draw the old port for a frame.
 *
 * ⛔⛔ **And how the keyboard plays** — TASK-381: transpose, bend range,
 * velocity curve and Chords, held by the backend (`MidiPlaying`, in
 * `midi.json` beside the port) and drawn from the status it answers, never
 * from what was asked for.
 */

import { create } from 'zustand';
import { stageSetting } from './settingsDraft';

import type { MidiPads } from '../bindings/MidiPads';
import type { MidiPlaying } from '../bindings/MidiPlaying';
import type { MidiPort } from '../bindings/MidiPort';
import type { MidiStatus } from '../bindings/MidiStatus';
import { callBackend } from '../lib/backend';
import { isPanelAwake } from './panels';

interface Store {
  /** The ports, or `null` before the first answer. */
  readonly ports: readonly MidiPort[] | null;
  /** ⛔ What the backend says, never what was asked for. `null` until it answers. */
  readonly status: MidiStatus | null;
  /** A choice is on its way. */
  readonly busy: boolean;
}

export const useMidi = create<Store>(() => ({ ports: null, status: null, busy: false }));

/** How often the status — and so the activity dot — is read. */
export const STATUS_MS = 200;

/** How often the port list is read — the hot-plug refresh. */
export const PORTS_MS = 2_000;

/**
 * ⛔ **How the keyboard plays before the backend has answered** — Rust's own
 * defaults (`MidiPlaying::default`): untransposed, a ±2 bend, as played, no
 * chords.
 */
export const DEFAULT_PLAYING: MidiPlaying = {
  transpose: 0,
  bendRange: 2,
  velocityCurve: 'linear',
  chords: false,
  chordSize: 3,
};

/**
 * ⛔ **The pad controller before the backend has answered** — TASK-380C,
 * Rust's own defaults (`MidiPads::default`): not learned, the common layout,
 * every finger.
 */
export const DEFAULT_PADS: MidiPads = { learned: null, layout: 'default', fingers: 'full' };

/** The widest transpose either way, in semitones — `midiin::MAX_TRANSPOSE`. */
export const MAX_TRANSPOSE = 48;

/** The widest bend range, in semitones — `midiin::MAX_BEND_RANGE`. */
export const MAX_BEND_RANGE = 48;

/**
 * ⛔ Which answer is current. Bumped by every choice, so a status poll sent
 * before it is recognised and dropped — see the module header.
 */
let generation = 0;

/** Reads the ports. ⚠ No backend is an empty list, not a wait. */
export async function refreshMidiPorts(): Promise<void> {
  const ports = await callBackend<MidiPort[]>('midi_inputs');
  useMidi.setState({ ports: ports ?? [] });
}

/**
 * ⛔ **The status read once** — the poll's read, and TASK-380C's: the stage
 * reads the pad controller's layout and fingers off it while it shows the
 * pads, with Settings ▸ MIDI shut.
 */
export async function readMidiStatus(): Promise<void> {
  const mine = generation;
  const status = await callBackend<MidiStatus>('midi_input_status');
  if (status !== undefined && mine === generation) useMidi.setState({ status });
}

/**
 * ⛔ **Chooses a port, or none.** The backend closes the old one first.
 *
 * ⚠ `finally`, so a rejected call cannot leave the list disabled for ever.
 */
export async function chooseMidiInput(name: string | null): Promise<void> {
  generation += 1;
  useMidi.setState({ busy: true });
  try {
    const status = await callBackend<MidiStatus>('midi_input_select', { name });
    if (status !== undefined) useMidi.setState({ status });
  } finally {
    useMidi.setState({ busy: false });
  }
  await refreshMidiPorts();
}

/**
 * ⛔⛔ **HOW THE KEYBOARD PLAYS, CHANGED** — TASK-381. The whole of it is sent,
 * so the backend never has to guess what an absent field meant, and the
 * status it answers is what the panel then draws.
 *
 * ⚠ A choice like any other: a status poll in flight is dropped (see the
 * module header), so the old settings never flash back.
 */
export function playMidiAs(playing: MidiPlaying): Promise<void> {
  return chooseSetting('midi_input_play_as', { playing });
}

/**
 * ⛔⛔ **THE PAD CONTROLLER, CHANGED** — TASK-380C: the learned map, the
 * layout and the fingers, sent whole and written to `midi.json` with the port;
 * the status it answers is what the panel draws.
 */
export function setMidiPads(pads: MidiPads): Promise<void> {
  return chooseSetting('midi_input_pads', { pads });
}

/**
 * The pad controller's map, layout and fingers, staged in Settings' draft: Apply sends them whole
 * (the owner, 2026-11-17: Settings saves nothing until Apply or OK). A finished Learn's map too.
 */
export function stagePads(next: MidiPads, live: MidiPads): void {
  stageSetting('midi', 'midi.pads', next, { live, commit: () => setMidiPads(next) });
}

/** ⚠ A setting chosen: a poll in flight is dropped, and the status answered is drawn. */
async function chooseSetting(command: string, args: Record<string, unknown>): Promise<void> {
  generation += 1;
  const status = await callBackend<MidiStatus>(command, args);
  if (status !== undefined) useMidi.setState({ status });
}

/**
 * ⛔⛔ **A READ THAT IS STILL ON ITS WAY IS NOT ASKED AGAIN** — H2 item 18.
 *
 * ▶ The status is read five times a second, and a slow MIDI driver (the
 * hot-plug watcher asking it for the port list) made the backend slow to
 * answer — so the interval stacked one call behind another, five a second,
 * for as long as it stayed slow. A tick while the last read is unanswered is
 * skipped.
 *
 * ⚠ **One guard per poll session**, made when the poll starts: a read that
 * never answers holds only its own session's guard, and the next time the
 * section opens starts clean.
 */
function guarded(read: () => Promise<void>): () => void {
  let busy = false;
  return () => {
    if (busy) return;
    busy = true;
    void read().finally(() => {
      busy = false;
    });
  };
}

let statusTimer: ReturnType<typeof setInterval> | undefined;
let portsTimer: ReturnType<typeof setInterval> | undefined;
let watchers = 0;

/**
 * Starts polling until the returned function is called.
 *
 * ⚠ Reference-counted, like `watchAudio`, so two views of it do not have the
 * first to close stop the poll for the other.
 */
export function watchMidi(): () => void {
  watchers += 1;
  if (watchers === 1) {
    const pollStatus = guarded(readMidiStatus);
    const pollPorts = guarded(refreshMidiPorts);
    pollStatus();
    pollPorts();
    // ⛔ TASK-679D (L6): nothing asked while this window is out of sight.
    statusTimer = setInterval(() => {
      if (isPanelAwake()) pollStatus();
    }, STATUS_MS);
    portsTimer = setInterval(() => {
      if (isPanelAwake()) pollPorts();
    }, PORTS_MS);
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    watchers -= 1;
    if (watchers === 0) {
      clearInterval(statusTimer);
      clearInterval(portsTimer);
      statusTimer = undefined;
      portsTimer = undefined;
    }
  };
}
