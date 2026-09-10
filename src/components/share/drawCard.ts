/**
 * ⛔⛔ **THE SESSION CARD, DRAWN** — TASK-121, FR-061, § F-31.
 *
 * A 1200×630 PNG — the size chat clients preview well — carrying the tempo, the
 * key, the track count, the arrangement's shape and the Wavelyne mark.
 *
 * # ⛔ What this function CANNOT draw, by construction
 *
 * [`Card`] is a different type from `ProjectSummary`, and it has **no field for
 * a project name, a path or a sample name**. § F-31 lists exactly what belongs
 * on the card and a name is not on that list — so there is nowhere to put one
 * and no sanitiser to get wrong. ⚠ The only free text is `roomCode`, which is
 * `string | null` and is set at one construction site, behind a toggle that is
 * off by default and carries the password warning.
 *
 * # ⛔ Every word comes in from the catalogue
 *
 * ⚠ **This drew English into a localised app.** The first version held its own
 * thirteen-arm switch returning `"harmonic minor"`, so a German producer's
 * shared card said *harmonic minor* where their own scale picker says
 * *Harmonisch Moll* — on the one artefact in the product designed to be posted
 * publicly. [`Labels`] now carries the words and this function only places
 * them; the caller reads them from `editor.kinds.<kind>`, which is the very key
 * the picker already uses.
 *
 * # ⚠ Pure, and that is what makes it testable
 *
 * No DOM, no fetch, no state — a context, a card and its words in, pixels out.
 * The gates record every string handed to the canvas and assert over that list,
 * which is the only honest way to check *"the room code is absent unless
 * enabled"*: asserting over the source would pass whether or not the branch ran.
 */

import { pitchClassName } from '../../lib/notes';

import type { ScaleKind } from '../../bindings/ScaleKind';

/**
 * ⛔⛔ **THE CATALOGUE KEY FOR EVERY SCALE, AND THE COMPILE-TIME GATE THAT WAS
 * NEARLY LOST.**
 *
 * ▶ This file used to hold a thirteen-arm `switch` returning English words,
 * ending in `const unreachable: never = kind`. That was wrong about the words —
 * it drew English into a localised app — but **right about the exhaustiveness**:
 * a fourteenth `ScaleKind` in Rust broke the TypeScript build until somebody
 * named it. ⚠ Replacing it with `t(\`editor.kinds.${kind}\`)` fixed the words and
 * silently deleted the gate: a template literal is not checked against anything,
 * so a new kind would have painted the literal string `editor.kinds.wholeTone`
 * at 56px onto a PNG designed to be posted in public.
 *
 * ⛔ **`Record<ScaleKind, string>` keeps both.** A missing variant is a compile
 * error and so is a stray one — the type system as the gate, which this project
 * prefers to a test — and the words still come from the catalogue.
 */
export const SCALE_KEYS: Record<ScaleKind, string> = {
  major: 'editor.kinds.major',
  minor: 'editor.kinds.minor',
  harmonicMinor: 'editor.kinds.harmonicMinor',
  melodicMinor: 'editor.kinds.melodicMinor',
  dorian: 'editor.kinds.dorian',
  phrygian: 'editor.kinds.phrygian',
  lydian: 'editor.kinds.lydian',
  mixolydian: 'editor.kinds.mixolydian',
  locrian: 'editor.kinds.locrian',
  pentatonicMajor: 'editor.kinds.pentatonicMajor',
  pentatonicMinor: 'editor.kinds.pentatonicMinor',
  blues: 'editor.kinds.blues',
  chromatic: 'editor.kinds.chromatic',
};

/** The palette a card is drawn in, so it follows the app's theme. */
export interface Palette {
  readonly background: string;
  readonly ink: string;
  readonly dim: string;
  readonly accent: string;
}

/**
 * ⛔ **The card's words, in the producer's language.**
 *
 * ⚠ Passed in rather than looked up, so [`drawSessionCard`] stays pure and the
 * strings still come from the catalogue. Each is already counted and
 * pluralised — i18next knows how many plural forms Polish has and this file
 * must not try to.
 */
