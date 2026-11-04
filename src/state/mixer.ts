/**
 * The mixer, as the UI sees it.
 *
 * ⛔ **A track is a PROJECT entity, and the rack is a projection of it.**
 * TASK-045B. Every gesture here names a `trackId` and becomes an `Operation`,
 * so a fader move is undoable, saved, journalled and — in Phase 9 — broadcast,
 * exactly like every other change in the product.
 *
 * ⚠ **This replaced a rack that edited `wavelyne_audio::mixer::Mixer` directly.**
 * Nothing in the interface committed a project operation, so Undo and Redo were
 * permanently greyed out, the unsaved marker never appeared and the journal was
 * always empty — with a full set of green tests proving the model could do all
 * of it. See `crates/wavelyne-app/src/mixer.rs`.
 *
 * ⛔ **One direction.** Nothing here edits a local copy and hopes the two
 * agree — Build Philosophy §5, resolved by not having two.
 *
 * ⚠ **`audible` is computed in Rust, not here.** The solo rule (a soloed track
 * inside a group, a soloed group, a muted ancestor beating a solo) is subtle
 * enough that a second implementation would get it wrong, and the failure —
 * silence when you solo something — is the one people report as "the mixer is
 * broken".
 */

import { readAttention, shareAttention } from './across';
import type { SeamState } from '../bindings/SeamState';
import type { StripFxField } from '../bindings/StripFxField';
import { callBackend } from '../lib/backend';
import { sendLatest } from '../lib/sendLatest';

import { commitSeam } from './commit';
import { absorb, useMixer } from './seam';

export { useMixer } from './seam';

/**
 * The top of the fader's travel, in decibels.
 *
 * ⚠ **A mirror of `wavelyne_audio::mixer::MAX_FADER_DB`, and the duplication is
 * safe by construction rather than by discipline.** The engine clamps every
 * gain it is given, so a drift here changes how far this slider *travels* and
 * cannot change what the audio does. That is the difference between a mirrored
 * constant and a second source of truth.
 */
export const MAX_FADER_DB = 6;

/**
 * The bottom of the travel, and the point at which the fader is off.
 *
 * ⚠ Mirrors `wavelyne_audio::mixer::MIN_FADER_DB`. See above — and note that the
 * engine treats this value as **exactly** silent, so a fader at the bottom
 * produces zero rather than a very small number.
 */
export const MIN_FADER_DB = -96;

/**
 * The longest a track may be named, in characters — **owner's requirement**.
 *
 * ⚠ **This is a product limit, not a safety one, and they are different
 * numbers on purpose.** `wavelyne_project::op::MAX_NAME_LEN` is 512 *bytes* and
 * exists because a project file is untrusted input; it says nothing about what
 * is usable. A track header is 196 px wide, so a name past this is an ellipsis
 * and nothing else — and a name nobody can read is a name nobody can pick out
 * of a session.
 *
 * ⛔ **Safe by construction rather than by discipline.** `maxLength` counts
 * UTF-16 code units, and the worst case is 4 bytes each — so 64 of them is at
 * most 256 bytes, which cannot reach the model's cap in any script. A drift
 * here changes what a producer may type and cannot produce a name Rust refuses.
 */
export const MAX_TRACK_NAME_LEN = 64;

/** Reads the rack back from the engine. */
export async function refreshMixer(): Promise<void> {
  absorb(await callBackend<SeamState>('mixer_state'));
}

/**
 * Posts a change and lands the whole answer.
 *
 * ⛔ **One round trip, not two.** Every mixer command returns the whole seam,
 * because a change to one strip changes others: a solo press changes `audible`
 * on every strip in the session, and a mute on a group changes it for all of
 * its children. It used to post and then read back separately, which meant two
 * sequential IPC hops before a button visibly moved — owner's requirement,
 * 2026-08-26: pressing a button has to feel instantaneous.
 *
 * ⛔ **And it lands through `absorb`, which is why it says `SeamState`.** These
 * commands answered with `MixerState` until Phase Gate 4. `MixerState` carries
 * no `summary`, so a mixer edit reached `useMixer` and nothing else: the strip
 * moved, `File ▸ Undo` stayed greyed out, the unsaved dot stayed dark and the
 * arrangement's headers still showed the tracks from before the edit. ⚠ A
 * producer who worked only in the mixer and quit was never warned they had
 * unsaved work. Found by driving the shipped binary, not by a test — every test
 * asserted on the rack that came back, which was correct the whole time.
 */
