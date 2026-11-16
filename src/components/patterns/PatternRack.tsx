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
 *
 * # ⛔⛔ THE WAY FL STUDIO'S RACK WORKS — TASK-387B
 *
 * ▶ Owner, 2026-10-31: *"i can switch to them, but how can i edit them because
 * when i go to edit a Guitar or Place a Guitar the button does nothing"*, and
 * *"where do i go to edit it or place it on the actual "Arrangement View"?"*.
 * A row used to hold only a clip already on the arrangement, so a track with
 * none was a dead end.
 *
 * - **Every MIDI row owns a part from the start**: Edit opens it at once (the
 *   router: the roll, or the grid for a kit) and Place puts it at the
 *   playhead. The dropdown links another part, or starts a fresh one.
 * - **Steps right in the rack** (`RackSteps`): a melodic row at its note, a
 *   drum row opened out into one step row per sound.
 * - **Place pattern**: every row on its own track at the playhead, one undo
 *   step, each clip a reference to its row's part.
 * - **The pattern's length and step grid**, and its swing, in the bar.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { MeterSnapshot } from '../../lib/meterBridge';
import { Glyph } from '../glyphs/Glyph';
import { Dropdown } from '../kit/Dropdown';
import { IconButton } from '../kit/IconButton';
import { PatternChooser } from './PatternChooser';
import { RackSteps } from './RackSteps';
import { SUBTICKS_PER_TICK, edit as arrangementEdit } from '../../state/arrangement';
import { tickInPattern, useListeningSwitch } from '../../state/listening';
import { playheadNow, useSnapshotAttr, useSnapshotData } from '../../state/meters';
import { revealArrangement } from '../../state/layout';
import { useMixer } from '../../state/mixer';
import { useProject } from '../../state/project';
import { openEditorFor } from '../editors/routing';
import { MAX_SWING } from '../editors/drumgrid/layout';
import { useResting } from '../editors/drumgrid/resting';
import {
  addPattern,
  editPatternRack,
  onPatternOpened,
  openPattern,
  refreshPatternRack,
  usePatternRack,
} from '../../state/patternrack';
import { pickPattern } from '../../state/picker';
import { Knob } from '../controls/Knob';
import { HardButton } from '../hardware/HardButton';
import { RackAddKey } from './RackAddKey';
import { RackRowHead } from './RackRowHead';
import { routesFrom, routingOf } from './rackLayout';

/** ⛔ The most steps a row draws — `wavelyne_project::pattern::MAX_STEPS`. */
const MAX_STEPS = 256;

/** ⛔ The longest a pattern is, in bars — `pattern::MAX_BARS`. */
const MAX_BARS = 16;

/** ⛔ The step grids — `pattern::GRIDS`: a step is that division of a whole note. */
const GRIDS = [4, 8, 16, 32] as const;

/** How long the swing knob rests before its turn is written — the grid's. */
const SETTLE_MS = 250;

/** ⚠ The dropdown's value for *a fresh empty part*: never a part's id. */
const FRESH_PART = '__fresh__';

/**
 * ⛔ **The longest a pattern may be named, in UTF-16 code units** — what
 * `maxLength` counts.
 *
 * ⚠ **Inside Rust's cap by construction.** `wavelyne_project::op::MAX_NAME_LEN`
 * is **512 bytes** and `check_name` refuses a pattern past it; one code unit is
 * at most 3 bytes of UTF-8, so 64 is at most 192 — no script can type a name
 * the model refuses. ⚠ 64 is the product limit `MAX_TRACK_NAME_LEN` already
 * sets for the names beside these: past it a name is an ellipsis in the chooser.
 */
const MAX_PATTERN_NAME_LEN = 64;

/**
 * ⛔ **A NAME NOTHING ELSE IS USING.**
 *
 * ▶ The count alone is not one. `patterns.length + 1` over
 * *Pattern 1 / 2 / 3* minus *Pattern 2* is **3**, so *New pattern* minted a
 * second *Pattern 3* — and the comment that stood here claimed this shape
 * prevented exactly that. ⚠ The chooser lists patterns **by name**, so two
 * that share one are not distinguishable in the only place a producer picks
 * between them.
 *
 * ⛔⛔ **The highest number in use, plus one** — the rule the marker button
 * already follows. ▶ This used to start at `patterns.length + 1` and step past
 * taken names, while the comment here claimed it never counted back into a
 * freed name: over *Pattern 1* and *Pattern 5* it minted *Pattern 3*, a name a
 * producer had deleted, now on a different part. ⚠ What it does NOT promise:
 * delete the HIGHEST and that number is free again — the next pattern takes
 * it, because nothing in the project still holds it.
 *
 * ⚠ **The number is read against the rendered TEMPLATE, not guessed at the
 * end of the name.**
 * `newName` is *Pattern {{number}}* in English and eighteen other things
 * elsewhere; rendering it around a marker gives this locale's own text either
 * side of the number, so no language's word order is assumed. A name a
 * producer typed by hand matches no template and does not move the count.
 *
 * ⚠ Terminates: each step rules out one taken name, and there are finitely
 * many.
 */
