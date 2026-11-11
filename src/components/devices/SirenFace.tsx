/**
 * ⛔⛔ **WAVELYNE SIREN'S FACE: ITS SOUNDS, ITS ALARM PATTERN, ITS SEQUENCE AND ITS MATRIX** —
 * TASK-461, TASK-463.
 *
 * ▶ Under the panel's own controls (the siren, the rotor, the envelopes, the LFOs — the knobs a
 * producer turns), the four things a knob cannot be:
 *
 * - **Sounds**: the sixty-two presets, one chosen applied as ONE undo step — its controls and its
 *   block together (`siren_preset_apply`);
 * - **the alarm pattern**: as many steps as the Steps control plays, each a gate, an accent, a tie
 *   into the next and a pitch;
 * - **the modulation sequence**: sixteen values, `−100 … 100 %`;
 * - **the matrix**: twelve slots, each a source, what it moves and how far.
 *
 * ⛔ **Every change is the whole block, one undo step** (`siren_state_set`), built on the block the
 * face read (`basedOn`): one the siren answers "moved" — an undo or a peer landed first — is read
 * again and the change put once more on what it holds, quietly. ⚠ Each gesture writes a VALUE,
 * never "the other one", so a change sent again means what the click meant.
 *
 * ⛔ THE LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`): groups under engraved
 * labels, split by rules; a selector window for one of many; icon toggles for on and off; number
 * windows for figures.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ParamChanged } from '../../bindings/ParamChanged';
import type { SirenAnswer } from '../../bindings/SirenAnswer';
import type { SirenDestination } from '../../bindings/SirenDestination';
import type { SirenPresetEntry } from '../../bindings/SirenPresetEntry';
import type { SirenSource } from '../../bindings/SirenSource';
import type { SirenState } from '../../bindings/SirenState';
import { callBackend } from '../../lib/backend';
import { landParamChanged } from '../../state/plugins';
import { clamp } from '../controls/gesture';
import { Dropdown } from '../kit/Dropdown';
import { IconToggle } from '../kit/IconButton';
import { NumberField } from '../kit/NumberField';
import { Group } from '../kit/Panel';
import { whenOpenPanelFollows } from './openPanel';

import './siren.css';

/** The matrix's sources, in their order. */
const SOURCES: readonly SirenSource[] = [
  'none',
  'lfo1',
  'lfo2',
  'lfo3',
  'env1',
  'env2',
  'modSeq',
  'velocity',
  'modWheel',
  'pressure',
  'key',
  'random',
];
/** What the matrix can move, in its order. */
const DESTINATIONS: readonly SirenDestination[] = [
  'none',
  'pitch',
  'range',
  'interval',
  'lfo1Rate',
  'lfo2Rate',
  'lfo3Rate',
  'tone',
  'level',
  'spinDown',
  'pitchEnv',
];

interface Props {
  readonly track: string;
  readonly device: string;
  /** How many steps the pattern plays — the panel's Steps. */
  readonly steps: number;
  /** Whether the pattern plays — the panel's Pattern. */
  readonly pattern: boolean;
}

/** A change to the block: what it does to whichever block the siren holds. */
type Change = (held: SirenState) => SirenState;

/** `list` with its `at`-th item edited, the rest as they were. */
function edited<T>(list: readonly T[], at: number, edit: (one: T) => T): T[] {
  return list.map((one, index) => (index === at ? edit(one) : one));
}

/** Whether an answer is the quiet "moved". */
function moved(answer: SirenAnswer | undefined): boolean {
  return answer !== undefined && 'moved' in answer && answer.moved;
}

