/**
 * ⛔⛔ **A NOTE DEVICE'S PICTURE: WHAT IT DOES TO A PLAYED PHRASE** — TASK-679L (the owner,
 * 2026-11-16: *"ensure that you do the rest of the fleet's app faces and UI cards, all of them,
 * not just a few of them"*, *"i mean for this app"*).
 *
 * ▶ The look's rule: the picture is the device, from the engine's own answer. A note device
 * makes no sound; it answers notes. So this draws `phrase_view`: the device built with the
 * producer's controls, played one phrase (a held triad, then four rising eighths), and the
 * notes it sends on written down (`wavelyne_app::phraseview`). An arpeggiator draws a run, a
 * chord builder chords, a scale the notes moved onto it, an echo the phrase again and again.
 * ⛔ Never a shape drawn from the knobs.
 *
 * - **What went in** is drawn faint and hollow behind; **what came out** lit, each note as
 *   strongly as it was struck, on a small roll: time across (six beats), pitch up.
 * - **Small (a card):** the roll alone, how many went in and came out in the corner.
 * - **Large (a face):** the beat grid with its bar line, the pitches named down the gutter, the
 *   ruler in bars and beats, and the counts on the bar (with the expression it sent, if any).
 *
 * ⚠ **Two states, each said:** not answered yet (the screen's waiting line, nothing drawn); the
 * phrase, whatever came out of it (a device that sent nothing on still shows what went in).
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { PhraseNoteView } from '../../../bindings/PhraseNoteView';
import type { PhraseView } from '../../../bindings/PhraseView';
import { pitchName } from '../../../lib/notes';

import { PlotInks, Screen, Uprights, Waiting } from './Pictures';
import { BOX, usePlotInks, type PictureSize, type ScreenReadout } from './parts';

/** Beats to a bar, as the ruler counts them. */
const BAR_BEATS = 4;
/** ⚠ The least span of pitches drawn: an octave, so one note is not a wall. */
const LEAST_RANGE = 12;
/** Room above the highest note and under the lowest, semitones. */
const PITCH_ROOM = 2;

/** ⛔ The pitches a picture spans: every note in and out, with room, at least an octave. */
export function pitchRange(view: PhraseView): { readonly low: number; readonly high: number } {
  const notes = [...view.played, ...view.answered].map((note) => note.note);
  if (notes.length === 0) return { low: 60 - LEAST_RANGE / 2, high: 60 + LEAST_RANGE / 2 };
  let low = Math.min(...notes) - PITCH_ROOM;
  let high = Math.max(...notes) + PITCH_ROOM;
  if (high - low < LEAST_RANGE) {
    const grow = LEAST_RANGE - (high - low);
    low -= Math.floor(grow / 2);
    high += Math.ceil(grow / 2);
  }
  return { low: Math.max(0, low), high: Math.min(127, high) };
}

/** A beat as bars and beats: `1.1`, `1.4`, `2.1`. */
export function barBeat(beat: number): string {
  return `${String(Math.floor(beat / BAR_BEATS) + 1)}.${String((beat % BAR_BEATS) + 1)}`;
}

