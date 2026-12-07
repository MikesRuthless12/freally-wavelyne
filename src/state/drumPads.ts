/**
 * ⛔⛔ **The drum machine's pads, as its face edits them** — TASK-380.
 *
 * The machine (`drum_machine`) keeps a pad's sound — its layers, envelope, tune,
 * filter and pan — in its own block (`DrumPads`, read by the device's
 * `load_state`). The face reads it with `drum_pads_get` and writes a whole new
 * one with `drum_pads_set`: **one edit, one undo step**, refused in words when
 * the machine could not play it. Each pad's Level and Choke are controls, on
 * the panel's knobs.
 *
 * ⚠ **Pure helpers first** (`withPad`, `putSound`, `withoutLayer`, `groupOf`):
 * every gesture is a function from one block to the next, so what a click
 * writes is tested without a backend.
 *
 * ⛔⛔ **AND A GESTURE IS SENT AS THAT FUNCTION, NEVER AS A FINISHED BLOCK** —
 * F4-1, M3's closeout round four (2026-10-31). A write carries the block its
 * change was put on (`basedOn`); the machine refuses it, quietly, when it holds
 * another (an undo, a peer's edit), and the change goes once more on that.
 */
import { create } from 'zustand';

import type { DrumLayer } from '../bindings/DrumLayer';
import type { DrumPad } from '../bindings/DrumPad';
import type { DrumPads } from '../bindings/DrumPads';
import type { KitSound } from '../bindings/KitSound';
import type { PadsAnswer } from '../bindings/PadsAnswer';
import type { PadsMoved } from '../bindings/PadsMoved';
import type { Sounded } from '../bindings/Sounded';
import { callBackend, callBackendResult } from '../lib/backend';
import { sendLatest } from '../lib/sendLatest';

import { claimPreview } from './preview';
import { absorb } from './seam';

/** The machine's own kits, in its block's order. */
export const KITS = ['sub', 'floor', 'neon', 'wire'] as const;
/** How many pads, and the most layers one plays. */
export const PADS = 16;
export const MAX_LAYERS = 4;

/** The kit a block starts from: none named is Sub. */
export const kitOf = (pads: DrumPads): string => pads.kit ?? 'sub';

/** The defaults: every pad its kit's own sound. */
export const EMPTY: DrumPads = { version: 1, pads: [] };

/** ⛔ **A gesture**: what it does to a block, so it can be put on a newer one (F4-1). */
export type PadsChange = (pads: DrumPads) => DrumPads;

/** A pad as the machine plays it when its block names none: its kit's sound. */
export function freshPad(pad: number): DrumPad {
  return {
    pad,
    layers: [],
    roundRobin: false,
    amp: { attackMs: 0.5, holdMs: 0, decayMs: 0, sustain: 1, releaseMs: 4000 },
    tune: 0,
    pitchAmount: 0,
    pitchDecayMs: 100,
    filter: { kind: 'off', cutoffHz: 20000, resonance: 0, envAmount: 0, envDecayMs: 200 },
    pan: 0,
  };
}

/** A layer playing one of the kits' sounds as it is. */
export function ownLayer(kit: string, sound: string): DrumLayer {
  return {
    sample: { kind: 'own', kit, sound },
    gainDb: 0,
    pan: 0,
    tune: 0,
    startMs: 0,
    velLo: 1,
    velHi: 127,
    edits: {
      trimStart: 0,
      trimEnd: 1,
      fadeInMs: 0,
      fadeOutMs: 0,
      reverse: false,
      normalise: false,
      gainDb: 0,
    },
  };
}

/** Pad `pad` of `pads`, shaped or not. */
export const padIn = (pads: DrumPads, pad: number): DrumPad | undefined =>
  pads.pads.find((each) => each.pad === pad);

/** ⛔ **`pads` with pad `pad` changed by `edit`** — a pad not yet shaped starts from its defaults. */
export function withPad(pads: DrumPads, pad: number, edit: (pad: DrumPad) => DrumPad): DrumPads {
  const next = edit(padIn(pads, pad) ?? freshPad(pad));
  return { ...pads, pads: [...pads.pads.filter((each) => each.pad !== pad), next] };
}

/**
 * ⛔ **A kit sound put on a pad** — its first layer (`asLayer` false: the pad's
 * other layers go), or one more (`asLayer` true, up to four). ⚠ A pad shaped
 * only by its first layer keeps the rest of its sound — its envelope, tune and
 * filter stay what they were.
 */
