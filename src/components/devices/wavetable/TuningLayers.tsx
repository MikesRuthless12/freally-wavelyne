/**
 * ⛔⛔ **TUNING: THE KEYBOARD, THE SCALE AND THE LAYERS** — TASK-674 (TASK-672, the face's half):
 * the keyboard's transpose, scale and swing; the tuning — equal, or a Scala scale (and its
 * keyboard map) chosen in the system's dialog, said by its own description; and the two layers,
 * their split, their ranges and levels, which sources each one plays, and their names.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import { IconButton } from '../../kit/IconButton';
import { Group, LedWord } from '../../kit/Panel';
import { KEYBOARD_BLOCKS, LAYER_BLOCKS } from './layout';
import { Blocks } from './Sources';

/** ⛔ The two layers' names, kept as typed and sent when a field is left. */
function LayerNames({
  patch,
  edit,
}: {
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [first, setFirst] = useState(patch?.layers[0] ?? '');
  const [second, setSecond] = useState(patch?.layers[1] ?? '');
  useEffect(() => {
    setFirst(patch?.layers[0] ?? '');
    setSecond(patch?.layers[1] ?? '');
  }, [patch]);
  const send = () => {
    if (first === (patch?.layers[0] ?? '') && second === (patch?.layers[1] ?? '')) return;
    void edit({ op: 'layerNames', first, second });
  };
  return (
    <Group label={t('wavetable.tuning.names')} testId="wt-layer-names">
      <div className="wavelyne-wt-controls">
        {(
          [
            [first, setFirst, t('wavetable.tuning.layerName', { n: 1 })],
            [second, setSecond, t('wavetable.tuning.layerName', { n: 2 })],
          ] as const
        ).map(([value, setValue, label], at) => (
          <label key={label} className="wavelyne-wt-editor-name">
            <span className="wavelyne-kit-eng">{label}</span>
            <input
              type="text"
              className="wavelyne-wt-editor-input"
              value={value}
              maxLength={32}
              placeholder={t('wavetable.tuning.unnamed', { n: at + 1 })}
              data-testid={`wt-layer-name-${String(at + 1)}`}
              onChange={(event) => setValue(event.target.value)}
              onBlur={send}
              onKeyDown={(event) => {
                if (event.key === 'Enter') send();
              }}
            />
          </label>
        ))}
      </div>
    </Group>
  );
}

/** ⛔⛔ **The tuning section.** */
export function TuningSection({
  patch,
  edit,
  ask,
}: {
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
  readonly ask: (command: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const scale = patch?.tuning.scale ?? null;
  return (
    <div className="wavelyne-wt-tuning" data-testid="wt-tuning">
      <Blocks blocks={KEYBOARD_BLOCKS} testId="wt-keyboard" />
      <Group label={t('wavetable.tuning.scaleFile')} testId="wt-scale-file">
        <div className="wavelyne-wt-key">
          {scale === null ? (
            <LedWord state="off" testId="wt-scale-equal">
              {t('wavetable.tuning.equal')}
            </LedWord>
          ) : (
            <LedWord state="on" testId="wt-scale-held">
              {t('wavetable.tuning.held', {
                name: scale === '' ? t('wavetable.tuning.unnamedScale') : scale,
                degrees: patch?.tuning.degrees ?? 12,
              })}
            </LedWord>
          )}
          {patch?.tuning.mapped === true && (
            <LedWord state="on">{t('wavetable.tuning.mapped')}</LedWord>
          )}
          <IconButton
            glyph="folder"
            size="sm"
            label={t('wavetable.tuning.choose')}
            description={t('wavetable.tuning.chooseHint')}
            testId="wt-scale-choose"
            onClick={() => void ask('wavetable_tuning_pick')}
          />
          <IconButton
            glyph="cancel"
            size="sm"
            label={t('wavetable.tuning.clear')}
            testId="wt-scale-clear"
            disabled={scale === null && patch?.tuning.mapped !== true}
            onClick={() => void edit({ op: 'clearTuning' })}
          />
        </div>
      </Group>
      <Blocks blocks={LAYER_BLOCKS} testId="wt-layers" />
      <LayerNames patch={patch} edit={edit} />
    </div>
  );
}
