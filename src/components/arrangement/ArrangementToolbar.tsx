/**
 * ⛔⛔ **THE ARRANGEMENT'S TOOLBAR, IN THE LAYOUT PASS'S STYLE** — TASK-437I (the
 * owner, 2026-11-04: *"overall adjust the layout for "EVERY" panel so that they
 * are all modern and sleek, not just a bunch of buttons and no comboboxes"*).
 *
 * Direction C (`design-system/freally-wavelyne/MASTER.md`): one row, its groups
 * split by rules — the tools (a segmented switch of icons), the picker; the
 * snap (a dropdown); the zoom and follow; the tempo, the metre (a dropdown) and
 * the seed; the marker, the import, the lyric lane, the arrange menu; the
 * drag-out strip; then the readout. ⚠ No rendered key: the timeline gets the
 * room (rule 1). Every control keeps its function, its shortcut and its name —
 * and its test id, so what drove it before drives it now.
 */

import { useTranslation } from 'react-i18next';

import { SNAP_MODES, type SnapMode } from '../../lib/bars';
import { useChords, type ShortcutId } from '../../lib/shortcuts';
import type { ArrangementView } from '../../bindings/ArrangementView';
import {
  KEY_ZOOM_STEP,
  MAX_PIXELS_PER_TICK,
  MIN_PIXELS_PER_TICK,
  setFollowPlayhead,
  setSnap,
  setTempo,
  setTimeSignature,
  setTool,
  rerollSeed,
  useArrangement,
  useFollowPlayhead,
  zoomAt,
  zoomToFit,
  type Tool,
} from '../../state/arrangement';
import { bounceToAudio } from '../../state/convert';
import { showLauncher, useLaunch } from '../../state/launch';
import { showPicker, usePicker } from '../../state/picker';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';
import { VRule } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';
import { Glyph } from '../glyphs/Glyph';
import type { GlyphName } from '../glyphs/geometry';

import { ArrangeMenu } from './ArrangeMenu';
import { ArrangementPicker } from './ArrangementPicker';
import { STOCK_METRES } from './layout';
import { DragOutBar } from './DragOut';
import { Readout } from './Readout';

/**
 * The tools, in FL Studio's playlist order by function, each with its glyph and its key
 * (FL's letters, TASK-437S).
 */
const TOOL_GLYPHS: readonly { tool: Tool; glyph: GlyphName; key: ShortcutId }[] = [
  { tool: 'pointer', glyph: 'select', key: 'arrangement.pointer' },
  { tool: 'draw', glyph: 'pencil', key: 'arrangement.draw' },
  { tool: 'paint', glyph: 'paint', key: 'arrangement.paint' },
  { tool: 'erase', glyph: 'erase', key: 'arrangement.erase' },
  { tool: 'mute', glyph: 'muteClip', key: 'arrangement.mute' },
  { tool: 'slip', glyph: 'slip', key: 'arrangement.slip' },
  { tool: 'blade', glyph: 'blade', key: 'arrangement.blade' },
  { tool: 'audition', glyph: 'play', key: 'arrangement.audition' },
];

interface Props {
  readonly view: ArrangementView;
  /** Where the playhead is, in ticks — read at the press, never subscribed. */
  readonly atTick: () => number;
  readonly showLyrics: boolean;
  readonly onLyrics: (shown: boolean) => void;
  /** The marker toggle and the import, which need the arrangement's own state. */
  readonly onMarker: () => void;
  readonly onImport: () => void;
  readonly canImport: boolean;
}