function freshName(
  t: ReturnType<typeof useTranslation>['t'],
  patterns: readonly PatternRackPattern[],
): string {
  const MARK = '\u0000';
  const template = t('patterns.newName', { number: MARK });
  const cut = template.indexOf(MARK);
  const before = cut < 0 ? '' : template.slice(0, cut);
  const after = cut < 0 ? '' : template.slice(cut + MARK.length);

  let highest = 0;
  if (cut >= 0) {
    for (const { name } of patterns) {
      if (!name.startsWith(before) || !name.endsWith(after)) continue;
      const digits = name.slice(before.length, name.length - after.length);
      if (/^\d+$/u.test(digits)) highest = Math.max(highest, Number(digits));
    }
  }

  const taken = new Set(patterns.map((one) => one.name));
  let number = highest + 1;
  while (taken.has(t('patterns.newName', { number }))) number += 1;
  return t('patterns.newName', { number });
}

/**
 * ⛔⛔ **THE ROW'S STRIP: WHAT IT PLAYS, NOT JUST WHAT IT IS CALLED.**
 *
 * ▶ Owner, 2026-09-16: the rack should read like Ableton's or FL Studio's.
 * What makes those readable is that a row SHOWS its part at a glance -- a name
 * and a dropdown tell you what a row is called and nothing about how it sounds.
 *
 * ⚠ **Divs, not a canvas.** The strip is at most 128 boxes and it does not
 * animate, so a canvas would buy nothing and cost the whole per-frame apparatus
 * -- a `requestAnimationFrame` loop, a palette read and a theme observer -- that
 * the seven canvas surfaces in this project each carry a copy of. Boxes inherit
 * the theme by being in it.
 *
 * ⛔ **Audio rows draw a block, deliberately.** A 200px waveform that is not
 * the audio editor's waveform is a second, worse answer to the same question,
 * and the real one is a double-click away.
 */
function Strip({ row }: { readonly row: PatternRackRow }) {
  const { t } = useTranslation();

  // ⛔ TASK-387B: a row with a PART plays it, placed or not.
  if (row.part === null && row.clip === null) {
    return (
      <span
        className="wavelyne-pattern-strip"
        data-testid={`pattern-strip-${row.track}`}
        data-empty="true"
      >
        <span className="wavelyne-pattern-strip-label">{t('patterns.rowEmpty')}</span>
      </span>
    );
  }

  return (
    <span
      className="wavelyne-pattern-strip"
      data-testid={`pattern-strip-${row.track}`}
      data-kind={row.part !== null ? 'midi' : (row.clipContent ?? 'blank')}
      // ⚠ The clip's name is the accessible answer. The boxes are decoration:
      // a screen reader reading 128 of them would be reading noise.
      aria-label={row.clipName ?? ''}
      role="img"
    >
      {row.sketch.length === 0 ? (
        <span className="wavelyne-pattern-strip-label">{row.clipName}</span>
      ) : (
        row.sketch.map((note, at) => (
          <span
            // ⚠ The index is the key and that is correct here: the sketch is a
            // rebuilt-whole thumbnail, not a list with identity. There is nothing
            // to preserve across a change because every note is replaced at once.
            key={at}
            className="wavelyne-pattern-strip-note"
            style={{
              left: `${note.at * 100}%`,
              width: `${note.len * 100}%`,
              // ⛔ **Top, not bottom.** A pitch of 1 is the HIGHEST note and
              // belongs at the top of the strip; using it as `bottom` would draw
              // every part upside down, which reads as a different melody.
              top: `${(1 - note.pitch) * 100}%`,
            }}
          />
        ))
      )}
    </span>
  );
}

/**
 * ⛔⛔ **OPENS A ROW IN ITS OWN EDITOR.**
 *
 * ▶ Through `openEditorFor`, which is the only place that decides which of
 * the three a clip belongs in. ⚠ A blank row opens nothing and that is a real
 * answer, not a failure: it is a span waiting for a take, so there is no
 * waveform to edit and no pattern to draw notes in.
 */