export interface Labels {
  /** `Minor` — `editor.kinds.<kind>`, the same key the scale picker draws. */
  readonly scale: string;
  /** `12 tracks` — `sessionCard.tracks` with its count. */
  readonly tracks: string;
  /** `48 clips` — `sessionCard.clips` with its count. */
  readonly clips: string;
}

/**
 * ⛔ **Everything drawable.** Deliberately NOT `SessionCardFacts` plus extras —
 * a separate type so that handing this function a `ProjectSummary` (which
 * carries `path`) is a compile error rather than a leak.
 *
 * ⚠ The counts themselves live in [`Labels`], already worded. What is left here
 * is what only arithmetic can place: the tempo, the pitch class, the length and
 * the shape.
 */
export interface Card {
  readonly bpm: number;
  readonly scaleRoot: number;
  readonly seconds: number;
  readonly shape: readonly number[];
  /** ⛔ `null` unless the producer turned the toggle on. Never undefined. */
  readonly roomCode: string | null;
}

/** The card's fixed size. § F-31: "1200×630 (the size chat clients preview well)". */
export const CARD_WIDTH = 1200;
export const CARD_HEIGHT = 630;

/**
 * The gap between the tempo and the letters `BPM`, in pixels.
 *
 * ⚠ **This was two spaces measured in the WRONG font.** The old code called
 * `measureText('  ')` after switching to the 40px face and named the result
 * `bpmWidth`, so the gap silently tracked a space's width in a font nobody
 * chose. A number says what it is.
 */
const BPM_GAP = 18;

/**
 * ⛔⛔ **HOW LONG A ROOM CODE MAY BE BEFORE IT MAY NOT GO ON A CARD AT ALL.**
 *
 * ▶ **Wavelyne's room code is not a short join token — it is the whole SDP offer.**
 * `wavelyne_link::code` says it in its own header: *"the code contains the host's
 * public IP address"*, and *"a four-peer SDP with every candidate a laptop can
 * gather is a few kilobytes"*. `MAX_CODE_CHARS` over there is derived from a
 * **64 KiB** payload.
 *
 * ⛔ **So the toggle, as built, drew a few thousand characters at 28px on a
 * 1200-pixel canvas.** It ran off the left edge across the shape and the mark,
 * and the PNG kept only the last stretch — a code nobody could join with,
 * smeared over the artwork.
 *
 * ⛔⛔ **AND THE OBVIOUS FIX IS THE DANGEROUS ONE.** Shrinking it to fit, or
 * wrapping it, would turn the one artefact designed for permanent public
 * posting into a durable publication of the producer's public IP address and
 * LAN topology — readable by anybody who scrapes the feed it is posted to. ▶ So
 * an oversized code is **not drawn**, and the dialog does not offer the toggle.
 *
 * ⚠ The number is what a producer could plausibly read off a picture. Every
 * code this build can actually mint is far past it, which is the honest state
 * of the feature and is recorded against TASK-121 for the owner to rule on.
 */
export const MAX_CODE_CHARS_ON_CARD = 48;

/**
 * ⛔ Whether a room code may go on a card at all.
 *
 * ⚠ Used by the dialog to decide whether to **offer** the toggle. The draw does
 * not trust it — it measures the real text in the real font and refuses
 * anything that would not fit, so a disagreement here can only ever produce a
 * card with no code, never one with a code across it.
 */
export function fitsOnCard(code: string | null): boolean {
  return code !== null && code !== '' && code.length <= MAX_CODE_CHARS_ON_CARD;
}

/** `3:42`, from whole seconds. */
function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const minutes = Math.floor(whole / 60);
  const rest = whole % 60;
  return `${minutes}:${rest.toString().padStart(2, '0')}`;
}

