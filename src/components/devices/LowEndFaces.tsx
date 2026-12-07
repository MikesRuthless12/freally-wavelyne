/**
 * ⛔⛔ **THE LOW-END PAIR'S FACES** — Phase M11, TASK-607, TASK-610 and TASK-611
 * (`build-prompts-guide.md` § F-41). Each an original layout in THE LAYOUT PASS's look (direction
 * C, Hardware Modern): the picture in a recessed display window, the figures in a display strip,
 * the knobs the panel's own (the fleet knob). ⛔ Never another product's panel, colours or display.
 *
 * - **Wavelyne Sub**: the low-end analyser, 10–320 Hz — the input dashed, the output solid, Sub
 *   1's pitch and Sub 2's landing as marks, and (linked) the shared crossover with Width's side of
 *   it shaded and Width's crossovers marked — and the readings: the pitch in hertz or as a note
 *   (its *Readout*), each sub's level, Steady's cut, the levels in and out. Read live
 *   (`sub_view`) while the face is shown.
 * - **Wavelyne Width**: its three bands, each as tall as it is wide, the crossovers, and (linked)
 *   the band its Sub generates shaded under the shared crossover; the Sub it links to, chosen by
 *   track; its presets and the pair's. The goniometer and the correlation meter are the panel's
 *   own picture (`StereoField`).
 *
 * ⚠ Nothing here turns or moves on its own but the analyser's lines, which follow the sound: under
 * WebKit's rules the face stands still when the sound does.
 */

import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { FactoryEntry } from '../../bindings/FactoryEntry';
import type { PairView } from '../../bindings/PairView';
import type { PanelParam } from '../../bindings/PanelParam';
import type { ParamChanged } from '../../bindings/ParamChanged';
import type { SubView } from '../../bindings/SubView';

import { callBackend, callBackendResult } from '../../lib/backend';
import { pitchName } from '../../lib/notes';
import { commitSeam } from '../../state/commit';
import { useFaceRider } from '../../state/faces';
import { revealDeviceRack } from '../../state/layout';
import { landParamChanged, refreshRack, refuseRack } from '../../state/plugins';
import { Dropdown, type Choice } from '../kit/Dropdown';
import { IconButton } from '../kit/IconButton';
import { Display } from '../kit/Panel';

import { pathThrough, xOfHz, yOfDb } from './liveReadings';
import { refreshOpenDevicePanel, whenOpenPanelFollows } from './openPanel';

import './lowend.css';

/** How often the analyser is read while shown, ms. */
const SUB_POLL_MS = 100;
/** The analyser's picture, in its own units. */
const SUB_WIDTH = 320;
const SUB_HEIGHT = 120;
/** Its axes: 10–320 Hz across, 0 to −72 dB down. */
const SUB_LOW_HZ = 10;
const SUB_HIGH_HZ = 320;
const FLOOR_DB = -72;
/** Width's picture — on the one frequency axis every box draws (`xOfHz`, 20 Hz–20 kHz). */
const BAND_WIDTH = 320;
const BAND_HEIGHT = 96;

/**
 * ⛔ **The controls each face's pair view is drawn from** (`pair::view`): the view is asked again
 * when one of these moves, never on every knob's drag. Sub's band is its crossover and Sub 2's
 * landing; a Width's link is its Link and the shared Crossover 1. ⚠ What the view reads of the
 * OTHER device, and the face's own pair gestures, are followed through the open panel
 * (`whenOpenPanelFollows`).
 */
const SUB_PAIR_CONTROLS = ['crossover', 'sub2_freq', 'sub2_width'] as const;
const WIDTH_PAIR_CONTROLS = ['link', 'crossover1'] as const;

/**
 * ⛔ **The Link picker's value for a Sub that has gone** — never a `track/device` pair, which every
 * candidate's is. ⚠ The Width is still linked (its Link on, the low band and the floor still held),
 * so the picker reading "Not linked" was a lie, and choosing "Not linked" was no change: nothing
 * could unlink it from its face (code review, M11).
 */
const GONE_SUB = 'gone';

