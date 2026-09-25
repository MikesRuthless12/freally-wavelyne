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
 * - notes go to the ARMED track, exactly as the on-screen keyboard's do.
 *
 * ⚠ **A radio group, because it is one choice out of a list** — a native one,
 * so the arrow keys move between ports and the group has a name, which is what
 * WCAG 4.1.2 asks. The activity dot is decorative: the word beside it says
 * what it is, and a screen reader announcing every note would be noise.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { MidiStatus } from '../../bindings/MidiStatus';
import { chooseMidiInput, refreshMidiPorts, useMidi, watchMidi } from '../../state/midi';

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
};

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

export function MidiSection() {
  const { t } = useTranslation();
  const ports = useMidi((state) => state.ports);
  const status = useMidi((state) => state.status) ?? EMPTY;
  const busy = useMidi((state) => state.busy);
  const lit = useActivity(status.notes);

  useEffect(() => watchMidi(), []);

  const names = (ports ?? []).map((port) => port.name);
  const chosen = status.chosen;
  // ⛔ **A chosen keyboard that is not plugged in is still listed**, as chosen,
  // so the producer can see what Wavelyne is waiting for rather than a list
  // where their choice has silently vanished.
  const missing = chosen !== null && !names.includes(chosen) ? chosen : null;

  return (
    <div className="wavelyne-settings-group">
      <fieldset className="wavelyne-settings-section" data-testid="midi-ports" disabled={busy}>
        <legend className="wavelyne-field-label">{t('midi.input')}</legend>
        <p className="wavelyne-field-description">{t('midi.inputDescription')}</p>
        <label className="wavelyne-field-inline">
          <input
            type="radio"
            name="midi-input"
            value=""
            checked={chosen === null}
            data-testid="midi-port-none"
            onChange={() => {
              void chooseMidiInput(null);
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
                void chooseMidiInput(name);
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

      <div>
        <button
          type="button"
          className="wavelyne-button"
          data-testid="midi-refresh"
          onClick={() => {
            void refreshMidiPorts();
          }}
        >
          {t('midi.refresh')}
        </button>
      </div>
    </div>
  );
}
