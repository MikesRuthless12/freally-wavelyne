/**
 * ⛔⛔ **Settings ▸ MIDI ▸ Pad controller** — TASK-380C (Freally Handscore's
 * FR-138 Learn, and the finger planner's inputs).
 *
 * While the armed track plays a drum machine, a pad controller's pads play
 * its pads: by the map **Learned** here (sixteen prompts, pad 1 to 16 from the
 * bottom-left; Esc cancels; a note another pad has is asked for again, and a
 * controller that sends two notes per pad is said so and given the last — see
 * `padLearn.ts`), else the common default, 36–51 from the bottom-left. The
 * **layout** says which General MIDI note each pad plays, and the **fingers**
 * are what the stage plans a pad part with. All three live in `midi.json`
 * with the port, written by the backend (`midi_input_pads`); every value
 * drawn is its answer.
 */
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { MidiPads } from '../../bindings/MidiPads';
import type { MidiStruck } from '../../bindings/MidiStruck';
import { callBackend } from '../../lib/backend';
import { stagePads } from '../../state/midi';
import { useDraft } from '../../state/settingsDraft';
import { Selector } from '../controls/Selector';
import { IconButton } from '../kit/IconButton';
import { asking, begin, heard, type Learning } from './padLearn';

/** How often the counter is read while Learn asks. */
export const LEARN_MS = 40;

/** The finger sets, as the course adds them (`PadFingers`). */
const FINGERS = ['one-index', 'index', 'thumbs', 'index-middle', 'full'] as const;
/** Each set's label key. */
const FINGERS_LABEL: Record<(typeof FINGERS)[number], string> = {
  'one-index': 'midi.fingersOneIndex',
  index: 'midi.fingersIndex',
  thumbs: 'midi.fingersThumbs',
  'index-middle': 'midi.fingersIndexMiddle',
  full: 'midi.fingersFull',
};

