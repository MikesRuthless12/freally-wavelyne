/**
 * The mixer rack: a strip per track, the master last.
 *
 * ⛔ **The order is the PROJECT's** — owner's requirement, TASK-045D. Dragging a
 * strip commits a `ReorderTracks` operation, so it is one undo press, it is in
 * the file, and the arrangement's track headers read the same answer. A rack
 * that sorted its own copy would be a second answer to "what order are the
 * tracks in".
 *
 * ⛔ **The meters are polled once for the whole rack**, by `watchMeters`, and
 * each strip selects out of the result. Forty strips each opening their own read
 * would each *drain* the engine's accumulators, so every meter would show a
 * fraction of the peaks — the exact failure the accumulator design exists to
 * prevent, reintroduced by the UI.
 *
 * ⚠ **The poller runs only while this is mounted.** A session with the mixer
 * panel hidden does no work at all, which matters because this is a 60 Hz loop
 * for the life of the session.
 *
 * ⚠ **The empty state is honest.** Outside Tauri — `vite dev`, Playwright —
 * there is no backend, so there are no strips and it says so rather than drawing
 * a master that is not connected to anything.
 */

import { Fragment, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PointerDrag } from '../../lib/pointerDrag';
import { enableLoudness, useLoudness } from '../../state/loudness';
import { enableMasking, useMasking } from '../../state/masking';
import { watchMeters } from '../../state/meters';
import { MIXER_VIEWS, setMixerView, useMixerView } from '../../state/mixerView';
import { METER_STYLES, VU_REFERENCE_DB, usePreferences } from '../../state/preferences';
import {
  addTrack,
  dismissMixerProblem,
  refreshMixer,
  removeTrack,
  reorderTracks,
} from '../../state/mixer';
import { isTyping } from '../../lib/shortcuts';
import { useMixer } from '../../state/seam';

import { ChannelStripView } from './ChannelStrip';
import { holdStrip, leadingStrip, type Anchor } from './scrollAnchor';
import { freshTrackName } from './trackName';

/** What *Add track* offers. ⚠ Audio and MIDI are different things to a project. */
const KINDS = ['audio', 'midi', 'group'] as const;

import { LoudnessPanel } from './LoudnessPanel';
import { MaskingRadar } from './MaskingRadar';
import { IconButton, IconToggle } from '../kit/IconButton';
import { NumberField } from '../kit/NumberField';
import { Group, VRule } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';

