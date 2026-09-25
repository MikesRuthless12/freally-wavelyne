/**
 * ⛔⛔ **THE VIRTUAL KEYBOARD**, ported from Freally MIDI Master.
 *
 * Owner instruction, 2026-08-29: *"you need to implement the virtual keyboard
 * like in 'Freally MIDI Master' for the arrangement view's separate midi clip's
 * piano rolls"*, then *"do the same one as 'Freally MIDI Master'"*, then — the
 * one that decided where it lives — *"it should be attached to the piano roll,
 * so if the piano roll leaves, or gets detached, then so should the midi
 * keyboard."*
 *
 * ## ⛔ It belongs to the ROLL, not to the panel list
 *
 * It is rendered inside the Editor region's roll, so it closes when the roll
 * closes and travels with the region when it is detached to a second window.
 * ▶ A keyboard left behind in the main window while the roll is on another
 * display would be playing notes into an editor the producer is not looking at —
 * and this product detaches regions, so that is a state that would really
 * happen. It also means no entry in `PANELS` and no panel shortcut.
 *
 * ## ⛔ Nothing here could sound a note until the live seam existed
 *
 * `wavelyne_audio::midi` was built, tested and referenced by no crate outside
 * `wavelyne-audio` — nothing in the product ever opened a MIDI port — and
 * `NoteBank` is filled only by the playback worker, from clips. So there was no
 * path from a gesture to an instrument at all. `note_play` / `note_release` /
 * `note_all_off` are that path, and a hardware controller will share it.
 *
 * ## ⚠ The height risk is real, and the other project reverted three attempts
 *
 * FMM's own note: a row that grows takes pixels from the editor above it, and
 * the velocity lane is what loses them. It is `flex: none` there for that
 * reason and here for the same one. ⚠ Its gate was an e2e run **on Linux**,
 * because the attempt that failed passed on Windows and differed only in font
 * metrics.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend, callBackendResult } from '../../../lib/backend';
import { pitchName } from '../../../lib/notes';
import { sendLatest } from '../../../lib/sendLatest';
import { actionFor, isTyping } from '../../../lib/shortcuts';
import { useMixer } from '../../../state/mixer';
import { setDeviceParam } from '../../../state/plugins';
import { usePreferences } from '../../../state/preferences';

import { MacroRow } from './MacroRow';

import type { ArmedPanel } from '../../../bindings/ArmedPanel';

import {
  BLACK_HEIGHT,
  OCTAVE_RANGES,
  clampStart,
  keyAt,
  layout,
  typedNote,
  velocityAt,
  type KeyBox,
  type OctaveRange,
} from './keys';

/** How many octaves the board shows until a producer changes it. */
const DEFAULT_OCTAVES: OctaveRange = 5;
/** Where it starts — C2, which puts a bass and a lead both in reach. */
const DEFAULT_START = 36;

/**
 * ⛔ **Send one note, and never wait for the answer.**
 *
 * ⚠ `void`, deliberately: a key press must not be held up by a round trip, and
 * the command answers `false` when nothing is armed — which is a state the
 * board already shows, not an error to surface twice.
 */
function play(note: number, velocity: number): void {
  void callBackend('note_play', { note, velocity });
}

/** Let one note up. */
function release(note: number): void {
  void callBackend('note_release', { note });
}

/**
 * ⛔ **Everything up.** For a closed board, a moved range, or an unmount.
 *
 * ⚠ It clears the queue as well as releasing: notes still waiting are gestures
 * the producer has abandoned, and sounding them afterwards is a stuck note.
 */
function panic(): void {
  void callBackend('note_all_off', {});
}