async function change(command: string, args: Record<string, unknown>): Promise<boolean> {
  // ⛔ **Through `commitSeam`, with the rack's one `refuse`** — DRIFT, code
  // review 2026-09-24. This kept its refusal and left clearing it to `absorb`,
  // which did it on ANY newer answer — so a peer's edit, or a press sent before
  // the refused one, wiped the sentence. See `state/commit.ts` for the rule.
  return commitSeam(command, args, refuseMixer);
}

/**
 * ⚠ **One function, not an arrow per call**, because `commitSeam` keeps its
 * ordering per `refuse` — see its `decided`.
 */
function refuseMixer(problem: string | undefined): void {
  useMixer.setState({ problem });
}

/** Clears whatever was refused last. */
export function dismissMixerProblem(): void {
  useMixer.setState({ problem: undefined });
}

/**
 * Moves a fader.
 *
 * ⚠ `track` is `null` for the master, which is a project **field** rather than
 * a `Track` — it is the one channel nobody adds, removes, arms or folds into a
 * group. See `wavelyne_project::op::ProjectField::MasterGainDb`.
 *
 * ⛔⛔ **THROUGH `sendLatest`, AND THAT IS NOT AN OPTIMISATION.** `ChannelStrip`
 * calls this out of the fader's `onpointermove` without awaiting it, and
 * `mixer_set_gain` is `#[tauri::command(async)]` — so a drag put sixty to a
 * hundred and twenty independent tasks a second into a commit that is not
 * atomic, and the order they landed in was the operating system's business.
 * ⛔ A drag that changed direction could commit its values **backwards**; the
 * fader draws from `strip.gainDb` and holds no position of its own, so it
 * simply jumped back and stayed there. See `sendLatest` for the whole of it.
 */
export function setGain(track: string | null, gainDb: number): Promise<void> {
  // ⚠ **Keyed by the control, not the command.** Two faders dragged at once
  // are two independent numbers and must not wait for each other; `null` is the
  // master, which is a channel like any other as far as this is concerned.
  return sendLatest(`gain:${track ?? 'master'}`, () => change('mixer_set_gain', { track, gainDb }));
}

/** Moves a pan control. ⚠ See [[setGain]] for the master and for `sendLatest`. */
export function setPan(track: string | null, pan: number): Promise<void> {
  return sendLatest(`pan:${track ?? 'master'}`, () => change('mixer_set_pan', { track, pan }));
}

/**
 * ⛔ **Which of a strip's seven knobs** — Freally Flipcopy's grid. The names are
 * `ChannelStrip.fx`'s own keys, so a knob is read and turned by one name.
 */
export type { StripFxField };

/**
 * ⛔⛔ **Turns one of a strip's knobs** — Low, Mid, High (−18 to +18 dB), Room,
 * Echo, Heat, Pitch Mod and Granular (0 to 1), or the strip compressor's switch
 * (0 or 1) and settings (TASK-423). Every grid knob's default is zero, and zero
 * is that stage switched out: exact bypass; the compressor's settings rest where
 * the engine starts them (`COMPRESSOR_FX`), and off it is bypassed too. ⚠ Rust
 * refuses a value past a knob's travel, as it refuses a pan past ±1 — see
 * `StripFxField::range`.
 *
 * ⚠ **`null` is the master**, whose one knob is Granular (Handscore's master had
 * it); Rust refuses any other field on it.
 *
 * ⛔⛔ **Through `sendLatest`, keyed by the track AND the knob**, for the reason
 * [[setGain]] gives at length: a knob drag sends from `onpointermove` without
 * awaiting, and two knobs dragged at once are two independent numbers.
 */
export function setStripFx(
  track: string | null,
  field: StripFxField,
  value: number,
): Promise<void> {
  return sendLatest(`fx:${track ?? 'master'}:${field}`, () =>
    change('mixer_set_fx', { track, field, value }),
  );
}

/** Presses mute. */
export async function setMute(track: string, mute: boolean): Promise<void> {
  await change('mixer_set_mute', { track, mute });
}

/**
 * Presses solo.
 *
 * ⚠ `additive` is the `Ctrl`/`Cmd` modifier, and the *caller* reads it off the
 * event rather than this deciding — a store that sniffed the keyboard would be
 * a second place that knows what the modifier means.
 */
export async function pressSolo(track: string, additive: boolean): Promise<void> {
  await change('mixer_press_solo', { track, additive });
}

/**
 * ⛔ **Solos `track` alone** — every other solo out, this one in — as ONE
 * operation, one undo, whatever was soloed (S1-1, the M3 review). ⚠ Not a
 * press: a press on a track soloed beside others clears every solo, so the
 * stage's Backing took two, and a failed second left nothing soloed.
 */
export async function soloAlone(track: string): Promise<void> {
  await change('mixer_solo_alone', { track });
}