/**
 * ⚠ Where `hz` falls across the analyser's log axis, 10–320 Hz: its own range, not the shared
 * 20 Hz–20 kHz one `xOfHz` draws, so the low end it is for fills the box.
 */
function subX(hz: number): number {
  const clamped = Math.min(Math.max(hz, SUB_LOW_HZ), SUB_HIGH_HZ);
  return (Math.log(clamped / SUB_LOW_HZ) / Math.log(SUB_HIGH_HZ / SUB_LOW_HZ)) * SUB_WIDTH;
}

/** The analyser's line through its points (log-spaced 10–320 Hz, as `subview` makes them). */
function analyserLine(levels: readonly number[]): string {
  return pathThrough(
    levels.map((db) => yOfDb(db, FLOOR_DB, SUB_HEIGHT)),
    SUB_WIDTH,
  );
}

/** Hertz as a note: the nearest one, and how far off it is. */
function asNote(hz: number): string {
  const midi = 69 + 12 * Math.log2(hz / 440);
  const nearest = Math.round(midi);
  const cents = Math.round((midi - nearest) * 100);
  return `${pitchName(nearest)}${cents === 0 ? '' : ` ${cents > 0 ? '+' : ''}${String(cents)}¢`}`;
}

/** A level as the strip shows it. */
function dbOf(db: number | undefined): string {
  if (db === undefined || !Number.isFinite(db) || db <= -119) return '−∞';
  return `${db.toFixed(1)} dB`;
}

/** ⚠ A level under this is silence, as every meter in the product draws it (dBFS). */
const SILENT_DB = -60;

/**
 * ⛔ TASK-679D (L2): **whether Sub's analyser hears anything** — a level in or out above the
 * floor. A still one is read once a second (`useFaceRider`).
 */
function subSounding(view: SubView | null): boolean {
  const readings = view?.readings ?? null;
  return readings !== null && (readings.inputDb > SILENT_DB || readings.outputDb > SILENT_DB);
}

/** Hertz as the strip shows it. */
function hzOf(hz: number): string {
  return `${hz < 100 ? hz.toFixed(1) : hz.toFixed(0)} Hz`;
}

/** A width as the strip shows it. */
function percentOf(value: number): string {
  return `${String(Math.round(value))} %`;
}

/** ⛔ Width's bands in words: its own picture's name, and the description of its Sub's. */
function bandsLabel(
  t: TFunction,
  cross1: number,
  cross2: number,
  widths: readonly number[],
): string {
  return t('lowEnd.bands', {
    low: percentOf(widths[0] ?? 0),
    mid: percentOf(widths[1] ?? 0),
    high: percentOf(widths[2] ?? 0),
    cross1: hzOf(cross1),
    cross2: hzOf(cross2),
  });
}

/** A control's value by its id, or `fallback`. */
function valueOf(params: readonly PanelParam[], id: string, fallback: number): number {
  return params.find((param) => param.id === id)?.value ?? fallback;
}

/**
 * ⛔ A factory library's presets as its picker's options: the prompt, then each preset with its
 * first two tags beside it — but a pair preset's, whose first tag is `pair` itself. ⚠ Built once
 * per list, never per render: a library is fifty rows.
 */
function usePresetOptions(library: 'sub' | 'width' | 'pair'): readonly Choice<string>[] {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<readonly FactoryEntry[]>([]);
  useEffect(() => {
    let current = true;
    void callBackend<FactoryEntry[]>('factory_presets', { library }).then((list) => {
      if (current) setEntries(list ?? []);
    });
    return () => {
      current = false;
    };
  }, [library]);
  return useMemo(
    () => [
      { value: '', label: t('lowEnd.choosePreset'), disabled: true },
      ...entries.map((entry) => ({
        value: String(entry.index),
        label: entry.name,
        ...(library === 'pair' ? {} : { detail: entry.tags.slice(0, 2).join(' · ') }),
      })),
    ],
    [entries, library, t],
  );
}

