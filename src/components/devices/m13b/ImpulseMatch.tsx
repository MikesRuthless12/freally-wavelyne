/**
 * ⛔⛔ **WAVELYNE REVERB SET FROM THE PRODUCER'S OWN IMPULSE-RESPONSE FILE** — TASK-654 (the
 * register's "settings matched from the user's own impulse-response file", its analyser built in
 * TASK-643). The file is picked in the system's own dialog (`reverb_match_impulse` takes no path
 * from the page), measured, and every setting it names written as ONE undo step; the panel's
 * knobs land where the match put them. ⛔ Nothing of the file is kept or played: the reverb that
 * sounds is the algorithm, which the line under the key says.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';

/** ⛔ A refusal's word (`m13bview::Refused::word`) in the producer's language. */
function refusal(t: TFunction, error: string | undefined): string {
  switch (error) {
    case 'impulse:unreadable':
      return t('m13bFaces.impulse.unreadable');
    case 'impulse:tooShort':
      return t('m13bFaces.impulse.tooShort');
    case 'impulse:notFinite':
      return t('m13bFaces.impulse.notFinite');
    case 'impulse:silent':
      return t('m13bFaces.impulse.silent');
    case 'impulse:notAnImpulse':
      return t('m13bFaces.impulse.notAnImpulse');
    case 'impulse:notAReverb':
      return t('m13bFaces.impulse.notAReverb');
    default:
      // ⚠ Any other refusal is the backend's own sentence (a locked track says so).
      return error === undefined || error === ''
        ? t('m13bFaces.impulse.failed')
        : t('m13bFaces.impulse.refused', { why: error });
  }
}

export function ImpulseMatch({
  track,
  device,
}: {
  readonly track: string;
  readonly device: string;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<{ readonly text: string; readonly ok: boolean } | null>(null);

  const pick = async () => {
    setBusy(true);
    const { value, error } = await callBackendResult<ParamChanged | null>('reverb_match_impulse', {
      track,
      device,
    });
    setBusy(false);
    if (value === undefined) {
      setSaid({ text: refusal(t, error), ok: false });
      return;
    }
    // ⚠ `null`: the producer cancelled the dialog — nothing changed, nothing to say.
    if (value === null) return;
    landParamChanged(device, value);
    setSaid({ text: t('m13bFaces.impulse.matched'), ok: true });
  };

  return (
    <div className="wavelyne-m13b-match" data-testid="reverb-match">
      <p className="wavelyne-m13b-note">{t('m13bFaces.impulse.what')}</p>
      <button
        type="button"
        className="wavelyne-textbutton"
        data-testid="reverb-match-pick"
        disabled={busy}
        onClick={() => {
          void pick();
        }}
      >
        {t('m13bFaces.impulse.pick')}
      </button>
      {said !== null && (
        <p
          className="wavelyne-m13b-said"
          role="status"
          data-ok={said.ok}
          data-testid="reverb-match-said"
        >
          {said.text}
        </p>
      )}
    </div>
  );
}
