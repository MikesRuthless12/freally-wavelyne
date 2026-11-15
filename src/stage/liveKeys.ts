/**
 * ⛔⛔ **THE STAGE'S LIVE KEYS: THE MOUSE ON THE 3D KEYS, AND WHAT EVERY DOOR HOLDS** — Phase M3,
 * TASK-381's stage half (with TASK-373's pianos).
 *
 * ▶ Freally Handscore's `StageView` did both: a press on a 3D key played it (`keys_audition`), a
 * slide played each key in turn, and the keys the host held (`transport_get.livePitches`, every
 * 33 ms) went down with it. Here:
 *
 * - ⛔ **The mouse plays through Wavelyne's one door** — `note_play` / `note_release`, the
 *   on-screen keyboard's (`components/editors/keyboard/Keyboard.tsx`), so the key reaches the ARMED
 *   track with everything the door does: Chords (each key a chord in the project's scale), the
 *   release on the track it was struck on, the wheels brought along (`midiin.rs`' `Keys`). ⚠ The
 *   stage puts the key down at once (`Stage.press`), never waiting on the round trip.
 * - ⛔ **What every door holds on the armed track** (`live_keys`: the screen's — this mouse, the
 *   roll's board and its typing bed — and a MIDI keyboard's), as they sound: transposed, a Chords
 *   key's whole chord. Asked every [[LIVE_POLL_MS]], one question out at a time, and laid on the
 *   stage's keys (`Stage.setHostPitches`, Handscore's own). ⚠ So the typing bed is shown, not
 *   doubled: the bed stays the roll's, and a second bed here would strike every typed key twice.
 * - ⛔ **And where the keyboard's wheels are** (the same answer's second half) — see
 *   [[wheelReadings]].
 *
 * ⚠ **Only while the stage plays live** — `StagePanel` decides: the stage follows the armed track,
 * a piano or a guitar or a bass standing (TASK-374: the mouse plucks a string at its fret, and the
 * held keys are fretted where the hand already is, `Stage.setHostPitches`) — or the pad controller
 * (TASK-376: the mouse strikes the pad under it, its layout's note, and every pad a held note
 * plays lights). See `StagePanel.tsx` for why.
 *
 * ⛔ **No three here**: the stage is a type. `StageView` hands its own in once it stands.
 */

import { callBackend } from '../lib/backend';
import type { MidiWheels } from '../bindings/MidiWheels';
// ⚠ Types only, erased from the build: this module never brings three with it.
import type { NeckHit } from './guitars/play';
import type { Stage } from './Stage';

/**
 * ⛔ How hard the mouse strikes: `Stage.ts`' `MOUSE_VELOCITY`, the velocity Handscore's mouse and
 * its host's keys were drawn at — and the typing bed's firm default. ⚠ Written again here
 * because importing it from `Stage.ts` would bring three; `liveKeys.test.ts` holds the two equal.
 */
export const LIVE_VELOCITY = 100;

/** How often the held keys and the wheels are asked for (Handscore's 33 ms: PRD § 4, ≥ 33 ms apart). */
export const LIVE_POLL_MS = 33;

/** Every wheel at rest: what a stage that is not playing live reads. */
export const AT_REST_WHEELS: MidiWheels = { bend: 0, modulation: 0, pressure: 0 };

/** What the live keys drive on the stage: `Stage`'s own methods, named so a test can stand one in. */
export type LiveStage = Pick<
  Stage,
  'press' | 'keyAt' | 'setHostPitches' | 'guitarAt' | 'pluck' | 'padAt' | 'pressPad'
>;

/**
 * What the mouse is on: a key, a string at a fret on a guitar's neck, or a pad (TASK-376) — and
 * the note it plays.
 */
interface Played {
  readonly note: number;
  readonly hit: NeckHit | null;
  readonly pad: number | null;
}

/**
 * ⛔ **The mouse on `canvas`'s 3D keys — or a guitar's neck** (TASK-374), played on `stage` and
 * through the one door. A press plays the key under it, or plucks the string under it at its
 * fret (`Stage.guitarAt`, Handscore's TASK-335 click); a slide lets that one go and plays the next
 * (a glissando, never a trail of held keys); the release is heard on the window, so a key let go
 * off the canvas comes up.
 *
 * ⛔ **One pointer plays at a time** (Handscore's own rule: a second finger once replaced the held
 * key, which was never let go). ⚠ Answers the stop, which lets a held key go — a stage closed or
 * taken off live mid-note hangs nothing.
 *
 * ⛔ **And the cursor's ring grows over what can be pressed** (`mark`, TASK-373A):
 * the move the mouse makes over the canvas asks the same question a press does — once a move.
 */
