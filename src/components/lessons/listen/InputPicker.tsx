/**
 * The input — Phase M5, TASK-405 (Handscore's PRD FR-157): the computer's input devices by name —
 * none opened to list them — and the channel to listen to, or every channel mixed; a choice is
 * kept on this computer and, with the input open, heard at once.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/InputPicker.tsx` at `7949472`. ⚠ What
 * changed:
 *
 * - **Wavelyne's selector** (`controls/Selector.tsx`, a native `<select>`) for each of the two
 *   choices, where Handscore drew its own.
 * - **The sidechain's routing lines did not come** (`listen.sidechain.{ableton,fl,reaper}`,
 *   `i18n/score/left-out.json`): Handscore inside a DAW listened on its sidechain and spelled out
 *   how to route a track to it in three hosts; Wavelyne is the DAW, its bridge answers
 *   `sidechain: false`, and only the shape's branch stays — its one sentence, rewritten in M2 for
 *   the input a track records from.
 */

import { useTranslation } from 'react-i18next';

import { chooseInput, useListen } from '../../../score/state/listen';
import { Selector, type SelectorOption } from '../../controls/Selector';
import './listen.css';

/** `''` stands for the system's default device, and for every channel mixed. */
const DEFAULT = '';

export function InputPicker() {
  const { t } = useTranslation('score');
  // Loaded as the Listen dialog opens.
  const devices = useListen((s) => s.devices);
  if (!devices) return null;

  if (devices.sidechain) {
    return (
      <section className="wavelyne-listen-route" data-testid="listen-route">
        <p className="wavelyne-listen-route-intro">{t('listen.sidechain.intro')}</p>
      </section>
    );
  }

  const { settings } = devices;
  const fallback = devices.devices.find((d) => d.default);
  const chosen = devices.devices.find((d) => d.name === settings.device) ?? fallback;
  const channels = chosen?.channels ?? 1;
  const deviceOptions: SelectorOption<string>[] = [
    {
      value: DEFAULT,
      label: fallback
        ? t('listen.defaultNamed', { name: fallback.name })
        : t('listen.systemDefault'),
    },
    ...devices.devices.map((device) => ({ value: device.name, label: device.name })),
  ];
  const channelOptions: SelectorOption<string>[] = [
    { value: DEFAULT, label: t('listen.allChannels') },
    ...Array.from({ length: channels }, (_, i) => ({
      value: String(i + 1),
      label: t('listen.channelNumber', { number: i + 1 }),
    })),
  ];
  return (
    <div className="wavelyne-listen-picker" data-testid="listen-picker">
      <Selector<string>
        label={t('listen.device')}
        value={settings.device ?? DEFAULT}
        options={deviceOptions}
        // Another device: its channels are its own, so every channel mixed until one is picked.
        onChange={(value) => void chooseInput(value === DEFAULT ? null : value, null)}
        testId="listen-device"
      />
      <Selector<string>
        label={t('listen.channel')}
        value={settings.channel === null ? DEFAULT : String(settings.channel)}
        options={channelOptions}
        disabled={channels < 2}
        onChange={(value) =>
          void chooseInput(settings.device, value === DEFAULT ? null : Number(value))
        }
        testId="listen-channel"
      />
    </div>
  );
}