function openRow(row: PatternRackRow): void {
  // ⛔ C14 (488.2): the row's double-click and its steps open through here too,
  // so a row Edit refuses (a parked clip) opens nothing by any of the three.
  if (!canOpen(row)) return;
  // ⛔⛔ TASK-387B: **a row's PART opens at once** — there is no clip, so the
  // router is handed the notes and the row's track (`content: 'part'`).
  if (row.part !== null) {
    void openEditorFor({ id: row.part, content: 'part', drumKit: row.drumKit, track: row.track });
    return;
  }
  if (row.clip === null || row.clipContent === null) return;
  void openEditorFor({ id: row.clip, content: row.clipContent, drumKit: row.drumKit });
}

/**
 * ⛔ Whether a row has anything to open — its part, or a clip that is still
 * there. ⚠ C14 (488.2): not a clip PARKED in another arrangement, which the row
 * plays (C11) but the editor cannot open: it opens clips on the timeline only.
 */
function canOpen(row: PatternRackRow): boolean {
  if (row.parked) return false;
  return row.part !== null || (row.clip !== null && row.clipContent !== null);
}

/** ⛔ Why a row's Edit is off, when it is; else the key's own name. */
function editTitle(t: ReturnType<typeof useTranslation>['t'], row: PatternRackRow): string {
  if (row.parked) return t('patterns.clipParked');
  if (row.part === null && row.clip !== null && row.clipContent === null) {
    return t('patterns.clipGone');
  }
  return t('patterns.edit');
}

/**
 * ⛔⛔ **PUTS WHAT THIS ROW PLAYS ON THE TIMELINE, AT THE PLAYHEAD.**
 *
 * ▶ The gesture that did not exist. `ClipContent::Midi` has been a live
 * reference since TASK-037A — *"editing the source changes every placement of
 * it, which is what a pattern is"* — and until 2026-09-19 nothing on the page
 * could make a second placement of anything. A producer could build a pattern
 * in this rack and had no way to get it into the song.
 *
 * ⛔ **It sends the SOURCE, so the placement is a reference and not a copy.**
 * Place one pattern twice, edit it once, and both change — with *Make unique*
 * on the clip menu to break that on purpose for one of them.
 *
 * ⚠ **A button rather than a drag.** ▶ Trap 27: Tauri's WebView2 hands every
 * HTML5 drag to the OS file-drop handler before the page sees it, so
 * `draggable` + `onDragStart` is wired, green under Playwright (Chromium has no
 * Tauri layer beneath it) and **dead in the shipped app**. A pointer-event drag
 * across two panels is the alternative and it is a much larger surface than the
 * placement itself; the handoff offers either, and a button is also the one
 * that a keyboard and a screen reader get for free.
 *
 * ⚠ **No playhead means bar one.** The reading is `null` only before the
 * engine's first answer and outside Tauri, where the rack cannot commit
 * anything anyway.
 */
function placeRow(row: PatternRackRow): void {
  if (row.source === null || row.lengthTicks === null) return;
  const now = playheadNow();
  void arrangementEdit({
    do: 'placePattern',
    track: row.track,
    startTick: now === null ? 0 : Math.round(now.position / SUBTICKS_PER_TICK),
    // ⚠ The clip's own length, so a placement is the pattern rather than a
    // guessed bar that loops or truncates it.
    lengthTicks: row.lengthTicks,
    source: row.source,
  }).then((took) => {
    // ⛔⛔ **AND SHOW THE PRODUCER WHERE IT WENT.** The arrangement is always
    // under the rack (TASK-398B/C) — unless it is out in a window of its own,
    // which `revealArrangement` brings to the front. ⚠ A placement the producer
    // cannot see is one they will press again: *New pattern*'s old defect, the
    // gesture landed and the button read as broken.
    if (took) revealArrangement();
  }, ignore);
}

/**
 * ⛔⛔ **PLACE PATTERN: EVERY ROW ON ITS TRACK, AT THE PLAYHEAD** — TASK-387B
 * (owner, 2026-10-31: *"Place pattern puts every row's part on its own track at
 * the playhead as one undo step, linked so editing the pattern changes every
 * placement"*).
 *
 * ⛔ **Through the arrangement's door**, as [[placeRow]] is: putting material on
 * the timeline is an arrangement edit (`ArrangementEdit::PlaceRackPattern`,
 * which asks the rack what the pattern is made of). ⚠ And the producer is
 * shown where it went — the same centre-slot reason as [[placeRow]]. No
 * playhead reading means bar one.
 */
