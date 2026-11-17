/**
 * ⛔⛔ **A STOCK DEVICE'S PICTURE, WHATEVER THE DEVICE** — TASK-679C and TASK-990 to 992 (the
 * owner, 2026-11-16: *"now can you have the rest of my stock plugins look that good? and can you
 * create the face and UI cards of all of them"*; *"make all my plugins look that good for the ui
 * card and the main ui"*).
 *
 * One door for a card's picture in small and a face's in large. Which answer is asked of the
 * engine is the one rule (`pictureRule.ts`):
 *
 * - an instrument: the note it plays (`NotePicture`);
 * - a note device: what it does to a played phrase (`PhrasePicture`, TASK-679L);
 * - an audio effect: the picture it declares, measured (`ShapePicture`: a curve over frequency,
 *   a transfer, its levels) — and where the engine says that picture has nothing to draw, or the
 *   device declares a live one or none, **its own answer to a hit** (`HitPicture`);
 * - anything else: nothing.
 *
 * ⚠ Each branch is its own component, so each asks only its own command; a device's hit is
 * asked only once its declared picture has said it has nothing to draw.
 */

import type { ComponentType } from 'react';
import { useTranslation } from 'react-i18next';

import type { TimeView } from '../../../bindings/TimeView';
import type { Visual } from '../../../bindings/Visual';
import { isOn, type Found } from '../m13b/controls';
import { READINGS, readingAt } from '../m13b/readings';

import { familyOf, type Family } from './families';
import { dbText, peakText, readoutTime } from './geometry';
import { NotePicture } from './NotePicture';
import { PhrasePicture } from './PhrasePicture';
import { DELAY_READINGS, type PictureInput, type PictureSize, type ScreenReadout } from './parts';
import { pictureAsked } from './pictureRule';
import { DelayPicture, ReverbPicture } from './Pictures';
import { CurvePicture, ShapePicture, type PictureLive } from './ShapePictures';
import { useDeviceAnswer, useNoteView } from './useDeviceView';

/** A reading by its slot, or `null`. */
function at(readings: readonly number[] | null, slot: number): number | null {
  return readings === null ? null : readingAt(readings, slot);
}

/** ⛔ **Wavelyne Reverb's picture**, its live figures on a face's bar. */
export function ReverbPictureFor({ view, readings, found, size, testId }: PictureInput) {
  const { t } = useTranslation();
  const slot = READINGS.reverb;
  const rt60 = at(readings, slot.rt60);
  const taken = at(readings, slot.dynamicsDb);
  const readouts: ScreenReadout[] = [
    { key: 'rt60', label: t('look.rt60'), value: readoutTime(rt60) },
    {
      key: 'duck',
      label: t('look.duck'),
      value: dbText(taken === null || Math.abs(taken) < 0.05 ? null : -Math.abs(taken)),
    },
    { key: 'out', label: t('look.out'), value: peakText(at(readings, slot.outPeak)) },
  ];
  return (
    <ReverbPicture
      view={view}
      rt60={rt60}
      outPeak={at(readings, slot.outPeak)}
      frozen={isOn(found.get('freeze')?.param)}
      size={size}
      readouts={readouts}
      testId={testId}
    />
  );
}

/** ⛔ **Wavelyne Delay's picture**, its live figures on a face's bar. */
export function DelayPictureFor({ view, readings, found, size, testId }: PictureInput) {
  const { t } = useTranslation();
  const slot = DELAY_READINGS;
  const line1 = at(readings, slot.line1S);
  const line2 = at(readings, slot.line2S);
  const feed = at(readings, slot.feed1);
  const duck = at(readings, slot.duckDb);
  const readouts: ScreenReadout[] = [
    { key: 'left', label: t('look.left'), value: readoutTime(line1) },
    { key: 'right', label: t('look.right'), value: readoutTime(line2) },
    {
      key: 'feedback',
      label: t('look.feedback'),
      value: feed === null || !Number.isFinite(feed) ? '—' : `${String(Math.round(feed * 100))} %`,
    },
    {
      key: 'duck',
      label: t('look.duck'),
      value: dbText(duck === null || duck < 0.05 ? null : -duck),
    },
  ];
  return (
    <DelayPicture
      view={view}
      lines={[line1, line2]}
      outPeak={at(readings, slot.echoPeak)}
      frozen={isOn(found.get('freeze')?.param)}
      size={size}
      readouts={readouts}
      testId={testId}
    />
  );
}

/**
 * ⛔ The two devices the picture was built on, each with its own live figures (its readings'
 * slots are its own). Every other device's hit is drawn by [[HitPicture]]'s general rule.
 */
const OWN_HIT: Readonly<Record<string, ComponentType<PictureInput>>> = {
  reverb: ReverbPictureFor,
  delay: DelayPictureFor,
};

/**
 * ⛔⛔ **Any audio effect's answer to a hit** — drawn the way the ENGINE says that answer is
 * best drawn (`TimeView.kind`), never by the device's name:
 *
 * - `echoes`: one that repeats, on the delay's time line, each echo in its three bands;
 * - `tail`: one that rings on, as its energy over time in three bands, as the reverb's tail is
 *   (and a reverb's walls, where the answer has them);
 * - `response`: one over in a blink — a chorus, a phaser, a width control — as **what it does at
 *   each frequency**: the spectrum of that same answer, on the curve picture. On a time line it
 *   was one spike at the left edge, the same spike for twenty devices.
 *
 * ⚠ `outLevel` is the level coming out now (linear, the engine's own measure of the device as
 * it plays): the meter beside a face's plot. With none, the meter is unlit.
 */
