/**
 * ⛔⛔ **WAVELYNE RETRO RECORD — THE PANEL** — TASK-481–483 (PRD FR-144–146; the plan in
 * `Freally Backroll/product-roadmap.md` § 8, *Main*). The last minutes of the input, drawn as a
 * waveform with the newest at the right; one key saves everything held, the last N, or a choice
 * drawn on the waveform — as a clip on a track, or as a broadcast-wave file.
 *
 * ⛔ **Its one main key is Save** (THE LAYOUT PASS: one rendered key per panel). Everything else is
 * the kit: an icon toggle for capture, an icon button for the wipe, segmented switches for the
 * short choices, dropdowns for the long ones, and a display strip for the figures.
 *
 * ⛔ **The trust rules are drawn here and in the indicator** (TASK-482): the privacy line is always
 * on screen, nothing listens before the producer's yes, the RAM held is a readout, and the wipe is
 * one press away.
 */

import { useEffect, useId, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { RetroDestination } from '../../bindings/RetroDestination';
import type { RetroFormat } from '../../bindings/RetroFormat';
import type { RetroMode } from '../../bindings/RetroMode';
import type { RetroStatus } from '../../bindings/RetroStatus';
import { chordFor, formatChord } from '../../lib/shortcuts';
import {
  RETRO_KEY,
  calibrateRetro,
  changeRetro,
  clock,
  closeRetro,
  consentRetro,
  learnFootswitch,
  memory,
  pollEvery,
  refreshWave,
  saveRetro,
  savedSaying,
  selectRetro,
  setCapture,
  useRetro,
  wipeRetro,
  type RetroSelection,
} from '../../retro/state';
// ⚠ The listening tap's own rule (PRD FR-157): exact zeros this long, and the page says why.
import { SILENT_MS, systemOf } from '../../lib/silence';
import { HardButton } from '../hardware/HardButton';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';
import { Display, Group, LedWord } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { STATE_KEYS, ledOf } from './led';
import './retro.css';

/** The buffer lengths offered (s): the plan's presets. */
const LENGTHS = [30, 60, 180, 300, 600, 1800, 3600] as const;
/** What one press may save (s; 0 is everything held). */
const KEY_SAVES = [0, 30, 60, 180, 300, 600] as const;
/** The waveform's columns. */
const COLUMNS = 720;
/** The bytes a sample takes, by format — the panel's cost before it is applied. */
const BYTES: Readonly<Record<RetroFormat, number>> = { f32: 4, i24: 3, i16: 2 };

/** The silence's hint, by system. */
const SILENT_KEYS = {
  windows: 'retro.silent.windows',
  mac: 'retro.silent.mac',
  linux: 'retro.silent.linux',
} as const;

/** ⛔ The waveform, its selection and the keys that move it. */
function Waveform({ status }: { status: RetroStatus }) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const wave = useRetro((s) => s.wave);
  const selection = useRetro((s) => s.selection);
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  const hintId = useId();

  // ⛔ The peaks, ten times a second while the panel is open — never the samples.
  useEffect(
    () =>
      pollEvery(
        () => refreshWave(COLUMNS),
        () => 100,
      ),
    [],
  );

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext('2d');
    if (!element || !context || wave === null) return;
    const { width, height } = element;
    const style = getComputedStyle(element);
    context.clearRect(0, 0, width, height);
    const span = wave.to - wave.from;
    if (selection !== null && span > 0) {
      const x0 = ((selection.from - wave.from) / span) * width;
      const x1 = ((selection.to - wave.from) / span) * width;
      // ⚠ The theme's own ink, through the panel's tokens; the element's colour if they are missing.
      const ink = style.getPropertyValue('--retro-selection').trim();
      context.fillStyle = ink || style.color;
      context.globalAlpha = ink === '' ? 0.2 : 1;
      context.fillRect(Math.min(x0, x1), 0, Math.abs(x1 - x0), height);
      context.globalAlpha = 1;
    }
    context.fillStyle = style.getPropertyValue('--retro-wave').trim() || style.color;
    const columns = wave.peaks.length;
    for (let column = 0; column < columns; column += 1) {
      const [low, high] = wave.peaks[column] ?? [0, 0];
      const x = (column / columns) * width;
      const top = (0.5 - Math.min(1, high) / 2) * height;
      const bottom = (0.5 - Math.max(-1, low) / 2) * height;
      context.fillRect(x, top, Math.max(1, width / columns), Math.max(1, bottom - top));
    }
  }, [wave, selection]);

  const frameAt = (clientX: number): number => {
    const element = canvas.current;
    if (!element || wave === null) return 0;
    const box = element.getBoundingClientRect();
    const at = Math.min(1, Math.max(0, (clientX - box.left) / Math.max(1, box.width)));
    return Math.round(wave.from + at * (wave.to - wave.from));
  };

  const onPointerDown = (event: PointerEvent<HTMLCanvasElement>) => {
    if (wave === null || wave.to <= wave.from) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const at = frameAt(event.clientX);
    setDragFrom(at);
    selectRetro(null);
  };
  const onPointerMove = (event: PointerEvent<HTMLCanvasElement>) => {
    if (dragFrom === null) return;
    const at = frameAt(event.clientX);
    selectRetro({ from: Math.min(dragFrom, at), to: Math.max(dragFrom, at) });
  };
  const onPointerUp = () => {
    setDragFrom(null);
  };

  // ⛔ Keyboard reachable: the arrows move the choice a second, Shift grows it, Escape clears it.
  const onKeyDown = (event: KeyboardEvent<HTMLCanvasElement>) => {
    if (wave === null || wave.to <= wave.from) return;
    const second = Math.max(1, wave.rate);
    const clamp = (frame: number) => Math.min(wave.to, Math.max(wave.from, frame));
    const current: RetroSelection = selection ?? {
      from: clamp(wave.to - 10 * second),
      to: wave.to,
    };
    let next: RetroSelection | null = current;
    if (event.key === 'Escape' && selection !== null) next = null;
    else if (event.key === 'ArrowLeft' && event.shiftKey)
      next = { from: clamp(current.from - second), to: current.to };
    else if (event.key === 'ArrowRight' && event.shiftKey)
      next = { from: Math.min(current.to - 1, current.from + second), to: current.to };
    else if (event.key === 'ArrowLeft') {
      const step = Math.min(second, current.from - wave.from);
      next = { from: current.from - step, to: current.to - step };
    } else if (event.key === 'ArrowRight') {
      const step = Math.min(second, wave.to - current.to);
      next = { from: current.from + step, to: current.to + step };
    } else return;
    event.preventDefault();
    event.stopPropagation();
    selectRetro(next);
  };

  const chosen =
    selection !== null && status.rate > 0
      ? clock((selection.to - selection.from) / status.rate)
      : null;
  return (
    <div className="wavelyne-retro-wave-well">
      <canvas
        ref={canvas}
        width={COLUMNS}
        height={96}
        className="wavelyne-retro-wave"
        role="img"
        tabIndex={0}
        aria-label={t('retro.waveform')}
        aria-describedby={hintId}
        data-hint={t('retro.waveformHint')}
        data-testid="retro-wave"
        data-selection={selection === null ? '' : `${selection.from}-${selection.to}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onKeyDown={onKeyDown}
      />
      <span id={hintId} className="wavelyne-visually-hidden">
        {t('retro.waveformHint')}
      </span>
      <div className="wavelyne-retro-wave-axis" aria-hidden="true">
        <span>−{clock(status.heldSeconds)}</span>
        {chosen !== null && <span data-testid="retro-chosen">{chosen}</span>}
        <span>0:00</span>
      </div>
    </div>
  );
}

export function RetroRecord() {
  const { t } = useTranslation();
  const open = useRetro((s) => s.open);
  const status = useRetro((s) => s.status);
  const selection = useRetro((s) => s.selection);
  const said = useRetro((s) => s.said);
  const saving = useRetro((s) => s.saving);
  const keys = useModalKeys<HTMLDivElement>(open, closeRetro);
  useModalSound(open);
  if (!open) return null;

  const settings = status?.settings;
  const state = status?.state ?? 'off';
  const held = status !== null && status.heldSeconds > 0;
  const wipesHeld = held ? { hint: t('retro.wipesHeldHint') } : {};
  const capturing = state === 'capturing' || state === 'waiting';
  const rate = status?.rate !== undefined && status.rate > 0 ? status.rate : 48_000;
  const lanes = settings?.stereo === false ? 1 : 2;
  const costOf = (seconds: number) =>
    memory(seconds * rate * lanes * BYTES[settings?.format ?? 'i24']);
  const silent =
    capturing &&
    status !== null &&
    !status.noInput &&
    status.channels > 0 &&
    status.silentMs >= SILENT_MS;
  const footswitch = settings?.footswitch ?? null;
  const footswitchValue = footswitch === null ? 'off' : footswitch === 64 ? 'sustain' : 'learned';
  const inputs = status?.inputChannels ?? 0;
  const inputChoices: { value: string; label: string }[] = [];
  for (let first = 0; first < inputs; first += 1) {
    if (first + 1 < inputs) {
      inputChoices.push({
        value: `pair-${first}`,
        label: t('retro.inputPair', { first: first + 1, second: first + 2 }),
      });
    }
    inputChoices.push({ value: `one-${first}`, label: t('retro.inputOne', { first: first + 1 }) });
  }
  const inputValue =
    settings === undefined ? '' : `${settings.stereo ? 'pair' : 'one'}-${settings.firstLane}`;
  if (inputChoices.length === 0)
    inputChoices.push({ value: inputValue, label: t('retro.inputNone') });
  const last = status?.lastSaved ?? null;
  const chord = chordFor(RETRO_KEY);

  const save = () => {
    if (selection !== null) {
      void saveRetro({ range: 'selection', from: selection.from, to: selection.to });
    } else {
      void saveRetro({ range: 'key' });
    }
  };

  return (
    <div className="wavelyne-modal-scrim" data-testid="retro-record">
      <div
        ref={keys.ref}
        className="wavelyne-modal wavelyne-retro"
        role="dialog"
        aria-modal="true"
        aria-label={t('retro.title')}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('retro.title')}</h2>
          <LedWord state={ledOf(status)} testId="retro-state">
            {t(STATE_KEYS[state])}
          </LedWord>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          <IconButton
            label={t('retro.close')}
            glyph="cancel"
            size="sm"
            testId="retro-close"
            onClick={closeRetro}
          />
        </header>

        {/* ⛔ The promise, always on screen (TASK-482). */}
        <p className="wavelyne-retro-privacy" data-testid="retro-privacy">
          {t('retro.privacy')}
        </p>

        {settings !== undefined && !settings.consented ? (
          <section className="wavelyne-retro-consent" data-testid="retro-consent">
            <h3 className="wavelyne-retro-consent-title">{t('retro.consent.title')}</h3>
            <p>{t('retro.consent.body')}</p>
            <HardButton primary data-testid="retro-allow" onClick={() => void consentRetro()}>
              {t('retro.consent.allow')}
            </HardButton>
          </section>
        ) : (
          <>
            <div className="wavelyne-retro-row">
              <IconToggle
                label={t('retro.capture')}
                description={t('retro.captureHint')}
                glyph="mic"
                on={capturing}
                testId="retro-capture"
                onChange={(on) => void setCapture(on)}
              />
              <IconButton
                label={t('retro.wipe')}
                description={t('retro.wipeHint')}
                glyph="trash"
                disabled={state === 'off'}
                disabledReason={t('retro.saveDisabled')}
                testId="retro-wipe"
                onClick={() => void wipeRetro()}
              />
              <Display
                label={t('retro.readouts')}
                testId="retro-readouts"
                readouts={[
                  {
                    label: t('retro.held'),
                    value: clock(status?.heldSeconds ?? 0),
                    testId: 'retro-held',
                  },
                  {
                    label: t('retro.ram'),
                    value: memory(status?.ramBytes ?? 0),
                    testId: 'retro-ram',
                  },
                  {
                    label: t('retro.level'),
                    value:
                      status?.levelDb === null || status?.levelDb === undefined
                        ? '−∞'
                        : status.levelDb.toFixed(1),
                    testId: 'retro-level',
                  },
                  {
                    label: t('retro.gate'),
                    value: (status?.thresholdDb ?? -61).toFixed(1),
                    testId: 'retro-gate',
                  },
                ]}
              />
            </div>

            {status !== null && <Waveform status={status} />}

            {status?.noInput === true && (
              <p className="wavelyne-retro-note" data-testid="retro-no-input">
                {t('retro.noInput')}
              </p>
            )}
            <p className="wavelyne-retro-note" aria-live="polite" data-testid="retro-silent">
              {silent && t(SILENT_KEYS[systemOf(navigator.userAgent)])}
            </p>

            <div className="wavelyne-retro-save">
              <Segmented<RetroDestination>
                label={t('retro.destination')}
                showLabel
                value={settings?.destination ?? 'clip'}
                options={[
                  { value: 'clip', label: t('retro.destinationClip') },
                  { value: 'wav', label: t('retro.destinationWav') },
                ]}
                testId="retro-destination"
                onChange={(destination) => void changeRetro({ destination })}
              />
              <HardButton
                primary
                data-testid="retro-save"
                disabled={!held || saving}
                aria-keyshortcuts={chord}
                title={formatChord(chord)}
                onClick={save}
              >
                {selection !== null ? t('retro.saveSelection') : t('retro.save')}
              </HardButton>
              {!held && <span className="wavelyne-retro-why">{t('retro.saveDisabled')}</span>}
            </div>

            {(said !== null || last !== null) && (
              <p className="wavelyne-retro-toast" role="status" data-testid="retro-said">
                {said ?? (last !== null ? savedSaying(last) : '')}
              </p>
            )}

            <Group label={t('retro.options')}>
              <div className="wavelyne-retro-options">
                <Dropdown<string>
                  label={t('retro.length')}
                  hint={t('retro.lengthHint')}
                  value={String(settings?.seconds ?? 300)}
                  options={LENGTHS.map((seconds) => ({
                    value: String(seconds),
                    label: clock(seconds),
                    detail: costOf(seconds),
                  }))}
                  testId="retro-length"
                  onChange={(seconds) => void changeRetro({ seconds: Number(seconds) })}
                />
                {/* ⛔ C8 (488.2): a new format or input starts the buffer again
                    (`retro.rs`' `set()`), so while something is held each says so, as the
                    length's hint does. */}
                <Segmented<RetroFormat>
                  label={t('retro.format')}
                  {...wipesHeld}
                  showLabel
                  value={settings?.format ?? 'i24'}
                  options={[
                    { value: 'f32', label: t('retro.formatF32') },
                    { value: 'i24', label: t('retro.formatI24') },
                    { value: 'i16', label: t('retro.formatI16') },
                  ]}
                  testId="retro-format"
                  onChange={(format) => void changeRetro({ format })}
                />
                <Segmented<RetroMode>
                  label={t('retro.mode')}
                  showLabel
                  value={settings?.mode ?? 'always'}
                  options={[
                    { value: 'always', label: t('retro.modeAlways') },
                    { value: 'playing', label: t('retro.modePlaying') },
                    { value: 'armed', label: t('retro.modeArmed') },
                  ]}
                  testId="retro-mode"
                  onChange={(mode) => void changeRetro({ mode })}
                />
                <Dropdown<string>
                  label={t('retro.input')}
                  {...wipesHeld}
                  value={inputValue}
                  options={inputChoices}
                  disabled={inputs === 0}
                  disabledReason={t('retro.noInput')}
                  testId="retro-input"
                  onChange={(choice) => {
                    const [kind, first] = choice.split('-');
                    void changeRetro({ stereo: kind === 'pair', firstLane: Number(first) });
                  }}
                />
                <Dropdown<string>
                  label={t('retro.keySaves')}
                  value={String(settings?.keySaves ?? 0)}
                  options={KEY_SAVES.map((seconds) => ({
                    value: String(seconds),
                    label:
                      seconds === 0
                        ? t('retro.keySavesAll')
                        : t('retro.keySavesLast', { clock: clock(seconds) }),
                  }))}
                  testId="retro-key-saves"
                  onChange={(seconds) => void changeRetro({ keySaves: Number(seconds) })}
                />
                <IconToggle
                  label={t('retro.skipSilence')}
                  description={t('retro.skipSilenceHint')}
                  glyph="silence"
                  on={settings?.skipSilence ?? false}
                  testId="retro-skip-silence"
                  onChange={(skipSilence) => void changeRetro({ skipSilence })}
                />
                <IconButton
                  label={
                    status?.calibrating === true ? t('retro.calibrating') : t('retro.calibrate')
                  }
                  description={t('retro.calibrateHint')}
                  glyph="refresh"
                  disabled={!capturing || status?.calibrating === true}
                  disabledReason={t('retro.saveDisabled')}
                  testId="retro-calibrate"
                  onClick={() => void calibrateRetro()}
                />
                <Dropdown<string>
                  label={t('retro.footswitch')}
                  value={footswitchValue}
                  options={[
                    { value: 'off', label: t('retro.footswitchOff') },
                    { value: 'sustain', label: t('retro.footswitchSustain') },
                    ...(footswitch !== null && footswitch !== 64
                      ? [
                          {
                            value: 'learned',
                            label: t('retro.footswitchLearned', { cc: footswitch }),
                          },
                        ]
                      : []),
                  ]}
                  testId="retro-footswitch"
                  onChange={(choice) =>
                    void changeRetro({
                      footswitch: choice === 'sustain' ? 64 : choice === 'off' ? null : footswitch,
                    })
                  }
                />
                <IconToggle
                  label={status?.learning === true ? t('retro.learning') : t('retro.learn')}
                  description={t('retro.learnHint')}
                  glyph="link"
                  on={status?.learning === true}
                  testId="retro-learn"
                  onChange={(on) => void learnFootswitch(on)}
                />
              </div>
            </Group>
          </>
        )}
      </div>
    </div>
  );
}