function placeAll(pattern: string): void {
  const now = playheadNow();
  void arrangementEdit({
    do: 'placeRackPattern',
    pattern,
    startTick: now === null ? 0 : Math.round(now.position / SUBTICKS_PER_TICK),
  }).then((took) => {
    if (took) revealArrangement();
  }, ignore);
}

/**
 * ⚠ A rejected promise here is not a thing to report: `edit` already keeps
 * every refusal as `problem` and the arrangement draws it. This exists so the
 * `.then` above has a rejection handler rather than an unhandled one.
 */
function ignore(): void {}

/**
 * ⛔⛔ **THE ROWS OF THE OPEN PATTERN, ONE LINE EACH** — TASK-398C (owner,
 * 2026-10-31: *"it needs to look better and more polished like FL Studio's"*).
 *
 * ▶ A row is three parts on one line: its head (`RackRowHead` — the light, the
 * pan and volume knobs, where it plays into, its name, S), its steps (or its
 * melody, or an audio row's strip), and its tools (what it plays, Edit, Place,
 * up, remove) — small keys at the row's end, never a 260 px command key per
 * row, which is what made the rack *"too packed in"*. ⚠ The rows scroll
 * sideways together, so a step stays under the step above it.
 *
 * ⛔ **The "+" at the bottom left** adds a row (`RackAddKey`): a new track with
 * an instrument from the browser, or a track already in the song.
 */
