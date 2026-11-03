/**
 * ⛔⛔ **THE "+" KEY AT THE BOTTOM LEFT** — TASK-398C (owner, 2026-10-31: *"the
 * same way to add patterns with the "+" button on the bottom left"*; 2026-11-02:
 * *the "+" makes a NEW MIDI track with the instrument chosen in the browser (it
 * appears in the arrangement and the mixer like any track) and gives it a row
 * in the open pattern, all as one undo step*).
 *
 * ▶ The key opens a chooser under it:
 * - **A new instrument row** — the instrument browser's own shelves (the
 *   factory's instruments, the producer's stars and the scanned instrument
 *   plugins, read through `browser_place` exactly as the Explorer reads them),
 *   searched by name. Choosing one is `pattern_rack_new_row`: the track, its
 *   instrument, its row and its part, ONE operation (`patternrack::new_row`).
 * - **A track already in the song** that is not a row yet — the old *Add a
 *   row* list, kept, since a row can still be any track.
 *
 * ⚠ **A list, not a second browser**: no audition, no folders, no stars to
 * set — those are the Explorer's (§ 8.13), and a track picked here can have
 * its instrument changed there as any track's can. ⚠ Escape closes it and
 * gives the focus back to the key; a click outside closes it.
 *
 * ⛔ Similar, never the same (THE MERGE, rule 1): FL's "+" and its instrument
 * list, drawn in the Freally kit.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { DeviceRow } from '../../bindings/DeviceRow';
import type { PatternRackNewRow } from '../../bindings/PatternRackNewRow';
import type { PatternRackTrack } from '../../bindings/PatternRackTrack';
import { callBackend, callBackendResult } from '../../lib/backend';
import { MAX_TRACK_NAME_LEN, selectStrip } from '../../state/mixer';
import { editPatternRack, refreshPatternRack, usePatternRack } from '../../state/patternrack';
import { absorb } from '../../state/seam';

/** ⚠ The most instruments the list draws at once; typing narrows the rest. */
const SHOWN_INSTRUMENTS = 60;

/** ⛔ The shelves an instrument is chosen from — the browser's, for a MIDI lane. */
const SHELVES = ['instruments', 'starred', 'plugins'] as const;

/** Where a new row's refusal is shown: the rack's. */
function refuseNewRow(problem: string | undefined): void {
  usePatternRack.setState({ problem });
}

/**
 * ⚠ **Each new row's place in line, and the newest that decided the refusal** —
 * `state/commit.ts`'s rule (a refusal stands until a gesture SENT AFTER it
 * lands), kept here because this answer carries the seam beside the new track
 * rather than being one.
 */
let sent = 0;
let decided = 0;

/** ⛔ Every instrument the browser lists for a MIDI lane, each once. */
async function readInstruments(): Promise<DeviceRow[]> {
  const shelves = await Promise.all(
    SHELVES.map((place) => callBackend<DeviceRow[]>('browser_place', { place, lane: 'midi' })),
  );
  const seen = new Set<string>();
  const found: DeviceRow[] = [];
  for (const row of shelves.flat()) {
    if (row === undefined || row.domain !== 'instrument' || seen.has(row.typeId)) continue;
    seen.add(row.typeId);
    found.push(row);
  }
  return found;
}

/**
 * ⛔⛔ **A NEW TRACK WITH THIS INSTRUMENT, AS A ROW OF `pattern`** — one undo
 * step. ⛔ The answer names the track it made (`PatternRackNewRow`) beside the
 * seam, and that track is selected, so the mixer, the arrangement and the
 * Explorer land on it (`selectStrip` crosses windows) — never guessed from the
 * difference between two lists of tracks (M4's `/simplify`).
 */
async function newInstrumentRow(pattern: string, instrument: DeviceRow): Promise<boolean> {
  const place = ++sent;
  // ⛔ Cut by characters (398.2 T5): `slice` counts UTF-16 units, and a cut inside an emoji left a
  // lone surrogate the IPC refuses.
  const name = [...instrument.name].slice(0, MAX_TRACK_NAME_LEN).join('');
  const { value, error } = await callBackendResult<PatternRackNewRow | null>(
    'pattern_rack_new_row',
    { pattern, name, uid: instrument.typeId },
  );
  const newest = place > decided;
  if (error !== undefined) {
    if (newest) {
      decided = place;
      refuseNewRow(error);
    }
    return false;
  }
  // ⚠ No backend (`vite dev`): nothing left the page, nothing to land.
  if (value === undefined || value === null) return false;
  if (newest) {
    decided = place;
    refuseNewRow(undefined);
  }
  absorb(value.seam);
  await refreshPatternRack();
  selectStrip(value.track);
  return true;
}