export function putSound(
  pads: DrumPads,
  pad: number,
  kit: string,
  sound: string,
  asLayer: boolean,
): DrumPads {
  return withPad(pads, pad, (held) => {
    const layer = ownLayer(kit, sound);
    if (!asLayer) return { ...held, layers: [layer] };
    if (held.layers.length >= MAX_LAYERS) return held;
    return { ...held, layers: [...held.layers, layer] };
  });
}

/** ⚠ Two values alike, field by field — how a layer is known by what it is. */
function alike(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ours = a as Record<string, unknown>;
  const theirs = b as Record<string, unknown>;
  const keys = Object.keys(ours).filter((key) => ours[key] !== undefined);
  return (
    keys.length === Object.keys(theirs).filter((key) => theirs[key] !== undefined).length &&
    keys.every((key) => alike(ours[key], theirs[key]))
  );
}

/**
 * ⛔⛔ **Two blocks the machine plays alike** — R6C-5, M3's closeout round six
 * (2026-10-31): compared as Rust compares them (`drumpads::as_played`), the
 * pads in pad order. ▶ Compared in the order each block kept its pads, a
 * change that left every pad as it was still differed — `withPad` puts the
 * pad it edits last — and was written as an undo step that changed nothing.
 */
function playedAlike(a: DrumPads, b: DrumPads): boolean {
  const inPadOrder = (pads: DrumPads): DrumPads => ({
    ...pads,
    pads: [...pads.pads].sort((one, other) => one.pad - other.pad),
  });
  return alike(inPadOrder(a), inPadOrder(b));
}

/**
 * ⛔⛔ **WHERE THE LAYER THE PRODUCER SAW IS NOW** — R5C-4, M3's closeout round
 * five (2026-10-31): at `at`, where it was drawn, if it is still that layer;
 * else wherever that layer went; `-1` when it is gone.
 *
 * ▶ A gesture is sent again on the block the machine has when that block moved
 * (F4-1), and "layer 2" on a block a peer took the first layer off is the layer
 * that was drawn third: a remove took the wrong sound off. ⚠ Found by what it
 * IS, so the change means on the new block what the click meant on the old.
 */
export function layerAt(pad: DrumPad, at: number, shown: DrumLayer): number {
  return alike(pad.layers[at], shown) ? at : pad.layers.findIndex((layer) => alike(layer, shown));
}

/**
 * ⛔ **Layer `shown`, drawn at `at`, taken off pad `pad`** — found by what it is
 * ([`layerAt`]); nothing when it is already gone.
 */
export function withoutLayer(pads: DrumPads, pad: number, at: number, shown: DrumLayer): DrumPads {
  const held = padIn(pads, pad);
  const index = held === undefined ? -1 : layerAt(held, at, shown);
  if (index < 0) return pads;
  return withPad(pads, pad, (each) => ({
    ...each,
    layers: each.layers.filter((_, place) => place !== index),
  }));
}

/**
 * ⛔ **Layer `shown`, drawn at `at` on pad `pad`, changed by `edit`** — found by
 * what it is ([`layerAt`]); nothing when it is gone.
 */
export function withLayer(
  pads: DrumPads,
  pad: number,
  at: number,
  shown: DrumLayer,
  edit: (layer: DrumLayer) => DrumLayer,
): DrumPads {
  const held = padIn(pads, pad);
  const index = held === undefined ? -1 : layerAt(held, at, shown);
  if (index < 0) return pads;
  return withPad(pads, pad, (each) => ({
    ...each,
    layers: each.layers.map((layer, place) => (place === index ? edit(layer) : layer)),
  }));
}

/** ⛔ **Back to the kit's own sound**: the pad leaves the block. */
export function resetPad(pads: DrumPads, pad: number): DrumPads {
  return { ...pads, pads: pads.pads.filter((each) => each.pad !== pad) };
}

/** The one-shots panel's groups, in its order (Handscore's). */
export const GROUPS = [
  'kicks',
  'snares',
  'hats',
  'toms',
  'cymbals',
  'percussion',
  'effects',
] as const;
export type SoundGroup = (typeof GROUPS)[number];

