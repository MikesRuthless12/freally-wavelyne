/**
 * ⛔⛔ **THE STRIP'S KNOBS, SUGGESTED** — Phase M6, TASK-420 (FR-128: *"the
 * strip's knobs where they carry the same job"*).
 *
 * ▶ The strip's Low and High shelves do an EQ's job and its compressor a
 * compressor's, so they get a suggestion by the same rules: what arrives at the
 * knobs (the track's whole chain, the knobs at rest) measured — boom under
 * 120 Hz, a dull or a harsh top, the role's reduction — and **Apply**, one undo
 * step.
 *
 * ⚠ **Here, in the rack of the selected track, not on the strip itself.** A
 * mixer strip is a fader's width; a suggestion is sentences and a list of
 * moves. The rack follows the mixer's selection, so pressing a strip and then
 * *Suggest for the strip's knobs* is the same track — and the moves read with
 * the strip's own words and readouts (`stripFx.ts`).
 */

import { useTranslation } from 'react-i18next';

import type { Change } from '../../bindings/Change';
import { applyStripSuggestion, suggestStrip } from '../../state/suggest';
import { COMPRESSOR_FX, compressorIsOn, STRIP_FX } from '../mixer/stripFx';

import { SuggestionKey, type Described } from './Suggestion';

/** ⛔ One of the strip's knobs as the strip itself words and reads it. */
function useStripDescribe(): (change: Change) => Described {
  const { t } = useTranslation();
  return (change) => {
    if (change.id === 'compressorOn') {
      const said = (value: number) => (compressorIsOn(value) ? t('suggest.on') : t('suggest.off'));
      return { label: t('suggest.compressor'), from: said(change.from), to: said(change.to) };
    }
    const knob = STRIP_FX.find((each) => each.field === change.id);
    if (knob !== undefined) {
      return {
        label: t(`mixer.knob.${knob.label}`),
        from: knob.format(change.from, false),
        to: knob.format(change.to, false),
      };
    }
    const comp = COMPRESSOR_FX.find((each) => each.field === change.id);
    if (comp !== undefined) {
      return {
        label: t(`mixer.comp.${comp.label}`),
        from: comp.format(change.from, false),
        to: comp.format(change.to, false),
      };
    }
    return { label: change.name, from: String(change.from), to: String(change.to) };
  };
}

export function StripSuggestion({ track }: { readonly track: string }) {
  const { t } = useTranslation();
  const describe = useStripDescribe();
  return (
    <SuggestionKey
      measure={() => suggestStrip(track)}
      apply={(suggestion) => applyStripSuggestion(track, suggestion)}
      describe={describe}
      label={t('suggest.strip')}
      testId="strip-suggest"
    />
  );
}
