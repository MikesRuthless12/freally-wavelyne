/**
 * ⛔ **THE SCAN'S SETTINGS** — TASK-448 (Freally Playmaker's plan, its FR-040, FR-042 and FR-043):
 * off, one switch or two; the dwell (0.5–5 s) for one; each switch shown and learned (a key, or a
 * MIDI note or controller — a click-to-arm toggle with no time limit, Escape gives up); and the
 * larger targets.
 */

import { useTranslation } from 'react-i18next';

import { pitchName } from '../../../lib/notes';
import { IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';

import {
  DWELL_MAX_S,
  DWELL_MIN_S,
  keyLegend,
  switchesOf,
  useScan,
  type ScanMode,
  type Switch,
  type SwitchRole,
} from './scan';

interface Props {
  readonly learning: SwitchRole | null;
  readonly onLearn: (role: SwitchRole | null) => void;
  /** A mode was chosen: the scan starts again, and the play area takes the focus. */
  readonly onMode: () => void;
}

export function ScanSettingsGroup({ learning, onLearn, onMode }: Props) {
  const { t } = useTranslation();
  const mode = useScan((store) => store.mode);
  const dwell = useScan((store) => store.dwell);
  const single = useScan((store) => store.single);
  const next = useScan((store) => store.next);
  const select = useScan((store) => store.select);
  const large = useScan((store) => store.large);
  const set = useScan((store) => store.set);

  const describe = (held: Switch): string => {
    if (held.kind === 'key') return t('chordTrigger.keySwitch', { key: keyLegend(held.code) });
    if (held.kind === 'note') return t('chordTrigger.midiNote', { note: pitchName(held.number) });
    return t('chordTrigger.midiCc', { n: held.number });
  };

  return (
    <Group label={t('chordTrigger.access')} testId="chord-trigger-access">
      <div className="wavelyne-chordtrigger-access">
        <Segmented<ScanMode>
          label={t('chordTrigger.scan')}
          showLabel
          value={mode}
          testId="chord-trigger-scan-mode"
          options={[
            { value: 'off', label: t('chordTrigger.scanOff') },
            { value: 'one', label: t('chordTrigger.scanOne') },
            { value: 'two', label: t('chordTrigger.scanTwo') },
          ]}
          onChange={(chosen) => {
            onLearn(null);
            set({ mode: chosen });
            onMode();
          }}
        />
        {mode === 'one' && (
          <NumberField
            label={t('chordTrigger.dwell')}
            value={dwell}
            min={DWELL_MIN_S}
            max={DWELL_MAX_S}
            step={0.1}
            unit="s"
            width="4.5em"
            testId="chord-trigger-dwell"
            onCommit={(seconds) => {
              set({ dwell: seconds });
            }}
          />
        )}
        {switchesOf({ mode, single, next, select }).map(({ role, held }) => {
          const name = t(`chordTrigger.switches.${role}`);
          return (
            <span className="wavelyne-chordtrigger-switch" key={role}>
              <span className="wavelyne-kit-eng">{name}</span>
              <span
                className="wavelyne-chordtrigger-note"
                data-testid={`chord-trigger-switch-${role}`}
              >
                {describe(held)}
              </span>
              <IconToggle
                glyph="radar"
                label={t('chordTrigger.learn', { name })}
                on={learning === role}
                testId={`chord-trigger-learn-${role}`}
                onChange={(on) => {
                  onLearn(on ? role : null);
                }}
              />
            </span>
          );
        })}
        <IconToggle
          glyph="zoomIn"
          label={t('chordTrigger.large')}
          on={large}
          testId="chord-trigger-large"
          onChange={(on) => {
            set({ large: on });
          }}
        />
      </div>
      {learning !== null && (
        <p
          className="wavelyne-chordtrigger-note"
          role="status"
          data-testid="chord-trigger-learning"
        >
          {t('chordTrigger.learning')}
        </p>
      )}
    </Group>
  );
}