export function SirenFace({ track, device, steps, pattern }: Props) {
  const { t } = useTranslation();
  const [held, setHeld] = useState<SirenState | null>(null);
  const [presets, setPresets] = useState<readonly SirenPresetEntry[]>([]);
  const [picked, setPicked] = useState('');
  const [refused, setRefused] = useState(false);
  const shown = useRef<SirenState | null>(null);
  /** ⚠ Which read is the newest, so an older answer landing late never draws the older block — and
   * none asked before the face's own write draws over it (`write` takes one too). */
  const ticket = useRef(0);

  const read = useCallback(async (): Promise<SirenState | null> => {
    ticket.current += 1;
    const asked = ticket.current;
    const block =
      (await callBackend<SirenState | null>('siren_state_get', { track, device })) ?? null;
    if (asked === ticket.current) {
      shown.current = block;
      setHeld(block);
    }
    return block;
  }, [track, device]);

  // ⛔⛔ R5-2 (488.2): read as the face opens AND whenever the project moves under it — an undo,
  // a redo, a peer's edit (`whenOpenPanelFollows`). ▶ It was read after its own writes alone, so
  // an undone step stayed drawn while the siren played the block the undo put back.
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(async () => {
      await read();
    });
  }, [read]);
  useEffect(() => {
    void callBackend<SirenPresetEntry[]>('siren_presets').then((list) => {
      setPresets(list ?? []);
    });
  }, []);

  /** ⛔ A change, sent on the block the face read — and once more on the siren's if it moved. */
  const write = async (change: Change): Promise<void> => {
    let basedOn = shown.current;
    for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
      const state = change(basedOn);
      // ⛔ VC-3 (488.2): the write takes a ticket too, so a read asked before it (a follow) is
      // dropped rather than drawing, and building the next write on, the block from before it.
      ticket.current += 1;
      shown.current = state;
      setHeld(state);
      const answer = await callBackend<SirenAnswer>('siren_state_set', {
        track,
        device,
        basedOn,
        state,
      });
      if (answer === undefined) {
        setRefused(true);
        await read();
        return;
      }
      if (!moved(answer)) {
        setRefused(false);
        landParamChanged(device, answer as ParamChanged);
        return;
      }
      basedOn = await read();
    }
  };

  const applyPreset = async (index: string): Promise<void> => {
    setPicked(index);
    const changed = await callBackend<ParamChanged>('siren_preset_apply', {
      track,
      device,
      index: Number(index),
    });
    if (changed !== undefined) landParamChanged(device, changed);
    await read();
  };

  const presetOptions = [
    { value: '', label: t('siren.choose'), disabled: true },
    ...presets.map((entry) => ({
      value: String(entry.index),
      label: entry.name,
      detail: t(`siren.kinds.${entry.kind}`),
    })),
  ];

  const step = (
    at: number,
    edit: (one: SirenState['pattern'][number]) => SirenState['pattern'][number],
  ) => void write((block) => ({ ...block, pattern: edited(block.pattern, at, edit) }));

  const slot = (
    at: number,
    edit: (one: SirenState['matrix'][number]) => SirenState['matrix'][number],
  ) => void write((block) => ({ ...block, matrix: edited(block.matrix, at, edit) }));

  const playing = clamp(Math.round(steps), 16, 32);

  return (
    <div className="wavelyne-siren-face" data-testid={`siren-face-${device}`}>
      <Group label={t('siren.sounds')}>
        <Dropdown
          label={t('siren.load')}
          value={picked}
          testId="siren-presets"
          options={presetOptions}
          onChange={(index) => {
            void applyPreset(index);
          }}
        />
      </Group>

      {held !== null && (
        <>
          <Group label={t('siren.pattern')} testId="siren-pattern">
            {!pattern && <p className="wavelyne-siren-note">{t('siren.patternOff')}</p>}
            <div className="wavelyne-siren-steps">
              {held.pattern.slice(0, playing).map((one, at) => {
                const n = at + 1;
                return (
                  <div className="wavelyne-siren-step" key={n} data-testid={`siren-step-${n}`}>
                    <IconToggle
                      label={t('siren.step', { n })}
                      icon={<span className="wavelyne-siren-step-n">{n}</span>}
                      size="sm"
                      on={one.gate}
                      onChange={(on) => {
                        step(at, (was) => ({ ...was, gate: on }));
                      }}
                    />
                    <IconToggle
                      label={t('siren.accent', { n })}
                      glyph="velocity"
                      size="sm"
                      on={one.accent}
                      onChange={(on) => {
                        step(at, (was) => ({ ...was, accent: on }));
                      }}
                    />
                    <IconToggle
                      label={t('siren.tie', { n })}
                      glyph="link"
                      size="sm"
                      on={one.tie}
                      onChange={(on) => {
                        step(at, (was) => ({ ...was, tie: on }));
                      }}
                    />
                    <NumberField
                      label={t('siren.pitch', { n })}
                      hideLabel
                      value={one.pitch}
                      min={-24}
                      max={24}
                      width="3.2em"
                      onCommit={(pitch) => {
                        step(at, (was) => ({ ...was, pitch }));
                      }}
                    />
                  </div>
                );
              })}
            </div>
          </Group>

          <Group label={t('siren.sequence')} testId="siren-sequence">
            <div className="wavelyne-siren-sequence">
              {held.modSeq.map((value, at) => (
                <NumberField
                  // ⚠ Positions, not ids: the sequence is sixteen places, never reordered.
                  key={`seq-${String(at)}`}
                  label={t('siren.seqStep', { n: at + 1 })}
                  hideLabel
                  value={Math.round(value * 100)}
                  min={-100}
                  max={100}
                  unit="%"
                  width="3.6em"
                  onCommit={(percent) => {
                    void write((block) => ({
                      ...block,
                      modSeq: edited(block.modSeq, at, () => percent / 100),
                    }));
                  }}
                />
              ))}
            </div>
          </Group>

          <Group label={t('siren.matrix')} testId="siren-matrix">
            <div className="wavelyne-siren-matrix">
              {held.matrix.map((one, at) => {
                const n = at + 1;
                return (
                  <div className="wavelyne-siren-slot" key={`slot-${String(n)}`}>
                    <Dropdown
                      label={t('siren.slotSource', { n })}
                      hideLabel
                      value={one.source}
                      testId={`siren-slot-${String(n)}-source`}
                      options={SOURCES.map((source) => ({
                        value: source,
                        label: t(`siren.sources.${source}`),
                      }))}
                      onChange={(source) => {
                        slot(at, (was) => ({ ...was, source }));
                      }}
                    />
                    <Dropdown
                      label={t('siren.slotDestination', { n })}
                      hideLabel
                      value={one.destination}
                      testId={`siren-slot-${String(n)}-destination`}
                      options={DESTINATIONS.map((destination) => ({
                        value: destination,
                        label: t(`siren.destinations.${destination}`),
                      }))}
                      onChange={(destination) => {
                        slot(at, (was) => ({ ...was, destination }));
                      }}
                    />
                    <NumberField
                      label={t('siren.slotDepth', { n })}
                      hideLabel
                      value={Math.round(one.depth * 100)}
                      min={-100}
                      max={100}
                      unit="%"
                      width="3.6em"
                      onCommit={(percent) => {
                        slot(at, (was) => ({ ...was, depth: percent / 100 }));
                      }}
                    />
                  </div>
                );
              })}
            </div>
          </Group>
        </>
      )}
      {refused && (
        <p className="wavelyne-siren-note" role="status">
          {t('siren.refused')}
        </p>
      )}
    </div>
  );
}
