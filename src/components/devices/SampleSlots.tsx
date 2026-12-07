/**
 * ⛔⛔ **A sampler's files** — TASK-380D: *Add samples…* on Wavelyne Sampler's, Wavelyne Multisampler's,
 * Wavelyne Drum Sampler's and Wavelyne Granular Player's faces.
 *
 * ▶ Until this, nothing assigned a file to a sampler, and the four had never
 * sounded in the app. *Add samples…* opens the system's own file dialog (the
 * backend's, so no path ever crosses from the page — `SECURITY.md`) and puts
 * the files chosen on the slots in order, from the first empty one; each slot
 * shows its file and takes it off (✕). Every change is one undo step, and the
 * list drawn is the backend's answer — read again whenever the project moves
 * under it, and only the newest answer drawn (`useDeviceSamples`, R5-1/S5-3).
 */
import { useTranslation } from 'react-i18next';

import type { DeviceSampleSlot } from '../../bindings/DeviceSampleSlot';
import type { SamplesAdded } from '../../bindings/SamplesAdded';
import { callBackendResult } from '../../lib/backend';
import { IconButton } from '../kit/IconButton';
import { firstOpen, picked } from './samplers';
import { useDeviceSamples } from './useDeviceSamples';

export function SampleSlots({ track, device }: { track: string; device: string }) {
  const { t } = useTranslation();
  const { slots, refusal, answered } = useDeviceSamples(track, device);

  const loaded = slots.filter((slot) => slot.file !== null);
  return (
    <section className="wavelyne-sample-slots" data-testid="sample-slots">
      {/* ⛔ THE LAYOUT PASS (TASK-437I): *Add samples…* and each slot's ✕ are
          small named icons. */}
      <IconButton
        glyph="importAudio"
        size="sm"
        label={t('score:drums.oneShots.add')}
        testId="sample-slots-add"
        disabled={slots.length === 0}
        onClick={() =>
          void answered(() =>
            picked(
              callBackendResult<SamplesAdded>('device_samples_pick', {
                track,
                device,
                slot: firstOpen(slots),
              }),
            ),
          )
        }
      />
      {refusal !== undefined && (
        <p className="wavelyne-field-warning" role="alert">
          {refusal}
        </p>
      )}
      <ol className="wavelyne-sample-slots-list">
        {loaded.map((slot) => (
          <li
            key={slot.slot}
            className="wavelyne-sample-slot"
            data-testid={`sample-slot-${slot.slot}`}
          >
            <span className="wavelyne-sample-slot-number">{slot.slot + 1}</span>
            <span className="wavelyne-sample-slot-name">{slot.file}</span>
            <IconButton
              glyph="cancel"
              size="sm"
              label={t('devices.sampleOff', { name: slot.file })}
              testId={`sample-slot-${slot.slot}-off`}
              onClick={() =>
                void answered(() =>
                  callBackendResult<DeviceSampleSlot[]>('device_sample_clear', {
                    track,
                    device,
                    slot: slot.slot,
                  }),
                )
              }
            />
          </li>
        ))}
      </ol>
      {loaded.length === 0 && slots.length > 0 && (
        <p className="wavelyne-field-description">{t('devices.sampleEmpty')}</p>
      )}
    </section>
  );
}
