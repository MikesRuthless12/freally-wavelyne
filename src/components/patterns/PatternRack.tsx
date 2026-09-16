/**
 * ⛔⛔ **THE PATTERN RACK** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"i need to ensure that we have a pattern
 * piano roll like FL Studio's so that i can create different patterns and use
 * different plugins for each type of pattern/clips on the patterns"*, *"add as
 * many different patterns as you want and rename the rows in your patterns, and
 * add as many rows to each pattern as you want"*, *"you should be able to edit
 * each row in the pattern separately"*, and *"it should be just as detailed as
 * FL Studio or Ableton's editors are"*.
 *
 * # ⛔⛔ CLICKING A ROW OPENS THE EDITOR THAT ALREADY EXISTS
 *
 * ⚠ *"Just as detailed as FL Studio or Ableton's editors"* is an argument **for**
 * reuse, not against it. ▶ The piano roll, the drum grid and the audio editor are
 * already at that depth — reverse, pitch, the waveform, comping, velocity, CC
 * lanes — so a row opens **those**, through the same selection the arrangement
 * uses. ⛔ A second, shallower editor drawn inside this panel would be this
 * codebase's signature defect: a mechanism beside the one that already works.
 *
 * # ⚠ A ROW IS A TRACK, SO THERE IS NO SECOND NAME AND NO SECOND CHAIN
 *
 * ⛔ The row's name and its device count are the **track's**, read from the view
 * rather than stored again — see `wavelyne_app::patternrack`. ▶ *"Different
 * plugins for each row"* is already what a track is; renaming a row renames the
 * track, in every pattern that carries it, which is what a producer means when
 * they rename the row called *Kick*.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';
import { Glyph } from '../glyphs/Glyph';
import { openClip } from '../../state/editor';
import {
  editPatternRack,
  openPattern,
  refreshPatternRack,
  usePatternRack,
} from '../../state/patternrack';

/** The rows of the open pattern, and the tracks that could join it. */
function Rows({ pattern }: { readonly pattern: PatternRackPattern }) {
  const { t } = useTranslation();
  const view = usePatternRack((state) => state.view);
  const tracks = view?.tracks ?? [];
  const spare = tracks.filter((track) => !pattern.rows.some((row) => row.track === track.id));

  return (
    <>
      {pattern.rows.length === 0 ? (
        <p className="wavelyne-region-empty" data-testid="pattern-rows-empty">
          {t('patterns.noRows')}
        </p>
      ) : (
        <ul className="wavelyne-pattern-rows" data-testid="pattern-rows">
          {pattern.rows.map((row, at) => (
            <li
              key={row.track}
              className="wavelyne-pattern-row"
              data-testid={`pattern-row-${row.track}`}
              data-kind={row.kind}
            >
              {/* ⛔⛔ **THE ROW'S NAME IS THE TRACK'S.** Editing it here is
                  editing the track — and it is not editable here at all, because
                  the mixer and the track header already do that and a third
                  field would be a third opinion. */}
              <span className="wavelyne-pattern-row-name">{row.name}</span>

              {/* ⛔ *"Different plugins for each row"*, said as a number. ⚠ Not a
                  badge that has to be interpreted: § 9 forbids meaning that
                  lives only in a shape.

                  ⚠ **A label and a digit, NOT a plural key** — the rule
                  `Roster.tsx` already records: Russian, Polish, Ukrainian and
                  Arabic need a *few* form that i18next would fail to find,
                  rendering the raw key in the middle of the rack. A label and a
                  number is correct in all eighteen and needs no rule. */}
              <span
                className="wavelyne-pattern-row-devices"
                data-testid={`pattern-row-devices-${row.track}`}
              >
                {t('patterns.devices')} <span>{row.devices}</span>
              </span>

              {/* ⛔⛔ **WHAT THIS ROW PLAYS, AND THE CONTROL THAT WAS MISSING.**

                  ⚠ `setRowClip` existed with a binding, a command, validation —
                  and **no caller anywhere**, which is this codebase's signature
                  defect written into the feature meant to demonstrate the
                  opposite. A producer added a row and it said *"Nothing yet"*
                  for ever. ▶ This is the control. */}
              {/* ⛔⛔ **`aria-label`, NOT a visually-hidden <label>.** ▶ A
                  visually-hidden label is a real text node clipped to 1px, and
                  `scaling.spec.ts` measures every element's `scrollWidth`
                  against its `clientWidth` — so it reported *"116px of text in
                  1px"* for the Russian string at 125 % and 150 %, in de, ru, vi
                  and ar. ⚠ The other uses of that class in the product sit on
                  surfaces the sweep never opens, so this was the first one it
                  could see. ▶ `aria-label` carries the same accessible name with
                  no text node to clip. */}
              <select
                className="wavelyne-select"
                aria-label={t('patterns.plays', { name: row.name })}
                id={`pattern-clip-${row.track}`}
                data-testid={`pattern-row-clip-${row.track}`}
                value={row.clip ?? ''}
                onChange={(event) => {
                  const chosen = event.target.value;
                  void editPatternRack({
                    kind: 'setRowClip',
                    pattern: pattern.id,
                    track: row.track,
                    // ⚠ The empty option EMPTIES the row rather than doing
                    // nothing — a producer needs a way back to no material.
                    clip: chosen === '' ? null : chosen,
                  });
                }}
              >
                <option value="">{t('patterns.rowEmpty')}</option>
                {row.choices.map((choice) => (
                  <option key={choice.id} value={choice.id}>
                    {choice.name}
                  </option>
                ))}
              </select>

              {/* ⛔ **Opens the editor that ALREADY EXISTS** — see the header.
                  ⚠ Disabled with nothing in the row: there is no material to
                  open, and a button that does nothing is worse than one that is
                  not offered. */}
              <button
                type="button"
                className="wavelyne-button"
                disabled={row.clip === null}
                data-testid={`pattern-row-open-${row.track}`}
                aria-label={t('patterns.openRow', { name: row.name })}
                onClick={() => {
                  if (row.clip !== null) void openClip(row.clip);
                }}
              >
                {t('patterns.edit')}
              </button>

              <button
                type="button"
                className="wavelyne-roll-button"
                data-testid={`pattern-row-up-${row.track}`}
                disabled={at === 0}
                aria-label={t('patterns.moveUp', { name: row.name })}
                onClick={() => {
                  void editPatternRack({
                    kind: 'moveRow',
                    pattern: pattern.id,
                    track: row.track,
                    to: at - 1,
                  });
                }}
              >
                ↑
              </button>
              <button
                type="button"
                className="wavelyne-roll-button"
                data-testid={`pattern-row-remove-${row.track}`}
                aria-label={t('patterns.removeRow', { name: row.name })}
                onClick={() => {
                  void editPatternRack({
                    kind: 'removeRow',
                    pattern: pattern.id,
                    track: row.track,
                  });
                }}
              >
                ✕
              </button>
            </li>
          ))}
        </ul>
      )}

      {/* ⚠ **Only tracks that are not already rows**, because the model refuses
          a second row for one track and offering one would be a control whose
          only outcome is a refusal. */}
      {spare.length > 0 && (
        <div data-fluid-row className="wavelyne-pattern-add">
          <select
            className="wavelyne-select"
            aria-label={t('patterns.addRow')}
            id="pattern-add-row"
            data-testid="pattern-add-row"
            value=""
            onChange={(event) => {
              const track = event.target.value;
              if (track === '') return;
              void editPatternRack({ kind: 'addRow', pattern: pattern.id, track });
            }}
          >
            <option value="">{t('patterns.addRow')}</option>
            {spare.map((track) => (
              <option key={track.id} value={track.id}>
                {track.name}
              </option>
            ))}
          </select>
          {/* ⛔ The slack goes here — see the bar above. */}
          <span className="wavelyne-region-fill" aria-hidden="true" />
        </div>
      )}
    </>
  );
}

