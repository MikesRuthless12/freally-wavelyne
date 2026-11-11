/**
 * ⛔⛔ **A CHIP'S DRAG GRIP, AND *DRAG ALL*** — Phase M4, TASK-393 (PRD FR-107; Handscore's
 * `SheetTray/Grip.tsx`, Wavelyne's drag-out of TASK-367, FR-089).
 *
 * A track's grip drags **that track's MIDI** out of the window — to the desktop or into another
 * program — and the full score's (*Drag all*) drags every sheet's track at once. ⛔ **Wavelyne's
 * own drag-out, never a second one**: the gesture is `state/dragout.ts`' (`beginDrag`: a press, a
 * threshold, `drag_prepare` … `drag_start`; Rust writes the files and Freally MIDI Master's
 * `freally-drag` hands them to the operating system), pressed through the arrangement's own hook
 * (`arrangement/dragGesture.ts`' `useDragGesture`, its handles' and these grips' one copy):
 *
 * - ⛔ **A click picks; a drag drags.** A click on a track's grip picks the track (lit Freally
 *   green, the toggles' rule) — the same pick as its header's handle; dragging a picked grip takes
 *   every picked track, one that is not picked takes its track alone. *Drag all* has nothing to
 *   pick.
 * - ⛔ **MIDI always**: a sheet is its track's notes. (The arrangement's MIDI-or-audio choice is
 *   the arrangement's own.)
 * - ⚠ **Drawn only where Rust says there is a drag source** (`drag_supported`): a grip that looks
 *   draggable and drops nothing is worse than none.
 * - ⚠ Grab is a cursor that means something, so it stays the system's (the stylesheet asks for it;
 *   the fleet cursor gives way).
 */

import { useTranslation } from 'react-i18next';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { subjectFor, togglePicked, useDragOut } from '../../state/dragout';
import { useArrangement } from '../../state/seam';
import { useDragGesture } from '../arrangement/dragGesture';

/** The grip's dots: two columns of three, drawn in the text's colour. */
const DOTS = (
  <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
    {[4, 8, 12].map((y) =>
      [6, 10].map((x) => <circle key={`${x}-${y}`} cx={x} cy={y} r="1.3" fill="currentColor" />),
    )}
  </svg>
);

/** The arrangement's tracks now, read at the press — not subscribed to. */
const arrangementTracks = (): readonly ArrangementTrack[] =>
  useArrangement.getState().view?.tracks ?? [];

/**
 * ⛔ **A track's grip**: drags its MIDI out; a click picks it to go with others. ⚠ Its picture
 * names the MIDI files the drop lands as — counted as Rust writes them (`filesOf`: a MIDI track
 * with something on it), never a picked audio or empty track.
 */
export function TrackGrip({ trackId, name }: { trackId: string; name: string }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const picked = useDragOut((state) => state.picked.includes(trackId));
  const handlers = useDragGesture(
    () =>
      subjectFor(
        trackId,
        arrangementTracks().map((track) => track.id),
      ),
    (_, files) => (files > 1 ? t('dragout.previewTracks', { tracks: files }) : name),
    arrangementTracks,
    () => {
      togglePicked(trackId);
    },
    'midi',
  );
  if (!supported) return null;
  const label = t('tray.grip', { track: name });
  return (
    <button
      type="button"
      className="wavelyne-sheets-grip"
      // ⛔ A toggle: picked or not — gray, white under the pointer, Freally green picked.
      aria-pressed={picked}
      aria-label={label}
      data-tip={label}
      data-testid={`sheets-grip-${trackId}`}
      {...handlers}
    >
      {DOTS}
    </button>
  );
}

/** ⛔ **Drag all**: every sheet's track, as MIDI, in one gesture. */
export function DragAllGrip({ trackIds: ids }: { trackIds: readonly string[] }) {
  const { t } = useTranslation();
  const supported = useDragOut((state) => state.supported);
  const handlers = useDragGesture(
    () => ({ whole: false, tracks: [...ids] }),
    (_, files) => t('dragout.previewTracks', { tracks: files }),
    arrangementTracks,
    undefined,
    'midi',
  );
  if (!supported || ids.length === 0) return null;
  return (
    <button
      type="button"
      className="wavelyne-sheets-grip"
      data-role="all"
      aria-label={t('tray.dragAllTitle')}
      data-tip={t('tray.dragAllTitle')}
      data-testid="sheets-drag-all"
      {...handlers}
    >
      {DOTS}
      <span className="wavelyne-sheets-grip-word">{t('tray.dragAll')}</span>
    </button>
  );
}