export function playKeys(canvas: HTMLElement, stage: LiveStage): () => void {
  let pointer: number | null = null;
  let held: Played | null = null;
  const sound = ({ note, hit, pad }: Played, down: boolean) => {
    // ⚠ At once on the stage: the string, the pad or the key never waits on the round trip.
    if (hit) stage.pluck(hit, down);
    else if (pad !== null) stage.pressPad(pad, down);
    else stage.press(note, LIVE_VELOCITY, down);
    // ⚠ `void`, as the board's: a key must not wait on a round trip.
    void (down
      ? callBackend('note_play', { note, velocity: LIVE_VELOCITY })
      : callBackend('note_release', { note }));
  };
  // ⚠ From the canvas's own box, not `offsetX`: the same point on a canvas with no border.
  const at = (event: PointerEvent): Played | null => {
    const box = canvas.getBoundingClientRect();
    const [x, y] = [event.clientX - box.left, event.clientY - box.top];
    const hit = stage.guitarAt(x, y);
    if (hit) return { note: hit.pitch, hit, pad: null };
    const pad = stage.padAt(x, y);
    if (pad) return { note: pad.note, hit: null, pad: pad.pad };
    const note = stage.keyAt(x, y);
    return note === null ? null : { note, hit: null, pad: null };
  };
  /** The same key, the same string at the same fret, or the same pad. */
  const same = (a: Played | null, b: Played | null) =>
    a?.note === b?.note &&
    a?.pad === b?.pad &&
    a?.hit?.string === b?.hit?.string &&
    a?.hit?.fret === b?.hit?.fret;
  const letGo = () => {
    if (held !== null) sound(held, false);
    held = null;
  };
  /**
   * ⛔ **The canvas wears `wavelyne-stage-canvas--pressable` while the mouse is over something it
   * can press** (TASK-373A): a key, a string at a fret, a pad. `stage.css` asks the hand for it
   * there, which the fleet's cursor kit reads as pressable and grows its ring over
   * (`cursor-kit/README.md`: *"anything the page draws the hand on"*, read again when a class
   * changes) — ⚠ never over the room, the hands and the case around them, which answer nothing. A
   * class, not `style.cursor`: the kit takes the stylesheet's hand over before it is ever drawn,
   * where an inline one shows the system's for a frame.
   */
  const mark = (pressable: boolean) =>
    canvas.classList.toggle('wavelyne-stage-canvas--pressable', pressable);
  const onDown = (event: PointerEvent) => {
    if (event.button !== 0 || pointer !== null) return;
    const played = at(event);
    if (played === null) return;
    // ⚠ Not every engine can capture (jsdom cannot): the window's release covers it.
    canvas.setPointerCapture?.(event.pointerId);
    pointer = event.pointerId;
    held = played;
    sound(played, true);
  };
  /** The press is over, heard or not: its key let go, and the pointer free for the next. */
  const release = () => {
    letGo();
    pointer = null;
  };
  const onMove = (event: PointerEvent) => {
    // ⚠ Nothing pressed: only the cursor's question.
    if (pointer === null) {
      mark(at(event) !== null);
      return;
    }
    if (event.pointerId !== pointer) return;
    // ⛔ R1-4 (the M3 review): the button came up where nothing heard it (a dialog took the
    // release, a capture the engine dropped). The move says so — no button down — and the key
    // comes up here, never played on as a phantom glissando to every key the mouse crosses.
    if (event.buttons === 0) {
      release();
      mark(at(event) !== null);
      return;
    }
    const played = at(event);
    mark(played !== null);
    if (same(played, held)) return;
    letGo();
    if (played !== null) {
      held = played;
      sound(played, true);
    }
  };
  const onUp = (event: PointerEvent) => {
    if (event.pointerId !== pointer) return;
    release();
  };
  // ⛔ R1-4: and where the press ends unheard with no move after it — the capture lost (it follows
  // a release the window hears, which has let go already) or the window losing the focus mid-note
  // (Alt+Tab: the release goes to another window).
  canvas.addEventListener('pointerdown', onDown);
  canvas.addEventListener('pointermove', onMove);
  canvas.addEventListener('lostpointercapture', onUp);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', onUp);
  window.addEventListener('blur', release);
  return () => {
    release();
    mark(false);
    canvas.removeEventListener('pointerdown', onDown);
    canvas.removeEventListener('pointermove', onMove);
    canvas.removeEventListener('lostpointercapture', onUp);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', onUp);
    window.removeEventListener('blur', release);
  };
}

