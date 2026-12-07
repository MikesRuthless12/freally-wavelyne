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

import { IconButton, IconToggle } from '../kit/IconButton';
import { Segmented } from '../kit/Segmented';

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
  // ⚠ The kit toggle presses through `onChange`; the gesture's own click (a
  // press that never travelled) is what picks the track.
  const { onClick: pickIt, ...drag } = handlers;
  return (
    // ⛔ A toggle: picked or not — the kit's four looks (TASK-437I), a grip.
    // ⚠ Grab is a cursor that means something, so it stays the system's.
    <IconToggle
      label={t('dragout.handle', { track: track.name })}
      glyph="grip"
      size="sm"
      on={picked}
      onChange={() => {
        pickIt();
      }}
      data-hint={t('dragout.hint')}
      testId={`drag-handle-${track.id}`}
      style={{ cursor: 'grab' }}
      {...drag}
    />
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

  return (
    <>
      {/* ⛔ THE LAYOUT PASS (TASK-437I): one of two is a segmented switch, and
          the arrangement's handle a cap with a grip. ⚠ `mixer.kind.*`: the same
          two words the headers and the mixer already show for the two kinds. */}
      <Segmented<DragFormat>
        label={t('dragout.format')}
        value={format}
        testId="drag-format"
        hint={t('dragout.formatHint')}
        onChange={setDragFormat}
        options={[
          { value: 'midi', label: t('mixer.kind.midi') },
          { value: 'audio', label: t('mixer.kind.audio') },
        ]}
      />
      <IconButton
        label={t('dragout.whole')}
        glyph="grip"
        size="sm"
        data-hint={t('dragout.wholeHint')}
        testId="drag-arrangement"
        style={{ cursor: 'grab' }}
        {...handlers}
      />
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