export function ArrangementToolbar({
  view,
  atTick,
  showLyrics,
  onLyrics,
  onMarker,
  onImport,
  canImport,
}: Props) {
  const { t } = useTranslation();
  const chords = useChords();
  const snap = useArrangement((state) => state.snap);
  const tool = useArrangement((state) => state.tool);
  const zoom = useArrangement((state) => state.pixelsPerTick);
  // ⛔ OWNER-D3: the whole selection — the model skips what holds no notes.
  const selection = useArrangement((state) => state.selection);
  // ⛔ Whether the view is following NOW, not whether following was ever asked
  // for: a press always means *follow, now* (see `state/arrangement.ts`).
  const following = useFollowPlayhead((state) => state.following && !state.suspended);
  const pickerShown = usePicker((state) => state.shown);
  const launcherShown = useLaunch((state) => state.shown);

  const signature = view.timeSigMap[0] ?? { tick: 0, numerator: 4, denominator: 4 };
  const metre = `${signature.numerator}/${signature.denominator}`;
  const metres = STOCK_METRES.includes(metre) ? STOCK_METRES : [metre, ...STOCK_METRES];
  const bpm = view.tempoMap[0]?.bpm ?? 120;

  return (
    <div
      data-fluid-row
      className="wavelyne-arr-toolbar"
      role="toolbar"
      aria-label={t('arrangement.toolbar')}
    >
      <Segmented
        label={t('arrangement.tool')}
        value={tool}
        testId="arrangement-tool"
        hint={t('hints.tool')}
        onChange={setTool}
        options={TOOL_GLYPHS.map(({ tool: each, glyph, key }) => ({
          value: each,
          label: t(`tool.${each}`),
          glyph,
          shortcut: chords[key],
        }))}
      />
      <IconToggle
        label={t('arrangement.pickerShow')}
        glyph="picker"
        size="sm"
        on={pickerShown}
        onChange={showPicker}
        data-hint={t('hints.picker')}
        testId="arrangement-picker-toggle"
      />
      <VRule />

      {/* ⛔⛔ TASK-437S: which arrangement is on the timeline, and its menu —
          and the clip launcher, shown above the timeline. */}
      <ArrangementPicker view={view} />
      <IconToggle
        label={t('launch.show')}
        glyph="launcher"
        size="sm"
        on={launcherShown}
        onChange={showLauncher}
        data-hint={t('hints.launcher')}
        testId="arrangement-launcher-toggle"
      />
      <VRule />

      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('arrangement.snap')}
      </span>
      <Dropdown
        label={t('arrangement.snap')}
        hideLabel
        value={snap}
        width="8.5em"
        testId="arrangement-snap"
        hint={t('hints.snap')}
        options={SNAP_MODES.map((mode) => ({ value: mode, label: t(`snap.${mode}`) }))}
        onChange={(mode: SnapMode) => {
          setSnap(mode);
        }}
      />
      <VRule />

      <div className="wavelyne-kit-group" role="group" aria-label={t('arrangement.zoom')}>
        <IconButton
          label={t('arrangement.zoomOut')}
          glyph="zoomOut"
          size="sm"
          data-hint={t('hints.zoom')}
          testId="arrangement-zoom-out"
          disabled={zoom <= MIN_PIXELS_PER_TICK}
          onClick={() => {
            zoomAt(1 / KEY_ZOOM_STEP, 0);
          }}
        />
        <IconButton
          label={t('arrangement.zoomIn')}
          glyph="zoomIn"
          size="sm"
          data-hint={t('hints.zoom')}
          testId="arrangement-zoom-in"
          disabled={zoom >= MAX_PIXELS_PER_TICK}
          onClick={() => {
            zoomAt(KEY_ZOOM_STEP, 0);
          }}
        />
        {/* ⛔ The whole song in one press (owner, 2026-09-05: *"i forgot exactly
            how to zoom out"*) — and a double-click on the zoom bar does it too. */}
        <IconButton
          label={t('arrangement.fit')}
          glyph="zoomFit"
          size="sm"
          data-hint={t('hints.fit')}
          testId="arrangement-fit"
          onClick={zoomToFit}
        />
        {/* ⛔ Follow the playhead (owner, 2026-09-05), lit while it IS following. */}
        <IconToggle
          label={t('arrangement.follow')}
          glyph="follow"
          size="sm"
          on={following}
          onChange={() => {
            setFollowPlayhead(!following);
          }}
          data-hint={t('hints.follow')}
          testId="arrangement-follow"
        />
      </div>
      <VRule />

      {/* ⛔ Tempo and metre live on the timeline, not in a dialog (§ 6). */}
      <label className="wavelyne-arr-field">
        <span className="wavelyne-kit-eng">{t('arrangement.tempo')}</span>
        {/* ⛔ Commits when the producer has FINISHED typing — on blur or Enter —
            so retyping 120 as 128 is one undo step, not three. ⚠ Keyed on the
            project's tempo, so it re-seeds when an undo moves it. */}
        <input
          key={bpm}
          type="number"
          className="wavelyne-arr-number"
          min={5}
          max={999}
          step={0.1}
          defaultValue={Math.round(bpm * 10) / 10}
          aria-label={t('arrangement.tempo')}
          data-hint={t('hints.tempo')}
          data-testid="arrangement-tempo"
          onBlur={(event) => {
            const value = Number(event.target.value);
            // ⚠ Refused rather than clamped — the model owns the range; an empty
            // field is somebody mid-edit, not a request for 0 BPM.
            if (event.target.value.trim() !== '' && Number.isFinite(value)) void setTempo(value);
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter') event.currentTarget.blur();
          }}
        />
      </label>
      <Dropdown
        label={t('arrangement.metre')}
        hideLabel
        value={metre}
        width="5.5em"
        testId="arrangement-metre"
        hint={t('hints.metre')}
        options={metres.map((each) => ({ value: each, label: each }))}
        onChange={(chosen) => {
          const [top, bottom] = chosen.split('/');
          const numerator = Number(top);
          const denominator = Number(bottom);
          if (Number.isFinite(numerator) && Number.isFinite(denominator)) {
            void setTimeSignature(numerator, denominator);
          }
        }}
      />
      {/* ⛔ The re-roll: a new seed for every device that makes a random choice,
          one undoable step, beside the tempo because it is a property of the
          song a producer reaches for while listening. */}
      <IconButton
        label={t('arrangement.reroll')}
        glyph="reroll"
        size="sm"
        data-hint={t('hints.reroll')}
        testId="arrangement-reroll"
        onClick={() => {
          void rerollSeed();
        }}
      />
      <VRule />

      {/* ⛔ A marker at the playhead, or off if one is there — decided at the
          PRESS (the playhead is never subscribed), so the label says both. */}
      <IconButton
        label={t('arrangement.markerToggle')}
        glyph="marker"
        size="sm"
        data-hint={t('hints.marker')}
        testId="arrangement-add-marker"
        onClick={onMarker}
      />
      {/* ⛔ The import that needs no drag: the native picker, onto the selected
          audio track at the playhead. */}
      <IconButton
        label={t('arrangement.importAudio')}
        glyph="importAudio"
        size="sm"
        data-hint={t('hints.import')}
        disabled={!canImport}
        disabledReason={t('arrangement.importWhy')}
        testId="arrangement-import"
        onClick={onImport}
      />
      {/* ⛔ The lyric lane's one affordance (TASK-118): a mode, so a toggle. */}
      <IconToggle
        label={t('lyrics.show')}
        glyph="lyrics"
        size="sm"
        on={showLyrics}
        onChange={onLyrics}
        data-hint={t('hints.lyrics')}
        testId="arrangement-lyrics"
      />
      <ArrangeMenu view={view} atTick={atTick} />
      <VRule />

      {/* ⛔ The way out — TASK-367; nothing where this build cannot drag. */}
      <DragOutBar tracks={view.tracks} />

      {/* ⛔⛔ BOUNCE THE SELECTION TO AUDIO — OWNER-D3 (2026-09-16): it REPLACES
          the notes, one undo brings every original back. ⚠ Shown only while
          something is selected, its count in its name and its badge. */}
      {selection.length > 0 && (
        <IconButton
          label={t('arrangement.bounce', { count: selection.length })}
          icon={
            <>
              <Glyph name="bounce" size={16} />
              <span className="wavelyne-arr-count" aria-hidden="true">
                {selection.length}
              </span>
            </>
          }
          size="sm"
          data-hint={t('hints.bounce')}
          testId="arrangement-bounce"
          onClick={() => {
            void bounceToAudio(selection);
          }}
        />
      )}

      <span className="wavelyne-region-fill" aria-hidden="true" />
      {/* ⛔ Where the playhead is, where the track ends, and the ceiling. */}
      <Readout view={view} />
    </div>
  );
}