export function HitPicture({
  typeId,
  view,
  readings,
  found,
  family,
  outLevel = null,
  live,
  size,
  testId,
}: PictureInput & {
  readonly typeId: string;
  readonly family: Family;
  readonly outLevel?: number | null;
  /** The sound now, behind a short answer's spectrum. */
  readonly live?: PictureLive | null | undefined;
}) {
  const { t } = useTranslation();
  const Own = OWN_HIT[typeId];
  if (Own !== undefined) {
    return <Own view={view} readings={readings} found={found} size={size} testId={testId} />;
  }
  if (view !== null && view.kind === 'response') {
    return (
      <CurvePicture curve={view.response} family={family} size={size} testId={testId} live={live} />
    );
  }
  const words = { family, title: t('look.hitTitle'), label: t('look.hitPicture') };
  const frozen = isOn(found.get('freeze')?.param);
  const readouts: ScreenReadout[] = [
    { key: 'out', label: t('look.out'), value: peakText(outLevel) },
  ];
  if (view !== null && view.kind === 'echoes') {
    // ⚠ Echoes are echoes whichever device repeats them: the delay's own title and sentence.
    return (
      <DelayPicture
        view={view}
        lines={[null, null]}
        outPeak={outLevel}
        frozen={frozen}
        size={size}
        readouts={readouts}
        testId={testId}
        family={family}
      />
    );
  }
  return (
    <ReverbPicture
      view={view}
      rt60={null}
      outPeak={outLevel}
      frozen={frozen}
      size={size}
      readouts={readouts}
      testId={testId}
      {...words}
    />
  );
}

/** What a device's picture is asked with, and drawn at. */
export interface DevicePictureInput {
  readonly typeId: string;
  /** The card's: `note`, `instrument` or `audio`. */
  readonly domain: string;
  /** The picture the device declares (`Face.visual`). */
  readonly visual: Visual;
  readonly track: string;
  readonly device: string;
  /** The device's controls by id (a card's are its own few). */
  readonly found: ReadonlyMap<string, Found>;
  /** The device's live readings, on a face; `null` on a card. */
  readonly readings: readonly number[] | null;
  /** The level coming out now, linear, on a face. */
  readonly outLevel?: number | null;
  /** ⛔ The sound now (a face's, while it plays): a dot on a curve, a spectrum behind one. */
  readonly live?: PictureLive | null | undefined;
  /** What the device's controls read now: the picture is asked again when it moves. */
  readonly revision: string;
  readonly size: PictureSize;
  readonly testId: string;
}

/** An instrument's picture: the note it plays, as it sounds now. */
function NoteFor({ track, device, revision, size, testId }: DevicePictureInput) {
  const view = useNoteView(track, device, revision);
  return <NotePicture view={view} size={size} testId={testId} />;
}

/** ⛔ A note device's phrase: waiting until it answers; nothing where the engine has none. */
function PhraseFor({ track, device, revision, size, testId }: DevicePictureInput) {
  const answer = useDeviceAnswer('phrase_view', track, device, revision);
  if (answer.answered && answer.view === null) return null;
  return <PhrasePicture view={answer.view} size={size} testId={testId} />;
}

/** A hit's answer drawn: waiting until it answers; nothing where the engine has none. */
function hitOf(
  input: DevicePictureInput,
  answer: { readonly answered: boolean; readonly view: TimeView | null },
) {
  // ⛔ Answered with none: a device this build declares and does not make. No picture, rather
  // than a screen that waits for an answer that already came.
  if (answer.answered && answer.view === null) return null;
  return (
    <HitPicture
      typeId={input.typeId}
      view={answer.view}
      readings={input.readings}
      found={input.found}
      family={familyOf(input.typeId, input.domain) ?? 'utility'}
      outLevel={input.outLevel ?? null}
      live={input.live}
      size={input.size}
      testId={input.testId}
    />
  );
}

/** An audio effect's own answer to a hit. */
function HitFor(input: DevicePictureInput) {
  return hitOf(input, useDeviceAnswer('time_view', input.track, input.device, input.revision));
}

/**
 * ⛔ An audio effect's declared picture — and its hit, asked only once the engine has said the
 * declared picture has nothing to draw (or that it has no such picture at all).
 */
function ShapeFor(input: DevicePictureInput) {
  const shape = useDeviceAnswer('shape_view', input.track, input.device, input.revision);
  const hitInstead = shape.answered && (shape.view === null || !shape.view.drawn);
  const hit = useDeviceAnswer(
    'time_view',
    hitInstead ? input.track : undefined,
    input.device,
    input.revision,
  );
  if (hitInstead) return hitOf(input, hit);
  return (
    <ShapePicture
      view={shape.view}
      declared={input.visual}
      family={familyOf(input.typeId, input.domain) ?? 'utility'}
      size={input.size}
      testId={input.testId}
      live={input.live}
    />
  );
}

/** ⛔⛔ **A stock device's picture**, by the one rule — nothing for a device that draws none. */
export function DevicePicture(input: DevicePictureInput) {
  switch (pictureAsked(input.typeId, input.domain, input.visual)) {
    case 'note':
      return <NoteFor {...input} />;
    case 'shape':
      return <ShapeFor {...input} />;
    case 'time':
      return <HitFor {...input} />;
    case 'phrase':
      return <PhraseFor {...input} />;
    default:
      return null;
  }
}
