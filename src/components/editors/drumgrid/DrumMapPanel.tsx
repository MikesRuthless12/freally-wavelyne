/**
 * ⛔⛔ **The Drum Map** — TASK-380B (Freally Handscore's FR-152, its
 * `DrumMap.tsx`, in Wavelyne's kit): *"the end user setup which rows of the
 * actual MIDI patterns do what for drums"*.
 *
 * ⛔ **Non-destructive.** The pattern's notes stay as they came; the track's
 * map says what each row plays, and the one placement rule
 * (`clipwindow::placed_notes`) sounds every note through it — so playback, the
 * export and the stage hear and see the same piece, and switching the map off
 * gives the part back exactly. The layout a part is read by (General MIDI, or
 * Handscore's reading of a DAW's or a drum library's), and a row per note the
 * pattern holds: its hits and the piece it plays, each changeable (marked when
 * it is) and reset to the preset's. Every change is the whole map, one undo
 * step (`setDrumMap`).
 *
 * ⚠ Handscore kept the producer's own maps on the machine (save, load,
 * delete); they are not carried here yet. A drum MIDI file is imported the
 * way any MIDI file is, onto a track.
 */
import { useTranslation } from 'react-i18next';

import type { DrumMap } from '../../../bindings/DrumMap';
import type { DrumMapPreset } from '../../../bindings/DrumMapPreset';
import type { EditorDrumMap } from '../../../bindings/EditorDrumMap';
import { edit as editorEdit } from '../../../state/editor';

import { Selector } from '../../controls/Selector';
import { Toggle } from '../../controls/Toggle';
import { PIECES, PRESET_NAMES, keyOf, mapWith, targetOf } from './drummap';

export function DrumMapPanel({ track, view }: { track: string; view: EditorDrumMap }) {
  const { t } = useTranslation('score');
  const send = (map: DrumMap | null): void => {
    void editorEdit({ do: 'setDrumMap', track, map });
  };
  const gmName = (note: number): string =>
    t(`score:drums.map.gm.${note}`, { defaultValue: t('drums.map.noteN', { note }) });
  const targetName = (key: string): string =>
    key === 'notOnKit' || key === 'bassline'
      ? t(`score:drums.map.target.${key}`)
      : t(`score:drums.map.piece.${key}`);

  return (
    <section
      className="wavelyne-drum-map"
      aria-label={t('drums.map.title')}
      data-testid="drum-map"
    >
      <div className="wavelyne-drum-map-head">
        {/* ⛔ On or off: off, every note plays its own pitch, as it came. */}
        <Toggle
          label={t('drums.map.title')}
          checked={view.on}
          onChange={(on) => send(on ? mapWith(view, {}) : null)}
          testId="drum-map-on"
        />
        <Selector
          label={t('drums.map.preset')}
          value={view.preset}
          options={(Object.keys(PRESET_NAMES) as DrumMapPreset[]).map((preset) => ({
            value: preset,
            label: PRESET_NAMES[preset],
          }))}
          onChange={(preset) => send(mapWith(view, { preset }))}
          testId="drum-map-preset"
        />
      </div>
      <table className="wavelyne-drum-map-rows" data-testid="drum-map-rows">
        <thead>
          <tr>
            <th scope="col">{t('drums.map.note')}</th>
            <th scope="col">{t('drums.map.hits')}</th>
            <th scope="col">{t('drums.map.plays')}</th>
            <th scope="col">
              <span className="wavelyne-visually-hidden">{t('drums.map.resetColumn')}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {view.rows.map((row) => (
            <tr
              key={row.note}
              data-changed={row.changed ? 'true' : 'false'}
              data-testid={`drum-map-row-${row.note}`}
            >
              <th scope="row" className="wavelyne-drum-map-note">
                <span className="wavelyne-drum-map-number">{row.note}</span>
                {gmName(row.note)}
              </th>
              <td className="wavelyne-drum-map-count">{row.hits}</td>
              <td>
                <select
                  className="wavelyne-drum-map-select"
                  value={keyOf(row.target)}
                  aria-label={t('drums.map.playsRow', { note: row.note, name: gmName(row.note) })}
                  data-testid={`drum-map-target-${row.note}`}
                  onChange={(event) =>
                    send(mapWith(view, { row: [row.note, targetOf(event.target.value)] }))
                  }
                >
                  {PIECES.map((piece) => (
                    <option key={piece} value={piece}>
                      {targetName(piece)}
                    </option>
                  ))}
                  <option value="notOnKit">{targetName('notOnKit')}</option>
                  <option value="bassline">{targetName('bassline')}</option>
                </select>
                {row.changed && (
                  <span className="wavelyne-drum-map-changed">{t('drums.map.changed')}</span>
                )}
              </td>
              <td>
                <button
                  type="button"
                  className="wavelyne-drum-map-reset"
                  disabled={!row.changed}
                  aria-label={t('drums.map.resetRow', { note: row.note })}
                  title={t('drums.map.resetRow', { note: row.note })}
                  data-testid={`drum-map-reset-${row.note}`}
                  onClick={() => send(mapWith(view, { row: [row.note, null] }))}
                >
                  ↺
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