/** The group a sound is listed under, by its id. */
export function groupOf(sound: string): SoundGroup {
  if (/^kick/.test(sound)) return 'kicks';
  if (/^(snare|rim|clap|cross_stick|brush)/.test(sound)) return 'snares';
  if (/^hat/.test(sound)) return 'hats';
  if (/^tom/.test(sound)) return 'toms';
  if (/^(crash|ride|china|splash)/.test(sound)) return 'cymbals';
  if (/^(riser|impact|reverse)/.test(sound)) return 'effects';
  return 'percussion';
}

interface DrumPadsStore {
  /** The device whose block is held. */
  readonly device: string | undefined;
  /** Its block. */
  readonly pads: DrumPads;
  /** Which pad the editor shows, 0–15 from the root. */
  readonly selected: number;
  /** Each kit's sounds, once asked for. */
  readonly sounds: Readonly<Record<string, readonly KitSound[]>>;
  /** ⛔ The backend's sentence when a block was refused. */
  readonly refusal: string | undefined;
}

export const useDrumPads = create<DrumPadsStore>(() => ({
  device: undefined,
  pads: EMPTY,
  selected: 0,
  sounds: {},
  refusal: undefined,
}));

/** Which pad the editor shows. */
export function selectPad(pad: number): void {
  useDrumPads.setState({ selected: Math.max(0, Math.min(PADS - 1, pad)) });
}

/** How long a knob rests before its change is written (one undo step). */
export const SETTLE_MS = 250;

/**
 * ⛔⛔ **EVERYTHING BELOW IS KEPT PER DEVICE** — F2P-3, M3's closeout round two
 * (2026-10-31). ▶ The ticket, the writes going through and the knob still
 * resting were one each for every device: a knob left resting on one machine
 * as the face moved to another, written late, took a ticket that dropped the
 * new machine's read — and drew the old machine's block on its face.
 *
 * ⛔ **The block each machine last confirmed** — read, or written and taken.
 * ⚠ What a refusal puts back (R5-4), and what every write's change is put on
 * and sent as `basedOn` (F4-1).
 */
const confirmed = new Map<string, DrumPads>();

/**
 * ⛔⛔ **WHICH READ OR WRITE IS THE NEWEST, per device** — R5-1, M3's closeout
 * (2026-10-31). ▶ Reads landed in whichever order they answered, and a read
 * could land after a write sent behind it — the face reads again after a file
 * goes on a pad — putting the block from before that write back on the face,
 * for the next knob turn to send. ⚠ Every read and every write takes a ticket;
 * a read's answer lands only if nothing has been sent since it was asked.
 */
const newest = new Map<string, number>();

/** A new ticket for `device`. */
function ticketFor(device: string): number {
  const ticket = (newest.get(device) ?? 0) + 1;
  newest.set(device, ticket);
  return ticket;
}

/**
 * ⚠ **The device the face shows** — the one it last opened on (`showPads`).
 * A read or a write for any other device is kept (`confirmed`) and never drawn.
 *
 * ⛔ **Only the face moves it** — F3P-3, M3's closeout round three
 * (2026-10-31). ▶ Every read set it to the device read: a gesture's own
 * re-read on machine A (a file onto a pad, then the pads read again) landing
 * after the face had moved to machine B moved it back, and A's block was drawn
 * on B's face — under a knob that then wrote B.
 */
let facing: string | undefined;

/**
 * The writes still going through per device, so a read asked after them is
 * answered after them. ⚠ `sendLatest`'s drain, which settles once the newest
 * has landed.
 */
const writing = new Map<string, Promise<void>>();

/**
 * ⛔⛔ **WHAT IS STILL OUT ON A DEVICE: its reads, its gestures and its
 * writes** — F2P-3, M3's closeout round two (2026-10-31). ▶ A knob's rest
 * wrote the block on the face, and a write takes a newer ticket than any read
 * out — so an undo whose read had not answered when the knob rested had the
 * pre-undo block written straight back (the read that would have shown the
 * undo dropped as overtaken), and a knob turned while a pack's file was going
 * onto a pad wrote the block from before the file, taking the pad off it.
 * ⚠ So a knob's rest waits for all of these, then writes its change on the
 * block the machine CONFIRMED (`flushPads`).
 */
const out = new Map<string, Set<Promise<unknown>>>();

/** `work`, counted as out on `device` until it settles. */
function outOn<T>(device: string, work: Promise<T>): Promise<T> {
  const held = out.get(device) ?? new Set<Promise<unknown>>();
  out.set(device, held);
  held.add(work);
  const done = (): void => {
    held.delete(work);
    if (held.size === 0 && out.get(device) === held) out.delete(device);
  };
  work.then(done, done);
  return work;
}

