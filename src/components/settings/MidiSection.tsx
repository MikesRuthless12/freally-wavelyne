/**
 * Settings → MIDI — which hardware keyboard plays the armed track.
 *
 * ⛔⛔ **THIS SECTION SAID MIDI HAD NO SUBSYSTEM, AND IT WAS RIGHT.** Nothing in
 * the product ever opened a MIDI port, while the README, the roadmap
 * (TASK-034) and the first-run story all promised *"play the MIDI keyboard →
 * sound"*. `PendingSection` was the honest answer until there was a real one.
 *
 * ⛔ **What this panel promises, and each is kept on the Rust side:**
 * - choosing a port opens it, and choosing another closes the first one first;
 * - a keyboard that is unplugged reads *not plugged in* and comes back by
 *   itself when it is plugged back in, matched by name;
 * - the choice is remembered on this machine and reopened at startup, and a
 *   keyboard missing at startup is said here, not in a dialog;
 * - notes go to the ARMED track, exactly as the on-screen keyboard's do;
 * - ⛔ TASK-381: **how the keyboard plays** — transpose, the pitch wheel's
 *   range and the velocity curve shape the HARDWARE keyboard (the on-screen
 *   one plays the notes it draws), and Chords turns each key of either into a
 *   chord in the project's scale. Every value shown is the backend's answer.
 *
 * ⚠ **A radio group, because it is one choice out of a list** — a native one,
 * so the arrow keys move between ports and the group has a name, which is what
 * WCAG 4.1.2 asks. The activity dot is decorative: the word beside it says
 * what it is, and a screen reader announcing every note would be noise.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { MidiPlaying } from '../../bindings/MidiPlaying';
import type { MidiStatus } from '../../bindings/MidiStatus';
import type { VelocityCurve } from '../../bindings/VelocityCurve';
import {
  chooseMidiInput,
  DEFAULT_PADS,
  DEFAULT_PLAYING,
  MAX_BEND_RANGE,
  MAX_TRANSPOSE,
  playMidiAs,
  refreshMidiPorts,
  stagePads,
  useMidi,
  watchMidi,
} from '../../state/midi';
import { stageSetting, useDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { NumberField } from '../controls/NumberField';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';
import { IconButton } from '../kit/IconButton';
import { PadController } from './PadController';

/**
 * ⛔ **What the panel draws when there is nothing to ask** — no backend, or
 * before the first answer. Nothing chosen and nothing heard. The controls still
 * render: a panel that renders nothing is indistinguishable from one that is
 * broken.
 */
const EMPTY: MidiStatus = {
  chosen: null,
  link: 'off',
  reason: null,
  notes: 0,
  // ⚠ Unknown until asked, and saying "nothing is armed" about a session the
  // panel has not heard from would be a claim with nothing behind it.
  armed: true,
  unsaved: false,
  playing: DEFAULT_PLAYING,
  pads: DEFAULT_PADS,
};

/** The velocity curves, in the order the picker lists them. */
const CURVES: readonly VelocityCurve[] = ['linear', 'soft', 'hard'];

/** Each curve's label key. */
const CURVE_LABEL: Record<VelocityCurve, string> = {
  linear: 'midi.curveLinear',
  soft: 'midi.curveSoft',
  hard: 'midi.curveHard',
};

/** A chord's size, as the picker carries it. */
type ChordSize = '3' | '4' | '5';

/** Each size's label key. */
const SIZE_LABEL: Record<ChordSize, string> = {
  '3': 'midi.chordTriad',
  '4': 'midi.chordSeventh',
  '5': 'midi.chordNinth',
};

/** A size from the backend, as the picker's value — 3 when it is anything else. */
function sizeOf(size: number): ChordSize {
  if (size === 4) return '4';
  if (size === 5) return '5';
  return '3';
}

/** How long the dot stays lit after a note. */
const LIT_MS = 250;

/**
 * ⛔ **Lights when the note count moves**, not when it is non-zero — a count
 * from an hour ago is not a keyboard being played now.
 */
