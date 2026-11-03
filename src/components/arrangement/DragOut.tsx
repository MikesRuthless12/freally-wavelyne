/**
 * ⛔⛔ **THE HANDLES A TRACK LEAVES THE WINDOW BY** — TASK-367.
 *
 * A handle on every track's header, and one in the toolbar for the whole
 * arrangement beside the MIDI-or-audio choice. Press one and drag it to the
 * desktop or into another program: the track lands there as files — a `.mid`
 * per part or audio with the mix kept, and while Ctrl (Command on a Mac) is
 * held, one file holding them all. The gesture itself is
 * `state/dragout.ts`'s, pressed through `dragGesture.ts` (the Sheets tray's
 * grips press through it too); this file is the handles and what they show.
 *
 * ⛔ **A click picks; a drag drags.** A click on a track's handle picks the
 * track (the handle lights Freally green, the toggles' rule); dragging any
 * picked handle takes every picked track, and dragging one that is not picked
 * takes that track alone. That is how several tracks go together without a
 * second selection model beside the mixer's one selected strip.
 *
 * ⚠ **Drawn only where Rust says there is a drag source** (`drag_supported`).
 * A handle that looks draggable and drops nothing is worse than none.
 */

import { useTranslation } from 'react-i18next';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import {
  dismissDragProblem,
  setDragFormat,
  subjectFor,
  togglePicked,
  useDragOut,
  type DragFormat,
} from '../../state/dragout';
import { useArrangement } from '../../state/seam';

import { useDragGesture } from './dragGesture';
import { percentOf } from './layout';
import { DismissButton } from './StatusBar';

/** ⚠ The arrangement's tracks now, read at the press — not subscribed to. */
const arrangementTracks = (): readonly ArrangementTrack[] =>
  useArrangement.getState().view?.tracks ?? [];

/**
 * ⛔ **A track's handle**, in its header.
 *
 * ⚠ The arrangement's tracks are read from the store at the press, never
 * subscribed to, so two hundred headers do not re-render on every edit for a
 * handle nobody is touching.
 */
export function TrackDragHandle({ track }: { track: ArrangementTrack }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const picked = useDragOut((state) => state.picked.includes(track.id));
  const handlers = useDragGesture(
    () =>
      subjectFor(
        track.id,
        arrangementTracks().map((each) => each.id),
      ),
    // ⚠ The track's own name alone, and how many when it carries others.
    (subject) =>
      !subject.whole && subject.tracks.length > 1
        ? t('dragout.previewTracks', { tracks: subject.tracks.length })
        : track.name,
    arrangementTracks,
    () => {
      togglePicked(track.id);
    },
  );
  if (!supported) return null;
  return (
    <button
      type="button"
      className="wavelyne-strip-button"
      data-role="drag"
      // ⛔ A toggle: picked or not. Gray off, white under the pointer, Freally
      // green on — the strip button's own rule (`toggles.test.ts`).
      aria-pressed={picked}
      aria-label={t('dragout.handle', { track: track.name })}
      title={t('dragout.handle', { track: track.name })}
      data-hint={t('dragout.hint')}
      data-testid={`drag-handle-${track.id}`}
      // ⚠ Grab is a cursor that means something, so it stays the system's
      // (the fleet cursor gives way to it).
      style={{ cursor: 'grab' }}
      {...handlers}
    >
      ⇗
    </button>
  );
}

/**
 * ⛔ **The toolbar's half**: MIDI or audio, the whole arrangement's handle, and
 * what a drag is doing — "getting it ready" while a long render runs under a
 * held button, and what Rust refused when it did.
 */
export function DragOutBar({ tracks }: { tracks: readonly ArrangementTrack[] }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const format = useDragOut((state) => state.format);
  const phase = useDragOut((state) => state.phase);
  const progress = useDragOut((state) => state.progress);
  const problem = useDragOut((state) => state.problem);
  const stalled = useDragOut((state) => state.stalled);
  const handlers = useDragGesture(
    () => ({ whole: true }),
    () => t('dragout.previewWhole'),
    () => tracks,
  );
  if (!supported) return null;

  const choice = (option: DragFormat, label: string) => (
    <button
      type="button"
      className="wavelyne-strip-button"
      data-role="drag-format"
      // ⛔ The toggles' rule: the chosen one is lit Freally green.
      aria-pressed={format === option}
      title={label}
      data-hint={t('dragout.formatHint')}
      data-testid={`drag-format-${option}`}
      onClick={() => {
        setDragFormat(option);
      }}
    >
      {label}
    </button>
  );

  return (
    <>
      <div className="wavelyne-arr-tools" role="group" aria-label={t('dragout.format')}>
        {/* ⚠ `mixer.kind.*`: the same two words the headers and the mixer
            already show for the same two kinds. */}
        {choice('midi', t('mixer.kind.midi'))}
        {choice('audio', t('mixer.kind.audio'))}
        <button
          type="button"
          className="wavelyne-strip-button"
          data-role="drag"
          aria-label={t('dragout.whole')}
          title={t('dragout.whole')}
          data-hint={t('dragout.wholeHint')}
          data-testid="drag-arrangement"
          style={{ cursor: 'grab' }}
          {...handlers}
        >
          ⇗
        </button>
      </div>
      {phase === 'preparing' && (
        // ⛔ A whole arrangement as audio is seconds of rendering under a held
        // button; without a number it reads as the application having hung.
        <span className="wavelyne-convert-note" role="status" data-testid="drag-preparing">
          {progress > 0
            ? t('dragout.preparingPercent', { percent: percentOf(progress) })
            : t('dragout.preparing')}
        </span>
      )}
      {phase === 'failed' && (problem !== null || stalled) && (
        <span className="wavelyne-convert-note" role="status" data-testid="drag-problem">
          {problem ?? t('dragout.stalled')}
          <DismissButton onClick={dismissDragProblem} />
        </span>
      )}
    </>
  );
}