/** Settles once everything out on `device` NOW has; `undefined` when nothing is. */
function busyOn(device: string): Promise<void> | undefined {
  const held = out.get(device);
  if (held === undefined || held.size === 0) return undefined;
  return Promise.allSettled([...held]).then(() => undefined);
}

/** A knob's change still resting on one device. */
interface Resting {
  readonly track: string;
  /** Every move since the last write, one after another. */
  readonly change: PadsChange;
  readonly timer: ReturnType<typeof setTimeout> | undefined;
}

/**
 * ⛔ **A knob's change still resting**, per device — the change itself (every
 * move since the last write, one after another), so a read that lands
 * meanwhile is drawn WITH it rather than over it, and the write at rest is the
 * change on the block the machine then has.
 */
const resting = new Map<string, Resting>();

/** Gestures made on one device and not yet sent. */
interface Queued {
  readonly track: string;
  /** Every one of them, one after another. */
  readonly change: PadsChange;
}

/**
 * ⛔⛔ **WHAT IS SHOWN AND NOT YET SENT, as the changes themselves**, per device
 * — F4-1, M3's closeout round four (2026-10-31). ⚠ `sendLatest` keeps one
 * write waiting and drops the one it replaces: a finished block could be
 * dropped, the next held it; a change cannot, so the write that goes takes
 * every change queued, one after another ([`writeNow`]).
 */
const queued = new Map<string, Queued>();

/**
 * `pads` as the face draws it: every change shown and not yet sent on top,
 * then a knob still resting on `device`.
 */
function drawn(device: string, pads: DrumPads): DrumPads {
  const sending = queued.get(device)?.change(pads) ?? pads;
  return resting.get(device)?.change(sending) ?? sending;
}

/** `then` after `first`. */
const after =
  (first: PadsChange | undefined, then: PadsChange): PadsChange =>
  (pads) =>
    then(first === undefined ? pads : first(pads));

/** The block `device` holds, asked of the machine — the defaults when it cannot say. */
async function askPads(track: string, device: string): Promise<DrumPads> {
  return (await callBackend<DrumPads | null>('drum_pads_get', { track, device })) ?? EMPTY;
}

/**
 * ⛔⛔ **The block a device holds**, read — and read AGAIN whenever the project
 * moves under the face (R5-1: an undo, a redo, a peer's edit; see
 * `DrumMachineFace`). ⚠ After every write already sent, so it is answered
 * with them; dropped if another read or a write was sent after it; and drawn
 * under any knob still resting, so a turn in the hand is neither lost nor
 * written over the newer block. ⚠ Out on the device until it answers, so a
 * knob resting meanwhile waits for it (F2P-3).
 *
 * ⛔ **Drawn only while the face shows `device`** — it never moves the face
 * (F3P-3): the face opens with [`showPads`].
 */
export function loadPads(track: string, device: string): Promise<void> {
  const ticket = ticketFor(device);
  return outOn(
    device,
    (async () => {
      await writing.get(device);
      const pads = await askPads(track, device);
      if (ticket !== newest.get(device)) return;
      confirmed.set(device, pads);
      if (facing !== device) return;
      useDrumPads.setState({ device, pads: drawn(device, pads), refusal: undefined });
    })(),
  );
}

/**
 * ⛔ **The face opens on `device`** — the one door that moves the face
 * (F3P-3), and its block read ([`loadPads`]). ⚠ What the face showed before
 * stays drawn until this read lands; the face draws nothing for a device that
 * is not the one held (`DrumMachineFace`).
 */
export function showPads(track: string, device: string): Promise<void> {
  facing = device;
  return loadPads(track, device);
}

/**
 * ⛔ **A gesture on `device` that is not a block written** — a file put on a
 * pad, and the read after it (F2P-3). ⚠ Out on the device until it is done, so
 * a knob turned meanwhile rests until the block holds the file, and is written
 * on THAT block.
 */
export function padGesture(device: string, work: () => Promise<void>): Promise<void> {
  return outOn(device, work());
}

/** What a kit has, asked once. */
export async function loadKitSounds(kit: string): Promise<void> {
  if (useDrumPads.getState().sounds[kit] !== undefined) return;
  const sounds = (await callBackend<KitSound[]>('drum_kit_sounds', { kit })) ?? [];
  useDrumPads.setState((state) => ({ sounds: { ...state.sounds, [kit]: sounds } }));
}

