/**
 * ⛔⛔ **WAVELYNE PITCH DELAY'S FACE** — TASK-646's device, TASK-654's face (Phase M13), an original
 * layout in THE LAYOUT PASS's look (direction C, Hardware Modern): never another product's panel,
 * colours or display.
 *
 * - **The head**: the engine (Grains or Splice), how many repeats play backwards, the sync.
 * - **The stage**: the four a producer reaches for first, large — Time, Pitch, Feedback, Mix —
 *   beside the repeats drawn as a staircase of notes and the voice ring, both from what the ENGINE
 *   is doing now (after the morph, the shapes, the sync and the scale), and a strip of the same
 *   figures with the levels in and out.
 * - **The sections**, one at a time: Grains, Splice, Pitch, Stereo, Gate, Motion (the morph pad,
 *   the two drawn shapes, and what each corner holds and each shape moves — [[PitchMotion]]),
 *   Effects, Levels.
 *
 * ⛔ Every control the device has is drawn here exactly once (`OWN_CONTROLS`: the panel's grid
 * stands aside), each through the one door the knobs use (`onParam`).
 */

import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { Display, Group, LedWord } from '../../kit/Panel';
import { ltr } from '../../controls/figure';

import { Control, Controls } from './Control';
import { useFound } from './controls';
import { useLive } from './live';
import { Meter, Sections } from './parts';
import { PitchMotion } from './PitchMotion';
import { MorphPad, RepeatStairs, VoiceRing } from './PitchPictures';
import { PITCH_DELAY, at, msText, peakDb, percentText, stText } from './readings';

import './m13c.css';

/** The device's type id. */
const TYPE = 'pitch_delay';

/** ⛔ The face's sections. */
export type PitchDelaySection =
  'grains' | 'splice' | 'pitch' | 'stereo' | 'gate' | 'motion' | 'effects' | 'levels';

/** ⛔ **Every control, where the face draws it** — each id exactly once. */
export const PITCH_DELAY_LAYOUT = {
  head: ['engine', 'reverse', 'sync'],
  main: ['time', 'pitch', 'feedback', 'mix'],
  sections: {
    grains: {
      cloud: [
        'grain_size',
        'density',
        'density_spray',
        'size_spray',
        'size_lock',
        'spray',
        'grain_shape',
        'grain_mix',
      ],
      trigger: ['grain_count', 'grain_offset', 'offset_lock', 'stretch', 'retrigger'],
    },
    splice: { splice: ['splice', 'splice_sync', 'splice_fade'] },
    pitch: { pitch: ['octave', 'spread', 'scale', 'pitch_spray'] },
    stereo: {
      stereo: ['pan_width', 'pitch_offset', 'splice_offset', 'delay_offset', 'feedback_mode'],
    },
    gate: { gate: ['gate_duck', 'threshold', 'gate_attack', 'gate_release', 'gate_target'] },
    motion: {
      morph: ['morph_x', 'morph_y'],
      shapes: ['lfo1_rate', 'lfo1_sync', 'lfo2_rate', 'lfo2_sync', 'shape_humanise'],
    },
    effects: { effects: ['effect1', 'effect1_mix', 'effect2', 'effect2_mix', 'compressor'] },
    levels: { levels: ['low_cut', 'filter', 'input', 'output', 'seed'] },
  },
} as const;

