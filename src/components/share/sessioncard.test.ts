/**
 * ⛔⛔ **THE SESSION CARD'S OWN GATES** — TASK-121, § F-31.
 *
 * `session_card.spec.ts` in the build spec asks for three things: it renders in
 * both themes, **the room code is absent unless explicitly enabled**, and **no
 * filesystem path appears in the output**.
 *
 * ⚠ **These assert over the DRAWN RESULT, not over the source.** A test that
 * grepped `drawCard.ts` for `roomCode` would pass whether or not the branch ever
 * ran — the exact vacuous shape recorded in
 * [[lesson-gates-that-match-their-own-text]]. These record every string the draw
 * actually asked the canvas to paint and assert over that list.
 */

import { describe, expect, it } from 'vitest';

import {
  CARD_HEIGHT,
  CARD_WIDTH,
  MAX_CODE_CHARS_ON_CARD,
  drawSessionCard,
  fitsOnCard,
} from './drawCard';

import type { Card, Labels, Palette } from './drawCard';

const DARK: Palette = {
  background: '#101012',
  ink: '#f4f4f5',
  dim: '#a1a1aa',
  accent: '#e11d48',
};

const LIGHT: Palette = {
  background: '#fafafa',
  ink: '#18181b',
  dim: '#52525b',
  accent: '#be123c',
};

/**
 * ⛔ A recording context: every `fillText` is kept, so a test can ask what was
 * actually painted rather than what the code looks like.
 *
 * ⚠ `jsdom` has no canvas implementation at all, so a real `getContext('2d')`
 * would be `null` here. Recording is not a convenience — it is the only way to
 * assert on the output in this environment.
 */
function recorder(): { ctx: CanvasRenderingContext2D; painted: string[] } {
  const painted: string[] = [];
  const ctx = {
    fillStyle: '',
    font: '',
    globalAlpha: 1,
    textAlign: 'left' as CanvasTextAlign,
    textBaseline: 'alphabetic' as CanvasTextBaseline,
    fillRect: () => {},
    fillText: (text: string) => {
      painted.push(text);
    },
    measureText: (text: string) => ({ width: text.length * 10 }),
  } as unknown as CanvasRenderingContext2D;
  return { ctx, painted };
}

function card(overrides: Partial<Card> = {}): Card {
  return {
    bpm: 174,
    scaleRoot: 9,
    seconds: 222,
    shape: Array.from({ length: 96 }, (_, index) => (index % 8) / 8),
    roomCode: null,
    ...overrides,
  };
}

/**
 * ⚠ **What `SessionCard.tsx` reads out of the catalogue**, standing in for
 * i18next. The card draws these verbatim, so a test that passed German here
 * would see German on the canvas — which is the property
 * `draws the words it is given, in whatever language they arrive in` asserts.
 */
function labels(overrides: Partial<Labels> = {}): Labels {
  return {
    scale: 'Minor',
    tracks: '12 tracks',
    clips: '48 clips',
    direction: 'ltr',
    ...overrides,
  };
}

/** Where one `fillText` actually landed, horizontally, and in which direction. */
interface Placed {
  readonly text: string;
  readonly left: number;
  readonly right: number;
  readonly direction: string;
}

/**
 * ⛔ A context that models the two canvas properties a document's direction
 * reaches: `direction` defaults to `inherit` — the `<html dir>` of the page
 * the canvas lives in — and `textAlign` defaults to `start`, which under an
 * inherited `rtl` anchors the text's RIGHT edge at `x`.
 *
 * ⚠ The widths are the same fake 10 px per character the recorder above uses;
 * what is asserted is which side of `x` the text went, not its exact size.
 */
function placer(documentDirection: 'ltr' | 'rtl'): {
  ctx: CanvasRenderingContext2D;
  placed: Placed[];
} {
  const placed: Placed[] = [];
  const state = { textAlign: 'start', direction: 'inherit' };
  const ctx = {
    fillStyle: '',
    font: '',
    globalAlpha: 1,
    textBaseline: 'alphabetic',
    get textAlign() {
      return state.textAlign;
    },
    set textAlign(value: string) {
      state.textAlign = value;
    },
    get direction() {
      return state.direction;
    },
    set direction(value: string) {
      state.direction = value;
    },
    fillRect: () => {},
    measureText: (text: string) => ({ width: text.length * 10 }),
    fillText: (text: string, x: number) => {
      const width = text.length * 10;
      const direction = state.direction === 'inherit' ? documentDirection : state.direction;
      const align = state.textAlign;
      const rightAnchored =
        align === 'right' ||
        (align === 'start' && direction === 'rtl') ||
        (align === 'end' && direction === 'ltr');
      const left = align === 'center' ? x - width / 2 : rightAnchored ? x - width : x;
      placed.push({ text, left, right: left + width, direction });
    },
  } as unknown as CanvasRenderingContext2D;
  return { ctx, placed };
}