/**
 * ⛔ A factory preset applied to this device as one undo step (`factory_apply`), its answer landed
 * on the panel's knobs; `say` tells a refusal, or clears one. The preset chosen, and the choosing.
 *
 * ⛔ **A refusal is the backend's own sentence** (code review, M11), said as the face's pair
 * gestures say theirs: a locked or frozen track, a device that has gone, each tells the producer
 * what to do next, and "That preset could not be applied." over it told them nothing. ⚠ The
 * generic sentence is only the fallback for an answer that carried none.
 */
function useFactoryPreset(track: string, device: string, say: (said: string | null) => void) {
  const { t } = useTranslation();
  const [preset, setPreset] = useState('');
  const apply = (value: string) => {
    setPreset(value);
    void callBackendResult<ParamChanged>('factory_apply', {
      track,
      device,
      index: Number(value),
    }).then(({ value: changed, error }) => {
      if (changed === undefined) {
        say(
          error === undefined || error === ''
            ? t('lowEnd.presetRefused')
            : t('lowEnd.refused', { why: error }),
        );
        return;
      }
      say(null);
      landParamChanged(device, changed);
    });
  };
  return [preset, apply] as const;
}

/**
 * ⛔ **The pair as this device's face sees it** — asked as the face opens, when one of `controls`
 * moves, and whenever the open panel is read again (an undo, a peer's edit, the face's own pair
 * gesture: `whenOpenPanelFollows`, R5-1). ⚠ Only the newest answer lands.
 */
function usePair(
  track: string,
  device: string,
  params: readonly PanelParam[],
  controls: readonly string[],
) {
  const [pair, setPair] = useState<PairView | null>(null);
  const ticket = useRef(0);
  const moved = controls.map((id) => String(valueOf(params, id, Number.NaN))).join(',');
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const view = await callBackend<PairView | null>('pair_view', { track, device });
    if (asked === ticket.current) setPair(view ?? null);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read, moved]);
  return pair;
}

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
}

/**
 * ⛔ **Sub's analyser and its readings, read live** (`sub_view`, every [[SUB_POLL_MS]] while
 * shown). ⚠ Its own component so each read re-renders the picture and the strip alone, never the
 * face's preset picker beside them.
 */