export function PatternRack() {
  const { t } = useTranslation();
  const view = usePatternRack((state) => state.view);
  const open = usePatternRack((state) => state.open);
  const problem = usePatternRack((state) => state.problem);
  const [renaming, setRenaming] = useState<string | null>(null);

  useEffect(() => {
    void refreshPatternRack();
  }, []);

  // ⛔ **The four states, each drawn as itself** — Build Philosophy §9, and the
  // lesson TASK-142 recorded: a read still in flight and a project with no
  // patterns are different answers and must not share a picture.
  if (view === null) {
    return (
      <p className="wavelyne-region-empty" data-testid="pattern-rack-reading" aria-live="polite">
        {t('patterns.reading')}
      </p>
    );
  }

  const current = view.patterns.find((one) => one.id === open) ?? null;

  return (
    <div className="wavelyne-pattern-rack" data-testid="pattern-rack">
      {problem !== undefined && (
        <p className="wavelyne-settings-problem" role="alert" data-testid="pattern-rack-problem">
          {problem}
        </p>
      )}

      <div data-fluid-row className="wavelyne-pattern-bar">
        <select
          className="wavelyne-select"
          aria-label={t('patterns.open')}
          id="pattern-open"
          data-testid="pattern-open"
          value={open ?? ''}
          onChange={(event) => {
            openPattern(event.target.value === '' ? null : event.target.value);
          }}
        >
          {view.patterns.map((one) => (
            <option key={one.id} value={one.id}>
              {one.name}
            </option>
          ))}
        </select>

        <button
          type="button"
          className="wavelyne-button"
          data-testid="pattern-add"
          disabled={view.patterns.length >= view.maxPatterns}
          onClick={() => {
            void editPatternRack({
              kind: 'addPattern',
              // ⚠ Numbered from what is there, so a producer who deletes
              // *Pattern 2* and adds one does not get a second *Pattern 2*.
              name: t('patterns.newName', { number: view.patterns.length + 1 }),
            });
          }}
        >
          <Glyph name="patterns" size={12} />
          {t('patterns.add')}
        </button>

        {current !== null && (
          <>
            <button
              type="button"
              className="wavelyne-roll-button"
              data-testid="pattern-rename"
              onClick={() => {
                setRenaming(current.name);
              }}
            >
              {t('patterns.rename')}
            </button>
            <button
              type="button"
              className="wavelyne-roll-button"
              data-testid="pattern-remove"
              aria-label={t('patterns.removeNamed', { name: current.name })}
              onClick={() => {
                void editPatternRack({ kind: 'removePattern', pattern: current.id });
              }}
            >
              ✕
            </button>
          </>
        )}
        {/* ⛔ **The slack goes HERE** — § F-35's seamless stretch, and the
            idiom `SessionRewind`'s head already uses. ⚠ Without it the last
            control ends short of the region's edge and `resize.spec.ts` reports
            a gutter at every width: *"DIV leaves 136.77px at its trailing
            edge"*, which is what it did. */}
        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {/* ⚠ **A field rather than a prompt**, because `window.prompt` is one of
          the browser dialogs that stops the whole window — and because a rename
          a producer can abandon by clicking away is kinder than a modal. */}
      {renaming !== null && current !== null && (
        <div data-fluid-row className="wavelyne-pattern-rename">
          <input
            aria-label={t('patterns.rename')}
            id="pattern-rename-field"
            data-testid="pattern-rename-field"
            value={renaming}
            autoFocus
            onChange={(event) => {
              setRenaming(event.target.value);
            }}
            onKeyDown={(event) => {
              // ⚠ Enter commits and Escape abandons, and the event is stopped:
              // Wavelyne binds bare keys to the transport and a field that let
              // them through would start playback mid-rename.
              if (event.key === 'Enter') {
                void editPatternRack({
                  kind: 'renamePattern',
                  pattern: current.id,
                  name: renaming,
                });
                setRenaming(null);
              }
              if (event.key === 'Escape') setRenaming(null);
              event.stopPropagation();
            }}
            onBlur={() => {
              setRenaming(null);
            }}
          />
        </div>
      )}

      {view.patterns.length === 0 ? (
        <p className="wavelyne-region-empty" data-testid="pattern-rack-empty">
          {t('patterns.none')}
        </p>
      ) : current === null ? (
        <p className="wavelyne-region-empty" data-testid="pattern-rack-closed">
          {t('patterns.chooseOne')}
        </p>
      ) : (
        <Rows pattern={current} />
      )}
    </div>
  );
}
