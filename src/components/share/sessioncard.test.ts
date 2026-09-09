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
 * [[ronin-gates-that-match-their-own-text]]. These record every string the draw
 * actually asked the canvas to paint and assert over that list.
 */

import { describe, expect, it } from 'vitest';

import { CARD_HEIGHT, CARD_WIDTH, drawSessionCard } from './drawCard';

import type { Card, Palette } from './drawCard';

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
    scaleKind: 'minor',
    tracks: 12,
    clips: 48,
    seconds: 222,
    shape: Array.from({ length: 96 }, (_, index) => (index % 8) / 8),
    roomCode: null,
    ...overrides,
  };
}

describe('the session card', () => {
  it('draws the tempo, the key and the counts', () => {
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card(), DARK);
    const all = painted.join(' | ');
    expect(all).toContain('174');
    expect(all).toContain('BPM');
    // A 9 with a minor scale is A minor.
    expect(all).toContain('A minor');
    expect(all).toContain('12 tracks');
    expect(all).toContain('48 clips');
    // 222 seconds is 3:42.
    expect(all).toContain('3:42');
    expect(all).toContain('RONIN');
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
    drawSessionCard(off.ctx, card({ roomCode: null }), DARK);

    const on = recorder();
    drawSessionCard(on.ctx, card({ roomCode: 'RONIN-7Q4X' }), DARK);

    expect(on.painted.length, 'enabling the code did not add exactly one drawn string').toBe(
      off.painted.length + 1,
    );
    expect(on.painted).toEqual([...off.painted, 'RONIN-7Q4X']);
    // ⚠ And the off case painted nothing extra at all — not the code, not an
    // empty string, not "null".
    expect(off.painted.every((text) => text.trim() !== '')).toBe(true);
    expect(off.painted).not.toContain('null');
    expect(off.painted).not.toContain('undefined');
  });

  it('⛔ an empty room code is treated as no room code', () => {
    // ⚠ `''` is not a code and must not reserve a slot on the card.
    const empty = recorder();
    drawSessionCard(empty.ctx, card({ roomCode: '' }), DARK);
    const none = recorder();
    drawSessionCard(none.ctx, card({ roomCode: null }), DARK);
    expect(empty.painted).toEqual(none.painted);
  });

  it('⛔⛔ never draws a filesystem path, because there is nowhere to put one', () => {
    // ⛔ § F-31: "Never include a file path, a sample name from disk, or a peer's
    // handle." The Rust facts have no String field, and `Card` adds only
    // `roomCode` — so the strongest assertion available is that nothing
    // path-shaped reaches the canvas even when the room code is a hostile value.
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card({ roomCode: 'C:/Users/mike/Secret/unreleased.wav' }), DARK);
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
    drawSessionCard(dark.ctx, card(), DARK);
    const light = recorder();
    drawSessionCard(light.ctx, card(), LIGHT);
    expect(light.painted).toEqual(dark.painted);
  });

  it('is the size chat clients preview well', () => {
    expect(CARD_WIDTH).toBe(1200);
    expect(CARD_HEIGHT).toBe(630);
  });

  it('survives an empty session without drawing nonsense', () => {
    // ⚠ A producer who presses the key on a fresh project gets a card, not a
    // crash and not an empty rectangle.
    const { ctx, painted } = recorder();
    drawSessionCard(ctx, card({ bpm: 120, tracks: 0, clips: 0, seconds: 0, shape: [] }), DARK);
    const all = painted.join(' | ');
    expect(all).toContain('120');
    expect(all).toContain('0 tracks');
    expect(all).toContain('0:00');
    expect(all).toContain('RONIN');
  });
});