function SubAnalyser({
  device,
  resolution,
  asNotes,
  pair,
}: {
  readonly device: string;
  readonly resolution: number;
  readonly asNotes: boolean;
  readonly pair: PairView | null;
}) {
  const { t } = useTranslation();
  const described = useId();
  // ⛔ TASK-679D (L2): on the faces' one loop, never an interval of its own — every
  // [[SUB_POLL_MS]] while anything sounds, once a second while the session is still, and not at
  // all in a hidden window (`state/faces.ts`' `useFaceRider`).
  const view =
    useFaceRider<SubView | null>(
      () =>
        callBackend<SubView | null>('sub_view', { device, resolution }).then((next) =>
          next === undefined ? undefined : (next ?? null),
        ),
      subSounding,
      SUB_POLL_MS,
      `${device}:${String(resolution)}`,
    ) ?? null;

  const readings = view?.readings ?? null;
  const pitch =
    readings === null || !readings.voiced
      ? t('lowEnd.noPitch')
      : asNotes
        ? asNote(readings.pitchHz)
        : hzOf(readings.pitchHz);
  // ⛔ TASK-610: the linked Width's bands, which Sub's picture shows as Width's shows Sub's band.
  const bands = pair?.widthBands ?? null;

  return (
    <>
      <svg
        className="wavelyne-lowend-picture"
        viewBox={`0 0 ${String(SUB_WIDTH)} ${String(SUB_HEIGHT)}`}
        role="img"
        aria-label={t('lowEnd.analyser', { pitch })}
        aria-describedby={bands === null ? undefined : described}
        preserveAspectRatio="none"
        data-testid="sub-analyser"
      >
        {bands !== null && (
          <desc id={described}>{bandsLabel(t, bands[0], bands[1], bands[2])}</desc>
        )}
        {[20, 40, 80, 160].map((hz) => (
          <line
            key={hz}
            className="wavelyne-lowend-grid"
            x1={subX(hz)}
            x2={subX(hz)}
            y1={0}
            y2={SUB_HEIGHT}
          />
        ))}
        {pair?.linked === true && pair.crossoverHz !== null && (
          <rect
            className="wavelyne-lowend-shade"
            data-testid="sub-width-side"
            x={subX(pair.crossoverHz)}
            y={0}
            width={SUB_WIDTH - subX(pair.crossoverHz)}
            height={SUB_HEIGHT}
          />
        )}
        {bands !== null && (
          // ⚠ Width's crossovers inside the analyser's range (Crossover 1, the shared one, as a
          // rule), dashed in the label's ink as Width draws its own: a solid line here would read
          // as Sub 1's pitch.
          <g data-testid="sub-width-crossovers">
            {[bands[0], bands[1]].map(
              (hz, at) =>
                hz >= SUB_LOW_HZ &&
                hz <= SUB_HIGH_HZ && (
                  <line
                    key={at}
                    className="wavelyne-lowend-mark"
                    data-kind="crossover"
                    x1={subX(hz)}
                    x2={subX(hz)}
                    y1={0}
                    y2={SUB_HEIGHT}
                  />
                ),
            )}
          </g>
        )}
        {view !== null && (
          <>
            <path
              className="wavelyne-lowend-line"
              data-kind="input"
              d={analyserLine(view.inputDb)}
            />
            <path
              className="wavelyne-lowend-line"
              data-kind="output"
              d={analyserLine(view.outputDb)}
            />
          </>
        )}
        {readings?.voiced === true && (
          <line
            className="wavelyne-lowend-mark"
            data-kind="sub1"
            data-testid="sub-mark-sub1"
            x1={subX(readings.pitchHz)}
            x2={subX(readings.pitchHz)}
            y1={0}
            y2={SUB_HEIGHT}
          />
        )}
        {readings !== null && readings.sub2Db > -119 && (
          <line
            className="wavelyne-lowend-mark"
            data-kind="sub2"
            data-testid="sub-mark-sub2"
            x1={subX(readings.sub2Hz)}
            x2={subX(readings.sub2Hz)}
            y1={0}
            y2={SUB_HEIGHT}
          />
        )}
      </svg>
      <Display
        label={t('lowEnd.readouts')}
        testId="sub-readouts"
        readouts={[
          { label: t('lowEnd.pitch'), value: pitch, testId: 'sub-pitch' },
          { label: t('lowEnd.sub1'), value: dbOf(readings?.sub1Db), testId: 'sub-level-1' },
          { label: t('lowEnd.sub2'), value: dbOf(readings?.sub2Db), testId: 'sub-level-2' },
          { label: t('lowEnd.steady'), value: dbOf(readings?.steadyDb), testId: 'sub-steady' },
          { label: t('lowEnd.in'), value: dbOf(readings?.inputDb), testId: 'sub-in' },
          { label: t('lowEnd.out'), value: dbOf(readings?.outputDb), testId: 'sub-out' },
        ]}
      />
    </>
  );
}

/** ⛔⛔ **Wavelyne Sub's face.** */
export function SubFace({ track, device, params }: Props) {
  const { t } = useTranslation();
  const [said, setSaid] = useState<string | null>(null);
  const presets = usePresetOptions('sub');
  const [preset, applyPreset] = useFactoryPreset(track, device, setSaid);
  const pair = usePair(track, device, params, SUB_PAIR_CONTROLS);

  return (
    <div className="wavelyne-lowend-face" data-testid={`sub-face-${device}`}>
      <SubAnalyser
        device={device}
        resolution={Math.round(valueOf(params, 'resolution', 1))}
        asNotes={valueOf(params, 'readout', 0) >= 0.5}
        pair={pair}
      />
      <div className="wavelyne-lowend-bar">
        <Dropdown
          label={t('lowEnd.presets')}
          value={preset}
          testId="sub-presets"
          width="16em"
          options={presets}
          onChange={applyPreset}
        />
        <p className="wavelyne-lowend-note" data-testid="sub-pair">
          {pair?.linked === true && pair.partner !== null
            ? t('lowEnd.linkedTo', { track: pair.partner.trackName })
            : t('lowEnd.notLinked')}
        </p>
      </div>
      {said !== null && (
        <p className="wavelyne-lowend-said" role="status">
          {said}
        </p>
      )}
    </div>
  );
}

