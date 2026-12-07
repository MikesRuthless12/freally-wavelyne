/**
 * Settings → Export — TASK-097A.
 *
 * ⛔ **`wavelyne_audio::export` builds the encoder; this is where a producer
 * chooses what it does.** The section holds the **defaults** a bounce starts
 * from; the export dialog can override any of them for one bounce.
 *
 * ⛔⛔ **EVERY LIST HERE COMES FROM RUST, AND NONE IS TYPED TWICE.**
 * ▶ TASK-097A: the rates are *"the same list
 * `wavelyne-audio::device::PREFERRED_RATES` already names, from that one place
 * rather than typed a second time here."* ⚠ A picker with its own copy will
 * offer a rate the engine refuses — and the failure arrives at the *end of a
 * bounce* rather than in the menu.
 *
 * ⚠ **The same argument covers the formats and the depths.** `Format::ALL` and
 * `Depth::ALL` are the encoder's own; `export_options` only carries them
 * across.
 *
 * ⚠ **Per machine, like every other preference.** Where somebody's bounces go
 * is a fact about their disk, not about the song.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackendResult } from '../../lib/backend';
import { useExportOptions, refreshExportOptions } from '../../state/exporting';
import { usePreferences } from '../../state/preferences';
import { usePreferenceDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { NumberField } from '../controls/NumberField';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

/** The tail's range, in seconds — what the field has always declared. */
const TAIL_MIN = 0;
const TAIL_MAX = 30;

