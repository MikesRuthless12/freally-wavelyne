/**
 * One mixer strip.
 *
 * ⛔ **The buttons ARE the state**, the same rule the panel row follows: `mute`
 * and `solo` read the engine's answer and write it, and there is no copy kept
 * beside them. `aria-pressed` carries the same fact a sighted user sees.
 *
 * ⛔ **`audible` is not `!mute`, and the strip does not try to work it out.**
 * A track inside a muted group, a track that is not soloed while something else
 * is, a group whose child is soloed — all of them are silent or audible for
 * reasons that are not on this strip. The engine computes it and the strip dims
 * accordingly, because a second implementation of the solo rule is how "solo
 * makes everything silent" ships.
 *
 * ⚠ **Dimmed, not hidden.** A strip that is inaudible because something else is
 * soloed still has to be visible and still has to be operable — that is how a
 * producer un-solos it.
 *
 * ⛔ **Arm, monitor and input are three separate controls and that is the
 * point.** Patching an input does not make it audible, and arming it does not
 * either. Collapsing any two of them is how a producer tracking a vocal in a
 * small room gets a feedback howl the instant they arm the track — which is
 * why `Channel::monitor` defaults to false in the engine as well.
 */

import { useTranslation } from 'react-i18next';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { useAudioStatus } from '../../state/audio';
import {
  MAX_FADER_DB,
  MIN_FADER_DB,
  pressSolo,
  setGain,
  setInput,
  setMonitor,
  setMute,
  setPan,
} from '../../state/mixer';
import { setArmed } from '../../state/transport';
import { Fader } from '../controls/Fader';
import { Knob } from '../controls/Knob';

import { MeterBar } from './MeterBar';