function Rows({ pattern }: { readonly pattern: PatternRackPattern }) {
  const { t } = useTranslation();
  const view = usePatternRack((state) => state.view);
  const tracks = view?.tracks ?? [];
  const ppq = view?.ppq ?? 960;
  const spare = tracks.filter((track) => !pattern.rows.some((row) => row.track === track.id));
  const full = pattern.rows.length >= (view?.maxRows ?? Number.POSITIVE_INFINITY);
  // ⛔ Where each row may play into, worked out ONCE for every row, from the
  // routing alone — flat strings through `useShallow`, so a fader frame anywhere
  // re-renders no row (M4's `/simplify`; `mixer/trackSources.ts`'s shape).
  const routing = useMixer(useShallow((store) => store.strips.flatMap(routingOf)));
  const routes = useMemo(() => routesFrom(routing), [routing]);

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
              // ⛔⛔ **DOUBLE-CLICK THE ROW ITSELF** — owner, 2026-09-16: *"go
              // right into the pattern's piano roll for that particular row"*.
              // ⚠ The same gesture the arrangement uses to open a clip, so it is
              // one thing to learn rather than two. The button beside it stays:
              // a double-click is not discoverable and not every producer has a
              // pointer.
              onDoubleClick={() => {
                openRow(row);
              }}
            >
              {/* ⛔⛔ **THE ROW'S HEAD** — TASK-398C. ⚠ Its name is the
                  TRACK's, and it is not editable here: the mixer and the track
                  header already do that, and a third field would be a third
                  opinion. Its knobs, light and S are the track's strip. */}
              <RackRowHead row={row} pattern={pattern} ppq={ppq} groups={routes(row.track)} />

              {/* ⛔⛔ **WHAT THE ROW PLAYS, IN THE ROW** — its steps (TASK-387B),
                  its melody (TASK-398C), or — an audio row, or one whose steps
                  the view does not carry — its strip. */}
              <div className="wavelyne-pattern-row-body">
                {row.steps !== null ? (
                  <RackSteps
                    pattern={pattern}
                    row={row}
                    steps={row.steps}
                    ppq={ppq}
                    onOpen={() => {
                      openRow(row);
                    }}
                  />
                ) : (
                  <Strip row={row} />
                )}
              </div>

              <div
                className="wavelyne-pattern-row-tools"
                // ⛔ Two quick presses of ↑ are two moves, never an editor opening.
                onDoubleClick={(event) => {
                  event.stopPropagation();
                }}
              >
                {/* ⛔⛔ **WHAT THIS ROW PLAYS, AND THE CONTROL THAT WAS MISSING.**

                    ⚠ `setRowClip` existed with a binding, a command, validation —
                    and **no caller anywhere**, which is this codebase's signature
                    defect written into the feature meant to demonstrate the
                    opposite. A producer added a row and it said *"Nothing yet"*
                    for ever. ▶ This is the control.

                    ⛔⛔ **`aria-label`, NOT a visually-hidden <label>.** ▶ A
                    visually-hidden label is a real text node clipped to 1px, and
                    `scaling.spec.ts` measures every element's `scrollWidth`
                    against its `clientWidth` — so it reported *"116px of text in
                    1px"* for the Russian string at 125 % and 150 %. ▶ `aria-label`
                    carries the same accessible name with no text node to clip. */}
                {row.kind === 'midi' ? (
                  // ⛔⛔ TASK-387B: **a MIDI row chooses its PART** — its own, a
                  // part played on this track (placed, or this track's row in
                  // another pattern: one part in two patterns, one edit changes
                  // both), or a fresh empty one.
                  <select
                    className="wavelyne-drums-choke wavelyne-pattern-plays"
                    aria-label={t('patterns.plays', { name: row.name })}
                    title={t('patterns.plays', { name: row.name })}
                    id={`pattern-clip-${row.track}`}
                    data-testid={`pattern-row-clip-${row.track}`}
                    value={row.part ?? row.source ?? ''}
                    onChange={(event) => {
                      const chosen = event.target.value;
                      void editPatternRack({
                        kind: 'setRowPart',
                        pattern: pattern.id,
                        track: row.track,
                        part: chosen === FRESH_PART ? null : chosen,
                      });
                    }}
                  >
                    {row.part === null && row.source === null && (
                      <option value="">{t('patterns.rowEmpty')}</option>
                    )}
                    {row.parts.map((choice) => (
                      <option key={choice.id} value={choice.id}>
                        {choice.name}
                      </option>
                    ))}
                    <option value={FRESH_PART}>{t('patterns.newPart')}</option>
                  </select>
                ) : (
                  <select
                    className="wavelyne-drums-choke wavelyne-pattern-plays"
                    aria-label={t('patterns.plays', { name: row.name })}
                    title={t('patterns.plays', { name: row.name })}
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
                )}

                {/* ⛔ *"Different plugins for each row"*, said as a number. ⚠ A
                    label and a digit, NOT a plural key — the rule `Roster.tsx`
                    records: Russian, Polish, Ukrainian and Arabic need a *few*
                    form i18next would fail to find. ⚠ The label is the number's
                    title and its accessible name, so the line stays narrow. */}
                <span
                  className="wavelyne-pattern-row-devices"
                  data-testid={`pattern-row-devices-${row.track}`}
                  role="img"
                  aria-label={`${t('patterns.devices')} ${String(row.devices)}`}
                  title={t('patterns.devices')}
                >
                  {row.devices}
                </span>

                {/* ⛔⛔ **THROUGH THE ROUTER** — `components/editors/routing.ts`
                    decides which editor a row opens (the roll, the grid for a
                    kit, the waveform for audio). ⚠ Disabled with nothing in the
                    row, and — with the reason — when its clip was DELETED or
                    is PARKED in another arrangement (C14). */}
                <button
                  type="button"
                  className="wavelyne-roll-button wavelyne-pattern-tool"
                  disabled={!canOpen(row)}
                  title={editTitle(t, row)}
                  data-testid={`pattern-row-open-${row.track}`}
                  aria-label={t('patterns.openRow', { name: row.name })}
                  onClick={() => {
                    openRow(row);
                  }}
                >
                  <Glyph name="pencil" size={12} />
                </button>

                <button
                  type="button"
                  className="wavelyne-roll-button wavelyne-pattern-tool"
                  // ⚠ An audio row and an empty one have no pattern to place, and
                  // `source` is `null` for both — one condition, not two.
                  disabled={row.source === null}
                  title={t('patterns.place')}
                  data-testid={`pattern-row-place-${row.track}`}
                  aria-label={t('patterns.placeRow', { name: row.name })}
                  onClick={() => {
                    placeRow(row);
                  }}
                >
                  <Glyph name="arrangement" size={12} />
                </button>

                <button
                  type="button"
                  className="wavelyne-roll-button wavelyne-pattern-tool"
                  data-testid={`pattern-row-up-${row.track}`}
                  disabled={at === 0}
                  aria-label={t('patterns.moveUp', { name: row.name })}
                  title={t('patterns.moveUp', { name: row.name })}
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
                  className="wavelyne-roll-button wavelyne-pattern-tool"
                  data-testid={`pattern-row-remove-${row.track}`}
                  aria-label={t('patterns.removeRow', { name: row.name })}
                  title={t('patterns.removeRow', { name: row.name })}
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
              </div>
            </li>
          ))}
        </ul>
      )}

      {/* ⛔⛔ **THE "+" AT THE BOTTOM LEFT** — TASK-398C. ⚠ Disabled at the
          model's row bound, which is a refusal it would only say afterwards. */}
      <div data-fluid-row className="wavelyne-pattern-foot">
        <RackAddKey pattern={pattern.id} spare={spare} disabled={full} />
        {/* ⛔ The slack goes here — see the bar above. */}
        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>
    </>
  );
}

