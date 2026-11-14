/**
 * ⛔⛔ **WHAT WAVELYNE PHASER'S AND WAVELYNE FILTER'S FACES SHARE** — TASK-654: they share one
 * modulation engine (`wavelyne_dsp::devices::motion`), so they share its face — one rail of
 * modulation tabs that follows the Mod Source (the LFO and its drawn cycle, the rhythm and the
 * steps with their editors, the follower and its triggers, MIDI), the editors themselves
 * (`MotionEditor.tsx`), and the live strip: where the sweep is now, the source's value, the level
 * the follower hears against its threshold, and the level out.
 *
 * ⛔ **Measured, live**: each figure is the device's own reading (`readings()`, read while shown).
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { FaceRail, FaceSection, ValueOf } from './ControlFace';
import { BipolarMeter, LevelMeter, LiveStrip, SweepMeter } from './Meters';
import { DrawnEditor, RhythmPattern, StepsEditor, useMotionBlock } from './MotionEditor';
import { readingAt, useDeviceReadings } from './useDeviceReadings';

/**
 * ⛔ Where each reading of the shared engine's devices is — `phaser.rs`'s and `resonant.rs`'s
 * `readings`: the source's value, the level out, where the sweep is (Hz), the follower's level
 * (linear).
 */
export const MOTION_READING = {
  modulation: 0,
  outputDb: 1,
  sweptHz: 2,
  follower: 3,
} as const;

/** ⛔ The Mod Source selector's positions — `motion::Source`. */
export const SOURCE = {
  lfo: 0,
  rhythm: 1,
  envelope: 2,
  random: 3,
  triggerStep: 4,
  adsr: 5,
  steps: 6,
  midi: 7,
  drawn: 8,
} as const;

/** The Trigger Source's positions that hear MIDI — `motion::TriggerFrom`'s MIDI and Both. */
const TRIGGER_MIDI = 1;

/** The tab of the modulation rail that shows what a source uses. */
function tabOf(source: number): string | null {
  switch (source) {
    case SOURCE.lfo:
    case SOURCE.drawn:
      return 'lfo';
    case SOURCE.rhythm:
    case SOURCE.random:
    case SOURCE.steps:
      return 'rhythmSteps';
    case SOURCE.envelope:
    case SOURCE.triggerStep:
    case SOURCE.adsr:
      return 'follower';
    case SOURCE.midi:
      return 'midi';
    default:
      return null;
  }
}

/** Whether the source is one of `sources`. */
const sourceIs =
  (...sources: number[]) =>
  (value: ValueOf) =>
    sources.includes(value('mod_source'));

/**
 * ⛔⛔ **The modulation rail**, from the device's own LFO controls and the amounts it routes the
 * source by — the rest of the shared engine's controls are the same ids on both devices.
 */
export function modulationRail(lfo: readonly string[], amounts: readonly string[]): FaceRail {
  const lfoSections: FaceSection[] = [
    { key: 'lfoShape', ids: lfo, slot: 'drawn', inUse: sourceIs(SOURCE.lfo, SOURCE.drawn) },
    { key: 'modAmounts', ids: amounts },
  ];
  return {
    key: 'modulation',
    follow: (value) => tabOf(value('mod_source')),
    tabs: [
      { key: 'lfo', sections: lfoSections },
      {
        key: 'rhythmSteps',
        sections: [
          {
            key: 'rhythm',
            ids: ['grid', 'bars', 'swing'],
            slot: 'pattern',
            inUse: sourceIs(SOURCE.rhythm, SOURCE.random, SOURCE.steps),
          },
          {
            key: 'stepSequence',
            ids: ['steps', 'step_glide'],
            slot: 'steps',
            inUse: sourceIs(SOURCE.steps),
          },
        ],
      },
      {
        key: 'follower',
        sections: [
          {
            key: 'detector',
            ids: ['threshold', 'sensitivity', 'follower_mode', 'trigger_source'],
            inUse: sourceIs(SOURCE.envelope, SOURCE.triggerStep, SOURCE.adsr),
          },
          {
            key: 'adsr',
            ids: ['attack', 'decay', 'sustain', 'release'],
            inUse: sourceIs(SOURCE.envelope, SOURCE.adsr),
          },
        ],
      },
      {
        key: 'midi',
        sections: [
          {
            key: 'midi',
            ids: ['midi_source', 'cc_number', 'response_curve'],
            inUse: (value) =>
              value('mod_source') === SOURCE.midi || value('trigger_source') >= TRIGGER_MIDI,
          },
        ],
      },
    ],
  };
}

/** The follower's linear level as dBFS, or `null`. */
function followerDb(level: number | null): number | null {
  return level === null ? null : 20 * Math.log10(Math.max(level, 1e-9));
}

/** ⛔ The live strip both devices draw, read while shown. */
export function MotionLive({
  type,
  device,
  threshold,
  sweepLabel,
}: {
  readonly type: string;
  readonly device: string;
  readonly threshold: number;
  /** What the sweep is called on this device: its centre, or its cutoff. */
  readonly sweepLabel: string;
}) {
  const { t } = useTranslation();
  const values = useDeviceReadings(device);
  return (
    <LiveStrip label={t('m13Faces.live')} testId={`${type}-live`}>
      <SweepMeter
        label={sweepLabel}
        hz={readingAt(values, MOTION_READING.sweptHz)}
        testId={`${type}-sweep`}
      />
      <BipolarMeter
        label={t('m13Faces.modulationNow')}
        value={readingAt(values, MOTION_READING.modulation)}
        testId={`${type}-modulation`}
      />
      <LevelMeter
        label={t('m13Faces.followerHears')}
        db={followerDb(readingAt(values, MOTION_READING.follower))}
        mark={Number.isFinite(threshold) ? threshold : undefined}
        testId={`${type}-follower`}
      />
      <LevelMeter
        label={t('m13Faces.out')}
        db={readingAt(values, MOTION_READING.outputDb)}
        testId={`${type}-out`}
      />
    </LiveStrip>
  );
}

/** ⛔ The editors the modulation rail's sections name, on the device's one block. */
export function useMotionSlots(
  type: string,
  track: string,
  device: string,
  value: ValueOf,
): Readonly<Record<string, ReactNode>> {
  const state = useMotionBlock(track, device);
  const refused =
    state.refused === null ? null : (
      <p className="wavelyne-field-warning" role="alert" data-testid={`${type}-motion-refused`}>
        {state.refused}
      </p>
    );
  return {
    pattern: (
      <>
        <RhythmPattern
          device={device}
          state={state}
          grid={value('grid')}
          bars={value('bars')}
          testId={`${type}-pattern`}
        />
        {refused}
      </>
    ),
    steps: (
      <>
        <StepsEditor state={state} count={value('steps')} testId={`${type}-steps`} />
        {refused}
      </>
    ),
    drawn: (
      <>
        <DrawnEditor state={state} testId={`${type}-drawn`} />
        {refused}
      </>
    ),
  };
}