export function PadController({ pads: held }: { pads: MidiPads }) {
  const { t } = useTranslation();
  // ⚠ What is staged, else what the backend holds.
  const pads = useDraft<MidiPads>('midi.pads', held);
  const [learning, setLearning] = useState<Learning | null>(null);
  const live = useRef<Learning | null>(null);
  const put = (next: Learning | null): void => {
    live.current = next;
    setLearning(next);
  };
  // ⚠ The settings a finished Learn keeps beside its map, read when it
  // finishes. A ref, not a dependency: the status poll hands a fresh `pads`
  // five times a second, and the effect below would be torn down and set up
  // again with each one.
  const latest = useRef(pads);
  const heldNow = useRef(held);
  useEffect(() => {
    latest.current = pads;
    heldNow.current = held;
  });

  // ⛔ While Learn asks: the counter read, and Esc cancels — nothing kept.
  // ⛔ A layout effect (M11's closeout): the listener is up in the commit that
  // shows the ask. A passive effect left a task between the two in which Esc
  // reached nothing and the ask stayed.
  const on = learning !== null;
  useLayoutEffect(() => {
    if (!on) return;
    const cancel = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopPropagation();
      put(null);
    };
    let busy = false;
    const timer = setInterval(() => {
      if (live.current === null || busy) return;
      busy = true;
      void callBackend<MidiStruck>('midi_last_struck')
        .then((now) => {
          const still = live.current;
          if (now === undefined || still === null) return;
          const next = heard(still, now);
          if (next.kind === 'done') {
            put(null);
            stagePads({ ...latest.current, learned: [...next.notes] }, heldNow.current);
          } else if (next.learning !== still) put(next.learning);
        })
        .finally(() => {
          busy = false;
        });
    }, LEARN_MS);
    window.addEventListener('keydown', cancel, true);
    return () => {
      clearInterval(timer);
      window.removeEventListener('keydown', cancel, true);
    };
  }, [on]);

  /**
   * ⛔⛔ **FOCUS STAYS IN SETTINGS ACROSS LEARN** — M3's closeout probe
   * (2026-10-31). ▶ Learn swaps the key that holds focus for its prompt and
   * Cancel, and back, so focus fell to `<body>` each way: the first Esc
   * cancelled Learn (its own listener, above), the second reached nothing —
   * Settings hears Esc on itself — and the dialog's Tab trap was gone.
   *
   * ⚠ To the control that took the key's place: Cancel while Learn asks, Learn
   * once it ends. ⚠ **Only when focus was lost** — a Learn that finishes while
   * the producer has moved on to another field leaves them there. A layout
   * effect, so it lands in the same commit the key left in.
   */
  const learnKey = useRef<HTMLButtonElement>(null);
  const cancelKey = useRef<HTMLButtonElement>(null);
  const was = useRef(on);
  useLayoutEffect(() => {
    if (was.current === on) return;
    was.current = on;
    const active = document.activeElement;
    if (active !== null && active !== document.body) return;
    (on ? cancelKey : learnKey).current?.focus();
  }, [on]);

  const start = async (): Promise<void> => {
    const now = await callBackend<MidiStruck>('midi_last_struck');
    put(begin(now ?? { count: 0, note: 0 }));
  };

  return (
    <fieldset className="wavelyne-settings-section" data-testid="midi-pads">
      <legend className="wavelyne-kit-eng">{t('midi.pads')}</legend>
      <p className="wavelyne-field-description">{t('midi.padsDescription')}</p>
      <Selector
        label={t('score:pads.layout')}
        value={pads.layout}
        options={(['default', 'performance'] as const).map((layout) => ({
          value: layout,
          label: t(`score:pads.layouts.${layout}`),
        }))}
        onChange={(layout) => {
          stagePads({ ...pads, layout }, held);
        }}
        testId="midi-pads-layout"
      />
      <Selector
        label={t('midi.fingers')}
        description={t('midi.fingersDescription')}
        value={pads.fingers}
        options={FINGERS.map((fingers) => ({ value: fingers, label: t(FINGERS_LABEL[fingers]) }))}
        onChange={(fingers) => {
          stagePads({ ...pads, fingers }, held);
        }}
        testId="midi-pads-fingers"
      />
      <p className="wavelyne-field-description" data-testid="midi-pads-learned">
        {pads.learned === null ? t('midi.notLearned') : t('midi.learnedMap')}
      </p>
      {/* ⚠ Keyed apart: one `<div>` shape each side, so React reused Forget's
          button as Cancel — and Cancel, still focused, became a disabled
          Forget when Learn ended. */}
      {learning === null ? (
        // ⛔ THE LAYOUT PASS (TASK-437I): *Learn* a worded text button, *Forget*
        // a small icon (disabled with nothing learned, its tooltip saying so).
        <div key="keys" className="wavelyne-settings-actions">
          <button
            ref={learnKey}
            type="button"
            className="wavelyne-textbutton"
            data-testid="midi-pads-learn"
            onClick={() => void start()}
          >
            {t('score:pads.learn')}
          </button>
          <IconButton
            glyph="trash"
            label={t('score:pads.forget')}
            testId="midi-pads-forget"
            disabled={pads.learned === null}
            disabledReason={t('midi.notLearned')}
            onClick={() => {
              stagePads({ ...pads, learned: null }, held);
            }}
          />
        </div>
      ) : (
        <div key="learning">
          <p className="wavelyne-field-description" role="status" data-testid="midi-pads-ask">
            {learning.again === 'taken'
              ? t('score:pads.learnAgain', { n: asking(learning) })
              : learning.again === 'twice'
                ? t('score:pads.learnTwice', { n: asking(learning) })
                : learning.again === 'double'
                  ? t('score:pads.learnDouble', {
                      was: asking(learning) - 1,
                      note: learning.notes.at(-1),
                      n: asking(learning),
                    })
                  : t('score:pads.learnAsk', { n: asking(learning) })}
          </p>
          <button
            ref={cancelKey}
            type="button"
            className="wavelyne-textbutton"
            data-testid="midi-pads-cancel"
            onClick={() => put(null)}
          >
            {t('score:pads.learnCancel')}
          </button>
        </div>
      )}
    </fieldset>
  );
}
