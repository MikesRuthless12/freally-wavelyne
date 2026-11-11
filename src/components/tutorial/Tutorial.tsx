/**
 * ⛔⛔ **THE WALKTHROUGH, ON SCREEN: ONE CARD AND ONE RING** — TASK-361G.
 *
 * ▶ Owner, 2026-10-29: an in-app walkthrough — steps inside Wavelyne that point
 * at the real controls — for MIDI Master, Flipcopy and Takelight within
 * Wavelyne. The steps, and why each targets what it does, are in
 * `state/tutorial.ts`; which control is on screen now is `target.ts`; where the
 * card goes is `place.ts`.
 *
 * - **The ring** goes round the real control and takes no pointer, so the
 *   producer presses the control through it — the walkthrough is followed, not
 *   watched.
 * - **The card** says what the step is about and what to do at the ringed
 *   control, with Back, Next (Finish on the last) and ✕; `Esc` closes it. ⚠ It
 *   is placed off the control and off any open menu (`place.ts`).
 *
 * ⛔ **Non-modal, on purpose.** Every other layer that asks something of the
 * producer covers the window with a scrim; this one exists so the producer can
 * work the window *while* it is up. So it is a `dialog` that is not modal, and
 * nothing behind it is fenced off.
 *
 * ⚠ **It looks again on a short beat while it is open.** The control a step
 * wants appears when the producer does what the step said — Plugins opens, a
 * track is selected, a song lands — and none of that passes through here. A
 * beat of a few looks a second, each a handful of `querySelectorAll`, is the
 * whole cost, and only while the walkthrough is up.
 *
 * ⛔ **Drawn on `document.body`** — `IntakeMenu`'s reason: a panel that slides
 * or pops out is a transformed box, and a fixed layer inside one is placed
 * against the panel rather than the window.
 */

import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import { listOf } from '../../i18n/list';
import { useReducedMotion } from '../../state/motion';
import { useLayerEscape } from '../motion/useLayerEscape';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import {
  TUTORIAL_PLUGINS,
  TUTORIAL_STEPS,
  closeTutorial,
  nextStep,
  previousStep,
  useTutorial,
  type TutorialStep,
} from '../../state/tutorial';

import { placeCard, union, type Box, type Point } from './place';
import { boxAround, findTarget, reveal, ringBox } from './target';

import './tutorial.css';

/** How often it looks again while open, in milliseconds. */
const BEAT_MS = 200;

/** The ring sits this far outside the control, so it never hides its edge. */
const RING_OUT = 4;

/** What the walkthrough shows for a step, now. */
interface Shown {
  /** The ringed control's own `data-testid`, or `''` when none is on screen. */
  readonly testId: string;
  /** The sentence for it: a `tutorial.say.*` key, or `null`. */
  readonly say: string | null;
  readonly ring: Box | null;
  readonly card: Point;
}

const NOTHING: Shown = { testId: '', say: null, ring: null, card: { left: 0, top: 0 } };

/** Two looks the same, so an unchanged page re-renders nothing. */
const same = (a: Shown, b: Shown): boolean => JSON.stringify(a) === JSON.stringify(b);

/** The plugins a step names, as one phrase in the reader's own language. */
function namesOf(step: TutorialStep, language: string): string {
  return listOf(
    step.names.map((plugin) => TUTORIAL_PLUGINS[plugin].name),
    language,
  );
}

/** Every open menu's box: the card keeps clear of a menu a step has opened. */
function openMenus(card: Element | null): Box[] {
  return [...document.querySelectorAll('[role="menu"]')]
    .filter((menu) => card === null || !card.contains(menu))
    .map((menu) => boxAround([menu]))
    .filter((box): box is Box => box !== null);
}