export function RackAddKey({
  pattern,
  spare,
  disabled,
}: {
  readonly pattern: string;
  readonly spare: readonly PatternRackTrack[];
  readonly disabled: boolean;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [instruments, setInstruments] = useState<readonly DeviceRow[] | null>(null);
  const key = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);

  // ⚠ Read when opened, every time: the stars and the scanned plugins move.
  useEffect(() => {
    if (!open) return;
    let live = true;
    setInstruments(null);
    void readInstruments().then((found) => {
      if (live) setInstruments(found);
    });
    return () => {
      live = false;
    };
  }, [open]);

  // ⚠ A click outside the chooser closes it.
  useEffect(() => {
    if (!open) return;
    const away = (event: PointerEvent): void => {
      const target = event.target;
      if (
        target instanceof Node &&
        (box.current?.contains(target) || key.current?.contains(target))
      )
        return;
      setOpen(false);
    };
    window.addEventListener('pointerdown', away);
    return () => {
      window.removeEventListener('pointerdown', away);
    };
  }, [open]);

  const matches = useMemo(() => {
    const wanted = query.trim().toLocaleLowerCase();
    return (instruments ?? []).filter(
      (one) =>
        wanted === '' ||
        one.name.toLocaleLowerCase().includes(wanted) ||
        one.family.toLocaleLowerCase().includes(wanted),
    );
  }, [instruments, query]);

  const close = (): void => {
    setOpen(false);
    setQuery('');
    key.current?.focus();
  };

  return (
    <div className="wavelyne-pattern-plus-wrap">
      <button
        ref={key}
        type="button"
        className="wavelyne-pattern-plus"
        data-testid="pattern-plus"
        aria-label={t('patterns.addRow')}
        title={t('patterns.addRow')}
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => {
          if (open) close();
          else setOpen(true);
        }}
      >
        +
      </button>
      {open && (
        <div
          ref={box}
          className="wavelyne-pattern-plus-box"
          role="dialog"
          aria-label={t('patterns.addRow')}
          data-testid="pattern-plus-box"
          onKeyDown={(event) => {
            // ⚠ Stopped: bare keys are the transport's, and a list being
            // searched must not start playback.
            event.stopPropagation();
            if (event.key === 'Escape') close();
          }}
        >
          <p className="wavelyne-pattern-plus-head">{t('patterns.newRow')}</p>
          <input
            className="wavelyne-combobox-field"
            type="search"
            aria-label={t('patterns.searchInstruments')}
            placeholder={t('patterns.searchInstruments')}
            data-testid="pattern-plus-search"
            value={query}
            autoFocus
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
          {instruments === null ? (
            <p className="wavelyne-pattern-plus-note" aria-live="polite">
              {t('patterns.readingInstruments')}
            </p>
          ) : matches.length === 0 ? (
            <p className="wavelyne-pattern-plus-note" aria-live="polite">
              {t('patterns.noInstruments')}
            </p>
          ) : (
            <ul className="wavelyne-pattern-plus-list" data-testid="pattern-plus-instruments">
              {matches.slice(0, SHOWN_INSTRUMENTS).map((one) => (
                <li key={one.typeId}>
                  <button
                    type="button"
                    className="wavelyne-combobox-option"
                    data-testid={`pattern-plus-instrument-${one.typeId}`}
                    onClick={() => {
                      close();
                      void newInstrumentRow(pattern, one);
                    }}
                  >
                    <span>{one.name}</span>
                    <span className="wavelyne-pattern-plus-family">{one.family}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {matches.length > SHOWN_INSTRUMENTS && (
            <p className="wavelyne-pattern-plus-note">
              {t('patterns.moreInstruments', {
                shown: SHOWN_INSTRUMENTS,
                total: matches.length,
              })}
            </p>
          )}

          {spare.length > 0 && (
            <>
              <p className="wavelyne-pattern-plus-head">{t('patterns.existingTracks')}</p>
              <ul className="wavelyne-pattern-plus-list" data-testid="pattern-plus-tracks">
                {spare.map((track) => (
                  <li key={track.id}>
                    <button
                      type="button"
                      className="wavelyne-combobox-option"
                      data-testid={`pattern-plus-track-${track.id}`}
                      onClick={() => {
                        close();
                        void editPatternRack({ kind: 'addRow', pattern, track: track.id });
                      }}
                    >
                      {track.name}
                    </button>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </div>
  );
}