export function MixerRack() {
  const { t } = useTranslation();
  const strips = useMixer((state) => state.strips);
  const loaded = useMixer((state) => state.loaded);
  const selected = useMixer((state) => state.selected);
  const problem = useMixer((state) => state.problem);
  const [kind, setKind] = useState<(typeof KINDS)[number]>('audio');

  /**
   * Which strip is being dragged, and which one it would land on.
   *
   * ⚠ **State, and it is affordable.** These were refs while the drag was an
   * HTML5 one, because `dragover` fires many times a second over the same two
   * ids and nothing drew the value. `startPointerDrag` reports a target only
   * when it *changes* — so this re-renders when the pointer crosses a strip
   * boundary and not otherwise — and now something does draw it: a drag with no
   * visible target is a drag a producer cannot aim.
   */
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);

  useEffect(() => {
    void refreshMixer();
  }, []);

  useEffect(() => watchMeters(), []);

  // ⛔ **Above the `!loaded` return, because hooks are not conditional.** It was
  // written below it first and `mixer.test.tsx` went red with "rendered more
  // hooks than during the previous render" the moment a rack finished loading —
  // React counts hooks per render and an early return had been skipping this one.
  const radarOn = useMasking((state) => state.on);
  const loudnessOn = useLoudness((state) => state.on);
  const knobsShown = usePreferences((state) => state.mixerKnobs);
  const meterStyle = usePreferences((state) => state.mixerMeters);
  const vuReferenceDb = usePreferences((state) => state.vuReferenceDb);
  const updatePreferences = usePreferences((state) => state.update);

  // ⛔⛔ **SIMPLE OR FULL** — TASK-866 (the owner, 2026-11-14: *"complex & simple
  // view of mixer - everything (knobs and view meter), or just faders and
  // regular meters"*). The project's own setting (`state/mixerView.ts`).
  const view = useMixerView();

  // ⛔ **Switching keeps the scroll** — the two views draw strips of two widths,
  // so the same scroll offset is a different place. The strip at the row's
  // leading edge is noted as the row scrolls, and put back there once the new
  // widths are laid out (`scrollAnchor.ts`). ⚠ Noted as it scrolls rather than
  // at the press, because the view also changes by an undo and by a peer.
  const stripRow = useRef<HTMLDivElement>(null);
  const leading = useRef<Anchor | null>(null);
  useLayoutEffect(() => {
    const row = stripRow.current;
    if (row !== null && leading.current !== null) holdStrip(row, leading.current);
  }, [view]);

  if (!loaded) {
    return (
      <p className="wavelyne-region-empty" data-testid="mixer-empty">
        {t('mixer.noEngine')}
      </p>
    );
  }

  /** The tracks, in the order they are drawn. ⚠ The master is not one. */
  const order = strips
    .filter((strip) => strip.trackId !== null)
    .map((strip) => strip.trackId as string);

  const commitReorder = (from: string, to: string | null): void => {
    setDragging(null);
    setOver(null);
    if (to === null || from === to) return;
    const fromAt = order.indexOf(from);
    const toAt = order.indexOf(to);
    if (fromAt < 0 || toAt < 0) return;
    const without = order.filter((id) => id !== from);
    const at = without.indexOf(to);
    if (at < 0) return;
    // ⛔ **Dragging forward lands AFTER the target; dragging back lands
    // before.** ⚠ Inserting at the target's index either way is the obvious
    // version and it is wrong in one direction: dragging the first strip onto
    // the second removes it and puts it back where it was, so the drag appears
    // to do nothing. That is the bug every hand-rolled reorder ships with once.
    without.splice(fromAt < toAt ? at + 1 : at, 0, from);
    void reorderTracks(without);
  };

  /**
   * ⛔ **The reorder gesture, on pointer events** — see `lib/pointerDrag.ts`.
   * The HTML5 version this replaces was wired, tested, green and dead in the
   * shipped application, because WebView2 gives every in-page drag to Tauri's
   * file-drop handler before the page sees it.
   */
  const reorder: PointerDrag = {
    group: 'mixer-strip',
    onStart: setDragging,
    onOver: setOver,
    onEnd: commitReorder,
  };

  // ⚠ Slot → name and slot → id, built from the strips the rack already has, so
  // the radar names real tracks rather than meter indices. A strip with no meter
  // slot simply does not appear.
  // ⛔ **The master's meter slot**, which the loudness panel measures. The strip
  // with no `trackId` IS the master — TASK-045B — and passing the slot the mixer
  // is already drawing beats a backend guessing which channel is the master and
  // labelling a track with total confidence.
  const masterSlot = strips.find((s) => s.trackId === null)?.meter ?? null;

  const radarNames: Record<number, string> = {};
  const radarIds: Record<number, string> = {};
  for (const strip of strips) {
    if (strip.meter === null || strip.meter === undefined) continue;
    radarNames[strip.meter] = strip.name;
    // ⚠ `trackId`, not `id` — `id` is the channel number and `selectStrip` wants
    // a track. The master has no track id, so it is named in the radar but
    // pressing its row selects nothing, which is the honest behaviour.
    if (strip.trackId !== null) radarIds[strip.meter] = strip.trackId;
  }

  return (
    <div
      className="wavelyne-mixer"
      data-testid="mixer-rack"
      // ⛔ TASK-866: the stylesheet draws the simple view's strips narrower.
      data-view={view}
      // ⛔ **Delete removes the selected track** — owner's requirement,
      // TASK-045C. On the rack rather than on each strip, because a strip that
      // owned the key would need focus, and a producer who selected a strip by
      // clicking its fader has focus on the fader.
      //
      // ⚠ `tabIndex={-1}` so the rack can hold focus without joining the tab
      // order — the strips' own controls are what a keyboard walks.
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key !== 'Delete' && event.key !== 'Backspace') return;
        if (selected === null) return;
        // ⚠ Never while somebody is typing in the rename field, which stops
        // the event itself — this is the second guard, for a text input added
        // later that forgets to.
        //
        // ⛔ **The shared one**, not a local `tagName` test. That version missed
        // `<textarea>` and anything `contenteditable`, so a `Delete` inside a
        // future notes field would have removed the selected track instead of a
        // character.
        if (isTyping(event.target)) return;
        event.preventDefault();
        void removeTrack(selected);
      }}
    >
      {/* ⛔ `data-fluid-row`: the rack must meet the panel's trailing edge at
          every width, which `resize.spec.ts` sweeps at eight of them. */}
      <div
        data-fluid-row
        className="wavelyne-mixer-strips"
        ref={stripRow}
        onScroll={(event) => {
          leading.current = leadingStrip(event.currentTarget);
        }}
      >
        {strips.map((strip) => (
          <Fragment key={strip.id}>
            {/* ⛔ Freally Flipcopy's master stands alone at the far end of the
                rack: the free space goes before it, not after it. */}
            {strip.kind === 'master' && (
              <span className="wavelyne-region-fill" aria-hidden="true" />
            )}
            <ChannelStripView
              strip={strip}
              reorder={reorder}
              dragging={strip.trackId !== null && strip.trackId === dragging}
              dropTarget={strip.trackId !== null && strip.trackId === over}
            />
          </Fragment>
        ))}
        {!strips.some((strip) => strip.kind === 'master') && (
          <span className="wavelyne-region-fill" aria-hidden="true" />
        )}
      </div>

      {/* ⛔⛔ **THE TOOLBAR, IN THE LAYOUT PASS'S STYLE** — TASK-437I (owner,
          2026-11-04: *"not just a bunch of buttons and no comboboxes"*). Two
          groups split by a rule: the tracks (what kind a new one is, a segmented
          switch; Add and Remove, icons) and what the rack shows (Knobs, Loudness
          and Radar, icon toggles with their LED pips). ⛔ The Mixer has no one
          main action, so it keeps no rendered key. */}
      <div className="wavelyne-mixer-actions">
        <Group label={t('mixer.layout.tracks')}>
          <Segmented
            label={t('mixer.trackKind')}
            value={kind}
            options={KINDS.map((option) => ({ value: option, label: t(`mixer.kind.${option}`) }))}
            onChange={setKind}
            hint={t('hints.trackKind')}
            testId="mixer-track-kind"
          />
          <IconButton
            glyph="add"
            label={t('mixer.addTrack')}
            testId="mixer-add-track"
            data-hint={t('hints.addTrack')}
            onClick={() => {
              // ⚠ Named by number, which is what every DAW does and what a
              // producer immediately renames. An untitled strip is one nobody can
              // refer to out loud in a session.
              // ⛔ **Past the highest number in use, not the count** — by count,
              // deleting Track 2 of three made the next one a second "Track 3".
              // See `freshTrackName`.
              void addTrack(
                kind,
                freshTrackName(
                  t,
                  strips.filter((strip) => strip.trackId !== null).map((strip) => strip.name),
                ),
              );
            }}
          />
          {/* ⛔ **A button as well as the key.** Delete is the gesture a producer
              reaches for, and a destructive action that exists only as a keyboard
              shortcut is one that half the people who need it never find. */}
          <IconButton
            glyph="trash"
            label={t('mixer.removeTrack')}
            shortcut="Delete"
            data-role="remove"
            disabled={selected === null}
            testId="mixer-remove-track"
            data-hint={t('hints.removeTrack')}
            onClick={() => {
              if (selected !== null) void removeTrack(selected);
            }}
          />
        </Group>

        <VRule />

        <Group label={t('mixer.layout.show')}>
          {/* ⛔⛔ **SIMPLE OR FULL** — TASK-866 (the owner, 2026-11-14: *"complex &
              simple view of mixer"*). Simple is faders, pan, mute, solo, arm and
              plain meters on narrower strips; Full is every control of every
              strip. ⚠ The project's, so a press is one project operation: one
              undo press, and every window and every peer on the same view. */}
          <Segmented
            label={t('mixer.view')}
            value={view}
            options={MIXER_VIEWS.map((each) => ({
              value: each,
              label: t(`mixer.viewStyle.${each}`),
            }))}
            onChange={(next) => {
              void setMixerView(next);
            }}
            hint={t('mixer.viewHint')}
            tip={t('mixer.viewHint')}
            testId="mixer-view"
          />
          {/* ⚠ The Meters key, its reference level and the Knobs key act on what
              only the full view draws: in Simple they are put away with it. */}
          {view === 'full' && (
            <>
              {/* ⛔⛔ **WHAT THE METERS ARE** — TASK-865 (the owner, 2026-11-14:
              *"view meters for built in"*): the peak ladder beside each fader,
              a VU needle over each strip, or both. One switch for every strip
              and the master, remembered (`Preferences.mixerMeters`). */}
              <Segmented
                label={t('mixer.meters')}
                value={meterStyle}
                options={METER_STYLES.map((style) => ({
                  value: style,
                  label: t(`mixer.meterStyle.${style}`),
                }))}
                onChange={(next) => {
                  updatePreferences({ mixerMeters: next });
                }}
                hint={t('mixer.metersHint')}
                tip={t('mixer.metersHint')}
                testId="mixer-meters"
              />
              {/* ⚠ The level 0 VU stands for: only while a needle is shown. */}
              {meterStyle !== 'peak' && (
                <NumberField
                  label={t('mixer.vuReference')}
                  value={vuReferenceDb}
                  min={VU_REFERENCE_DB.min}
                  max={VU_REFERENCE_DB.max}
                  unit="dBFS"
                  hint={t('mixer.vuReferenceHint')}
                  width="4.5rem"
                  testId="mixer-vu-reference"
                  onCommit={(next) => {
                    updatePreferences({ vuReferenceDb: next });
                  }}
                />
              )}
              {/* ⛔⛔ **THE KNOB GRIDS' KEY** (owner, 2026-10-10: *"do i really need all
              these knobs here on the mixer panels … that's taking up a lot of room
              for my actual app"*). One toggle for every strip's Low, Mid, High,
              Room, Echo, Heat and Pitch Mod: off by default, so the rack is faders
              and meters, and remembered (`Preferences.mixerKnobs`). Folded, the
              effects keep sounding and following their automation. */}
              <IconToggle
                glyph="knobs"
                label={t('mixer.knobs')}
                description={t('mixer.knobsHint')}
                data-hint={t('mixer.knobsHint')}
                on={knobsShown}
                testId="mixer-knobs"
                onChange={(next) => {
                  updatePreferences({ mixerKnobs: next });
                }}
              />
            </>
          )}

          {/* ⛔⛔ **THE LOUDNESS PANEL'S AFFORDANCE** — TASK-124, § F-17's
              "Master strip → Loudness". ⚠ Disabled with no master slot rather than
              hidden: a session whose master has no meter slot is a real state and
              saying nothing about it would read as the feature not existing.
              ⚠ **What it costs is said** — its description and its status-bar
              line, where its key's tooltip used to say it. */}
          <IconToggle
            glyph="loudness"
            label={t('mixer.loudness')}
            description={t('mixer.loudnessCost')}
            data-hint={t('mixer.loudnessCost')}
            on={loudnessOn}
            disabled={masterSlot === null}
            testId="mixer-loudness"
            onChange={(next) => {
              if (masterSlot === null) return;
              void enableLoudness(next, masterSlot);
            }}
          />

          {/* ⛔⛔ **THE RADAR'S AFFORDANCE** — TASK-123, § F-16's "Mixer → Radar".
              ⚠ **Off by default and it says what it costs.** § F-16: "it costs CPU
              and the UI says so" — pressing it builds the analysers and starts the
              audio thread capturing; pressing it again drops both. ⛔ Not a
              detachable region: the spec says it lives in the mixer. */}
          <IconToggle
            glyph="radar"
            label={t('mixer.radar')}
            description={t('mixer.radarCost')}
            data-hint={t('mixer.radarCost')}
            on={radarOn}
            testId="mixer-radar"
            onChange={(next) => {
              void enableMasking(next);
            }}
          />
        </Group>
      </div>

      {/* ⛔ The panel itself, mounted by the rack — which is what makes it
          reachable. `MaskingRadar` draws nothing while the radar is off. */}
      <LoudnessPanel />
      <MaskingRadar names={radarNames} ids={radarIds} />

      {problem !== undefined && (
        <p className="wavelyne-mixer-problem" role="status" data-testid="mixer-problem">
          {problem}
          {/* ⛔ **A refusal a producer cannot clear stays on screen for ever.**
              `dismissMixerProblem` was written and never wired, so the rack was
              the one surface of three where "the master cannot be removed"
              lingered under every later action until something else happened to
              succeed. ⚠ The arrangement's copy of this, twenty lines away, has
              always had the button. */}
          <IconButton
            glyph="cancel"
            size="sm"
            label={t('project.dismiss')}
            testId="mixer-problem-dismiss"
            onClick={dismissMixerProblem}
          />
        </p>
      )}
    </div>
  );
}
