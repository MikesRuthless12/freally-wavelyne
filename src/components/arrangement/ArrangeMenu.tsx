/**
 * ⛔⛔ **THE ARRANGE MENU** — TASK-437Q: the playlist operations FL Studio keeps
 * in its menus, by function (`state/arrange.ts`), behind one icon in the
 * toolbar (direction C: *an action with options is an icon that opens a menu*).
 * Every entry one edit, so one undo; an entry with nothing to act on is
 * disabled, never a press that silently does nothing.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import {
  autoNameTrack,
  canMerge,
  canPaste,
  chopSelection,
  chopToSnap,
  cloneTrack,
  groupSelection,
  hasGroupSelected,
  hasAudioSelected,
  mergeSelection,
  moveTrack,
  copySelection,
  deleteLoopTime,
  insertLoopTime,
  invertSelection,
  jumpToMarker,
  muteSelection,
  pasteAt,
  quantizeStarts,
  selectEveryCopy,
  selectMuted,
  selectOverlapping,
  selectStacked,
  sizeEveryTrack,
  ungroupSelection,
  zoomToSelection,
  type TrackSize,
} from '../../state/arrange';
import { useArrangement } from '../../state/arrangement';
import { useMixer } from '../../state/seam';
import { IconMenu, type MenuItem } from '../kit/IconMenu';

export function ArrangeMenu({ view, atTick }: { view: ArrangementView; atTick: () => number }) {
  const { t } = useTranslation();
  const clips = useArrangement((state) => state.clips);
  // ⚠ Re-read with the selection: whether it can merge, be chopped by its audio, or ungrouped.
  // ⛔ R2-3 (488.2): the selection itself, never only its size — one swapped for another of
  // the same size left those entries answering for the old one.
  const selectionSize = useArrangement((state) => state.selection).length;
  const selected = selectionSize > 0;
  // ⛔ The track the track operations act on — the mixer's selected strip, which pressing a
  // track's header or one of its clips selects.
  const track = useMixer((state) => state.selected);
  // ⚠ The clipboard is the page's and not a store, so a copy re-renders here.
  const [, copied] = useState(0);
  const looped = view.loopSpan.end > view.loopSpan.start;
  const marked = view.markers.length > 0;

  const size = (each: TrackSize): MenuItem => ({
    id: `size-${each}`,
    label: t(`arrangement.arrange.size.${each}`),
    disabled: view.tracks.length === 0,
    onSelect: () => {
      void sizeEveryTrack(each);
    },
  });
  /** An entry that acts on the selected track, disabled while none is. */
  const onTrack = (
    id: string,
    label: string,
    act: (track: string) => Promise<boolean>,
  ): MenuItem => ({
    id,
    label,
    disabled: track === null,
    onSelect: () => {
      if (track !== null) void act(track);
    },
  });

  const items: MenuItem[] = [
    {
      id: 'select-copies',
      label: t('arrangement.arrange.selectCopies'),
      disabled: !selected,
      onSelect: selectEveryCopy,
    },
    { id: 'invert', label: t('arrangement.arrange.invert'), onSelect: invertSelection },
    // ⛔ FL's *select muted / overlapping / stacked* (TASK-437S), over the loaded clips.
    {
      id: 'select-muted',
      label: t('arrangement.arrange.selectMuted'),
      disabled: !clips.some((clip) => clip.muted),
      onSelect: selectMuted,
    },
    {
      id: 'select-overlapping',
      label: t('arrangement.arrange.selectOverlapping'),
      disabled: clips.length < 2,
      onSelect: selectOverlapping,
    },
    {
      id: 'select-stacked',
      label: t('arrangement.arrange.selectStacked'),
      disabled: clips.length < 2,
      onSelect: selectStacked,
    },
    {
      id: 'mute',
      label: t('arrangement.arrange.mute'),
      disabled: !selected,
      onSelect: () => {
        void muteSelection(true);
      },
    },
    {
      id: 'unmute',
      label: t('arrangement.arrange.unmute'),
      disabled: !selected,
      onSelect: () => {
        void muteSelection(false);
      },
    },
    {
      id: 'quantize',
      label: t('arrangement.arrange.quantize'),
      disabled: !selected,
      onSelect: () => {
        void quantizeStarts();
      },
    },
    {
      id: 'chop',
      label: t('arrangement.arrange.chop'),
      disabled: !selected,
      onSelect: () => {
        void chopToSnap();
      },
    },
    // ⛔ TASK-437S: group the selection, so it moves, mutes and deletes as one; or ungroup it.
    {
      id: 'group',
      label: t('arrangement.arrange.group'),
      disabled: selectionSize < 2,
      onSelect: () => {
        void groupSelection();
      },
    },
    {
      id: 'ungroup',
      label: t('arrangement.arrange.ungroup'),
      disabled: !hasGroupSelected(),
      onSelect: () => {
        void ungroupSelection();
      },
    },
    // ⛔ TASK-437S: merge the selected patterns; chop the selected audio by what it holds.
    {
      id: 'merge',
      label: t('arrangement.arrange.merge'),
      disabled: !canMerge(),
      onSelect: () => {
        void mergeSelection();
      },
    },
    {
      id: 'chop-transients',
      label: t('arrangement.arrange.chopTransients'),
      disabled: !hasAudioSelected(),
      onSelect: () => {
        void chopSelection('transients');
      },
    },
    {
      id: 'chop-regions',
      label: t('arrangement.arrange.chopRegions'),
      disabled: !hasAudioSelected(),
      onSelect: () => {
        void chopSelection('regions');
      },
    },
    {
      id: 'copy',
      label: t('arrangement.arrange.copy'),
      disabled: !selected,
      onSelect: () => {
        copySelection();
        copied((count) => count + 1);
      },
    },
    {
      id: 'paste',
      label: t('arrangement.arrange.paste'),
      disabled: !canPaste(),
      onSelect: () => {
        void pasteAt(atTick());
      },
    },
    {
      id: 'zoom-selection',
      label: t('arrangement.arrange.zoomSelection'),
      disabled: !selected,
      onSelect: zoomToSelection,
    },
    {
      id: 'marker-previous',
      label: t('arrangement.arrange.markerPrevious'),
      disabled: !marked,
      onSelect: () => {
        jumpToMarker(atTick(), -1);
      },
    },
    {
      id: 'marker-next',
      label: t('arrangement.arrange.markerNext'),
      disabled: !marked,
      onSelect: () => {
        jumpToMarker(atTick(), 1);
      },
    },
    {
      id: 'insert-time',
      label: t('arrangement.arrange.insertTime'),
      disabled: !looped,
      onSelect: () => {
        void insertLoopTime();
      },
    },
    {
      id: 'delete-time',
      label: t('arrangement.arrange.deleteTime'),
      disabled: !looped,
      onSelect: () => {
        void deleteLoopTime();
      },
    },
    size('small'),
    size('medium'),
    size('large'),
    // ⛔ TASK-437S, on the selected track: clone it, name it after its first clip, move it.
    onTrack('clone-track', t('arrangement.arrange.cloneTrack'), cloneTrack),
    onTrack('auto-name', t('arrangement.arrange.autoName'), autoNameTrack),
    onTrack('track-up', t('arrangement.arrange.trackUp'), (each) => moveTrack(each, -1)),
    onTrack('track-down', t('arrangement.arrange.trackDown'), (each) => moveTrack(each, 1)),
  ];

  return (
    <IconMenu
      label={t('arrangement.arrange.menu')}
      glyph="arrangement"
      size="sm"
      items={items}
      testId="arrangement-arrange"
    />
  );
}