export function PhrasePicture({
  view,
  size,
  testId,
}: {
  /** `null` until the engine answers. */
  readonly view: PhraseView | null;
  readonly size: PictureSize;
  readonly testId?: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const id = testId ?? 'phrase';
  const readouts: ScreenReadout[] =
    view === null
      ? []
      : [
          { key: 'in', label: t('look.in'), value: String(view.played.length) },
          { key: 'out', label: t('look.out'), value: String(view.answered.length) },
          ...(view.expression > 0
            ? [{ key: 'expression', label: t('look.expression'), value: String(view.expression) }]
            : []),
        ];
  const screen = (children: ReactNode) => (
    <Screen
      family="note"
      size={size}
      title={t('look.phraseTitle')}
      readouts={readouts}
      label={t('look.phrasePicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      {children}
    </Screen>
  );
  if (view === null || !(view.spanBeats > 0)) return screen(<Waiting size={size} />);

  const plotW = box.w - box.gutter - box.meter;
  const height = box.plot;
  const pad = size === 'face' ? 8 : 4;
  const { low, high } = pitchRange(view);
  const rows = high - low + 1;
  const row = (height - pad) / rows;
  const x = (beats: number) =>
    box.gutter + (Math.min(Math.max(beats, 0), view.spanBeats) / view.spanBeats) * plotW;
  /** The top of `note`'s row. */
  const y = (note: number) => pad + (high - note) * row;
  // ⚠ A bar is never thinner than a hair, so a staccato note still shows.
  const bar = (note: PhraseNoteView) => {
    const from = x(note.atBeats);
    return {
      x: from,
      y: y(note.note) + row * 0.12,
      width: Math.max(1.5, x(note.atBeats + note.lengthBeats) - from - 1),
      height: Math.max(1, row * 0.76),
    };
  };
  const beats = Array.from({ length: Math.round(view.spanBeats) }, (_, beat) => beat);
  // The pitches the gutter names: each C in the range, and the range's own ends.
  const named = Array.from({ length: rows }, (_, at) => low + at).filter(
    (note) => note % 12 === 0 || note === low || note === high,
  );
  return screen(
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
      data-testid={`${id}-plot`}
    >
      <PlotInks inks={inks} top={pad} foot={height} />
      {size === 'face' && (
        <>
          <Uprights
            xs={beats.filter((beat) => beat > 0).map((beat) => x(beat) - box.gutter)}
            x0={box.gutter}
            height={height}
            testId={`${id}-beats`}
          />
          {beats
            .filter((beat) => beat > 0 && beat % BAR_BEATS === 0)
            .map((beat) => (
              <line
                key={beat}
                x1={x(beat)}
                y1={0}
                x2={x(beat)}
                y2={height}
                className="wavelyne-look-split"
                data-bar="true"
              />
            ))}
          <g data-testid={`${id}-pitches`}>
            {named.map((note) => (
              <text
                key={note}
                x={box.gutter - 6}
                y={y(note) + row / 2 + 4}
                textAnchor="end"
                className="wavelyne-look-grid-text"
              >
                {pitchName(note)}
              </text>
            ))}
          </g>
        </>
      )}
      {/* ⛔ What went in: faint, hollow, behind. */}
      <g data-part="in" className="wavelyne-look-phrase" data-testid={`${id}-in-notes`}>
        {view.played.map((note, at) => {
          const drawn = bar(note);
          return (
            <rect
              key={`in-${String(at)}`}
              {...drawn}
              rx={Math.min(2, drawn.height / 2)}
              className="wavelyne-look-phrase-in"
              data-note={note.note}
            />
          );
        })}
      </g>
      {/* ⛔ What came out: lit, each note as strongly as it was struck. */}
      <g data-part="out" className="wavelyne-look-phrase" data-testid={`${id}-out-notes`}>
        {view.answered.map((note, at) => {
          const drawn = bar(note);
          return (
            <rect
              key={`out-${String(at)}`}
              {...drawn}
              rx={Math.min(2, drawn.height / 2)}
              className="wavelyne-look-phrase-out"
              fill={`url(#${inks}-body)`}
              fillOpacity={0.3 + 0.7 * Math.min(1, Math.max(0, note.velocity))}
              data-note={note.note}
            />
          );
        })}
      </g>
      {size === 'face' && (
        <g data-testid={`${id}-ruler`}>
          <line
            x1={box.gutter}
            y1={height + 0.5}
            x2={box.gutter + plotW}
            y2={height + 0.5}
            className="wavelyne-look-ruler-base"
          />
          {beats.map((beat) => (
            <g key={beat}>
              <line
                x1={x(beat)}
                y1={height}
                x2={x(beat)}
                y2={height + 4}
                className="wavelyne-look-ruler-tick"
              />
              <text
                x={x(beat) + 3}
                y={height + 17}
                textAnchor="start"
                className="wavelyne-look-ruler-text"
              >
                {barBeat(beat)}
              </text>
            </g>
          ))}
        </g>
      )}
      {size === 'card' && (
        <text
          x={box.w - 4}
          y={12}
          textAnchor="end"
          className="wavelyne-look-span-text"
          data-testid={`${id}-corner`}
        >
          {`${String(view.played.length)} → ${String(view.answered.length)}`}
        </text>
      )}
    </svg>,
  );
}
