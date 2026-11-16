/**
 * ⛔⛔ **What a device's choices are called, in the producer's own language** — charter rule 6,
 * all 18 locales: every stock device's modes, styles, types and shapes read in English in every
 * language until this file.
 *
 * ▶ The key comes from the BACKEND (`ParamSpec::choice_key`, carried as
 * `PanelParam.choiceKeys`), never slugged here, for the reason the control labels' is: a renamed
 * choice produces a key the locale gate reports as missing rather than a panel that quietly
 * reverts to English. One key per meaning, shared across the roster — `Off` is one string for
 * every device — and a word with two meanings (`Peak`, the detector, and `Peak`, the EQ band's
 * shape) has two keys.
 *
 * ⚠ **The English choice is the fallback and it is the right one**: a choice whose translation
 * has not been written yet reads in English, which a producer can still use, where the key would
 * put `controlChoices.lowShelf` in the middle of a panel.
 *
 * ⛔ **Every control that SHOWS a choice draws it through here**: the panel's dropdowns and
 * switches (`DevicePanel`), a knob over a selector (`ParamKnob`) and every device face. The
 * value stays the choice's INDEX; only what is drawn is translated.
 */

import i18next, { type ResourceStore, type TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import { LOCALE_CODES } from '../../i18n/locales';

import CHOICE_WIDTHS from './choiceWidths.json';

/** What these helpers read of a control: its English choices and their keys, in order. */
export type ChoiceParam = Pick<PanelParam, 'choices' | 'choiceKeys'>;

/**
 * ⛔ **Choice `index` of `param`, in the producer's language** — `controlChoices.<key>`, falling
 * back to the English choice. ⚠ An index past the end is the empty string, never `undefined`
 * drawn as text.
 */
export function choiceLabel(t: TFunction, param: ChoiceParam, index: number): string {
  const english = param.choices[index] ?? '';
  const key = param.choiceKeys[index];
  if (key === undefined || key === '') return english;
  return t(`controlChoices.${key}`, { defaultValue: english });
}

/** Every choice of `param`, in order, in the producer's language. */
export function choiceLabels(t: TFunction, param: ChoiceParam): string[] {
  return param.choices.map((_, index) => choiceLabel(t, param, index));
}

/**
 * ⛔ **The options a selector draws** — a `Selector`, a kit `Dropdown` or a `Segmented`: each
 * choice's INDEX as its value (what `onParam` sends), its translation as its label.
 */
export function choiceOptions(
  t: TFunction,
  param: ChoiceParam,
): { readonly value: string; readonly label: string }[] {
  return param.choices.map((_, index) => ({
    value: String(index),
    label: choiceLabel(t, param, index),
  }));
}

/** {@link choiceLabels}, as a hook: every choice of `param`, translated. */
export function useChoiceLabels(param: ChoiceParam): string[] {
  const { t } = useTranslation();
  return choiceLabels(t, param);
}

/**
 * {@link choiceLabel}, as a hook: the choice `param` stands at (its value, rounded), or choice
 * `index` when one is named.
 */
export function useChoiceLabel(
  param: ChoiceParam & Pick<PanelParam, 'value'>,
  index: number = Math.round(param.value),
): string {
  const { t } = useTranslation();
  return choiceLabel(t, param, index);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────

/**
 * What a face draws a control as — THE LAYOUT PASS's look (`design-system/freally-wavelyne/
 * MASTER.md`): a continuous control a knob, on and off an icon toggle, two to five short choices
 * a segmented switch, anything else a dropdown.
 */
export type ChoiceControlKind = 'knob' | 'toggle' | 'segmented' | 'dropdown';

/** ⚠ A segmented switch holds this many choices at most. */
const SEGMENTS = 5;

/** ⚠ …and each of them this many columns at most, in every language. */
export const SHORT = 9;

/**
 * ⚠ **The wide scripts: a character of these fills two columns** — Hangul, the CJK ideographs and
 * their punctuation, kana, and the fullwidth forms. Four Japanese characters take the room of
 * eight Latin ones.
 */
const WIDE =
  /[\u{1100}-\u{115F}\u{2E80}-\u{A4CF}\u{AC00}-\u{D7A3}\u{F900}-\u{FAFF}\u{FE30}-\u{FE4F}\u{FF00}-\u{FF60}\u{FFE0}-\u{FFE6}]/u;

/** A string's characters as a reader counts them: a base and its marks are one. */
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** How many columns `text` fills: a character one, a wide script's two. */
export function columns(text: string): number {
  let width = 0;
  for (const { segment } of graphemes.segment(text)) width += WIDE.test(segment) ? 2 : 1;
  return width;
}

/** Each choice key's widest string in any language, read once; forgotten when a string is added. */
let widest = new Map<string, number>();
/** The store `widest` was read from, so a store that is new (or re-initialised) is read afresh. */
let readFrom: ResourceStore | undefined;

/** The widest of choice key `key`'s strings in the 18 catalogues; 0 for a key none of them has. */
function widestTranslation(key: string): number {
  // ⚠ `undefined` until i18next is initialised: then only the English choice is measured.
  const store = i18next.store as ResourceStore | undefined;
  if (store === undefined) return 0;
  if (store !== readFrom) {
    readFrom = store;
    widest = new Map();
    const forget = () => {
      widest = new Map();
    };
    store.on('added', forget);
    store.on('removed', forget);
  }
  const known = widest.get(key);
  if (known !== undefined) return known;
  // ⛔ **Every shipped language, loaded or not** (review of M12–M14's gates): since the
  // catalogues load only when chosen (TASK-679D), the store holds English and the language in
  // use — so Erosion Clock's Sync, *Синхронизация* in Russian, drew a segment in English and a
  // dropdown in Russian. `choiceWidths.json` holds each choice too wide for a segment in some
  // shipped language (`choiceWidths.test.ts` writes it from the 18 catalogues and holds it to
  // them), so the face is the same in every language, as this rule says.
  let width = (CHOICE_WIDTHS as Readonly<Record<string, number>>)[key] ?? 0;
  for (const code of LOCALE_CODES) {
    const text: unknown = i18next.getResource(code, 'translation', `controlChoices.${key}`);
    if (typeof text === 'string') width = Math.max(width, columns(text));
  }
  widest.set(key, width);
  return width;
}

/**
 * ⚠ **How much room a family of faces gives a segmented switch's words, and which words it
 * measures.** {@link SEGMENT_ROOM} holds every one there is.
 */
export interface SegmentRoom {
  /** The most one choice may fill (unbounded when not given). */
  readonly each?: number;
  /** The most all the choices may fill between them (unbounded when not given). */
  readonly together?: number;
  /**
   * Which words are measured: every shipped language's (in columns, a wide script's character
   * two), the English alone, or the language in use (both in letters, as those faces counted).
   */
  readonly measured: 'everyLanguage' | 'english' | 'languageInUse';
}

/**
 * ⛔⛔ **EVERY ROOM A FACE MEASURES A SEGMENT BY — THE ONE TABLE** (the gates of M12–M14,
 * 2026-11-16; *never two of the same*).
 *
 * ▶ `rule` is THE rule: every language, nine columns a choice. The rest are the limits each
 * family of faces was built to before it, which stood as nine copies of the same few lines with
 * a different number in each: kept here EXACTLY as they drew, so no face changed with the fold.
 *
 * ⚠ **They disagree, and THE LOOK settles it** (TASK-679C). Held to `rule`, 171 of the 579
 * choice controls on the faces with a fixture would turn from a segmented switch into a
 * dropdown, in English too: one long word in one language is enough (*Off* is *Desactivado* in
 * Spanish, eleven columns, so every switch with an *Off* in it). Held to their own, a face
 * measured in English crowds in a long language, and one measured in the language in use is a
 * different layout in each. ⛔ A new face takes `rule`; a row is never added here.
 */
export const SEGMENT_ROOM = {
  /** ⛔ The rule: Grain Layers, and every face from here on. */
  rule: { each: SHORT, measured: 'everyLanguage' },
  /** Phase M12's flagship faces: Wavelyne EQ, the compressors, the Limiter, Resonance. */
  m12Flagship: { each: 9, measured: 'languageInUse' },
  /** Phase M12's dynamics faces: the gates, the De-Esser, the Transient Shaper, Multiband. */
  m12Dynamics: { each: 10, measured: 'languageInUse' },
  /** Phase M13's flagship faces: Chorus, Phaser, Flanger, Filter, Clipper, Tape and the rest. */
  m13Flagship: { each: 13, measured: 'english' },
  /** Phase M13's rooms (Voice Changer, Reverb, Plate, Room) and Wavelyne Echo Reverb. */
  m13Rooms: { together: 36, measured: 'english' },
  /** Phase M13's Pitch Delay, Lo-Fi and Stutter. */
  m13Tools: { each: 12, measured: 'english' },
  /** Wavelyne Shaper. */
  shaper: { each: 10, measured: 'english' },
  /** Wavelyne Wavetable. */
  wavetable: { each: 9, measured: 'english' },
} as const satisfies Readonly<Record<string, SegmentRoom>>;

/** How much of a segment's room choice `index` of `param` fills, as `room` measures it. */
function filled(param: ChoiceParam, index: number, room: SegmentRoom): number {
  const english = param.choices[index] ?? '';
  const key = param.choiceKeys[index];
  if (room.measured === 'english') return english.length;
  if (room.measured === 'languageInUse') {
    if (key === undefined || key === '') return english.length;
    return i18next.t(`controlChoices.${key}`, { defaultValue: english }).length;
  }
  const translated = key === undefined || key === '' ? 0 : widestTranslation(key);
  return Math.max(columns(english), translated);
}

/**
 * ⛔⛔ **What a face draws `param` as** — the one function every face asks, by its choices in
 * EVERY language unless a family built before the rule names its own room ({@link SEGMENT_ROOM}).
 *
 * ▶ GrainLayersFace picked a segmented switch when its choices were few and each was short — in
 * English. The panel draws them in the producer's language (`choiceLabel`), so a list that fitted
 * in English gave Erosion Clock's `Синхронизация` the room of `Sync`. ⚠ The rule measures a
 * choice by its widest string in any of the 18 catalogues (and its English, for a key none has
 * yet), never the current language's: a face whose controls changed shape when the language
 * changed would be a different layout in every language, and the one nobody checked would crowd.
 */
export function choiceControlKind(
  param: ChoiceParam,
  room: SegmentRoom = SEGMENT_ROOM.rule,
): ChoiceControlKind {
  const { choices } = param;
  if (choices.length === 0) return 'knob';
  if (choices.length === 2 && choices[0] === 'Off') return 'toggle';
  if (choices.length > SEGMENTS) return 'dropdown';
  const each = choices.map((_, index) => filled(param, index, room));
  const together = each.reduce((sum, width) => sum + width, 0);
  const fits =
    each.every((width) => width <= (room.each ?? Infinity)) &&
    together <= (room.together ?? Infinity);
  return fits ? 'segmented' : 'dropdown';
}