/**
 * ⛔ **One kit sound, heard alone**, through the browser's preview voice.
 *
 * ⚠ It claims the preview's ticket (R4-3, M3's closeout): it is the newest
 * audition, so a row still rendering when the sound is pressed must neither
 * take the voice back nor fall back to its own note when its answer lands.
 */
export async function auditionSound(kit: string, sound: string): Promise<void> {
  claimPreview();
  await callBackend<Sounded>('drum_sound_audition', { kit, sound });
}

/**
 * ⛔⛔ **A GESTURE, ONE UNDO STEP.** Shown at once — `change` on the face — and
 * sent as the change on the block the machine confirmed ([`writeNow`]); a
 * refusal puts the block back and says why. ⚠ Through `sendLatest` per device,
 * so edits land in the order they were made.
 *
 * ⛔ A knob still resting goes with it, first: the face draws it, so the
 * gesture was made on it.
 *
 * ⛔⛔ **A CHANGE, NOT THE BLOCK ON THE FACE** — F4-1, M3's closeout round four
 * (2026-10-31). ▶ It was sent the finished block, built on whatever the face
 * showed: a click between an undo and the face's read of it wrote the block
 * from before the undo, and the undone edit came straight back with it. ⚠ A
 * change can be put on the block the machine has, whatever that turns out to
 * be.
 */
export function setPads(track: string, device: string, change: PadsChange): Promise<void> {
  const held = resting.get(device);
  if (held !== undefined) {
    clearTimeout(held.timer);
    resting.delete(device);
  }
  if (facing === device) {
    useDrumPads.setState((state) => ({ pads: change(state.pads), refusal: undefined }));
  }
  return send(track, device, after(held?.change, change));
}

/**
 * ⛔ **`change` queued on `device` and a write asked for** — the one door every
 * write goes through. ⚠ It takes a ticket, so a read asked before it is
 * dropped as overtaken (R5-1); and it is out on the device until it lands, so
 * a knob resting meanwhile waits for it (F2P-3).
 */
function send(track: string, device: string, change: PadsChange): Promise<void> {
  ticketFor(device);
  queued.set(device, { track, change: after(queued.get(device)?.change, change) });
  const job = sendLatest(`drums:${device}`, () => writeNow(device));
  writing.set(device, job);
  return outOn(device, job);
}

/** Whether `answer` is the machine's quiet "moved" (F4-1). */
const isMoved = (answer: PadsAnswer | undefined): answer is PadsMoved =>
  answer !== undefined && 'moved' in answer;

/**
 * ⛔⛔ **EVERY CHANGE QUEUED ON `device`, WRITTEN — ON THE BLOCK THE MACHINE
 * CONFIRMED, AND ONLY OVER IT** — F4-1, M3's closeout round four
 * (2026-10-31): a compare-and-set.
 *
 * ▶ A knob coming to rest between an undo and the face's read of it (or as a
 * peer's edit landed) wrote its change on the block from before: the undone
 * tune came straight back. ⚠ So the write carries the block its change was
 * put on (`basedOn`), and the machine answers `{ moved: true }` when it holds
 * another — quietly: no banner, nothing wrong was asked. The block is read
 * again and the change sent ONCE more, on it. ⛔ Moved again — the machine
 * moving under the hand — the change is given up and the machine's block
 * shown: never a loop.
 *
 * ⛔⛔ **"Back" is the block the machine last CONFIRMED** — R5-4, M3's closeout
 * (2026-10-31). ▶ It was the block on the face when the write was sent, and a
 * knob's move is put on the face before it is written: a refused knob turn
 * "reverted" to itself and stayed on the face, a value the machine never took.
 * ⚠ With every change still queued drawn on top: those writes decide for
 * themselves.
 */