/**
 * ⛔⛔ **THE NUMBER OF STEPS, FROM THE RACK ITSELF** — TASK-398C (owner,
 * 2026-10-31: *"the same way to change the number of steps"*). One step fewer,
 * one more, or a number typed — each ONE edit (`setSteps`), every part resized
 * with it. ⚠ The keyboard's way to the length the dimmed steps drag; held to
 * 1 and the pattern's most (256 steps, sixteen bars).
 */
function StepCount({ pattern }: { readonly pattern: PatternRackPattern }) {
  const { t } = useTranslation();
  const [text, setText] = useState(String(pattern.steps));
  useEffect(() => {
    setText(String(pattern.steps));
  }, [pattern.steps]);
  const send = (wanted: number): void => {
    const steps = Math.round(Math.min(pattern.maxSteps, Math.max(1, wanted)));
    setText(String(steps));
    if (!Number.isFinite(steps) || steps === pattern.steps) return;
    void editPatternRack({ kind: 'setSteps', pattern: pattern.id, steps });
  };
  return (
    <span className="wavelyne-roll-field wavelyne-pattern-stepcount">
      <span className="wavelyne-kit-eng">{t('patterns.steps')}</span>
      <IconButton
        label={t('patterns.fewerSteps')}
        glyph="stepLess"
        size="sm"
        testId="pattern-steps-less"
        disabled={pattern.steps <= 1}
        onClick={() => {
          send(pattern.steps - 1);
        }}
      />
      <input
        className="wavelyne-pattern-stepcount-field"
        type="number"
        inputMode="numeric"
        min={1}
        max={pattern.maxSteps}
        data-testid="pattern-steps"
        aria-label={t('patterns.stepsOf', { name: pattern.name })}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
        onKeyDown={(event) => {
          // ⚠ Stopped: bare keys are the transport's.
          event.stopPropagation();
          if (event.key === 'Enter') send(Number(text));
          if (event.key === 'Escape') setText(String(pattern.steps));
        }}
        onBlur={() => {
          const typed = Number(text);
          if (text.trim() === '' || !Number.isFinite(typed)) setText(String(pattern.steps));
          else send(typed);
        }}
      />
      <IconButton
        label={t('patterns.moreSteps')}
        glyph="stepMore"
        size="sm"
        testId="pattern-steps-more"
        disabled={pattern.steps >= pattern.maxSteps}
        onClick={() => {
          send(pattern.steps + 1);
        }}
      />
    </span>
  );
}

/**
 * ⛔ **The pattern's length and step grid** — TASK-387B, one edit each, every
 * part resized with it (`patternrack::SetShape`).
 *
 * ⚠ **A choice that would draw more than `MAX_STEPS` steps a row is offered
 * disabled**, with the model's own refusal behind it: a bar's ticks come from
 * the metre at the song's start, read off what the view already measured.
 */
function Shape({ pattern, ppq }: { readonly pattern: PatternRackPattern; readonly ppq: number }) {
  const { t } = useTranslation();
  const barTicks = pattern.lengthTicks / Math.max(1, pattern.bars);
  const stepsOf = (bars: number, grid: number) => (bars * barTicks) / ((ppq * 4) / grid);
  const shape = (bars: number, grid: number): void => {
    void editPatternRack({ kind: 'setShape', pattern: pattern.id, bars, grid });
  };
  // ⛔ THE LAYOUT PASS (TASK-437I): one of many is a dropdown, each with its
  // engraved label beside it. ⚠ A choice that would draw too many steps is
  // offered disabled, as the `<select>` offered it.
  return (
    <>
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('patterns.bars')}
      </span>
      <Dropdown
        label={t('patterns.bars')}
        hideLabel
        width="4.5em"
        testId="pattern-bars"
        value={String(pattern.bars)}
        options={Array.from({ length: MAX_BARS }, (_, at) => at + 1).map((bars) => ({
          value: String(bars),
          label: String(bars),
          disabled: stepsOf(bars, pattern.grid) > MAX_STEPS,
        }))}
        onChange={(chosen) => {
          shape(Number(chosen), pattern.grid);
        }}
      />
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('patterns.grid')}
      </span>
      <Dropdown
        label={t('patterns.grid')}
        hideLabel
        width="5em"
        testId="pattern-grid"
        value={String(pattern.grid)}
        options={GRIDS.map((grid) => ({
          value: String(grid),
          label: `1/${grid}`,
          disabled: stepsOf(pattern.bars, grid) > MAX_STEPS,
        }))}
        onChange={(chosen) => {
          shape(pattern.bars, Number(chosen));
        }}
      />
    </>
  );
}