describe('the session card', () => {
  it('draws the tempo, the key and the counts', () => {
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card(), DARK, labels());
    const all = painted.join(' | ');
    expect(all).toContain('174');
    expect(all).toContain('BPM');
    // ⚠ A 9 is `A`, and `Minor` is the catalogue's word — the same key the scale
    // picker draws, which is exactly the point of passing it in.
    expect(all).toContain('A Minor');
    expect(all).toContain('12 tracks');
    expect(all).toContain('48 clips');
    // 222 seconds is 3:42.
    expect(all).toContain('3:42');
    expect(all).toContain('WAVELYNE');
  });

  it('⛔⛔ never draws the room code unless it was explicitly enabled', () => {
    // ⛔ § F-31: "The room code is off by default."
    //
    // ⚠ **THE FIRST VERSION OF THIS TEST WAS VACUOUS AND ITS OWN SABOTAGE PROVED
    // IT.** It asserted that the painted text did not CONTAIN the code string —
    // so a draw changed to `if (true)` with `String(card.roomCode)` painted the
    // word "null" and the assertion still passed. ▶ It now compares the whole
    // painted list against the enabled one: turning the toggle on must add
    // EXACTLY ONE entry, and that entry must be the code. There is nothing a
    // wrongly-unconditional branch can paint that this does not see.
    const off = recorder();
    drawSessionCard(off.ctx, card({ roomCode: null }), DARK, labels());

    const on = recorder();
    drawSessionCard(on.ctx, card({ roomCode: 'WAVELYNE-7Q4X' }), DARK, labels());

    expect(on.painted.length, 'enabling the code did not add exactly one drawn string').toBe(
      off.painted.length + 1,
    );
    expect(on.painted).toEqual([...off.painted, 'WAVELYNE-7Q4X']);
    // ⚠ And the off case painted nothing extra at all — not the code, not an
    // empty string, not "null".
    expect(off.painted.every((text) => text.trim() !== '')).toBe(true);
    expect(off.painted).not.toContain('null');
    expect(off.painted).not.toContain('undefined');
  });

  it('⛔ an empty room code is treated as no room code', () => {
    // ⚠ `''` is not a code and must not reserve a slot on the card.
    const empty = recorder();
    drawSessionCard(empty.ctx, card({ roomCode: '' }), DARK, labels());
    const none = recorder();
    drawSessionCard(none.ctx, card({ roomCode: null }), DARK, labels());
    expect(empty.painted).toEqual(none.painted);
  });

  it('⛔⛔ never draws a filesystem path, because there is nowhere to put one', () => {
    // ⛔ § F-31: "Never include a file path, a sample name from disk, or a peer's
    // handle." The Rust facts have no String field, and `Card` adds only
    // `roomCode` — so the strongest assertion available is that nothing
    // path-shaped reaches the canvas even when the room code is a hostile value.
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card({ roomCode: 'C:/Users/mike/Secret/unreleased.wav' }), DARK, labels());
    const all = painted.join(' | ');
    // ⚠ The room code IS drawn — it is the one field the producer opted into —
    // so this asserts the shape of what a card can hold, not that the string was
    // filtered. What matters is that NOTHING ELSE on the card is free text: a
    // project name, a track name and a sample name have no field at all.
    const withoutCode = painted.filter(
      (text) => !text.includes('C:/Users/mike/Secret/unreleased.wav'),
    );
    expect(withoutCode.join(' | ')).not.toContain('/');
    expect(withoutCode.join(' | ')).not.toContain('\\');
    expect(withoutCode.join(' | ')).not.toContain('.wav');
    expect(all).toContain('174');
  });

  it('renders the same content in both themes', () => {
    // ⛔ The build spec's "renders in both themes". The palette changes what is
    // drawn WITH, never what is drawn — a card that lost its key in light mode
    // would be a card somebody posts with a hole in it.
    const dark = recorder();
    drawSessionCard(dark.ctx, card(), DARK, labels());
    const light = recorder();
    drawSessionCard(light.ctx, card(), LIGHT, labels());
    expect(light.painted).toEqual(dark.painted);
  });

  it('⛔ draws the words it is given, in whatever language they arrive in', () => {
    // ⛔⛔ **THE CARD HELD ITS OWN ENGLISH.** A thirteen-arm switch in this file
    // returned `"harmonic minor"`, so a German producer's shared card said
    // *harmonic minor* where their own scale picker says *Harmonisch Moll* —
    // a visible disagreement on the one artefact designed to be posted
    // publicly, and the same shape as the sharp glyph below.
    //
    // ⚠ **This goes red the moment a word is hard-coded back in.** It asserts
    // the German strings ARE on the canvas and that no English one is: a draw
    // that ignored `labels` and switched on a kind again could not pass it.
    const { ctx, painted } = recorder();
    drawSessionCard(
      ctx,
      card(),
      DARK,
      labels({ scale: 'Harmonisch Moll', tracks: '12 Spuren', clips: '48 Clips' }),
    );
    const all = painted.join(' | ');
    expect(all).toContain('A Harmonisch Moll');
    expect(all).toContain('12 Spuren');
    expect(all).toContain('48 Clips');
    expect(all).not.toContain('minor');
    expect(all).not.toContain('tracks');
    expect(all).not.toContain('clips');
  });

  it('⛔ spells a sharp the way the rest of the app spells it', () => {
    // ⛔ **The card used `C♯` where the piano roll, the keyboard and the scale
    // picker all use `C#`.** Three surfaces said one thing and the shareable
    // one said another. All four now read the same table, so this asserts the
    // glyph a producer actually sees.
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card({ scaleRoot: 1 }), DARK, labels());
    const all = painted.join(' | ');
    expect(all).toContain('C# Minor');
    expect(all).not.toContain('♯');
  });

  it('⛔⛔ never draws a room code that is too long to read off the picture', () => {
    // ⛔⛔ **A WAVELYNE ROOM CODE IS THE WHOLE SDP OFFER.** `wavelyne_link::code` says
    // it in its own header: *"the code contains the host's public IP address"*,
    // and *"a four-peer SDP with every candidate a laptop can gather is a few
    // kilobytes"*. The toggle drew that at 28px on a 1200-pixel canvas — off the
    // left edge, across the shape and the mark, keeping only the tail. Nobody
    // could join from it.
    //
    // ⛔⛔ **AND THE OBVIOUS FIX IS THE DANGEROUS ONE.** Shrinking or wrapping it
    // to fit would publish the producer's public IP, permanently, on the one
    // artefact designed to be posted in public. ▶ So it is not drawn at all, and
    // this asserts the painted list is IDENTICAL to the no-code case — nothing
    // partial, nothing truncated, nothing extra.
    const realistic = `WAVELYNE1 ${'aZ9_-bY8'.repeat(250)}`;
    expect(realistic.length).toBeGreaterThan(1_000);

    const none = recorder();
    drawSessionCard(none.ctx, card({ roomCode: null }), DARK, labels());
    const long = recorder();
    drawSessionCard(long.ctx, card({ roomCode: realistic }), DARK, labels());

    expect(long.painted).toEqual(none.painted);
    expect(long.painted.join(' | ')).not.toContain('WAVELYNE1');
  });

  it('⚠ still draws a code short enough to read', () => {
    // ⛔ Anti-vacuity for the test above: a rule that dropped EVERY code would
    // pass it while quietly deleting the feature.
    const short = 'WAVELYNE-7Q4X';
    expect(fitsOnCard(short)).toBe(true);
    expect(fitsOnCard('x'.repeat(MAX_CODE_CHARS_ON_CARD))).toBe(true);
    expect(fitsOnCard('x'.repeat(MAX_CODE_CHARS_ON_CARD + 1))).toBe(false);
    expect(fitsOnCard(null)).toBe(false);
    expect(fitsOnCard(''), 'an empty code is not a code').toBe(false);

    const none = recorder();
    drawSessionCard(none.ctx, card({ roomCode: null }), DARK, labels());
    const on = recorder();
    drawSessionCard(on.ctx, card({ roomCode: short }), DARK, labels());
    expect(on.painted).toEqual([...none.painted, short]);
  });

  it('⛔ drops a code that MEASURES too wide even when its length passes', () => {
    // ⛔ **The character count is a cheap predicate; the draw measures.** A card
    // is rendered on somebody else's machine in somebody else's fonts, so a
    // short code in a very wide face must still be dropped rather than run off
    // the canvas. ⚠ This recorder reports 200px per character, which no real
    // face does — that is the point: it drives the measurement branch, which a
    // length check alone can never reach.
    const wide = recorder();
    (wide.ctx as unknown as { measureText: (text: string) => { width: number } }).measureText = (
      text: string,
    ) => ({ width: text.length * 200 });
    drawSessionCard(wide.ctx, card({ roomCode: 'WAVELYNE-7Q4X' }), DARK, labels());

    const none = recorder();
    drawSessionCard(none.ctx, card({ roomCode: null }), DARK, labels());
    expect(wide.painted).toEqual(none.painted);
  });

  /**
   * ⛔⛔ **CRB9 — AN ARABIC PRODUCER'S CARD WAS DRAWN OFF THE CANVAS.** The draw
   * never set `textAlign` or `direction`, so both came from the canvas
   * defaults: `start`, resolved against the `<html dir="rtl">` the canvas
   * inherits. Every line placed at x=80 was anchored by its RIGHT edge — the
   * tempo, the key, the counts and the mark ran leftwards off the card, and the
   * PNG kept a sliver of each.
   */
  it('⛔⛔ keeps every line on the card when the page is right-to-left', () => {
    const { ctx, placed } = placer('rtl');
    drawSessionCard(
      ctx,
      card({ roomCode: 'WAVELYNE-7Q4X' }),
      DARK,
      labels({ scale: 'صغير', tracks: '12 مسارًا', clips: '48 مقطعًا', direction: 'rtl' }),
    );

    expect(placed.length).toBeGreaterThan(4);
    for (const line of placed) {
      expect(
        line.left,
        `"${line.text}" starts off the left edge of the card`,
      ).toBeGreaterThanOrEqual(0);
      expect(line.right, `"${line.text}" runs off the right edge`).toBeLessThanOrEqual(CARD_WIDTH);
    }
  });

  it('⛔ lays the translated words out in their own direction', () => {
    // ⚠ The words are Arabic; the direction is what orders the number, the
    // separator and the word inside each line, so it is asserted where the
    // words are painted — and the Latin-only lines stay left-to-right.
    const { ctx, placed } = placer('rtl');
    drawSessionCard(
      ctx,
      card(),
      DARK,
      labels({ scale: 'صغير', tracks: '12 مسارًا', clips: '48 مقطعًا', direction: 'rtl' }),
    );

    const worded = placed.filter(
      (line) => line.text.includes('صغير') || line.text.includes('مسار'),
    );
    expect(worded).toHaveLength(2);
    for (const line of worded) expect(line.direction, line.text).toBe('rtl');
    expect(placed.find((line) => line.text === 'WAVELYNE')?.direction).toBe('ltr');
  });

  it('⚠ a left-to-right card is placed exactly where it always was', () => {
    // Anti-regression: the fix must not move an English card by a pixel.
    const { ctx, placed } = placer('ltr');
    drawSessionCard(ctx, card(), DARK, labels());
    expect(placed.find((line) => line.text === '174')?.left).toBe(80);
    expect(placed.find((line) => line.text === 'A Minor')?.left).toBe(80);
    expect(placed.find((line) => line.text === 'WAVELYNE')?.left).toBe(80);
  });

  it('is the size chat clients preview well', () => {
    expect(CARD_WIDTH).toBe(1200);
    expect(CARD_HEIGHT).toBe(630);
  });

  it('survives an empty session without drawing nonsense', () => {
    // ⚠ A producer who presses the key on a fresh project gets a card, not a
    // crash and not an empty rectangle.
    const { ctx, painted } = recorder();
    drawSessionCard(
      ctx,
      card({ bpm: 120, seconds: 0, shape: [] }),
      DARK,
      labels({ tracks: '0 tracks', clips: '0 clips' }),
    );
    const all = painted.join(' | ');
    expect(all).toContain('120');
    expect(all).toContain('0 tracks');
    expect(all).toContain('0:00');
    expect(all).toContain('WAVELYNE');
  });
});