async function writeNow(device: string): Promise<void> {
  const gesture = queued.get(device);
  if (gesture === undefined) return;
  queued.delete(device);
  const { track, change } = gesture;
  /** `pads` confirmed, and drawn — under whatever is queued or resting — on the face. */
  const settle = (pads: DrumPads): void => {
    confirmed.set(device, pads);
    if (facing === device) useDrumPads.setState({ pads: drawn(device, pads) });
  };

  // ⚠ A device whose block was never read: read it, so the change has
  // something true to go on.
  let basedOn = confirmed.get(device) ?? (await askPads(track, device));
  for (const again of [false, true]) {
    const pads = change(basedOn);
    // ⛔ R5C-4: a change that leaves the block as it is — a layer already gone,
    // a switch already where the click put it — writes nothing: an undo step
    // that changes nothing is a press of Ctrl+Z spent on nothing. ⛔ R6C-5:
    // whichever pad it was, and wherever that pad sits in the block.
    if (playedAlike(pads, basedOn)) {
      settle(basedOn);
      return;
    }
    const answer = await callBackendResult<PadsAnswer>('drum_pads_set', {
      track,
      device,
      basedOn,
      pads,
    });
    if (answer.error !== undefined) {
      settle(basedOn);
      if (facing === device) useDrumPads.setState({ refusal: answer.error });
      return;
    }
    if (isMoved(answer.value)) {
      basedOn = await askPads(track, device);
      continue;
    }
    // ⚠ The first time the face already shows it; after a move it shows the
    // change on the old block, so it is drawn again.
    if (again) settle(pads);
    else confirmed.set(device, pads);
    if (answer.value !== undefined) absorb(answer.value.seam);
    return;
  }
  // ⛔ Moved twice — the machine moving under the hand: the change is given
  // up and the machine's block shown. Never a loop.
  settle(basedOn);
}

/**
 * ⛔ **A knob's move: shown at once, written when it rests** ([`SETTLE_MS`]) —
 * one undo step for a whole turn. `change` is the move as a change to a
 * block, so a read landing while it rests is drawn with it (see
 * [`loadPads`]).
 */
export function setPadsSoon(track: string, device: string, change: PadsChange): void {
  // ⚠ The face moved to another machine: what rests on the old one goes now.
  for (const other of resting.keys()) if (other !== device) void flushPads(other);
  const before = resting.get(device);
  clearTimeout(before?.timer);
  resting.set(device, {
    track,
    change: after(before?.change, change),
    timer: setTimeout(() => void flushPads(device), SETTLE_MS),
  });
  useDrumPads.setState((state) => ({ pads: change(state.pads) }));
}

/**
 * ⛔⛔ **A knob's move still resting, written NOW** — S5-2 and R5-1, M3's
 * closeout (2026-10-31). ▶ Two paths dropped or overtook it: the face closing
 * cleared the timer, so a turn made just before was drawn and never sent; and
 * a file put on a pad went out first, so the knob's write — built before it —
 * landed after and took the file off again. ⚠ Resolves once it — and every
 * write before it — has landed. With no `device`, every device's.
 *
 * ⛔⛔ **…once nothing else is out on its device, and on the block the machine
 * CONFIRMED** — F2P-3, round two of the same review. ▶ It wrote the block on
 * the face, whatever was still out: a read (an undo's, a peer's) was dropped
 * as overtaken with the pre-undo block written back, and a file going onto a
 * pad was taken off again. ⚠ So while a read, a gesture or a write is out on
 * the device the change keeps resting (a read landing is drawn with it), and
 * once they are all in it is written as the change on the confirmed block —
 * exactly what the face then shows.
 *
 * ⛔ **And only over that block** — F4-1, round four. ▶ Nothing was out in the
 * moment between an undo and the face's follow read being ASKED, and the
 * rest wrote the undone edit back. ⚠ The write carries the block, and a
 * machine that has moved says so ([`writeNow`]).
 */
export function flushPads(device?: string): Promise<void> {
  if (device === undefined) {
    const devices = new Set([...resting.keys(), ...writing.keys()]);
    return Promise.all([...devices].map((each) => flushPads(each))).then(() => undefined);
  }
  const held = resting.get(device);
  if (held === undefined) return writing.get(device) ?? Promise.resolve();
  clearTimeout(held.timer);
  const busy = busyOn(device);
  if (busy !== undefined) {
    // ⚠ Still resting — its timer stopped, since this flush now owns it.
    resting.set(device, { ...held, timer: undefined });
    return busy.then(() => flushPads(device));
  }
  resting.delete(device);
  // ⚠ Not `setPads`: the face already shows the turn.
  return send(held.track, device, held.change);
}

/** ⚠ Test seam — module state outlives a test file's cases. */
export function resetDrumPadsForTest(): void {
  for (const held of resting.values()) clearTimeout(held.timer);
  resting.clear();
  queued.clear();
  confirmed.clear();
  newest.clear();
  writing.clear();
  out.clear();
  facing = undefined;
}