/** ⛔⛔ **Wavelyne Width's face.** */
export function WidthFace({ track, device, params }: Props) {
  const { t } = useTranslation();
  const [pairPreset, setPairPreset] = useState('');
  const [said, setSaid] = useState<string | null>(null);
  const presets = usePresetOptions('width');
  const pairPresets = usePresetOptions('pair');
  const [preset, applyPreset] = useFactoryPreset(track, device, setSaid);
  const pair = usePair(track, device, params, WIDTH_PAIR_CONTROLS);

  const cross1 = valueOf(params, 'crossover1', 400);
  const cross2 = valueOf(params, 'crossover2', 4_000);
  const widths = [
    valueOf(params, 'low_width', 0),
    valueOf(params, 'mid_width', 100),
    valueOf(params, 'high_width', 100),
  ];
  const linked = valueOf(params, 'link', 0) >= 0.5;
  const x = (hz: number) => xOfHz(hz, BAND_WIDTH);
  const edges = [0, x(cross1), x(cross2), BAND_WIDTH];
  const names = [t('lowEnd.low'), t('lowEnd.mid'), t('lowEnd.high')];

  const refuse = (error: string | undefined) => {
    setSaid(error === undefined ? null : t('lowEnd.refused', { why: error }));
  };
  /**
   * ⛔ A pair gesture, one undo step. ⚠ Landed, it has moved this Width's Link and Crossover 1,
   * which the panel's knobs draw, and the pair: the open panel is read again, and the pair with
   * it (`usePair` follows it). A local answer re-reads nothing by itself (`absorb`).
   */
  const gesture = async (command: string, args: Record<string, unknown>) => {
    if (await commitSeam(command, args, refuse)) void refreshOpenDevicePanel();
  };
  const choose = async (value: string) => {
    if (value === '') {
      await gesture('pair_unlink', { track, device });
      return;
    }
    const picked = pair?.candidates.find(
      (candidate) => `${candidate.track}/${candidate.device}` === value,
    );
    if (picked === undefined) return;
    await gesture('pair_link', { track, device, subTrack: picked.track, subDevice: picked.device });
  };
  const linkedTo = pair?.partner ?? undefined;
  const subGone = pair?.linked === true && pair.gone;
  const applyPair = async (value: string) => {
    setPairPreset(value);
    if (linkedTo === undefined) return;
    await gesture('pair_apply_preset', {
      subTrack: linkedTo.track,
      subDevice: linkedTo.device,
      widthTrack: track,
      widthDevice: device,
      index: Number(value),
    });
  };

  return (
    <div className="wavelyne-lowend-face" data-testid={`width-face-${device}`}>
      <svg
        className="wavelyne-lowend-picture"
        viewBox={`0 0 ${String(BAND_WIDTH)} ${String(BAND_HEIGHT)}`}
        role="img"
        aria-label={bandsLabel(t, cross1, cross2, widths)}
        preserveAspectRatio="none"
        data-testid="width-bands"
      >
        {pair?.subBand !== null && pair?.subBand !== undefined && (
          <rect
            className="wavelyne-lowend-shade"
            data-kind="sub"
            data-testid="width-sub-band"
            x={x(pair.subBand[0])}
            y={0}
            width={Math.max(x(pair.subBand[1]) - x(pair.subBand[0]), 1)}
            height={BAND_HEIGHT}
          />
        )}
        {widths.map((width, band) => {
          const height = (Math.min(Math.max(width, 0), 200) / 200) * (BAND_HEIGHT - 8);
          return (
            <rect
              key={band}
              className="wavelyne-lowend-band"
              data-band={band}
              x={(edges[band] ?? 0) + 1}
              y={BAND_HEIGHT - height}
              width={Math.max((edges[band + 1] ?? 0) - (edges[band] ?? 0) - 2, 1)}
              height={height}
            />
          );
        })}
        {[cross1, cross2].map((hz, at) => (
          <line
            key={at}
            className="wavelyne-lowend-mark"
            data-kind={at === 0 && linked ? 'shared' : 'crossover'}
            x1={x(hz)}
            x2={x(hz)}
            y1={0}
            y2={BAND_HEIGHT}
          />
        ))}
      </svg>
      <Display
        label={t('lowEnd.widthReadouts')}
        testId="width-readouts"
        readouts={widths.map((width, band) => ({
          label: names[band] ?? '',
          value: percentOf(width),
          testId: `width-band-${String(band)}`,
        }))}
      />
      <div className="wavelyne-lowend-bar">
        <Dropdown
          label={t('lowEnd.link')}
          hint={t('lowEnd.linkHint')}
          value={
            linkedTo !== undefined
              ? `${linkedTo.track}/${linkedTo.device}`
              : subGone
                ? GONE_SUB
                : ''
          }
          testId="width-link"
          width="16em"
          options={[
            { value: '', label: t('lowEnd.notLinked') },
            // ⚠ Shown, never chosen: it is what the Width holds, not something to link to.
            ...(subGone ? [{ value: GONE_SUB, label: t('lowEnd.gone'), disabled: true }] : []),
            ...(pair?.candidates ?? []).map((candidate) => ({
              value: `${candidate.track}/${candidate.device}`,
              label: candidate.trackName,
            })),
          ]}
          onChange={(value) => {
            void choose(value);
          }}
        />
        <Dropdown
          label={t('lowEnd.presets')}
          value={preset}
          testId="width-presets"
          width="16em"
          options={presets}
          onChange={applyPreset}
        />
        <Dropdown
          label={t('lowEnd.pairPresets')}
          value={pairPreset}
          testId="width-pair-presets"
          width="16em"
          disabled={linkedTo === undefined}
          disabledReason={t('lowEnd.pairNeedsLink')}
          options={pairPresets}
          onChange={(value) => {
            void applyPair(value);
          }}
        />
        {pair?.gone === true && (
          <p className="wavelyne-lowend-note" role="status" data-testid="width-gone">
            {t('lowEnd.gone')}
          </p>
        )}
        {(pair?.candidates.length ?? 0) === 0 && (
          <p className="wavelyne-lowend-note" data-testid="width-no-subs">
            {t('lowEnd.noSubs')}
          </p>
        )}
      </div>
      {said !== null && (
        <p className="wavelyne-lowend-said" role="status">
          {said}
        </p>
      )}
    </div>
  );
}