/** ⚠ Whether two answers hold the same keys, in the same order (the engine sorts them). */
function sameKeys(a: readonly number[] | null, b: readonly number[]): boolean {
  return a !== null && a.length === b.length && a.every((note, at) => note === b[at]);
}

/** ⚠ Whether two readings put every wheel in the same place. */
function sameWheels(a: MidiWheels | null, b: MidiWheels): boolean {
  return (
    a !== null && a.bend === b.bend && a.modulation === b.modulation && a.pressure === b.pressure
  );
}

/**
 * ⛔ **Asks what every door holds on the armed track, and where the wheels are**, every
 * [[LIVE_POLL_MS]] — ⚠ one question out at a time, and none while the window is hidden — and lays
 * the keys on `stage` and the wheels on `onWheels`. ⚠ An answer that is not one (no Rust behind a
 * browser render) reads as nothing held and every wheel at rest, never as the last answer kept.
 *
 * ⛔⛔ TASK-679D: **one question a poll** (`live_keys`, both answers at once, off the window's own
 * thread), where it asked two — sixty a second while the stage played live — **and only what
 * changed is handed on**: the same keys and the same wheels thirty times a second re-rendered the
 * stage thirty times a second with nothing held.
 *
 * Answers the stop: the keys come up, the wheels read at rest, and nothing more is asked.
 */
export function watchLive(
  stage: Pick<LiveStage, 'setHostPitches'>,
  onWheels: (wheels: MidiWheels) => void,
): () => void {
  let asking = false;
  let stopped = false;
  let keysTold: readonly number[] | null = null;
  let wheelsTold: MidiWheels | null = null;
  const timer = window.setInterval(() => {
    if (asking || document.hidden) return;
    asking = true;
    void callBackend<[number[], MidiWheels]>('live_keys')
      .then((answer) => {
        if (stopped) return;
        const [held, wheels] = Array.isArray(answer) ? answer : [];
        const keys = Array.isArray(held) ? held : [];
        const at = wheels ?? AT_REST_WHEELS;
        if (!sameKeys(keysTold, keys)) {
          keysTold = keys;
          stage.setHostPitches(keys);
        }
        if (!sameWheels(wheelsTold, at)) {
          wheelsTold = at;
          onWheels(at);
        }
      })
      .finally(() => {
        asking = false;
      });
  }, LIVE_POLL_MS);
  return () => {
    stopped = true;
    window.clearInterval(timer);
    stage.setHostPitches([]);
    onWheels(AT_REST_WHEELS);
  };
}

/** One wheel off its rest, as the stage reads it out: which, and its value in `locale`. */
export interface WheelReading {
  readonly wheel: keyof MidiWheels;
  readonly value: string;
}

/**
 * ⛔⛔ **THE WHEELS, READ OUT — THE STAGE'S ONE WORD ON THEM, AND WHY IT IS ONLY A WORD.**
 *
 * ▶ Handscore's stage had no way to show a pitch wheel, a mod wheel or pressure: a piano has none
 * of the three, and no key moves for any of them. So the stage draws nothing for them on the
 * instrument — a bent key would be a picture of something no piano does — and says where each
 * wheel is instead, in a small readout over the stage, only for a wheel off its rest: the bend in
 * semitones, signed; the mod wheel and pressure as a share of their travel. What each does to the
 * SOUND is the instrument's (TASK-381's engine half).
 */
export function wheelReadings(wheels: MidiWheels, locale: string): WheelReading[] {
  const semitones = new Intl.NumberFormat(locale, {
    signDisplay: 'exceptZero',
    maximumFractionDigits: 1,
  });
  const share = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 });
  const out: WheelReading[] = [];
  // ⚠ A bend that would read as zero is at rest: the readout never says "+0".
  if (Math.abs(wheels.bend) >= 0.05)
    out.push({ wheel: 'bend', value: semitones.format(wheels.bend) });
  if (wheels.modulation > 0)
    out.push({ wheel: 'modulation', value: share.format(wheels.modulation) });
  if (wheels.pressure > 0) out.push({ wheel: 'pressure', value: share.format(wheels.pressure) });
  return out;
}
