/**
 * ⛔⛔ **THE CLIP LAUNCHER, ABOVE THE TIMELINE** — TASK-437S (FL Studio's
 * performance mode and a session view, by function; original work: no other
 * program's look).
 *
 * A grid: a column per audio or MIDI track, a row per scene. A slot's press
 * launches its clip on its track on the next bar line (or beat, or at once —
 * the toolbar's dropdown); a row's arrow launches the whole scene; a column's
 * stop stops its track. ⚠ The playing slot is lit and says *Playing*; one
 * waiting for its boundary says *Queued* — colour is never the only signal.
 *
 * ⚠ The keyboard: Tab reaches every control in the order drawn; the arrows
 * move between slots, Enter or Space launches. Every slot has a menu that puts
 * the arrangement's selected clip in it or empties it.
 *
 * ⛔ TASK-437S's second round: **Record the performance** (a toggle in the
 * bar — gray off, white under the pointer, green on — and *Recording* in words
 * while a take is noted) writes what was launched onto the arrangement at
 * Stop, and the bar says what it wrote; each scene row carries its **follow
 * action** (a dropdown) and its bars (a number, disabled while it plays on).
 */

import type { TFunction } from 'i18next';
import { useEffect, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { FollowAction } from '../../bindings/FollowAction';
import type { TakeReport } from '../../bindings/TakeReport';
import { listOf } from '../../i18n/list';
import { refusalText } from '../../lib/refusal';

import { useArrangement } from '../../state/arrangement';
import { useTransportPhase } from '../../state/meters';
import { isPanelAwake } from '../../state/panels';
import {
  FOLLOW,
  FOLLOW_BARS,
  QUANTIZE,
  backToArrangement,
  dismissLaunchProblem,
  dismissTake,
  editScenes,
  launchClip,
  launchScene,
  nextSceneName,
  refreshLaunch,
  setFollow,
  setQuantize,
  setRecording,
  slotState,
  stopAll,
  stopTrack,
  useLaunch,
  type Quantize,
} from '../../state/launch';
import { RenameField } from '../arrangement/ArrangementPicker';
import { DismissButton } from '../arrangement/StatusBar';
import { hexOf } from '../arrangement/layout';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';
import { IconMenu, type MenuItem } from '../kit/IconMenu';
import { NumberField } from '../kit/NumberField';
import { LedWord, VRule } from '../kit/Panel';

import '../../styles/launch.css';

/** How often the launcher re-reads what plays, so a queued slot lights on its boundary. */
const POLL_MS = 150;
/**
 * ⛔ TASK-679D: how often it re-reads with nothing to light — stopped, nothing
 * queued, taking or recording (ms). A launch armed here answers with its view,
 * so the fast poll is back the moment one is queued.
 */
const IDLE_POLL_MS = 1_000;

function cssColour(colour: number | null | undefined): string | undefined {
  return colour === null || colour === undefined ? undefined : hexOf(colour);
}

/** ⛔ **What a recorded performance wrote**, in the producer's words. */
function reportOf(report: TakeReport, t: TFunction, language: string): string {
  if (report.problem !== null) {
    return t('launch.recordRefused', { problem: refusalText(report.problem) });
  }
  const wrote = t('launch.recorded');
  return report.locked.length === 0
    ? wrote
    : `${wrote} ${t('launch.recordedLocked', { tracks: listOf(report.locked, language) })}`;
}

/** ⛔ **The arrows move between slots** — the grid's own two dimensions. */
function moveBetweenSlots(event: KeyboardEvent<HTMLElement>): void {
  const from = (event.target as HTMLElement).closest<HTMLElement>('[data-slot]');
  if (from === null) return;
  const row = Number(from.dataset.row);
  const col = Number(from.dataset.col);
  const step: Record<string, readonly [number, number]> = {
    ArrowUp: [-1, 0],
    ArrowDown: [1, 0],
    ArrowLeft: [0, -1],
    ArrowRight: [0, 1],
  };
  const by = step[event.key];
  if (by === undefined) return;
  // ⚠ Right to left, the columns run the other way.
  const rtl = getComputedStyle(from).direction === 'rtl';
  const colStep = rtl ? -by[1] : by[1];
  const grid = from.closest('[data-launch-grid]');
  const next = grid?.querySelector<HTMLElement>(
    `[data-slot][data-row="${String(row + by[0])}"][data-col="${String(col + colStep)}"]`,
  );
  if (next === null || next === undefined) return;
  event.preventDefault();
  next.focus();
}

export function Launcher({ atTick }: { atTick: () => number }) {
  const { t, i18n } = useTranslation();
  const view = useLaunch((state) => state.view);
  const problem = useLaunch((state) => state.problem);
  const dismissedTake = useLaunch((state) => state.dismissedTake);
  const selection = useArrangement((state) => state.selection);
  const revision = useArrangement((state) => state.view?.clipRevision);
  const tracksShown = useArrangement((state) => state.view?.tracks);
  // ⚠ The scene whose name is being typed, in place of its name.
  const [renaming, setRenaming] = useState<number | null>(null);

  // ⚠ Re-read when the clips or the tracks change, and on a short clock while
  // it is shown, so a queued launch lights the moment its boundary passes.
  useEffect(() => {
    void refreshLaunch();
  }, [revision, tracksShown]);
  // ⛔⛔ **FAST ONLY WHILE SOMETHING CAN LIGHT** — TASK-679D. ▶ This re-read
  // every 150 ms for as long as the launcher was open; stopped with nothing
  // queued there is no boundary to light on. ⚠ The transport's phase rides the
  // meter snapshot, so a Play pressed anywhere brings the fast poll back at once.
  const phase = useTransportPhase();
  const busy =
    view === undefined ||
    view.rolling ||
    view.taking ||
    view.recording ||
    (phase !== null && phase !== 'stopped') ||
    view.tracks.some((track) => track.queued !== null);
  useEffect(() => {
    const timer = setInterval(
      () => {
        // ⛔ TASK-679D (L6): nothing asked while this window is out of sight.
        if (isPanelAwake()) void refreshLaunch();
      },
      busy ? POLL_MS : IDLE_POLL_MS,
    );
    return () => {
      clearInterval(timer);
    };
  }, [busy]);

  if (view === undefined) {
    return (
      <section className="wavelyne-launcher" aria-label={t('launch.title')} data-testid="launcher">
        <p className="wavelyne-launcher-empty">{t('launch.loading')}</p>
      </section>
    );
  }

  const named = (number: number): string => t('launch.sceneNumbered', { number });
  const addScene = (capture: boolean): void => {
    void editScenes({
      do: 'add',
      name: nextSceneName(view, named),
      at: capture ? Math.max(0, Math.round(atTick())) : null,
    });
  };
  const chosen = selection.length === 1 ? selection[0] : undefined;
  const report =
    view.lastTake !== null && view.lastTake.serial !== dismissedTake ? view.lastTake : undefined;

  return (
    <section className="wavelyne-launcher" aria-label={t('launch.title')} data-testid="launcher">
      <div className="wavelyne-launcher-bar" role="toolbar" aria-label={t('launch.toolbar')}>
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {t('launch.title')}
        </span>
        <Dropdown
          label={t('launch.quantize')}
          hideLabel
          value={view.quantize as Quantize}
          width="8.5em"
          testId="launch-quantize"
          hint={t('hints.launchQuantize')}
          options={QUANTIZE.map((each) => ({ value: each, label: t(`launch.on.${each}`) }))}
          onChange={(each: Quantize) => {
            void setQuantize(each);
          }}
        />
        <VRule />
        <IconToggle
          label={t('launch.record')}
          glyph="recordPerformance"
          size="sm"
          on={view.recording}
          data-hint={t('hints.launchRecord')}
          testId="launch-record"
          onChange={(on) => {
            void setRecording(on);
          }}
        />
        {view.taking && (
          <LedWord state="stop" testId="launch-taking">
            {t('launch.taking')}
          </LedWord>
        )}
        <VRule />
        <IconButton
          label={t('launch.addScene')}
          glyph="add"
          size="sm"
          data-hint={t('hints.launcher')}
          testId="launch-add-scene"
          onClick={() => {
            addScene(true);
          }}
        />
        <IconButton
          label={t('launch.addEmpty')}
          glyph="addLane"
          size="sm"
          data-hint={t('hints.launcher')}
          testId="launch-add-empty"
          onClick={() => {
            addScene(false);
          }}
        />
        <VRule />
        <IconButton
          label={t('launch.stopAll')}
          glyph="stop"
          size="sm"
          data-hint={t('hints.launcher')}
          testId="launch-stop-all"
          disabled={view.tracks.length === 0}
          onClick={() => {
            void stopAll();
          }}
        />
        <IconButton
          label={t('launch.back')}
          glyph="back"
          size="sm"
          data-hint={t('hints.launcher')}
          testId="launch-back"
          disabled={!view.active}
          disabledReason={t('launch.backWhy')}
          onClick={() => {
            void backToArrangement();
          }}
        />
      </div>

      {problem !== undefined && (
        <p className="wavelyne-arr-problem" role="status" data-testid="launch-problem">
          {problem}
          <DismissButton onClick={dismissLaunchProblem} />
        </p>
      )}

      {report !== undefined && (
        <p className="wavelyne-arr-problem" role="status" data-testid="launch-recorded">
          {reportOf(report, t, i18n.language)}
          <DismissButton
            onClick={() => {
              dismissTake(report.serial);
            }}
          />
        </p>
      )}

      {view.tracks.length === 0 ? (
        <p className="wavelyne-launcher-empty" data-testid="launch-no-tracks">
          {t('launch.noTracks')}
        </p>
      ) : (
        <div className="wavelyne-launcher-scroll">
          <table
            className="wavelyne-launcher-grid"
            data-launch-grid
            aria-label={t('launch.grid')}
            onKeyDown={moveBetweenSlots}
          >
            <thead>
              <tr>
                <th scope="col" className="wavelyne-launcher-corner">
                  <span className="wavelyne-visually-hidden">{t('launch.scenes')}</span>
                </th>
                {view.tracks.map((lane) => (
                  <th
                    key={lane.track}
                    scope="col"
                    className="wavelyne-launcher-track"
                    style={{ borderBlockStartColor: cssColour(lane.color) }}
                  >
                    <span className="wavelyne-launcher-track-name">{lane.name}</span>
                    <span className="wavelyne-launcher-track-state">
                      {t(`launch.state.${lane.playing}`)}
                    </span>
                    <IconButton
                      label={t('launch.stop', { track: lane.name })}
                      glyph="stop"
                      size="sm"
                      data-hint={t('hints.launcher')}
                      testId={`launch-stop-${lane.track}`}
                      disabled={lane.playing === 'silence' && lane.queued === null}
                      onClick={() => {
                        void stopTrack(lane.track);
                      }}
                    />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {view.scenes.length === 0 && (
                <tr>
                  <td colSpan={view.tracks.length + 1} className="wavelyne-launcher-empty">
                    {t('launch.empty')}
                  </td>
                </tr>
              )}
              {view.scenes.map((scene, row) => {
                const sceneItems: MenuItem[] = [
                  {
                    id: 'rename',
                    label: t('launch.renameScene'),
                    onSelect: () => {
                      setRenaming(row);
                    },
                  },
                  {
                    id: 'remove',
                    label: t('launch.removeScene'),
                    onSelect: () => {
                      void editScenes({ do: 'remove', scene: row });
                    },
                  },
                ];
                return (
                  <tr key={`${String(row)}-${scene.name}`}>
                    <th scope="row" className="wavelyne-launcher-scene">
                      <IconButton
                        label={t('launch.launchScene', { name: scene.name })}
                        glyph="play"
                        size="sm"
                        data-hint={t('hints.launcher')}
                        testId={`launch-scene-${String(row)}`}
                        onClick={() => {
                          void launchScene(row);
                        }}
                      />
                      {renaming === row ? (
                        <RenameField
                          name={scene.name}
                          label={t('launch.sceneName')}
                          className="wavelyne-launcher-rename"
                          testId={`launch-scene-rename-${String(row)}`}
                          onRename={(name) => {
                            void editScenes({ do: 'rename', scene: row, name });
                          }}
                          onDone={() => {
                            setRenaming(null);
                          }}
                        />
                      ) : (
                        <span className="wavelyne-launcher-scene-name">{scene.name}</span>
                      )}
                      <IconMenu
                        label={t('launch.sceneMenu', { name: scene.name })}
                        glyph="rename"
                        size="sm"
                        items={sceneItems}
                        testId={`launch-scene-menu-${String(row)}`}
                      />
                      <Dropdown
                        label={t('launch.followLabel', { name: scene.name })}
                        hideLabel
                        value={scene.follow}
                        width="8em"
                        testId={`launch-follow-${String(row)}`}
                        hint={t('hints.launchFollow')}
                        options={FOLLOW.map((each) => ({
                          value: each,
                          label: t(`launch.follow.${each}`),
                        }))}
                        onChange={(each: FollowAction) => {
                          void setFollow(row, each, scene.followBars);
                        }}
                      />
                      <NumberField
                        label={t('launch.followBars', { name: scene.name })}
                        hideLabel
                        value={scene.followBars}
                        min={FOLLOW_BARS.min}
                        max={FOLLOW_BARS.max}
                        unit={t('launch.bars')}
                        width="4.5em"
                        disabled={scene.follow === 'none'}
                        hint={t('hints.launchFollow')}
                        testId={`launch-follow-bars-${String(row)}`}
                        onCommit={(bars) => {
                          void setFollow(row, scene.follow, bars);
                        }}
                      />
                    </th>
                    {scene.slots.map((slot, col) => {
                      const lane = view.tracks[col];
                      const trackName = lane?.name ?? '';
                      const state = slotState(lane, slot.clip);
                      const stateWord = state === 'idle' ? '' : t(`launch.slot.${state}`);
                      const named =
                        slot.clip === null
                          ? t('launch.slotEmpty', { track: trackName })
                          : t('launch.slotLaunch', { clip: slot.name ?? '', track: trackName });
                      const label = stateWord === '' ? named : `${named} — ${stateWord}`;
                      const slotItems: MenuItem[] = [
                        {
                          id: 'put',
                          label: t('launch.putSelected'),
                          disabled: chosen === undefined,
                          onSelect: () => {
                            if (chosen !== undefined) {
                              void editScenes({
                                do: 'setSlot',
                                scene: row,
                                track: slot.track,
                                clip: chosen,
                              });
                            }
                          },
                        },
                        {
                          id: 'empty',
                          label: t('launch.emptySlot'),
                          disabled: slot.clip === null,
                          onSelect: () => {
                            void editScenes({
                              do: 'setSlot',
                              scene: row,
                              track: slot.track,
                              clip: null,
                            });
                          },
                        },
                      ];
                      return (
                        <td key={slot.track} className="wavelyne-launcher-cell">
                          <button
                            type="button"
                            className="wavelyne-launcher-slot"
                            data-slot
                            data-row={row}
                            data-col={col}
                            data-state={state}
                            data-empty={slot.clip === null}
                            aria-label={label}
                            data-tip={label}
                            data-hint={t('hints.launcher')}
                            data-testid={`launch-slot-${String(row)}-${slot.track}`}
                            style={{ borderInlineStartColor: cssColour(slot.color ?? lane?.color) }}
                            onClick={() => {
                              // ⛔ An empty slot stops its track, as a row with nothing on it does.
                              if (slot.clip === null) void stopTrack(slot.track);
                              else void launchClip(slot.track, slot.clip);
                            }}
                          >
                            <span
                              className="wavelyne-kit-led"
                              data-state={
                                state === 'playing' ? 'on' : state === 'queued' ? 'warn' : 'off'
                              }
                              aria-hidden="true"
                            />
                            <span className="wavelyne-launcher-slot-name">
                              {slot.clip === null ? '' : (slot.name ?? '')}
                            </span>
                            {stateWord !== '' && (
                              <span className="wavelyne-launcher-slot-state" aria-hidden="true">
                                {stateWord}
                              </span>
                            )}
                          </button>
                          <IconMenu
                            label={t('launch.slotMenu', { track: trackName })}
                            glyph="rename"
                            size="sm"
                            items={slotItems}
                            testId={`launch-slot-menu-${String(row)}-${slot.track}`}
                          />
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
