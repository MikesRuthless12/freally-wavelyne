/**
 * The mixer, as the UI sees it.
 *
 * ⛔ **The engine owns the mixer and this holds a projection of it.** Every
 * change is posted to Rust and the answer comes back from Rust; nothing here
 * edits a local copy and hopes the two agree. That is Build Philosophy §5 —
 * *"where two pieces of code can answer the same question, add a test that they
 * agree"* — resolved by not having two.
 *
 * ⚠ **`audible` is computed in Rust, not here.** The solo rule (a soloed track
 * inside a group, a soloed group, a muted ancestor beating a solo) is subtle
 * enough that a second implementation would get it wrong, and the failure —
 * silence when you solo something — is the one people report as "the mixer is
 * broken".
 */

import { create } from 'zustand';

import type { ChannelStrip } from '../bindings/ChannelStrip';
import type { MixerState } from '../bindings/MixerState';
import { callBackend } from '../lib/backend';

interface Store {
  readonly strips: readonly ChannelStrip[];
  /** ⚠ `false` until the first read answers. Outside Tauri it stays false. */
  readonly loaded: boolean;
}

export const useMixer = create<Store>(() => ({ strips: [], loaded: false }));

/**
 * The top of the fader's travel, in decibels.
 *
 * ⚠ **A mirror of `ronin_audio::mixer::MAX_FADER_DB`, and the duplication is
 * safe by construction rather than by discipline.** The engine clamps every
 * gain it is given, so a drift here changes how far this slider *travels* and
 * cannot change what the audio does. That is the difference between a mirrored
 * constant and a second source of truth.
 */
export const MAX_FADER_DB = 6;

/**
 * The bottom of the travel, and the point at which the fader is off.
 *
 * ⚠ Mirrors `ronin_audio::mixer::MIN_FADER_DB`. See above — and note that the
 * engine treats this value as **exactly** silent, so a fader at the bottom
 * produces zero rather than a very small number.
 */
export const MIN_FADER_DB = -96;

/** Reads the rack back from the engine. */
export async function refreshMixer(): Promise<void> {
  const state = await callBackend<MixerState>('mixer_state');
  if (state === undefined) return;
  useMixer.setState({ strips: state.strips, loaded: true });
}

/**
 * Posts a change and reads the result back.
 *
 * ⛔ **Refreshed after every change, and that is not laziness.** A fader move
 * changes one number, but a *solo* press changes `audible` on every strip in the
 * session — and a mute on a group changes it for all of its children. Updating
 * only the strip that was touched would leave the rest of the rack lit wrongly
 * until something else happened to refresh it.
 */
async function change(command: string, args: Record<string, unknown>): Promise<void> {
  await callBackend(command, args);
  await refreshMixer();
}

/** Moves a fader. */
export async function setGain(channel: number, gainDb: number): Promise<void> {
  await change('mixer_set_gain', { channel, gainDb });
}

/** Moves a pan control. */
export async function setPan(channel: number, pan: number): Promise<void> {
  await change('mixer_set_pan', { channel, pan });
}

/** Presses mute. */
export async function setMute(channel: number, mute: boolean): Promise<void> {
  await change('mixer_set_mute', { channel, mute });
}

/**
 * Presses solo.
 *
 * ⚠ `additive` is the `Ctrl`/`Cmd` modifier, and the *caller* reads it off the
 * event rather than this deciding — a store that sniffed the keyboard would be
 * a second place that knows what the modifier means.
 */
export async function pressSolo(channel: number, additive: boolean): Promise<void> {
  await change('mixer_press_solo', { channel, additive });
}

/**
 * Patches a strip to a device input, or unpatches it.
 *
 * ⚠ **Patched is not monitored.** Choosing an input does not make it audible —
 * see [[setMonitor]]. A producer who has selected a microphone and left
 * monitoring off wants the take recorded and their room quiet.
 */
export async function setInput(channel: number, input: number | null): Promise<void> {
  await change('mixer_set_input', { channel, input });
}

/**
 * Passes a strip's input through to the output, or stops.
 *
 * ⛔ **Off by default and it must stay that way.** A strip that monitored the
 * instant an input was chosen puts a live microphone into the monitors at
 * whatever volume they happen to be on, which is feedback in somebody's room.
 */
export async function setMonitor(channel: number, monitor: boolean): Promise<void> {
  await change('mixer_set_monitor', { channel, monitor });
}

/** Adds a track. */
export async function addTrack(name: string): Promise<void> {
  await change('mixer_add_track', { name });
}

/** Clears a latched clip indicator. */
export async function clearClip(channel: number): Promise<void> {
  await callBackend('meter_clear_clip', { channel });
}

/** ⚠ Tests only. */
export function resetMixerForTest(): void {
  useMixer.setState({ strips: [], loaded: false });
}