/** ⛔ **Draws the whole card.** Pure: a context, a card and its words in, pixels out. */
export function drawSessionCard(
  ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  card: Card,
  palette: Palette,
  labels: Labels,
): void {
  ctx.fillStyle = palette.background;
  ctx.fillRect(0, 0, CARD_WIDTH, CARD_HEIGHT);

  // ── The shape, low and wide, behind everything ──────────────────────────
  // ⚠ Drawn first so the type sits over it rather than fighting it.
  const columns = card.shape.length;
  if (columns > 0) {
    const usable = CARD_WIDTH - 160;
    const width = usable / columns;
    const base = CARD_HEIGHT - 130;
    const tallest = 190;
    ctx.fillStyle = palette.accent;
    ctx.globalAlpha = 0.55;
    for (let index = 0; index < columns; index += 1) {
      const value = Math.max(0, Math.min(1, card.shape[index] ?? 0));
      const height = Math.max(2, value * tallest);
      ctx.fillRect(80 + index * width, base - height, Math.max(1, width - 2), height);
    }
    ctx.globalAlpha = 1;
  }

  // ── The headline figures ────────────────────────────────────────────────
  ctx.fillStyle = palette.ink;
  ctx.font = '700 108px system-ui, sans-serif';
  ctx.textBaseline = 'alphabetic';
  const bpm = `${Math.round(card.bpm)}`;
  ctx.fillText(bpm, 80, 190);
  // ⚠ Measured while the 108px face is still set — which is the whole reason
  // this line sits here rather than after the switch below.
  const bpmWidth = ctx.measureText(bpm).width;

  // ⚠ `BPM` is left a literal on purpose: it is an initialism, printed
  // identically in all eighteen catalogues' languages, in the same family as
  // `MIDI` on the export sheet. The words that DO differ arrive in `labels`.
  ctx.font = '400 40px system-ui, sans-serif';
  ctx.fillStyle = palette.dim;
  ctx.fillText('BPM', 80 + bpmWidth + BPM_GAP, 190);

  ctx.fillStyle = palette.ink;
  ctx.font = '600 56px system-ui, sans-serif';
  ctx.fillText(`${pitchClassName(card.scaleRoot)} ${labels.scale}`, 80, 275);

  ctx.font = '400 36px system-ui, sans-serif';
  ctx.fillStyle = palette.dim;
  ctx.fillText(`${labels.tracks} · ${labels.clips} · ${clock(card.seconds)}`, 80, 335);

  // ── The mark ────────────────────────────────────────────────────────────
  // ⚠ The word rather than the SVG: one mark, drawn once, and a canvas that
  // had to rasterise an SVG would need a network-free image path this feature
  // does not have.
  ctx.fillStyle = palette.accent;
  ctx.font = '700 44px system-ui, sans-serif';
  ctx.fillText('WAVELYNE', 80, CARD_HEIGHT - 60);

  // ── The room code, only if asked, and only if it fits ───────────────────
  // ⛔ § F-31: off by default. There is no branch here that can draw it
  // otherwise, because `roomCode` is null unless the toggle set it.
  if (fitsOnCard(card.roomCode) && card.roomCode !== null) {
    ctx.fillStyle = palette.dim;
    ctx.font = '400 28px system-ui, sans-serif';
    // ⛔⛔ **MEASURED, NOT ASSUMED.** `fitsOnCard` counts characters; this
    // measures the actual glyphs in the actual face. A card is rendered on
    // somebody else's machine with somebody else's fonts, and text that runs off
    // the canvas is not merely ugly here — see `MAX_CODE_CHARS_ON_CARD` for why
    // an overflowing code must be dropped rather than made to fit.
    const room = ctx.measureText(card.roomCode).width;
    if (room <= CARD_WIDTH - 80 - CODE_LEFT_EDGE) {
      ctx.textAlign = 'right';
      ctx.fillText(card.roomCode, CARD_WIDTH - 80, CARD_HEIGHT - 60);
      ctx.textAlign = 'left';
    }
  }
}

/**
 * Where the mark ends and the code's room begins, in pixels.
 *
 * ⚠ `WAVELYNE` is drawn at x=80 in a 700-weight 44px face. This is comfortably
 * past its right edge, so a code can never sit on top of it.
 */
const CODE_LEFT_EDGE = 300;