/**
 * Patches a strip to a device input, or unpatches it.
 *
 * ⚠ **Patched is not monitored.** Choosing an input does not make it audible —
 * see [[setMonitor]]. A producer who has selected a microphone and left
 * monitoring off wants the take recorded and their room quiet.
 */
export async function setInput(track: string, input: number | null): Promise<void> {
  await change('mixer_set_input', { track, input });
}

/**
 * ⛔⛔ **Points a strip at another track's plugin output, or stops** —
 * TASK-088C, and what Live draws as **"MIDI From"**.
 *
 * ▶ **The gesture a whole pipeline was missing.** A plugin that generates notes
 * had its output drained, encoded, sent across the process boundary and
 * decoded — and dropped, because nothing could name a destination for it.
 *
 * ⚠ **Additive**: the track still plays its own clips. A producer layering an
 * arpeggio over a written part is the ordinary case, and a routing choice that
 * silently muted a part would be a bug report nobody could write.
 *
 * ⛔ **A cycle is refused by the ENGINE**, in the same topological pass that
 * refuses an audio routing cycle. This function does not check, because a second
 * opinion about one session is how the two would one day disagree.
 */
export async function setNotesFrom(track: string, source: string | null): Promise<void> {
  await change('mixer_set_notes_from', { track, source });
}

/**
 * Passes a strip's input through to the output, or stops.
 *
 * ⛔ **Off by default and it must stay that way.** A strip that monitored the
 * instant an input was chosen puts a live microphone into the monitors at
 * whatever volume they happen to be on, which is feedback in somebody's room.
 */
export async function setMonitor(track: string, monitor: boolean): Promise<void> {
  await change('mixer_set_monitor', { track, monitor });
}

/** Adds a track. ⚠ `kind` is `audio`, `midi` or `group`. */
export async function addTrack(kind: string, name: string): Promise<void> {
  await change('mixer_add_track', { kind, name });
}

/** Renames a track. ⛔ One name — a track *is* its mixer strip. */
export async function renameTrack(track: string, name: string): Promise<void> {
  // ⛔ **Cut here as well as at the field.** `maxLength` is what stops somebody
  // typing past the cap; this is what stops a future field that forgets it —
  // one door, so there is one answer to how long a track name may be.
  await change('mixer_rename_track', { track, name: name.slice(0, MAX_TRACK_NAME_LEN) });
}

/**
 * ⛔ **Deletes the selected track** — owner's requirement, TASK-045C.
 *
 * ⚠ **The next track is selected**, falling back to the previous one when the
 * last track was the one deleted. The neighbour is asked for **before** the
 * delete, because afterwards the deleted track is not in the order to have one.
 *
 * ⛔ The master cannot be deleted and there is no argument that would name it:
 * it has no `trackId` at all.
 */
export async function removeTrack(track: string): Promise<void> {
  const next = await callBackend<string | null>('mixer_next_selection', { track });
  if (await change('mixer_remove_track', { track })) {
    useMixer.setState({ selected: next ?? null });
  }
}

/**
 * ⛔ **Reorders the rack** — owner's requirement, TASK-045D.
 *
 * ⚠ One operation for the whole drag, so one undo press puts the order back.
 * The order is the **project's**, which is what the arrangement's track headers
 * and the `.wavelyne` file read too.
 */
export async function reorderTracks(order: readonly string[]): Promise<void> {
  await change('mixer_reorder_tracks', { order: [...order] });
}

/**
 * Selects a strip, or clears the selection.
 *
 * ⛔ **And tells every other window** — TASK-063A, FR-008. The owner's rule of
 * 2026-08-26 is that the track selected in the mixer is the track selected in
 * the arrangement *"so if you go to record you don't record into a track you
 * didn't expect"*. A detached mixer is one of those surfaces, so the rule has to
 * cross the window boundary or it holds everywhere except where it matters most.
 *
 * ⚠ A window that hears this applies it WITHOUT emitting — see
 * `state/across.ts`.
 */
export function selectStrip(track: string | null): void {
  useMixer.setState({ selected: track });
  // ⚠ The other half of the attention is left as it was: a producer picking a
  // track has not closed the editor.
  void readAttention().then((held) => {
    void shareAttention({ selected: track, clip: held?.clip ?? null });
  });
}

/** Clears a latched clip indicator. */
export async function clearClip(channel: number): Promise<void> {
  await callBackend('meter_clear_clip', { channel });
}

/** ⚠ Tests only. */
export function resetMixerForTest(): void {
  useMixer.setState({ strips: [], loaded: false, selected: null, problem: undefined });
}
