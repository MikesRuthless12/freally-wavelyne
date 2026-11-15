/**
 * ⛔⛔ **WAVELYNE PITCH DELAY'S MORPH CORNERS AND DRAWN SHAPES, EDITED** — TASK-654's seams: the
 * device's own data (`PDS1`), read as the face opens and whenever the open panel is read again
 * (`pitch_delay_morph`), each move one undo step (`pitch_delay_edit`).
 *
 * - **The corners**: one of the pad's four picked; the controls it holds, each a knob at the value
 *   the corner holds it at (taken away with its button); a control added at its knob's value (so
 *   nothing jumps until it is turned); the corner cleared. The pad blends the four.
 * - **The shapes**: one of the two picked; its form (Triangle, Saw Up, Saw Down, Square, Sine);
 *   the controls it moves, each a knob of how far (its depth, either way); a control given at
 *   half its range; at most as many as the device takes.
 *
 * ⚠ A knob writes when it comes to rest ([[HeldControl]]); the backend's refusal is its own
 * sentence.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { PitchDelayEdit } from '../../../bindings/PitchDelayEdit';
import type { PitchMorphView } from '../../../bindings/PitchMorphView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';
import { ltr } from '../../controls/figure';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { IconMenu } from '../../kit/IconMenu';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { whenOpenPanelFollows } from '../openPanel';

import type { Found } from './controls';
import { HeldControl } from './Held';
import { percentText } from './readings';

/** ⛔ The pad's corners, as Morph X and Y reach them: (0, 0), (100, 0), (0, 100), (100, 100). */
export const CORNERS = [
  [0, 0],
  [100, 0],
  [0, 100],
  [100, 100],
] as const;

/** ⛔ A new target's depth, percent: half its control's range, so it is heard at once. */
export const NEW_DEPTH = 50;

/**
 * ⛔ **The morph and the shapes, as the device holds them** — read as the editor opens, after each
 * of its own moves, and whenever the open panel is read again. ⚠ Only the newest read lands.
 */
function useMorph(track: string, device: string) {
  const [morph, setMorph] = useState<PitchMorphView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<PitchMorphView | null>('pitch_delay_morph', {
      track,
      device,
    });
    if (asked === ticket.current && answer !== undefined) setMorph(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);
  return [morph, read] as const;
}