/**
 * ⛔ **The pattern's swing** — TASK-380A's rule on every part of its rows, one
 * undo step (`patternrack::Swing`), written when the knob rests.
 *
 * ⛔ **One resting write PER PATTERN** — F3P-1's rule, the grid's too
 * (`useResting`): a turn on another pattern inside the rest sends this one, and
 * one still resting as the rack closes is sent, never dropped. ⚠ "No change" is
 * measured against what the pattern has — or the write still out for it.
 */
function PatternSwing({ pattern }: { readonly pattern: PatternRackPattern }) {
  const { t } = useTranslation();
  const resting = useResting(SETTLE_MS);
  const [turn, setTurn] = useState<{ readonly pattern: string; readonly amount: number }>();
  const sent = useRef(new Map<string, number>());
  const id = pattern.id;
  const shown = turn?.pattern === id ? turn.amount : pattern.swing;
  return (
    <Knob
      label={t('score:drums.seq.swing')}
      value={shown}
      min={0}
      max={MAX_SWING}
      defaultValue={0}
      step={1}
      format={(value) => `${50 + Math.round(value)} %`}
      size={32}
      testId="pattern-swing"
      onChange={(value) => {
        const amount = Math.round(Math.min(MAX_SWING, Math.max(0, value)));
        setTurn({ pattern: id, amount });
        const settle = (): void =>
          setTurn((was) => (was?.pattern === id && !resting.holds(id) ? undefined : was));
        resting.rest(id, () => {
          const has =
            sent.current.get(id) ??
            usePatternRack.getState().view?.patterns.find((one) => one.id === id)?.swing;
          if (amount === has) {
            if (!sent.current.has(id)) settle();
            return;
          }
          sent.current.set(id, amount);
          void editPatternRack({ kind: 'swing', pattern: id, swing: amount }).finally(() => {
            if (sent.current.get(id) !== amount) return;
            sent.current.delete(id);
            settle();
          });
        });
      }}
    />
  );
}

/**
 * ⛔⛔ **THE PLAYHEAD, INSIDE THE PATTERN** — TASK-387C (*"the playhead draws
 * inside the pattern in the rack"*), while the switch says *Pattern* and the
 * open pattern is the one looping.
 *
 * ⚠ **Written into the DOM from every snapshot, never through React** — the
 * rule `useSnapshotText`'s note records: a position that changes every frame,
 * held in a component's state, re-renders the whole rack sixty times a second.
 * One custom property on the rack's root (`--rack-step`, the step the playhead
 * is in) and one `data-playing`; the stylesheet rings that step in every row
 * (`patterns.css`), so the rows and the playhead cannot disagree about where a
 * step is. ⚠ Only the DOM write when the step changes — `useSnapshotWrite`
 * compares.
 */
function useRackPlayhead(root: React.RefObject<HTMLDivElement | null>): void {
  // ⛔⛔ R5C-2: **the switch, kept up with in whichever window this rack is** —
  // a rack in a window of its own has no transport bar to do it.
  useListeningSwitch(true);
  const step = (snapshot: MeterSnapshot): number | null => {
    const { open, view } = usePatternRack.getState();
    const shown = view?.patterns.find((one) => one.id === open);
    if (shown === undefined || !(shown.stepTicks > 0)) return null;
    // ⛔ R5C-3: wrapped by the pattern's length as the rack has it now.
    const tick = tickInPattern(
      open,
      snapshot.transport.position,
      snapshot.transport.state === 'playing',
      shown.lengthTicks,
    );
    if (tick === null) return null;
    return Math.min(shown.steps - 1, Math.floor(tick / shown.stepTicks));
  };
  useSnapshotData(root, 'playing', (snapshot) => (step(snapshot) === null ? 'false' : 'true'));
  useSnapshotAttr(root, 'style', (snapshot) => {
    const at = step(snapshot);
    return at === null ? '' : `--rack-step: ${at}`;
  });
}