function TutorialLayer() {
  const { t, i18n } = useTranslation();
  // ⛔ Esc closes the walkthrough wherever focus is, and focus goes back to
  // where it was when it opened (`useLayerEscape`).
  useLayerEscape(closeTutorial);
  const at = useTutorial((state) => state.step);
  const step = TUTORIAL_STEPS[at] ?? TUTORIAL_STEPS[0];
  const reduced = useReducedMotion();
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const [shown, setShown] = useState<Shown>(NOTHING);
  /** The control last brought into view, so each is scrolled to once. */
  const revealed = useRef<Element | null>(null);

  const look = useCallback(() => {
    if (step === undefined) return;
    const found = findTarget(step);
    const control = found?.elements[0] ?? null;
    if (control !== null && control !== revealed.current) {
      revealed.current = control;
      reveal(control, reduced);
    }
    // ⛔ Ringed only where it shows (`ringBox`): a target scrolled out of its
    // list is still found and revealed, but no ring is drawn over whatever
    // lies below the list; one cut off by a region that cannot scroll rings
    // the visible part of what holds it.
    const shown = (found?.elements ?? []).flatMap((element) => ringBox(element) ?? []);
    const box = shown.length === 0 ? null : union(shown);
    const measured = card.current?.getBoundingClientRect();
    const size = { width: measured?.width ?? 0, height: measured?.height ?? 0 };
    const view = { width: window.innerWidth, height: window.innerHeight };
    const rtl = document.documentElement.dir === 'rtl';
    const clear = box === null ? [] : [box, ...openMenus(card.current)];
    const now: Shown = {
      testId: control?.getAttribute('data-testid') ?? '',
      say: found?.target.say ?? null,
      ring:
        box === null
          ? null
          : {
              left: box.left - RING_OUT,
              top: box.top - RING_OUT,
              width: box.width + 2 * RING_OUT,
              height: box.height + 2 * RING_OUT,
            },
      card: placeCard(size, clear, view, rtl),
    };
    setShown((was) => (same(was, now) ? was : now));
  }, [step, reduced]);

  // ⚠ Before the first paint, and again whenever what the card says changes —
  // its size changes with its words, and its place with its size.
  useLayoutEffect(look, [look, shown.say, i18n.language]);

  useEffect(() => {
    const beat = window.setInterval(look, BEAT_MS);
    window.addEventListener('resize', look);
    // ⚠ Capturing: a list scrolled anywhere moves the control with it.
    window.addEventListener('scroll', look, true);
    return () => {
      window.clearInterval(beat);
      window.removeEventListener('resize', look);
      window.removeEventListener('scroll', look, true);
    };
  }, [look]);

  // ⚠ Focus into the card as it opens, so `Esc` closes it at once — and back
  // onto Next when Back, on the first step, can no longer hold it.
  useEffect(() => {
    if (at === 0) next.current?.focus();
  }, [at]);

  if (step === undefined) return null;
  const last = at === TUTORIAL_STEPS.length - 1;
  const name = namesOf(step, i18n.language);

  return (
    <>
      {shown.ring !== null && (
        <div
          className="wavelyne-tutorial-ring"
          aria-hidden="true"
          data-testid="tutorial-ring"
          style={{
            left: `${shown.ring.left}px`,
            top: `${shown.ring.top}px`,
            width: `${shown.ring.width}px`,
            height: `${shown.ring.height}px`,
          }}
        />
      )}
      <div
        ref={card}
        className="wavelyne-float wavelyne-tutorial-card"
        role="dialog"
        aria-modal="false"
        aria-labelledby={titleId}
        data-testid="tutorial"
        data-step={step.id}
        // ⚠ Which control the step rings now — `''` for none. The app leg's
        // `@shell.tutorial` reads it to hold every step to a real target.
        data-target={shown.testId}
        style={{ left: `${shown.card.left}px`, top: `${shown.card.top}px` }}
        // ⛔⛔ **A press here never reaches the titlebar.** The card is a portal
        // out of `MenuBar`, and React carries a portal's events up ITS tree —
        // to `Titlebar`'s `onMouseDown`, which starts the OS move loop on
        // anything that is not a control. The card's words are not one.
        onMouseDown={(event) => {
          event.stopPropagation();
        }}
      >
        {/* ⛔⛔ **THE LAYOUT PASS** — TASK-437I (the owner's pick, direction C):
            the bar holds the count and two small icons — Back and ✕ — and the
            card's ONE rendered key is Next, at its foot. */}
        <div className="wavelyne-float-bar">
          <span className="wavelyne-tutorial-count" data-testid="tutorial-count">
            {t('tutorial.step', { step: at + 1, steps: TUTORIAL_STEPS.length })}
          </span>
          <span className="wavelyne-tutorial-icons">
            {/* ⚠ Back points the way the page reads: mirrored right to left. */}
            <IconButton
              glyph="stepLess"
              size="sm"
              label={t('tutorial.back')}
              data-mirror="rtl"
              testId="tutorial-back"
              disabled={at === 0}
              onClick={previousStep}
            />
            <IconButton
              glyph="cancel"
              size="sm"
              label={t('tutorial.close')}
              testId="tutorial-close"
              onClick={closeTutorial}
            />
          </span>
        </div>
        <h3 id={titleId} className="wavelyne-float-title" data-testid="tutorial-title">
          {t(step.title)}
        </h3>
        <p className="wavelyne-tutorial-about" data-testid="tutorial-about">
          {t(step.about, { name })}
        </p>
        {/* ⚠ Polite and live: a producer on a screen reader hears the next
            thing to do when the control it is about appears. */}
        <p className="wavelyne-tutorial-say" aria-live="polite" data-testid="tutorial-say">
          {shown.say === null ? '' : t(shown.say, { name })}
        </p>
        <div className="wavelyne-tutorial-actions">
          <HardButton ref={next} primary data-testid="tutorial-next" onClick={nextStep}>
            {last ? t('tutorial.finish') : t('tutorial.next')}
          </HardButton>
        </div>
      </div>
    </>
  );
}

/**
 * ⛔ **The walkthrough's mount point**, in `MenuBar` beside the Help menu that
 * opens it. It reads its own flag, so the menu bar does not re-render when it
 * opens, and draws nothing until Help ▸ *Tutorial* is chosen.
 */
export function Tutorial() {
  const open = useTutorial((state) => state.open);
  if (!open) return null;
  return createPortal(<TutorialLayer />, document.body);
}