/**
 * ⛔ **Insert the pair** — the browser's row action on Wavelyne Sub's and Width's rows: a Sub,
 * then a Width linked to it, at the end of the selected track's chain (`at`), one undo step.
 *
 * ⛔ **Through the door an Add takes** (`addDeviceOnce`; code review, M11). A refusal — a full
 * chain, a locked or frozen track — is the backend's sentence, shown where every refused rack
 * gesture's is (`refuseRack`); it went to `() => undefined`, and the press did nothing visible.
 * ⚠ Landed, the rack is read again and shown: the window that made an edit never re-reads its own
 * rack (`windows.ts`), so the two devices stayed off it. ⚠ Refused, nobody is moved to a rack that
 * did not change.
 */
async function insertPair(track: string, at: number): Promise<void> {
  if (!(await commitSeam('pair_insert', { track, at }, refuseRack))) return;
  await refreshRack(track);
  revealDeviceRack();
}

/** ⛔ The browser's *Insert the pair* key (`insertPair`). */
export function InsertPairButton({
  track,
  at,
  tabIndex,
}: {
  readonly track: string | null;
  readonly at: () => number;
  /** ⚠ Its place in the list's grid walk, as a row's other cells have theirs. */
  readonly tabIndex?: number;
}) {
  const { t } = useTranslation();
  return (
    <IconButton
      glyph="link"
      size="sm"
      label={t('lowEnd.insertPair')}
      description={t('lowEnd.insertPairHint')}
      testId="plugin-insert-pair"
      disabled={track === null}
      disabledReason={t('plugins.noTrack')}
      tabIndex={tabIndex}
      onClick={() => {
        if (track === null) return;
        void insertPair(track, at());
      }}
    />
  );
}
