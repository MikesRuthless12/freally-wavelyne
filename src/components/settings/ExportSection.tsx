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

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { useExportOptions, refreshExportOptions } from '../../state/exporting';
import { usePreferences } from '../../state/preferences';

export function ExportSection() {
  const { t } = useTranslation();
  const options = useExportOptions((store) => store.options);
  const settings = usePreferences((state) => state.export);
  const update = usePreferences((state) => state.update);

  // ⛔ **Asked for once.** The lists are compiled in and cannot change while
  // the application runs.
  useEffect(() => {
    void refreshExportOptions();
  }, []);

  const set = (patch: Partial<typeof settings>) => {
    update({ export: { ...settings, ...patch } });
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
   */
  const ditherApplies = (chosen?.lossless ?? true) && settings.depth !== 32;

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
        <select
          id="export-format"
          data-testid="export-format"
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
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-rate">
            {t('export.sampleRate')}
          </label>
        </span>
        <select
          id="export-rate"
          data-testid="export-rate"
          value={settings.sampleRate}
          onChange={(event) => {
            set({ sampleRate: Number(event.target.value) });
          }}
        >
          {options.rates.map((rate) => (
            <option key={rate} value={rate}>
              {/* ⚠ Grouped for reading — `48 000`, not `48000`. */}
              {rate.toLocaleString()} Hz
            </option>
          ))}
        </select>
      </div>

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
        <select
          id="export-depth"
          data-testid="export-depth"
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
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-dither">
            {t('export.dither')}
          </label>
          <span className="wavelyne-field-description" data-testid="export-dither-note">
            {t('export.ditherDescription')}
          </span>
        </span>
        <input
          id="export-dither"
          type="checkbox"
          data-testid="export-dither"
          checked={settings.dither && ditherApplies}
          disabled={!ditherApplies}
          onChange={(event) => {
            set({ dither: event.target.checked });
          }}
        />
      </div>

      {/* ── What to write ──────────────────────────────────────────── */}
      <fieldset className="wavelyne-field-row" data-testid="export-writes">
        <legend className="wavelyne-field-label">{t('export.writes')}</legend>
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
          <span
            className="wavelyne-field-warning"
            role="alert"
            data-testid="export-writes-nothing"
          >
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
        <input
          id="export-folder"
          type="text"
          data-testid="export-folder"
          value={settings.folder}
          placeholder={t('export.folderAsk')}
          onChange={(event) => {
            set({ folder: event.target.value });
          }}
        />
      </div>

      {/* ── Normalise ──────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-normalise">
            {t('export.normalise')}
          </label>
        </span>
        <input
          id="export-normalise"
          type="checkbox"
          data-testid="export-normalise"
          checked={settings.normalise}
          onChange={(event) => {
            set({ normalise: event.target.checked });
          }}
        />
      </div>

      {/* ── Tail ───────────────────────────────────────────────────── */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="export-tail">
            {t('export.tail')}
          </label>
          {/* ⛔ **The setting whose absence truncates every bounce.** A reverb
              over the last chord is part of the music; a bounce that stops at
              the final note cuts it dead, and it reads as a broken file. */}
          <span className="wavelyne-field-description">{t('export.tailDescription')}</span>
        </span>
        <input
          id="export-tail"
          type="number"
          min={0}
          max={30}
          step={0.5}
          data-testid="export-tail"
          value={settings.tailSeconds}
          onChange={(event) => {
            set({ tailSeconds: Number(event.target.value) });
          }}
        />
      </div>
    </div>
  );
}