/**
 * The board itself.
 *
 * ⛔⛔ **KEYED ON ITS RANGE, AND THAT *IS* THE ALL-NOTES-OFF.** Ported from
 * FMM, whose note explains it: moving the octave with a key held would leave a
 * note sounding and nothing on screen left to press. ▶ Doing that with an
 * effect that cleared state on `[start, octaves]` is a cascading render and
 * exactly what `react-hooks/set-state-in-effect` refuses. **Remounting is
 * React's own answer to "reset state when a prop changes"** — and the unmount
 * cleanup below already sends the panic, so one mechanism covers a moved range,
 * a closed board and a closed roll rather than three that can drift.
 */
export function Keyboard() {
  const { t } = useTranslation();
  const [start, setStart] = useState(DEFAULT_START);
  const [octaves, setOctaves] = useState<OctaveRange>(DEFAULT_OCTAVES);
  /**
   * ⛔⛔ **SHOWN AND HIDDEN THE SAME WAY — PERSISTED, OPEN BY DEFAULT.**
   *
   * ▶ TASK-195 § 2, and it is how `Freally MIDI Master` carries it.
   *
   * ⚠ **A preference rather than component state**, because "persisted" is the
   * requirement: a producer who closes the board means it, and reopening the
   * project should not put it back. See `preferences.keyboardOpen` for why the
   * default is open and why the reader is `!== false`.
   */
  const open = usePreferences((state) => state.keyboardOpen);
  const update = usePreferences((state) => state.update);

  /**
   * ⛔⛔ **THE INSTRUMENT THIS BOARD WOULD PLAY, AND THE WHOLE SHELL DEPENDS ON
   * IT** — owner instruction, 2026-09-15: *"ensure that the virtual keyboard
   * doesn't show unless there is an instrument being used for the clip."*
   *
   * ⚠ **`armed_instrument_panel` already answers exactly that question** and it
   * is the right one to ask: its own header records that "armed" was the wrong
   * question and the honest answer is *the armed track if there is one and the
   * selected track otherwise*. ▶ `null` means neither carries an instrument, so
   * a key press would reach nothing — and a keyboard that sounds nothing is a
   * control that answers every gesture with silence.
   *
   * ⛔ **Read HERE and passed down, not read in both places.** `Board` needs the
   * same panel for its macro row, and two components asking the same command
   * would be two answers to "is there an instrument" that can disagree — the
   * shape this project has recorded as trap 30.
   *
   * ⚠ **This does NOT undo the empty-state fix above it.** A producer who has
   * just put an instrument on a track and has no clip yet still gets a board:
   * the condition is the instrument, not the clip. What goes away is a keyboard
   * over an audio track, which is the case the owner is naming.
   */
  const [armed, setArmed] = useState<ArmedPanel | null>(null);

  // ⚠ **Read at call time, not subscribed to** — the same rule `laneOfSelection`
  // follows: a store read inside a fetch is not a re-render dependency, and the
  // effect below is what re-reads when the selection moves.
  // ⚠ It answers its promise, so a macro move can coalesce the re-read through
  // `sendLatest` — see `Board`.
  const refresh = useCallback(
    (): Promise<void> =>
      callBackendResult<ArmedPanel | null>('armed_instrument_panel', {
        selected: useMixer.getState().selected,
      }).then((answer) => {
        setArmed(answer.value ?? null);
      }),
    [],
  );

  // ⚠ **Re-read when the selection changes**, or the board would keep showing
  // the instrument of whichever track happened to be selected on mount.
  const selected = useMixer((store) => store.selected);
  useEffect(() => {
    void refresh();
  }, [refresh, selected]);

  // ⛔ **Nothing at all — not a disabled board, not an empty one, and not the
  // toggle either.** ▶ The toggle exists so a producer who closed the board can
  // reopen it; on a track with no instrument there is nothing to open, and a
  // control that reveals an empty thing is worse than no control.
  //
  // ⚠ **Also `null` while the first read is in flight**, deliberately: a board
  // that appeared and then vanished would be worse than one that arrived a beat
  // late, and the arrival is one IPC round trip.
  if (armed === null) return null;

  return (
    <div className="wavelyne-keys-shell" data-testid="keyboard-shell">
      {/* ⛔ **The toggle stays whether the board is open or not.** A control
          that disappeared with the thing it controls would leave a closed
          keyboard with no way back — which is how a persisted "off" becomes a
          feature the producer has lost rather than one they put away. */}
      <button
        type="button"
        className="wavelyne-keys-toggle"
        data-testid="keys-toggle"
        aria-expanded={open}
        aria-controls="wavelyne-virtual-keyboard"
        title={open ? t('editor.keys.hide') : t('editor.keys.show')}
        onClick={() => {
          update({ keyboardOpen: !open });
        }}
      >
        {t('editor.keys.board')}
      </button>
      {/* ⚠ **Unmounted when closed, not merely hidden.** The board's unmount
          cleanup sends the all-notes-off, and a `display: none` board would keep
          any held note sounding with nothing on screen left to release it. */}
      {open && (
        <Board
          key={`${start}:${octaves}`}
          start={start}
          octaves={octaves}
          armed={armed}
          onRefresh={refresh}
          onStart={setStart}
          onOctaves={setOctaves}
        />
      )}
    </div>
  );
}

