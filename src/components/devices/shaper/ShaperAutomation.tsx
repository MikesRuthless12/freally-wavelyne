/**
 * ⛔ **A CURVE WRITTEN OUT AS AUTOMATION** — TASK-654: the shown curve laid on an automation lane
 * of this track (its volume, its pan, or the shown shaper's depth or mix), from the song's start,
 * one cycle after another — every point, both sides of every jump and the bows followed
 * (`Curve::automation`). One undo step (`shaper_curve_automation`).
 *
 * ⚠ A cycle's length is the shaper's own Sync; a free or note cycle has no length in the song,
 * so it is written a bar long, and the face says so.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { AutomationTarget } from '../../../bindings/AutomationTarget';
import type { SeamState } from '../../../bindings/SeamState';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import { callBackendResult } from '../../../lib/backend';
import { absorb } from '../../../state/seam';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';

type Lane = 'volume' | 'pan' | 'depth' | 'mix';

interface Props {
  readonly track: string;
  readonly device: string;
  /** The shown shaper's id. */
  readonly kind: string;
  readonly points: readonly ShaperPoint[];
  /** One cycle in quarter notes, or `null` for a free or note cycle. */
  readonly cycle: number | null;
  /** One bar in quarter notes. */
  readonly bar: number;
  /** A control's place on the device, by id. */
  readonly indexOf: (id: string) => number | undefined;
}

export function ShaperAutomation({ track, device, kind, points, cycle, bar, indexOf }: Props) {
  const { t } = useTranslation();
  const [lane, setLane] = useState<Lane>('volume');
  const [cycles, setCycles] = useState(4);
  const [said, setSaid] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);

  const write = async () => {
    let target: AutomationTarget;
    if (lane === 'volume') target = { on: 'volume' };
    else if (lane === 'pan') target = { on: 'pan' };
    else {
      const parameter = indexOf(`${kind}_${lane}`);
      if (parameter === undefined) return;
      target = { on: 'device', device, parameter };
    }
    const { value, error } = await callBackendResult<SeamState>('shaper_curve_automation', {
      track,
      target,
      points,
      span: { startBeat: 0, cycleBeats: cycle ?? bar, cycles },
    });
    if (error !== undefined) {
      setRefusal(error);
      setSaid(null);
      return;
    }
    if (value === undefined) return;
    absorb(value);
    setRefusal(null);
    setSaid(t('shaperFace.automation.written', { cycles }));
  };

  return (
    <Group label={t('shaperFace.automation.label')} testId="shaper-automation">
      <div className="wavelyne-shaper-toolrow">
        <Dropdown
          label={t('shaperFace.automation.onto')}
          testId="shaper-automation-lane"
          value={lane}
          options={[
            { value: 'volume', label: t('shaperFace.automation.volume') },
            { value: 'pan', label: t('shaperFace.automation.pan') },
            { value: 'depth', label: t('shaperFace.automation.depth') },
            { value: 'mix', label: t('shaperFace.automation.mix') },
          ]}
          onChange={setLane}
        />
        <NumberField
          label={t('shaperFace.automation.cycles')}
          value={cycles}
          min={1}
          max={256}
          onCommit={setCycles}
          width="5em"
          testId="shaper-automation-cycles"
        />
        <IconButton
          glyph="automation"
          label={t('shaperFace.automation.write')}
          onClick={() => {
            void write();
          }}
          testId="shaper-automation-write"
        />
      </div>
      {cycle === null ? (
        <p className="wavelyne-shaper-note" data-testid="shaper-automation-bar">
          {t('shaperFace.automation.freeCycle')}
        </p>
      ) : null}
      {said !== null ? (
        <p className="wavelyne-shaper-note" role="status" data-testid="shaper-automation-said">
          {said}
        </p>
      ) : null}
      {refusal !== null ? (
        <p className="wavelyne-field-warning" role="alert" data-testid="shaper-automation-refusal">
          {refusal}
        </p>
      ) : null}
    </Group>
  );
}