function useActivity(notes: number): boolean {
  const seen = useRef<number | null>(null);
  const [lit, setLit] = useState(false);
  useEffect(() => {
    const before = seen.current;
    seen.current = notes;
    // ⚠ The first answer is where the count already was, not a note.
    if (before === null || before === notes) return undefined;
    setLit(true);
    const timer = setTimeout(() => {
      setLit(false);
    }, LIT_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [notes]);
  return lit;
}

/** The keyboard to listen to, staged: Apply opens it. */
function choose(name: string | null, live: string | null): void {
  stageSetting('midi', 'midi.input', name, { live, commit: () => chooseMidiInput(name) });
}

/** How the keyboard plays, staged: Apply sends it whole. */
function stagePlaying(next: MidiPlaying, live: MidiPlaying): void {
  stageSetting('midi', 'midi.playing', next, { live, commit: () => playMidiAs(next) });
}

export function MidiSection() {
  const { t } = useTranslation();
  const ports = useMidi((state) => state.ports);
  const status = useMidi((state) => state.status) ?? EMPTY;
  const busy = useMidi((state) => state.busy);
  const lit = useActivity(status.notes);
  // ⛔ Staged, sent by Apply or OK (the owner, 2026-11-17: Settings saves nothing until then): the
  // keyboard chosen and how it plays are shown here at once and reach the engine only then.
  const playing = useDraft<MidiPlaying>('midi.playing', status.playing);
  const chosen = useDraft<string | null>('midi.input', status.chosen);
  useRestoreDefaults('midi', [], () => {
    choose(null, status.chosen);
    stagePlaying(DEFAULT_PLAYING, status.playing);
    stagePads(DEFAULT_PADS, status.pads);
  });

  useEffect(() => watchMidi(), []);

  /**
   * ⛔ **One setting changed, the rest as the backend holds them** — the
   * whole sent, and the promise returned so a field puts the backend's answer
   * back on screen when it settles.
   */
  const play = (change: Partial<MidiPlaying>): Promise<void> => {
    stagePlaying({ ...playing, ...change }, status.playing);
    return Promise.resolve();
  };

  const names = (ports ?? []).map((port) => port.name);
  // ⛔ **A chosen keyboard that is not plugged in is still listed**, as chosen,
  // so the producer can see what Wavelyne is waiting for rather than a list
  // where their choice has silently vanished.
  const missing = chosen !== null && !names.includes(chosen) ? chosen : null;

  return (
    <div className="wavelyne-settings-group">
      <fieldset className="wavelyne-settings-section" data-testid="midi-ports" disabled={busy}>
        <legend className="wavelyne-kit-eng">{t('midi.input')}</legend>
        {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): *Refresh* is a small icon beside the
            list it looks again for, its name its tooltip — not a long key at the
            page's foot. */}
        <div className="wavelyne-settings-head">
          <p className="wavelyne-field-description">{t('midi.inputDescription')}</p>
          <IconButton
            glyph="refresh"
            label={t('midi.refresh')}
            testId="midi-refresh"
            onClick={() => {
              void refreshMidiPorts();
            }}
          />
        </div>
        <label className="wavelyne-field-inline">
          <input
            type="radio"
            name="midi-input"
            value=""
            checked={chosen === null}
            data-testid="midi-port-none"
            onChange={() => {
              choose(null, status.chosen);
            }}
          />
          {t('midi.none')}
        </label>
        {/* ⛔ Keyed by place AND name (H2 item 18): two identical keyboards
            listed under one name drew two radios with one key. The backend
            numbers them now (`midi::distinct_names`); the panel does not rely
            on it. */}
        {names.map((name, index) => (
          <label key={`${String(index)}:${name}`} className="wavelyne-field-inline">
            <input
              type="radio"
              name="midi-input"
              value={name}
              checked={chosen === name}
              data-testid={`midi-port-${index}`}
              onChange={() => {
                choose(name, status.chosen);
              }}
            />
            {name}
          </label>
        ))}
        {missing !== null && (
          <label className="wavelyne-field-inline">
            <input
              type="radio"
              name="midi-input"
              value={missing}
              checked
              readOnly
              data-testid="midi-port-missing"
            />
            {t('midi.missing', { port: missing })}
          </label>
        )}
      </fieldset>

      {/* ⛔ **No ports is a sentence, not an empty box.** Most machines have no
          keyboard, and a blank list reads as a broken one. */}
      {ports !== null && names.length === 0 && (
        <p className="wavelyne-field-description" data-testid="midi-no-ports">
          {t('midi.noPorts')}
        </p>
      )}

      {/* ⚠ `role="status"`, so a keyboard that is unplugged or comes back is
          announced — and it only changes when the connection does, never per
          note. */}
      <p
        className="wavelyne-field-description"
        role="status"
        data-testid="midi-link"
        data-link={status.link}
      >
        {status.link === 'connected' && chosen !== null && t('midi.connected', { port: chosen })}
        {status.link === 'disconnected' &&
          chosen !== null &&
          t('midi.disconnected', { port: chosen })}
        {status.link === 'failed' && chosen !== null && t('midi.failed', { port: chosen })}
      </p>
      {/* ⚠ The MIDI stack's own words, which are not translated — shown so a
          producer has something to search for, not in place of the sentence. */}
      {status.link === 'failed' && status.reason !== null && (
        <p className="wavelyne-readout" data-testid="midi-reason">
          {status.reason}
        </p>
      )}

      {status.link === 'connected' && (
        <div className="wavelyne-field-inline" data-testid="midi-activity" data-lit={lit}>
          <span
            aria-hidden="true"
            className={
              lit
                ? 'inline-block size-2 rounded-full bg-[var(--color-success)]'
                : 'inline-block size-2 rounded-full bg-[var(--color-border)]'
            }
          />
          <span className="wavelyne-field-description">{t('midi.activity')}</span>
        </div>
      )}

      {/* ⛔ **Heard and going nowhere is said**, or a keyboard that works looks
          broken. */}
      {status.link === 'connected' && !status.armed && (
        <p className="wavelyne-field-description" data-testid="midi-nothing-armed">
          {t('midi.nothingArmed')}
        </p>
      )}

      {status.unsaved && (
        <p className="wavelyne-field-warning" role="alert" data-testid="midi-unsaved">
          {t('midi.unsaved')}
        </p>
      )}

      {/* ⛔⛔ **HOW THE KEYBOARD PLAYS** — TASK-381. ⚠ Drawn whether or not a
          port is chosen: a producer sets these before plugging in as often as
          after, and the backend keeps them either way. */}
      <fieldset className="wavelyne-settings-section" data-testid="midi-playing">
        <legend className="wavelyne-kit-eng">{t('midi.playing')}</legend>
        <p className="wavelyne-field-description">{t('midi.playingDescription')}</p>
        <NumberField
          label={t('midi.transpose')}
          description={t('midi.transposeDescription')}
          value={playing.transpose}
          min={-MAX_TRANSPOSE}
          max={MAX_TRANSPOSE}
          unit={t('midi.semitones')}
          onChange={(transpose) => play({ transpose })}
          testId="midi-transpose"
        />
        <NumberField
          label={t('midi.bendRange')}
          description={t('midi.bendRangeDescription')}
          value={playing.bendRange}
          min={0}
          max={MAX_BEND_RANGE}
          unit={t('midi.semitones')}
          onChange={(bendRange) => play({ bendRange })}
          testId="midi-bend-range"
        />
        <Selector
          label={t('midi.velocityCurve')}
          description={t('midi.velocityCurveDescription')}
          value={playing.velocityCurve}
          options={CURVES.map((curve) => ({ value: curve, label: t(CURVE_LABEL[curve]) }))}
          onChange={(velocityCurve) => {
            void play({ velocityCurve });
          }}
          testId="midi-velocity-curve"
        />
        <Toggle
          label={t('midi.chords')}
          description={t('midi.chordsDescription')}
          checked={playing.chords}
          onChange={(chords) => {
            void play({ chords });
          }}
          testId="midi-chords"
        />
        {/* ⚠ Dimmed, not hidden, with Chords off: the size is still what a key
            will play the moment they are turned on. */}
        <Selector
          label={t('midi.chordSize')}
          value={sizeOf(playing.chordSize)}
          options={(['3', '4', '5'] as const).map((size) => ({
            value: size,
            label: t(SIZE_LABEL[size]),
          }))}
          disabled={!playing.chords}
          onChange={(size) => {
            void play({ chordSize: Number(size) });
          }}
          testId="midi-chord-size"
        />
      </fieldset>

      {/* ⛔⛔ **THE PAD CONTROLLER** — TASK-380C: Learn, the layout and the
          fingers. ⚠ Drawn whatever is armed: they apply while the armed track
          plays a drum machine, and are set before as often as during. */}
      <PadController pads={status.pads} />
    </div>
  );
}