export function PitchMotion({
  track,
  device,
  found,
}: {
  readonly track: string;
  readonly device: string;
  /** The device's controls by id: their names, and their knobs' values to start a corner at. */
  readonly found: ReadonlyMap<string, Found>;
}) {
  const { t } = useTranslation();
  const [morph, read] = useMorph(track, device);
  const [corner, setCorner] = useState(0);
  const [shape, setShape] = useState(0);
  const [refusal, setRefusal] = useState<string | null>(null);

  /** ⛔ One of the editor's moves — one undo step, or why not, in the backend's words. */
  const edit = async (move: PitchDelayEdit): Promise<void> => {
    const { value, error } = await callBackendResult<ParamChanged | null>('pitch_delay_edit', {
      track,
      device,
      edit: move,
    });
    setRefusal(error ?? null);
    if (value !== undefined && value !== null) landParamChanged(device, value);
    await read();
  };

  if (morph === null) return null;
  /** A control's name in the producer's language, by its id. */
  const nameOf = (id: string): string => {
    const control = found.get(id)?.param;
    return control === undefined
      ? id
      : t(`controlLabels.${control.labelKey}`, { defaultValue: control.name });
  };
  const held = morph.corners[corner] ?? [];
  const heldIds = new Set(held.map((param) => param.id));
  const drawn = morph.shapes[shape];
  const targets = drawn?.targets ?? [];
  const targetIds = new Set(targets.map((target) => target.control));
  const full = targets.length >= morph.maxTargets;
  const cornerName = ([x, y]: readonly [number, number]) =>
    t('m13cFaces.pitchDelay.morphAt', { x: ltr(percentText(x)), y: ltr(percentText(y)) });

  return (
    <div className="wavelyne-m13c-motion-edit" data-testid="pitch-delay-motion-edit">
      <p className="wavelyne-m13c-note">{t('m13cSeams.pitchDelay.motionAbout')}</p>
      <Group label={t('m13cSeams.pitchDelay.corners')} testId="pitch-delay-corners">
        <div className="wavelyne-m13c-row">
          <Dropdown
            label={t('m13cSeams.pitchDelay.corner')}
            testId="pitch-delay-corner"
            value={String(corner)}
            options={CORNERS.map((at, index) => ({
              value: String(index),
              label: cornerName(at),
            }))}
            onChange={(next) => setCorner(Number(next))}
          />
          <span className="wavelyne-m13c-toolbar">
            <IconMenu
              glyph="add"
              label={t('m13cSeams.pitchDelay.cornerAdd')}
              testId="pitch-delay-corner-add"
              items={morph.movable
                .filter((id) => !heldIds.has(id))
                .map((id) => ({
                  id,
                  label: nameOf(id),
                  onSelect: () =>
                    void edit({
                      do: 'corner',
                      corner,
                      control: id,
                      value: found.get(id)?.param.value ?? 0,
                    }),
                }))}
            />
            <IconButton
              glyph="trash"
              label={t('m13cSeams.pitchDelay.cornerClear')}
              testId="pitch-delay-corner-clear"
              disabled={held.length === 0}
              onClick={() => void edit({ do: 'clearCorner', corner })}
            />
          </span>
        </div>
        {held.length === 0 ? (
          <p className="wavelyne-m13c-note" data-testid="pitch-delay-corner-empty">
            {t('m13cSeams.pitchDelay.cornerEmpty')}
          </p>
        ) : (
          <div className="wavelyne-m13c-row" data-testid="pitch-delay-corner-held">
            {held.map((param) => (
              <span key={`${String(corner)}-${param.id}`} className="wavelyne-m13c-held">
                <HeldControl
                  param={param}
                  testId={`pitch-delay-corner-param-${param.id}`}
                  onWrite={(value) => edit({ do: 'corner', corner, control: param.id, value })}
                />
                <IconButton
                  glyph="erase"
                  size="sm"
                  label={t('m13cSeams.pitchDelay.cornerRemove', { control: nameOf(param.id) })}
                  testId={`pitch-delay-corner-remove-${param.id}`}
                  onClick={() => void edit({ do: 'uncorner', corner, control: param.id })}
                />
              </span>
            ))}
          </div>
        )}
      </Group>
      <Group label={t('m13cSeams.pitchDelay.shapes')} testId="pitch-delay-shapes-edit">
        <div className="wavelyne-m13c-row">
          <Segmented
            label={t('m13cSeams.pitchDelay.shape')}
            showLabel
            testId="pitch-delay-shape"
            value={String(shape)}
            options={morph.shapes.map((_, index) => ({
              value: String(index),
              label: t('m13cSeams.pitchDelay.shapeN', { n: ltr(index + 1) }),
            }))}
            onChange={(next) => setShape(Number(next))}
          />
          {/* ⚠ A dropdown, not a segmented switch: a shape with no form of the five (none yet, or
              a preset's own drawing) has nothing chosen, and a switch with nothing chosen has no
              tab stop. */}
          <Dropdown
            label={t('controlLabels.shape')}
            testId="pitch-delay-shape-form"
            value={drawn?.form === null || drawn?.form === undefined ? '' : String(drawn.form)}
            options={choiceOptions(t, morph.forms)}
            onChange={(next) => void edit({ do: 'form', shape, form: Number(next) })}
          />
          <IconMenu
            glyph="add"
            label={t('m13cSeams.pitchDelay.targetAdd')}
            testId="pitch-delay-target-add"
            disabled={full}
            disabledReason={t('m13cSeams.pitchDelay.targetsFull', {
              most: ltr(morph.maxTargets),
            })}
            items={morph.movable
              .filter((id) => !targetIds.has(id))
              .map((id) => ({
                id,
                label: nameOf(id),
                onSelect: () => void edit({ do: 'target', shape, control: id, depth: NEW_DEPTH }),
              }))}
          />
        </div>
        {drawn?.drawn === true && drawn.form === null ? (
          <p className="wavelyne-m13c-note" data-testid="pitch-delay-shape-drawn">
            {t('m13cSeams.pitchDelay.drawnByPreset')}
          </p>
        ) : null}
        {targets.length === 0 ? (
          <p className="wavelyne-m13c-note" data-testid="pitch-delay-targets-empty">
            {t('m13cSeams.pitchDelay.targetsEmpty')}
          </p>
        ) : (
          <div className="wavelyne-m13c-row" data-testid="pitch-delay-targets">
            {targets.map((target) => (
              <span key={`${String(shape)}-${target.control}`} className="wavelyne-m13c-held">
                <HeldControl
                  param={target.depth}
                  label={t('m13cSeams.pitchDelay.depthOf', { control: nameOf(target.control) })}
                  testId={`pitch-delay-target-depth-${target.control}`}
                  onWrite={(depth) => edit({ do: 'target', shape, control: target.control, depth })}
                />
                <IconButton
                  glyph="erase"
                  size="sm"
                  label={t('m13cSeams.pitchDelay.targetRemove', {
                    control: nameOf(target.control),
                  })}
                  testId={`pitch-delay-target-remove-${target.control}`}
                  onClick={() => void edit({ do: 'untarget', shape, control: target.control })}
                />
              </span>
            ))}
          </div>
        )}
      </Group>
      {refusal !== null ? (
        <p className="wavelyne-m13c-said" role="alert" data-testid="pitch-delay-refusal">
          {refusal}
        </p>
      ) : null}
    </div>
  );
}