/** ⚠ A switch's glyph, from the app's own family. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  size_lock: 'link',
  offset_lock: 'link',
};

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function PitchDelayFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const found = useFound(params);
  const live = useLive(device);
  const panelId = `${useId()}-pitch-delay`;
  const splice = (found.get('engine')?.param.value ?? 0) >= 0.5;
  const [section, setSection] = useState<PitchDelaySection>(splice ? 'splice' : 'grains');
  const reading = (slot: number) => at(live.readings, slot);
  const delayMs = reading(PITCH_DELAY.delayMs);
  const pitchSt = reading(PITCH_DELAY.pitchSt);
  const feedback = reading(PITCH_DELAY.feedback);
  const voices = reading(PITCH_DELAY.voices);
  const gate = reading(PITCH_DELAY.gate);
  const gateOn = (found.get('gate_duck')?.param.value ?? 0) !== 0;
  const morphX = found.get('morph_x');
  const morphY = found.get('morph_y');

  const group = (label: string, ids: readonly string[], key: string) => (
    <Group key={key} label={label} testId={`pitch-delay-group-${key}`}>
      <div className="wavelyne-m13c-row">
        <Controls ids={ids} found={found} onParam={onParam} prefix={TYPE} glyphs={GLYPHS} />
      </div>
    </Group>
  );
  const names = {
    grains: t('m13cFaces.pitchDelay.sections.grains'),
    splice: t('controlLabels.splice'),
    pitch: t('controlLabels.pitch'),
    stereo: t('controlLabels.stereo'),
    gate: t('m13cFaces.pitchDelay.sections.gate'),
    motion: t('m13cFaces.pitchDelay.sections.motion'),
    effects: t('m13cFaces.pitchDelay.sections.effects'),
    levels: t('m13cFaces.pitchDelay.sections.levels'),
  } satisfies Record<PitchDelaySection, string>;
  const { sections: layout } = PITCH_DELAY_LAYOUT;

  return (
    <div className="wavelyne-m13c-face" data-testid={`face-${TYPE}`}>
      <div className="wavelyne-m13c-head">
        <Controls
          ids={PITCH_DELAY_LAYOUT.head}
          found={found}
          onParam={onParam}
          prefix={TYPE}
          glyphs={GLYPHS}
        />
        {gateOn && gate !== null ? (
          <LedWord state={gate >= 0.5 ? 'on' : 'off'} testId="pitch-delay-gate-led">
            {gate >= 0.5 ? t('m13cFaces.pitchDelay.gateOpen') : t('m13cFaces.pitchDelay.gateShut')}
          </LedWord>
        ) : null}
      </div>
      <div className="wavelyne-m13c-stage">
        <div className="wavelyne-m13c-main" data-testid="pitch-delay-main">
          <Controls
            ids={PITCH_DELAY_LAYOUT.main}
            found={found}
            onParam={onParam}
            prefix={TYPE}
            main
          />
        </div>
        <div className="wavelyne-m13c-pictures">
          <RepeatStairs delayMs={delayMs} pitchSt={pitchSt} feedback={feedback} />
          <VoiceRing voices={voices} />
        </div>
      </div>
      {live.readings !== null || live.levelIn !== null ? (
        <Display
          label={t('m13cFaces.readings')}
          testId="pitch-delay-readouts"
          readouts={[
            ...(live.readings === null
              ? []
              : [
                  {
                    label: t('m13cFaces.pitchDelay.delayNow'),
                    value: ltr(msText(delayMs)),
                    testId: 'pitch-delay-delay-now',
                  },
                  {
                    label: t('m13cFaces.pitchDelay.pitchNow'),
                    value: ltr(stText(pitchSt)),
                    testId: 'pitch-delay-pitch-now',
                  },
                  {
                    label: t('m13cFaces.pitchDelay.feedbackNow'),
                    value: ltr(percentText(feedback)),
                    testId: 'pitch-delay-feedback-now',
                  },
                ]),
            ...(live.levelIn === null
              ? []
              : [
                  {
                    label: t('lowEnd.in'),
                    value: ltr(peakDb(live.levelIn)),
                    testId: 'pitch-delay-in',
                  },
                  {
                    label: t('lowEnd.out'),
                    value: ltr(peakDb(live.levelOut)),
                    testId: 'pitch-delay-out',
                  },
                ]),
          ]}
        />
      ) : null}
      <Sections
        label={t('m13cFaces.sections')}
        value={section}
        onChange={setSection}
        panelId={panelId}
        testId="pitch-delay-sections"
        sections={(Object.keys(names) as PitchDelaySection[]).map((value) => ({
          value,
          label: names[value],
        }))}
      >
        {section === 'grains' ? (
          <>
            {group(t('m13cFaces.pitchDelay.cloud'), layout.grains.cloud, 'cloud')}
            {group(t('m13cFaces.pitchDelay.trigger'), layout.grains.trigger, 'trigger')}
          </>
        ) : null}
        {section === 'splice' ? group(names.splice, layout.splice.splice, 'splice') : null}
        {section === 'pitch' ? group(names.pitch, layout.pitch.pitch, 'pitch') : null}
        {section === 'stereo' ? group(names.stereo, layout.stereo.stereo, 'stereo') : null}
        {section === 'gate' ? (
          <>
            {group(names.gate, layout.gate.gate, 'gate')}
            <Meter
              value={gateOn ? gate : null}
              label={t('m13cFaces.pitchDelay.gateNow')}
              text={percentText(gate === null ? null : gate * 100)}
              testId="pitch-delay-gate-meter"
            />
          </>
        ) : null}
        {section === 'motion' ? (
          <>
            {morphX !== undefined && morphY !== undefined ? (
              <div className="wavelyne-m13c-motion">
                <MorphPad
                  x={morphX}
                  y={morphY}
                  nowX={reading(PITCH_DELAY.morphX)}
                  nowY={reading(PITCH_DELAY.morphY)}
                  onParam={onParam}
                />
                <Group label={t('m13cFaces.pitchDelay.morph')} testId="pitch-delay-group-morph">
                  <div className="wavelyne-m13c-row">
                    {layout.motion.morph.map((id) => {
                      const control = found.get(id);
                      return control === undefined ? null : (
                        <Control key={id} found={control} onParam={onParam} prefix={TYPE} />
                      );
                    })}
                  </div>
                </Group>
              </div>
            ) : null}
            {group(t('m13cFaces.pitchDelay.shapes'), layout.motion.shapes, 'shapes')}
            <PitchMotion track={track} device={device} found={found} />
          </>
        ) : null}
        {section === 'effects' ? group(names.effects, layout.effects.effects, 'effects') : null}
        {section === 'levels' ? group(names.levels, layout.levels.levels, 'levels') : null}
      </Sections>
    </div>
  );
}