interface BoardProps {
  readonly start: number;
  readonly octaves: OctaveRange;
  /**
   * ⛔ **The instrument being played, from the shell.** ⚠ Never `null` here:
   * the shell renders no board at all without one — see its gate.
   */
  readonly armed: ArmedPanel;
  /** Re-reads the instrument after a macro move, so the knob and the DSP agree. */
  readonly onRefresh: () => Promise<void>;
  readonly onStart: (start: number) => void;
  readonly onOctaves: (octaves: OctaveRange) => void;
}

function Board({ start, octaves, armed, onRefresh, onStart, onOctaves }: BoardProps) {
  const { t } = useTranslation();
  const surface = useRef<HTMLDivElement>(null);
  /** Which notes are down, so a key lights and releases exactly once. */
  const [held, setHeld] = useState<ReadonlySet<number>>(() => new Set());
  /** Which note each pointer is on, so a drag across the board re-triggers. */
  const pointers = useRef(new Map<number, number>());
  /** Which note each typed key sounded, by `KeyboardEvent.code`. */
  const typed = useRef(new Map<string, number>());

  const keys = useMemo(() => layout(start, octaves), [start, octaves]);

  const down = useCallback((note: number, velocity: number) => {
    setHeld((current) => {
      if (current.has(note)) return current;
      const next = new Set(current);
      next.add(note);
      return next;
    });
    play(note, velocity);
  }, []);

  const up = useCallback((note: number) => {
    setHeld((current) => {
      if (!current.has(note)) return current;
      const next = new Set(current);
      next.delete(note);
      return next;
    });
    release(note);
  }, []);

  // ⛔ **The panic on the way out.** This is what makes the remount above a
  // complete mechanism: unmounting for a moved range, a closed board or a
  // closed roll all arrive here.
  useEffect(() => panic, []);

  // ⛔ **The typing bed.** ⚠ On the WINDOW, because a producer typing notes is
  // not going to keep the board focused — and guarded on `repeat`, or holding a
  // key machine-guns note-ons at the OS's repeat rate.
  useEffect(() => {
    const onDown = (event: KeyboardEvent): void => {
      if (event.repeat || event.metaKey || event.ctrlKey || event.altKey) return;
      // ⛔⛔ **THE SHARED GUARD, NOT A LOCAL `tagName` TEST.**
      //
      // ▶ This was a hand-rolled `INPUT || TEXTAREA || isContentEditable` check
      // and it missed `<select>` entirely. With the snap or track-kind select
      // focused, typing letters to jump between its options played a MIDI note
      // per letter. Being a `tagName` test on the target rather than a
      // `closest()` walk, it also missed anything nested inside a
      // contenteditable.
      //
      // ⚠ `MixerRack.tsx` records killing this exact pattern once already;
      // this was the survivor. Found by `/simplify`, 2026-09-16.
      if (isTyping(event.target)) return;
      // ⛔⛔ **A KEY THAT IS A SHORTCUT IS THE SHORTCUT'S** — CRA7.
      //
      // ▶ `B`, `V`, `P`, `F`, `G` and `Shift`+`V`/`C`/`D` are notes here AND
      // chords in the shortcut table, and both listen on the window — so the
      // outcome depended on which listener registered first. Dispatcher first:
      // the key did both, a tool changed AND a note sounded. Board first: this
      // `preventDefault`ed, the dispatcher's `defaultPrevented` guard stood
      // down, and the chord died for as long as the keyboard was open. ⚠ The
      // bed yields either way — to a key the table maps to an action, and to one
      // somebody else has already claimed — so the order stops mattering.
      if (event.defaultPrevented || actionFor(event) !== undefined) return;
      const note = typedNote(event.code, start);
      if (note === null) return;
      event.preventDefault();
      // ⚠ Remembered by the physical key, so its release lets up the note THIS
      // press sounded — and a key the bed yielded releases nothing.
      typed.current.set(event.code, note);
      // ⚠ A typed note has no travel to read a velocity from, so it takes a
      // firm default rather than a guess.
      down(note, 100);
    };
    const onUp = (event: KeyboardEvent): void => {
      const note = typed.current.get(event.code);
      if (note === undefined) return;
      typed.current.delete(event.code);
      up(note);
    };
    window.addEventListener('keydown', onDown);
    window.addEventListener('keyup', onUp);
    return () => {
      window.removeEventListener('keydown', onDown);
      window.removeEventListener('keyup', onUp);
    };
  }, [start, down, up]);

  /** Where a pointer is, in fractions of the board. */
  const at = (event: React.PointerEvent<HTMLDivElement>): { x: number; y: number } => {
    const box = event.currentTarget.getBoundingClientRect();
    return {
      x: box.width === 0 ? 0 : (event.clientX - box.left) / box.width,
      y: box.height === 0 ? 0 : (event.clientY - box.top) / box.height,
    };
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    const { x, y } = at(event);
    const key = keyAt(keys, x, y);
    if (key === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    pointers.current.set(event.pointerId, key.note);
    down(key.note, velocityAt(y, 1));
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const was = pointers.current.get(event.pointerId);
    if (was === undefined) return;
    const { x, y } = at(event);
    const key = keyAt(keys, x, y);
    if (key === null || key.note === was) return;
    // ⚠ **A drag across the board plays a glissando**, which is what a finger
    // on a real keyboard does — the old note is released before the new one
    // sounds, so a slide never leaves a trail of held notes.
    up(was);
    pointers.current.set(event.pointerId, key.note);
    down(key.note, velocityAt(y, 1));
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    const was = pointers.current.get(event.pointerId);
    if (was === undefined) return;
    pointers.current.delete(event.pointerId);
    up(was);
  };

  const lowest = clampStart(start - 12, octaves);
  const highest = clampStart(start + 12, octaves);

  return (
    <div className="wavelyne-keys" id="wavelyne-virtual-keyboard" data-testid="virtual-keyboard">
      {/* ⛔⛔ **THE SOUND RACK, ABOVE THE BOARD** — owner instruction,
          2026-08-29: *"it needs to be above the virtual piano, so that you can
          change the [reverb, delay and drive] separately as well as the pitch
          modulation"*, and 2026-09-01: *"i want the same 'Drive', 'Reverb' pitch
          modulation type of knobs above the virtual keyboard that 'Freally MIDI
          Master' has"*.

          ⛔ **It draws nothing unless the armed instrument's pitch can be
          modulated** — owner, 2026-09-02. `MacroRow` owns that decision so
          there is one place it is made; see its header. */}
      <MacroRow
        armed={armed}
        onChange={(index, value) => {
          // ⛔⛔ **THROUGH `setDeviceParam`, THE DOOR THE PANEL USES** — SA3.
          // ▶ This called `device_set_param` straight from every pointer move:
          // no `sendLatest`, so a drag's values raced each other for the lock
          // and could land out of order, and no `absorb`, so a change that WAS
          // in the project never lit Undo or the unsaved dot. ⚠ The re-read of
          // the instrument is coalesced the same way, so a drag that queued
          // twenty values asks for the panel once or twice, not twenty times.
          void setDeviceParam(armed.track, armed.device, index, value).then(() =>
            sendLatest('armed-instrument-panel', onRefresh),
          );
        }}
      />

      <div data-fluid-row className="wavelyne-keys-bar">
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid="keys-down"
          disabled={lowest === start}
          title={t('editor.keys.down')}
          onClick={() => {
            onStart(lowest);
          }}
        >
          −
        </button>
        <span className="wavelyne-keys-range" data-testid="keys-range">
          {t('editor.keys.range', { octaves })}
        </span>
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid="keys-up"
          disabled={highest === start}
          title={t('editor.keys.up')}
          onClick={() => {
            onStart(highest);
          }}
        >
          +
        </button>
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.keys.octaves')}</span>
          <select
            className="wavelyne-roll-select"
            data-testid="keys-octaves"
            value={octaves}
            onChange={(event) => {
              const chosen = Number(event.target.value);
              const found = OCTAVE_RANGES.find((span) => span === chosen);
              if (found !== undefined) onOctaves(found);
            }}
          >
            {OCTAVE_RANGES.map((span) => (
              <option key={span} value={span}>
                {span}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div
        ref={surface}
        className="wavelyne-keys-board"
        data-testid="keys-board"
        role="application"
        aria-label={t('editor.keys.board')}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      >
        {keys.map((key: KeyBox) => (
          <span
            key={key.note}
            // ⚠ **One class and a data attribute**, not a conditional class
            // string — the house style every other stateful surface here uses
            // (`data-enabled`, `data-collapsed`, `data-tool`). ⛔ It is also
            // what `classes.defined.test.ts` can see: that gate reads
            // `className="…"` literals, so a ternary hides both class names
            // from it and they report as orphans.
            className="wavelyne-key"
            data-note={key.note}
            data-black={key.black}
            data-held={held.has(key.note)}
            style={{
              left: `${key.x * 100}%`,
              width: `${key.w * 100}%`,
              height: key.black ? `${BLACK_HEIGHT * 100}%` : '100%',
            }}
          >
            {/*
              ⛔⛔ **THE KEY'S NAME, WITH A REAL PIANO'S CONTRAST.**

              ▶ Owner instruction: *"they need to have labels on those keys as
              well"*, and *"the black keys need to have white labels and the
              white keys need to have black labels"*. TASK-195 § 2 asks for
              exactly that here.

              ⛔ **At the FOOT of the key**, which is the part a pressed key does
              not hide — a name near the top is swallowed by the held state's
              fill the moment the key goes down.

              ⚠ **Which keys show one is a WIDTH question, so the CSS decides
              it.** Every C is labelled at any size because it is the landmark a
              player navigates by — `C4` alone tells you where you are on a board
              of any width — and the rest appear once a key is wide enough to
              hold two characters. A component cannot know that without measuring
              itself every frame, and this board redraws on every pointer move.

              ⚠ `aria-hidden`, because the key's own `data-note` and the board's
              application role already carry the note for a screen reader; a
              second announcement per key would make the board unreadable.
            */}
            <span
              className="wavelyne-key-name"
              // ⚠ **A data attribute, not a second class name** — the house style
              // the key itself uses, and the one `classes.defined.test.ts` can
              // see. A ternary over two class strings hides both from that gate
              // and they report as orphans; the comment on the key above says
              // so, and the first draft of this line did it anyway.
              data-landmark={key.note % 12 === 0}
              aria-hidden="true"
            >
              {pitchName(key.note)}
            </span>
          </span>
        ))}
      </div>
    </div>
  );
}