export function PatternRack() {
  const { t } = useTranslation();
  const view = usePatternRack((state) => state.view);
  const open = usePatternRack((state) => state.open);
  const problem = usePatternRack((state) => state.problem);
  const [renaming, setRenaming] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  useRackPlayhead(root);
  // ⛔⛔ **RE-READ WHEN THE PROJECT MOVES, NOT ONLY ON MOUNT** — CR6. ▶ The
  // rack was read once and after its own edits, so an undo, a redo, a peer's
  // edit, an open or a track renamed in the mixer left it drawing a project
  // that no longer existed. ⚠ Every absorb writes a NEW summary, so its
  // identity moves exactly when the log does; `refreshPatternRack` keeps the
  // open pattern when it still exists.
  const summary = useProject((state) => state.summary);

  useEffect(() => {
    void refreshPatternRack();
  }, [summary]);

  // ⛔⛔ **THE PATTERN OPENED HERE IS THE ONE THE ARRANGEMENT DRAWS** — TASK-901
  // (the owner, 2026-11-16: *"when you add a pattern, that when you click it in
  // the history, that you can always click to draw it in the arrangement
  // view"*). ▶ The rack opened patterns and made them, and the arrangement's
  // picker never heard: *New pattern*, the Draw tool and a click placed nothing.
  // ⚠ Only a producer's open (`onPatternOpened`), never a read's fallback to the
  // first pattern (R6C-1): the rack opening by itself picks nothing.
  useEffect(() => onPatternOpened(pickPattern), []);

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
    <div className="wavelyne-pattern-rack" data-testid="pattern-rack" ref={root}>
      {problem !== undefined && (
        <p className="wavelyne-settings-problem" role="alert" data-testid="pattern-rack-problem">
          {problem}
        </p>
      )}

      <div data-fluid-row className="wavelyne-pattern-bar">
        {/* ⛔ **Searchable** — owner, 2026-09-19. A project holds up to 512
            patterns and this used to offer them as one flat list. ⚠ The whole
            ARIA combobox contract lives in the component, because a styled text
            field beside a list would lose exactly what the `<select>` gave
            free. */}
        <PatternChooser patterns={view.patterns} open={open} onOpen={openPattern} />

        {/* ⛔ THE LAYOUT PASS (TASK-437I): *Place pattern* is the rack's one
            rendered key; adding, renaming and removing are icon caps. */}
        <IconButton
          label={t('patterns.add')}
          glyph="addPattern"
          size="sm"
          testId="pattern-add"
          disabled={view.patterns.length >= view.maxPatterns}
          onClick={() => {
            void addPattern(freshName(t, view.patterns));
          }}
        />

        {current !== null && (
          <>
            <Shape pattern={current} ppq={view.ppq} />
            <StepCount pattern={current} />
            <PatternSwing pattern={current} />
            {/* ⛔⛔ **PLACE PATTERN** — TASK-387B (owner, 2026-10-31): every
                row's part on its own track at the playhead, one undo step,
                linked. ⚠ Disabled with nothing a row could place. */}
            <HardButton
              data-testid="pattern-place-all"
              primary
              disabled={!current.rows.some((row) => row.kind === 'midi' || row.clip !== null)}
              aria-label={t('patterns.placeAllNamed', { name: current.name })}
              onClick={() => {
                placeAll(current.id);
              }}
            >
              {t('patterns.placeAll')}
            </HardButton>
            <IconButton
              label={t('patterns.rename')}
              glyph="rename"
              size="sm"
              testId="pattern-rename"
              onClick={() => {
                setRenaming(current.name);
              }}
            />
            <IconButton
              label={t('patterns.removeNamed', { name: current.name })}
              glyph="cancel"
              size="sm"
              testId="pattern-remove"
              onClick={() => {
                void editPatternRack({ kind: 'removePattern', pattern: current.id });
              }}
            />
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
            // ⛔ **Capped at the field** — see `MAX_PATTERN_NAME_LEN`.
            maxLength={MAX_PATTERN_NAME_LEN}
            onChange={(event) => {
              setRenaming(event.target.value);
            }}
            onKeyDown={(event) => {
              // ⚠ Enter commits and Escape abandons, and the event is stopped:
              // Wavelyne binds bare keys to the transport and a field that let
              // them through would start playback mid-rename.
              if (event.key === 'Enter') {
                // ⛔ **An empty name is refused, and the old one kept** — the
                // rule the track header's field follows. ▶ Rust takes any
                // string, so `"   "` became a pattern with no name: a blank row
                // in the only list a producer picks patterns from. ⚠ Unchanged
                // commits nothing too, rather than an undo step that does nothing.
                // ⛔ Cut by characters (398.2 T5): the field's `maxLength` caps only
                // typing, and `slice` counting UTF-16 units cut a name a peer gave
                // inside an emoji, a lone surrogate the IPC refuses.
                const wanted = [...renaming.trim()].slice(0, MAX_PATTERN_NAME_LEN).join('');
                if (wanted !== '' && wanted !== current.name) {
                  void editPatternRack({
                    kind: 'renamePattern',
                    pattern: current.id,
                    name: wanted,
                  });
                }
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