/** How a fader position reads. ⚠ `−∞` at the bottom, never `-96.0`. */
function formatGain(db: number): string {
  if (db <= MIN_FADER_DB) return '−∞ dB';
  return `${db >= 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

/**
 * How a pan position reads.
 *
 * ⚠ `C`, `L50`, `R100` — the convention every desk uses, rather than `-0.5`.
 * A number a producer has to translate is a number they misread under pressure.
 */
function formatPan(pan: number): string {
  const amount = Math.round(Math.abs(pan) * 100);
  if (amount === 0) return 'C';
  return `${pan < 0 ? 'L' : 'R'}${amount}`;
}

export function ChannelStripView({ strip }: { strip: Strip }) {
  const { t } = useTranslation();
  const isMaster = strip.kind === 'master';
  // ⛔ **The device's real input count, not a guess.** An input picker that
  // offers channels the hardware does not have is a picker that patches a strip
  // to silence and gives no reason. `0` when nothing is open, which correctly
  // leaves the picker with nothing but "none".
  const inputChannels = useAudioStatus((state) => state.status?.inputChannels ?? 0);

  return (
    <section
      className="ronin-strip"
      data-kind={strip.kind}
      // ⛔ Dimmed by the engine's answer, not by `mute`. See the module comment.
      data-audible={strip.audible}
      aria-label={strip.name}
      data-testid={`strip-${strip.id}`}
    >
      <header className="ronin-strip-name" title={strip.name}>
        {strip.name}
      </header>

      <Knob
        label={t('mixer.pan', { channel: strip.name })}
        value={strip.pan}
        min={-1}
        max={1}
        defaultValue={0}
        step={0.01}
        format={formatPan}
        onChange={(value) => {
          void setPan(strip.id, value);
        }}
        testId={`strip-pan-${strip.id}`}
      />

      <div className="ronin-strip-body">
        <Fader
          label={t('mixer.gain', { channel: strip.name })}
          value={strip.gainDb}
          min={MIN_FADER_DB}
          max={MAX_FADER_DB}
          // ⚠ Unity, so double-click returns to 0 dB rather than to the bottom.
          defaultValue={0}
          step={0.1}
          format={formatGain}
          onChange={(value) => {
            void setGain(strip.id, value);
          }}
          testId={`strip-fader-${strip.id}`}
        />
        <MeterBar label={strip.name} slot={strip.meter} testId={`strip-meter-${strip.id}`} />
      </div>

      {/* ⚠ The master has no mute and no solo. Muting the master is what the
          fader is for, and soloing the thing everything already passes through
          means nothing — a lit button that does nothing is § F-34's decorative
          control. */}
      {!isMaster && (
        <div className="ronin-strip-buttons">
          <button
            type="button"
            className="ronin-strip-button"
            data-role="mute"
            aria-pressed={strip.mute}
            aria-label={t('mixer.mute', { channel: strip.name })}
            title={t('mixer.mute', { channel: strip.name })}
            data-hint={t('hints.mute')}
            data-testid={`strip-mute-${strip.id}`}
            onClick={() => {
              void setMute(strip.id, !strip.mute);
            }}
          >
            M
          </button>
          <button
            type="button"
            className="ronin-strip-button"
            data-role="solo"
            aria-pressed={strip.solo}
            aria-label={t('mixer.solo', { channel: strip.name })}
            title={t('mixer.solo', { channel: strip.name })}
            data-hint={t('hints.solo')}
            data-testid={`strip-solo-${strip.id}`}
            onClick={(event) => {
              // ⚠ The modifier is read here, off the event, rather than by the
              // store. A store that sniffed the keyboard would be a second
              // place that knows what `Ctrl`/`Cmd` means.
              void pressSolo(strip.id, event.ctrlKey || event.metaKey);
            }}
          >
            S
          </button>
          {/* ⛔ **Arm and monitor are two buttons, deliberately.** Arming says
              "record this"; monitoring says "let me hear it". Collapsing them
              into one control is how a producer tracking a loud source in a
              small room gets feedback the moment they arm. */}
          <button
            type="button"
            className="ronin-strip-button"
            data-role="arm"
            aria-pressed={strip.armed}
            aria-label={t('mixer.arm', { channel: strip.name })}
            title={t('mixer.arm', { channel: strip.name })}
            data-hint={t('hints.arm')}
            data-testid={`strip-arm-${strip.id}`}
            onClick={() => {
              void setArmed(strip.id, !strip.armed);
            }}
          >
            R
          </button>
          <button
            type="button"
            className="ronin-strip-button"
            data-role="monitor"
            aria-pressed={strip.monitor}
            aria-label={t('mixer.monitor', { channel: strip.name })}
            title={t('mixer.monitor', { channel: strip.name })}
            data-hint={t('hints.monitor')}
            data-testid={`strip-monitor-${strip.id}`}
            onClick={() => {
              void setMonitor(strip.id, !strip.monitor);
            }}
          >
            I
          </button>
        </div>
      )}

      {/* ⚠ **The master has no input.** Everything reaches it through the
          rack; patching a device input straight to it would bypass every strip
          and every fader above it. */}
      {!isMaster && (
        <label className="ronin-strip-input">
          <span className="ronin-strip-input-label">{t('mixer.input')}</span>
          <select
            value={strip.input === null ? '' : String(strip.input)}
            aria-label={t('mixer.inputFor', { channel: strip.name })}
            data-hint={t('hints.input')}
            data-testid={`strip-input-${strip.id}`}
            onChange={(event) => {
              const raw = event.target.value;
              void setInput(strip.id, raw === '' ? null : Number(raw));
            }}
          >
            {/* ⚠ Always offered, so a strip can be unpatched again. A picker
                you cannot back out of is a trap. */}
            <option value="">{t('mixer.inputNone')}</option>
            {Array.from({ length: inputChannels }, (_, channel) => (
              <option key={channel} value={String(channel)}>
                {t('mixer.inputChannel', { number: channel + 1 })}
              </option>
            ))}
          </select>
        </label>
      )}
    </section>
  );
}