export function ExportSection() {
  const { t } = useTranslation();
  const options = useExportOptions((store) => store.options);
  // ⛔ Staged, written by Apply or OK (the owner, 2026-11-17).
  const [settings, setSettings] = usePreferenceDraft('export', 'export');
  const live = usePreferences((state) => state.export);
  useRestoreDefaults('export', ['export']);

  // ⛔ **Asked for once.** The lists are compiled in and cannot change while
  // the application runs.
  useEffect(() => {
    void refreshExportOptions();
  }, []);

  const set = (patch: Partial<typeof settings>) => {
    setSettings({ ...settings, ...patch });
  };

  /** Why the last folder chosen was refused (not on this computer), or `null`. */
  const [refused, setRefused] = useState<string | null>(null);

  /**
   * ⛔ The system's own picker, in Rust, which stores the folder itself (S-8). It acts at once, as
   * Settings' other actions do; a cancelled picker changes nothing.
   */
  const chooseFolder = async () => {
    const { value, error } = await callBackendResult<string | null>('export_folder_choose');
    if (error !== undefined) {
      setRefused(error);
      return;
    }
    if (typeof value !== 'string') return;
    setRefused(null);
    // ⚠ Rust has stored it. The saved preferences take it as they are (the latest, not this
    // render's: the picker was open meanwhile), and a change staged in this panel takes it too,
    // so Apply never sends the old folder back.
    usePreferences.setState({ export: { ...usePreferences.getState().export, folder: value } });
    if (settings !== live) setSettings({ ...settings, folder: value });
  };

  const chosen = options.formats.find((row) => row.token === settings.format);
  /**
   * ⛔⛔ **DITHER APPLIES ONLY WHEN BITS ARE BEING THROWN AWAY.**
   *
   * ⚠ TASK-097A asks for *"the note that it applies only when reducing
   * depth"*. It is a **disabled control** as well as a note, because a
   * checkbox that can be ticked and does nothing is worse than one that says
   * why it cannot: going to 32-bit float discards nothing, so dither there
   * adds noise and removes nothing.
   *
   * ⛔ **Rust's answer, per format** — `FormatRow::ditherDepths`. ▶ This said
   * "not at 32" for every format, and FLAC asked for float is written at 24
   * bits: bits ARE thrown away there, and the switch was disabled over the one
   * case the encoder had been written to dither (review item 16, 2026-09-25).
   * ⚠ Before the list has arrived, the old rule.
   */
  const ditherApplies =
    chosen === undefined ? settings.depth !== 32 : chosen.ditherDepths.includes(settings.depth);
  /**
   * ⛔ **THE RATE THIS FORMAT WILL ACTUALLY BE WRITTEN AT**, when it is lower
   * than the one chosen — `FormatRow::maxRate`. ▶ MP3 stops at 48 kHz, and a
   * 96 kHz MP3 export rendered the whole song and then failed at the encoder.
   * It is rendered at 48 kHz now, and the panel says so before the bounce
   * rather than leaving the file's header to say it after.
   */
  const maxRate = chosen?.maxRate ?? null;
  const cappedAt = maxRate !== null && settings.sampleRate > maxRate ? maxRate : null;

  return (
    <div className="wavelyne-settings-group">
      {/* ── Format ─────────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-format">
            {t('export.format')}
          </label>
          <span className="wavelyne-field-description">{t('export.formatDescription')}</span>
        </span>
        {/* ⛔ SB9: `wavelyne-select`, or it renders as the platform's bare
            default beside every styled picker in Settings. ⚠ Not `Selector`:
            this list needs a DISABLED option with a reason, which `Selector`
            cannot draw. */}
        <select
          id="export-format"
          data-testid="export-format"
          className="wavelyne-select"
          value={settings.format}
          onChange={(event) => {
            set({ format: event.target.value });
          }}
        >
          {options.formats.map((row) => (
            <option
              key={row.token}
              value={row.token}
              /* ⛔ **Shown DISABLED with a reason, never omitted.** A producer
                 who cannot find a format they know exists concludes the
                 product cannot do it, and stops looking. */
              disabled={!row.available}
            >
              {row.token.toUpperCase()}
              {row.available ? '' : ` — ${t('export.notBuilt')}`}
            </option>
          ))}
        </select>
      </div>

      {/* ── Sample rate ────────────────────────────────────────────── */}
      {/* ⛔ SB9: the product's `Selector`, not a bare `<select>`. */}
      <Selector
        label={t('export.sampleRate')}
        value={String(settings.sampleRate)}
        options={options.rates.map((rate) => ({
          value: String(rate),
          // ⚠ Grouped for reading — `48 000`, not `48000`.
          label: `${rate.toLocaleString()} Hz`,
        }))}
        onChange={(rate) => {
          set({ sampleRate: Number(rate) });
        }}
        testId="export-rate"
      />
      {cappedAt !== null ? (
        <p className="wavelyne-field-description" data-testid="export-rate-note">
          {t('export.rateCapped', {
            format: settings.format.toUpperCase(),
            rate: cappedAt.toLocaleString(),
          })}
        </p>
      ) : null}

      {/* ── Bit depth ──────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-depth">
            {t('export.depth')}
          </label>
          {chosen !== undefined && !chosen.lossless ? (
            /* ⚠ **A lossy format has no bit depth**, and saying so is better
               than a control that silently does nothing. */
            <span className="wavelyne-field-description" data-testid="export-depth-note">
              {t('export.depthLossy')}
            </span>
          ) : null}
        </span>
        {/* ⛔ SB9: styled like every other picker. ⚠ Not `Selector`: its note
            appears only for a lossy format and carries its own test id. */}
        <select
          id="export-depth"
          data-testid="export-depth"
          className="wavelyne-select"
          value={settings.depth}
          disabled={chosen !== undefined && !chosen.lossless}
          onChange={(event) => {
            set({ depth: Number(event.target.value) });
          }}
        >
          {options.depths.map((depth) => (
            <option key={depth} value={depth}>
              {depth === 32 ? t('export.float32') : t('export.bits', { bits: depth })}
            </option>
          ))}
        </select>
      </div>

      {/* ── Dither ─────────────────────────────────────────────────── */}
      {/* ⛔ SB9: a switch, like every other on/off setting — a lone checkbox
          here was the one bare control in the section. */}
      <Toggle
        label={t('export.dither')}
        checked={settings.dither && ditherApplies}
        disabled={!ditherApplies}
        onChange={(dither) => {
          set({ dither });
        }}
        testId="export-dither"
      />
      <p className="wavelyne-field-description" data-testid="export-dither-note">
        {t('export.ditherDescription')}
      </p>

      {/* ── What to write ──────────────────────────────────────────── */}
      <fieldset className="wavelyne-field-row" data-testid="export-writes">
        <legend className="wavelyne-kit-eng">{t('export.writes')}</legend>
        {(['master', 'stems', 'midi'] as const).map((what) => (
          <label key={what} className="wavelyne-field-inline">
            <input
              type="checkbox"
              data-testid={`export-write-${what}`}
              checked={settings.writes[what]}
              onChange={(event) => {
                set({ writes: { ...settings.writes, [what]: event.target.checked } });
              }}
            />
            {t(`export.write.${what}`)}
          </label>
        ))}
        {/* ⛔ **A bounce that writes nothing is a button that runs and produces
            nothing.** Said before it starts rather than after. */}
        {!settings.writes.master && !settings.writes.stems && !settings.writes.midi ? (
          <span className="wavelyne-field-warning" role="alert" data-testid="export-writes-nothing">
            {t('export.writesNothing')}
          </span>
        ) : null}
      </fieldset>

      {/* ── Stem naming ────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-pattern">
            {t('export.stemPattern')}
          </label>
          <span className="wavelyne-field-description">{t('export.stemPatternHint')}</span>
        </span>
        <input
          id="export-pattern"
          type="text"
          data-testid="export-pattern"
          value={settings.stemPattern}
          onChange={(event) => {
            set({ stemPattern: event.target.value });
          }}
        />
      </div>

      {/* ── Folder ─────────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-folder">
            {t('export.folder')}
          </label>
          {/* ⚠ Empty means *ask each time*, which is the honest default: this
              product has no opinion about where somebody's bounces live. */}
          <span className="wavelyne-field-description">{t('export.folderDescription')}</span>
        </span>
        {/* ⛔⛔ S-8 (Gemini's review, 2026-12-01): **only the operating system's own picker says
            where exports go.** This was a text field, so any script in the page could point every
            export at a folder nobody chose, or at a network share whose asking hands over the
            producer's NetNTLMv2 hash. Rust writes the folder the picker answered
            (`export_folder_choose`) and keeps any other a page sends out
            (`window::merge_preferences`); *Ask each time* is the one value a page may set. */}
        <span className="wavelyne-export-folder">
          <output id="export-folder" data-testid="export-folder" title={settings.folder}>
            {settings.folder === '' ? t('export.folderAsk') : settings.folder}
          </output>
          <button
            type="button"
            className="wavelyne-textbutton"
            data-testid="export-folder-choose"
            onClick={() => {
              void chooseFolder();
            }}
          >
            {t('export.folderChoose')}
          </button>
          <button
            type="button"
            className="wavelyne-textbutton"
            data-testid="export-folder-ask"
            disabled={settings.folder === ''}
            onClick={() => {
              setRefused(null);
              set({ folder: '' });
            }}
          >
            {t('export.folderAsk')}
          </button>
        </span>
      </div>
      {refused !== null ? (
        <span className="wavelyne-field-warning" role="alert" data-testid="export-folder-refused">
          {refused}
        </span>
      ) : null}

      {/* ── Normalise ──────────────────────────────────────────────── */}
      <Toggle
        label={t('export.normalise')}
        checked={settings.normalise}
        onChange={(normalise) => {
          set({ normalise });
        }}
        testId="export-normalise"
      />

      {/* ── Tail ───────────────────────────────────────────────────── */}
      {/* ⛔ **The setting whose absence truncates every bounce.** A reverb over
          the last chord is part of the music; a bounce that stops at the final
          note cuts it dead, and it reads as a broken file.

          ⛔⛔ **SB9 — AND IT USED TO DO EXACTLY THAT, ON EVERY CLEAR.** A bare
          input committed `Number(value)` per keystroke: clearing the field to
          type a new tail saved **0**, and nothing clamped, so `99` was stored
          past the field's own `max`. `NumberField` commits on blur or Enter,
          clamps, and puts an empty field back to what it was. */}
      <NumberField
        label={t('export.tail')}
        description={t('export.tailDescription')}
        value={settings.tailSeconds}
        min={TAIL_MIN}
        max={TAIL_MAX}
        step={0.5}
        onChange={(tailSeconds) => {
          set({ tailSeconds });
        }}
        testId="export-tail"
      />
    </div>
  );
}
