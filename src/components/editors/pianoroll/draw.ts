/**
 * ⛔ **Painting the piano roll** — TASK-055, FR-021.
 *
 * ⚠ **One canvas, drawn from a `Frame`.** The same shape as the arrangement's
 * `draw.ts`, for the same reason: 128 rows × a screenful of notes is more DOM
 * nodes than a browser lays out in a frame, and a roll that stutters while you
 * are writing a part is a roll you stop writing parts in.
 *
 * ⚠ **Nothing here reads a store.** Everything it needs arrives in the frame,
 * so a test can paint into a stub context and assert on what was called.
 */

import type { EditorGhost } from '../../../bindings/EditorGhost';
import type { EditorNote } from '../../../bindings/EditorNote';
import type { EditorView } from '../../../bindings/EditorView';
import type { Scale } from '../../../bindings/Scale';

import { pitchName } from '../../../lib/notes';
import { readPalette, type Palette } from '../../arrangement/draw';

import { wornTheme } from '../../../state/theme';
import { noteColour } from './colours';
import { gridOf, type Signature } from './grid';
import {
  GUTTER_WIDTH,
  inScale,
  isBlack,
  noteBox,
  tickToX,
  xToTick,
  type RollLayout,
  type TimeAxis,
} from './layout';

/** Where a tick falls on the surface, the gutter included. */
function surfaceX(tick: number, layout: TimeAxis): number {
  return GUTTER_WIDTH + tickToX(tick, layout);
}

/** ⛔ TASK-437F: the roll's own grid, from its tokens (`--roll-grid-*`), both themes. */
export interface RollGrid {
  readonly ground: string;
  readonly bar: string;
  readonly beat: string;
  readonly step: string;
  readonly shade: string;
  /**
   * ⛔ TASK-437R: the sixteen note colours (`colours.ts`, the worn theme's); entry 0 is the
   * palette's own note colour. ⚠ Absent, every note is the first.
   */
  readonly colours?: readonly string[];
}

/** Reads the roll's grid tokens off an element, the way `readPalette` reads the rest. */
export function readRollGrid(element: Element): RollGrid {
  const style = getComputedStyle(element);
  const theme = wornTheme();
  const read = (token: string, fallback: string): string => {
    const value = style.getPropertyValue(token).trim();
    return value === '' ? fallback : value;
  };
  return {
    ground: read('--roll-ground', 'rgb(14 18 14)'),
    bar: read('--roll-grid-bar', 'rgb(232 234 240 / 46%)'),
    beat: read('--roll-grid-beat', 'rgb(232 234 240 / 22%)'),
    step: read('--roll-grid-step', 'rgb(232 234 240 / 12%)'),
    shade: read('--roll-bar-shade', 'rgb(255 255 255 / 3%)'),
    // ⚠ '' for the first: the note falls back to the palette's own colour.
    colours: Array.from({ length: 16 }, (_, at) => noteColour(at, theme) ?? ''),
  };
}

/**
 * ⛔⛔ **WHERE THE PLAYHEAD IS IN THE OPEN CLIP'S SOURCE** — TASK-437R (FL Studio's piano
 * roll runs its playhead through the notes; this one drew none).
 *
 * The song tick, moved to the source: `windowStart + (song − clipStart)`, wrapped when the
 * clip repeats its pattern; `null` before the clip, past its end, or for a Pattern Rack
 * row's part, which is on no timeline. ⚠ `clipLength` — the clip's own length on the
 * timeline, where the page knows it — ends a repeating clip.
 */
export function rollPlayhead(
  view: Pick<
    EditorView,
    'clip' | 'clipStartTick' | 'windowStartTick' | 'windowLengthTicks' | 'looping'
  >,
  songTick: number,
  clipLength?: number,
): number | null {
  if (view.clip === null || view.windowLengthTicks <= 0) return null;
  const into = songTick - view.clipStartTick;
  if (into < 0) return null;
  if (clipLength !== undefined && into > clipLength) return null;
  if (!view.looping && into > view.windowLengthTicks) return null;
  return view.windowStartTick + (view.looping ? into % view.windowLengthTicks : into);
}

// ⛔ **One palette for both canvases.** The arrangement's `readPalette`
// already reads every token this needs, written as `var(--x)` and stripped so
// `tokens.defined.test.ts` can see them — a second reader would be a second
// set of answers about what a grid line is worth, and its hard-coded
// fallbacks were rightly refused by the no-literal-colour rule.
export { readPalette as readRollPalette };
export type RollPalette = Palette;

/** Everything one paint needs. */
export interface RollFrame {
  readonly layout: RollLayout;
  readonly palette: RollPalette;
  readonly width: number;
  readonly height: number;
  readonly notes: readonly EditorNote[];
  /**
   * ⛔ **Somebody else's notes, drawn behind these** — B5-1.
   *
   * ⚠ Empty whenever the producer has not asked for any, which is what the
   * roll opens on.
   */
  readonly ghosts: readonly EditorGhost[];
  /**
   * ⚠ **A `Set`, not the selection's array.** `paintNotes` asks it once per note
   * per frame, and `Array.includes` made that a scan of the selection each time
   * — the lanes under the roll learned this first; see `NoteLane`.
   */
  readonly selection: ReadonlySet<string>;
  readonly scale: Scale;
  /** How long the source is, so past its end can be shaded. */
  readonly lengthTicks: number;
  /** Ticks per quarter note, for the grid. */
  readonly ppq: number;
  /** What one grid line is worth, in ticks. ⚠ Zero when snapping is off. */
  readonly gridTicks: number;
  /** ⛔ TASK-437F: the song's time signature map, so a bar is the metre's. */
  readonly signatures: readonly Signature[];
  /** ⛔ TASK-437F: the song tick the source's tick 0 sits at. */
  readonly offset: number;
  /** ⛔ TASK-437F: the roll's own grid colours. */
  readonly grid: RollGrid;
  /** A marquee being dragged, in surface pixels. */
  readonly marquee: { x: number; y: number; width: number; height: number } | null;
  /** ⛔ Where the clip's window over the source is — see `EditorView`. */
  readonly windowStartTick: number;
  readonly windowLengthTicks: number;
  /** ⛔ TASK-437R: the playhead, in source ticks — `rollPlayhead`'s answer. */
  readonly playheadTick?: number | null;
  /** ⛔ TASK-437R: a slice being drawn, in surface pixels (the gutter included). */
  readonly slice?: {
    readonly from: { readonly x: number; readonly y: number };
    readonly to: { readonly x: number; readonly y: number };
  } | null;
  /** ⛔ TASK-437T: the ruler's time selection, in source ticks. */
  readonly timeSelection?: { readonly from: number; readonly to: number } | null;
  /** ⛔ TASK-437T: the arrangement's markers, moved to source ticks. */
  readonly markers?: readonly { readonly tick: number }[];
}

/** ⛔ Paints one frame. ⚠ Order matters: ground, grid, ghosts, notes, marquee. */
export function paintRoll(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { palette, width, height } = frame;

  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = palette.surface;
  ctx.fillRect(0, 0, width, height);

  paintRows(ctx, frame);
  paintGrid(ctx, frame);
  paintPastEnd(ctx, frame);
  paintWindow(ctx, frame);
  paintTimeSelection(ctx, frame);
  paintMarkers(ctx, frame);
  // ⛔ **Before the notes, and that ordering is the feature.** A ghost painted
  // after would sit on top of the phrase a producer is writing, which is the
  // one thing it must never do.
  paintGhosts(ctx, frame);
  paintNotes(ctx, frame);
  paintPlayhead(ctx, frame);
  paintGutter(ctx, frame);
  paintMarquee(ctx, frame);
  paintSlice(ctx, frame);
}

/**
 * ⛔ **The playhead** — TASK-437R: a line of the signal colour over a dark halo, as the
 * arrangement and the waveform editor draw theirs (a one-pixel line over bright notes is a
 * line nobody can find).
 */
function paintPlayhead(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, width, height, playheadTick } = frame;
  if (playheadTick === undefined || playheadTick === null) return;
  const x = Math.round(surfaceX(playheadTick, layout));
  if (x < GUTTER_WIDTH || x > width) return;
  ctx.save();
  ctx.globalAlpha = 0.55;
  ctx.fillStyle = palette.bg;
  ctx.fillRect(x - 1, 0, 3, height);
  ctx.globalAlpha = 1;
  ctx.fillStyle = palette.signal;
  ctx.fillRect(x, 0, 1, height);
  ctx.restore();
}

/**
 * ⛔ **The time selection** — TASK-437T: the span the ruler chose, washed over the grid in the
 * signal colour, edged, so insert space, delete space and trim show what they will act on.
 */
function paintTimeSelection(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const span = frame.timeSelection;
  if (span === undefined || span === null) return;
  const { layout, palette, width, height } = frame;
  const from = Math.max(GUTTER_WIDTH, surfaceX(span.from, layout));
  const to = Math.min(width, surfaceX(span.to, layout));
  if (to <= from) return;
  ctx.save();
  ctx.globalAlpha = 0.12;
  ctx.fillStyle = palette.signal;
  ctx.fillRect(from, 0, to - from, height);
  ctx.globalAlpha = 0.7;
  ctx.fillRect(Math.round(from), 0, 1, height);
  ctx.fillRect(Math.round(to) - 1, 0, 1, height);
  ctx.restore();
}

/** ⛔ **The song's markers through the roll** — TASK-437T: a dashed line at each. */
function paintMarkers(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, width, height, markers } = frame;
  if (markers === undefined || markers.length === 0) return;
  ctx.save();
  ctx.strokeStyle = palette.text;
  ctx.globalAlpha = 0.45;
  ctx.lineWidth = 1;
  ctx.setLineDash([3, 4]);
  for (const marker of markers) {
    const x = Math.round(surfaceX(marker.tick, layout));
    if (x < GUTTER_WIDTH || x > width) continue;
    ctx.beginPath();
    ctx.moveTo(x + 0.5, 0);
    ctx.lineTo(x + 0.5, height);
    ctx.stroke();
  }
  ctx.restore();
}

/** ⛔ **The slice being drawn** — TASK-437R: a dashed cut line, where the notes will part. */
function paintSlice(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const line = frame.slice;
  if (line === undefined || line === null) return;
  ctx.save();
  ctx.strokeStyle = frame.palette.signal;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.beginPath();
  ctx.moveTo(line.from.x, line.from.y);
  ctx.lineTo(line.to.x, line.to.y);
  ctx.stroke();
  ctx.restore();
}

/**
 * The pitch rows.
 *
 * ⛔ **Two different shadings, and they say different things.** A black key is
 * darker because it is a black key; a pitch OUT OF THE SCALE is dimmed because
 * it is out of key. Conflating them would make a C sharp in C minor look like a
 * white note, which is the one thing the highlighting exists to prevent.
 */
function paintRows(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, width, height, scale } = frame;
  const left = GUTTER_WIDTH;

  layout.rows.forEach((pitch, row) => {
    const y = row * layout.rowHeight - layout.scrollY;
    if (y + layout.rowHeight < 0 || y > height) return;

    ctx.fillStyle = isBlack(pitch) ? palette.surface : palette.surface2;
    ctx.fillRect(left, y, width - left, layout.rowHeight);

    // ⛔ Out of key: a wash over whatever the key colour was.
    if (!inScale(pitch, scale)) {
      ctx.save();
      ctx.globalAlpha = 0.55;
      ctx.fillStyle = palette.surface;
      ctx.fillRect(left, y, width - left, layout.rowHeight);
      ctx.restore();
    }

    // ⚠ A line under every C, so the octaves are countable at a glance.
    if (pitch % 12 === 0) {
      ctx.fillStyle = palette.border;
      ctx.fillRect(left, y + layout.rowHeight - 1, width - left, 1);
    }
  });
}

/** Bars and beats. */
function paintGrid(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  // ⛔⛔ TASK-437F (the owner: *"when you switch between note sizes, then the piano roll
  // should have grids that show that"*): bars strongest, beats next, the snap's steps
  // wherever they are 6 px apart, alternate bars (or beats) shaded, the bar the metre's.
  const { layout, width, height, ppq, gridTicks, signatures, offset, grid } = frame;
  const left = GUTTER_WIDTH;
  const firstTick = layout.scrollTicks;
  const lastTick = xToTick(width - left, layout);
  const plan = gridOf({
    firstTick,
    lastTick,
    ppq,
    step: gridTicks,
    pixelsPerTick: layout.pixelsPerTick,
    signatures,
    offset,
  });
  ctx.fillStyle = grid.shade;
  for (const shade of plan.shades) {
    const from = Math.max(left, surfaceX(shade.from, layout));
    const to = Math.min(width, surfaceX(shade.to, layout));
    if (to > from) ctx.fillRect(from, 0, to - from, height);
  }
  for (const line of plan.lines) {
    const x = Math.round(surfaceX(line.tick, layout));
    if (x < left || x > width) continue;
    ctx.fillStyle = line.kind === 'bar' ? grid.bar : line.kind === 'beat' ? grid.beat : grid.step;
    ctx.fillRect(x, 0, 1, height);
  }
}

/**
 * ⛔ **Past the end of the SOURCE**, shaded.
 *
 * ⚠ A pattern has a length, and notes drawn past it do not play. Drawing that
 * ground the same as the rest is how a producer writes a bar nobody hears.
 */
function paintPastEnd(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, width, height, lengthTicks } = frame;
  const x = surfaceX(lengthTicks, layout);
  if (x >= width) return;
  ctx.save();
  ctx.globalAlpha = 0.5;
  ctx.fillStyle = palette.surface;
  ctx.fillRect(Math.max(GUTTER_WIDTH, x), 0, width - Math.max(GUTTER_WIDTH, x), height);
  ctx.restore();
}

/**
 * ⛔ **Which part of the source THIS CLIP plays** — FR-021's *clip markers*.
 *
 * ⛔ **A trimmed clip shows part of its source, and the roll draws the whole
 * source with that part marked.** Hiding the rest would make a trim
 * irreversible from the one surface that should be able to undo it — and a
 * producer editing a note outside the window has written something that will
 * not sound, which is worth saying before they wonder why.
 *
 * ⚠ Two thin marks and a dimming, not a box: the notes have to stay readable
 * through it.
 */
function paintWindow(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, width, height, windowStartTick, windowLengthTicks } = frame;
  if (windowLengthTicks === 0) return;

  const from = surfaceX(windowStartTick, layout);
  const to = surfaceX(windowStartTick + windowLengthTicks, layout);

  // ⚠ Everything outside the window is dimmed — including before it, which
  // `paintPastEnd` does not cover.
  ctx.save();
  ctx.globalAlpha = 0.35;
  ctx.fillStyle = palette.surface;
  if (from > GUTTER_WIDTH) {
    ctx.fillRect(GUTTER_WIDTH, 0, Math.min(from, width) - GUTTER_WIDTH, height);
  }
  if (to < width)
    ctx.fillRect(Math.max(GUTTER_WIDTH, to), 0, width - Math.max(GUTTER_WIDTH, to), height);
  ctx.restore();

  ctx.fillStyle = palette.signal;
  for (const x of [from, to]) {
    if (x >= GUTTER_WIDTH && x <= width) ctx.fillRect(Math.round(x), 0, 1, height);
  }
}

/**
 * ⛔⛔ **THE GHOSTS** — B5-1, the gap the owner named first.
 *
 * ⛔ **An OUTLINE, not a paler fill.** ▶ A dimmed rectangle is what a
 * low-velocity note already is — `paintNotes` puts velocity into the alpha —
 * so a ghost drawn the same way would be indistinguishable from a quiet note a
 * producer wrote themselves, at exactly the moment they are deciding which
 * notes are theirs. ⚠ The outline reads as *"not yours"* at a glance and at
 * every zoom, which a shade of grey does not.
 *
 * ⛔ **`textMuted`, never `primary` or `signal`.** Those two are what an
 * editable note and a selected note are; a third meaning on either colour is
 * how a producer starts trying to drag something that cannot move.
 *
 * ⚠ **A ghost's `startTick` may be NEGATIVE** — see the binding. Nothing here
 * clamps it: the culling below simply finds it off the left of the surface, in
 * exactly the way a note scrolled out of view is found.
 */
function paintGhosts(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, ghosts, height, width } = frame;
  if (ghosts.length === 0) return;

  ctx.save();
  ctx.strokeStyle = palette.textMuted;
  ctx.lineWidth = 1;
  for (const ghost of ghosts) {
    // ⛔ **The SAME geometry as a real note.** ▶ `noteBox` returns `null` when
    // the roll is FOLDED and this pitch is out of key, and it is where the
    // minimum-width rule lives. A second copy here would drift the day either
    // changed, and a ghost a pixel off its note is the *"drawing that says
    // something false"* this feature exists to avoid.
    const box = noteBox(ghost, layout);
    if (box === null) continue;
    const { y } = box;
    if (y + layout.rowHeight < 0 || y > height) continue;

    const x = GUTTER_WIDTH + box.x;
    const w = box.width;
    if (x + w < GUTTER_WIDTH || x > width) continue;

    // ⚠ Velocity reaches the opacity here too, so the SHAPE of somebody else's
    // dynamics is readable — but over a narrower range than a real note's, and
    // never reaching 1.0. A ghost as solid as a note is a note.
    ctx.globalAlpha = 0.25 + (Math.min(127, Math.max(1, ghost.velocity)) / 127) * 0.3;
    // ⛔⛔ **DRAWN AT ITS TRUE POSITION, LIKE A REAL NOTE — NOT CLAMPED.**
    //
    // ▶ The first draft clamped the left edge to the gutter but kept the full
    // width, which TRANSLATES the rectangle rather than clipping it: a ghost
    // starting a bar off-screen appeared flush against the gutter **and ending a
    // whole bar later than it does**, with its stroked left edge reading as
    // *"this note starts here"*. That is precisely the drawing that says
    // something false this feature exists to avoid.
    //
    // ⚠ `paintNotes` has always drawn off the left and let `paintGutter` — which
    // runs last — cover the overhang. Ghosts do the same.
    ctx.strokeRect(x + 0.5, y + 1.5, Math.max(1, w - 1), Math.max(1, layout.rowHeight - 3));
  }
  ctx.restore();
}

/**
 * The notes. ⚠ Velocity is the fill's opacity, so a quiet note looks quiet.
 *
 * ⛔ TASK-437R: **each in its colour** (the note's MIDI channel; the first is the palette's
 * note colour), and **a muted note hollow** — its outline in its colour over a faint fill, so
 * it is still there to find and unmute but plainly not playing. ⚠ Never `textMuted`: an
 * outline in that is a ghost (B5-1), somebody else's note.
 */
function paintNotes(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, notes, selection, height } = frame;
  const colours = frame.grid.colours;
  for (const note of notes) {
    const box = noteBox(note, layout);
    if (box === null) continue;
    const x = GUTTER_WIDTH + box.x;
    if (x + box.width < GUTTER_WIDTH || x > frame.width) continue;
    if (box.y + box.height < 0 || box.y > height) continue;

    const chosen = selection.has(note.id);
    // ⚠ The first colour's entry is '', so it falls back to the palette's own.
    const own = colours?.[note.colour ?? 0] || palette.primary;
    const muted = note.chance === 0;
    ctx.save();
    // ⚠ 0.35 at velocity 1 and 1.0 at 127 — a floor, so a whisper is still
    // findable rather than invisible.
    ctx.globalAlpha = muted
      ? 0.18
      : 0.35 + (Math.min(127, Math.max(1, note.velocity)) / 127) * 0.65;
    ctx.fillStyle = chosen ? palette.signal : own;
    ctx.fillRect(x, box.y + 1, box.width, Math.max(1, box.height - 2));
    ctx.restore();

    if (muted && !chosen) {
      ctx.strokeStyle = own;
      ctx.lineWidth = 1;
      ctx.strokeRect(x + 0.5, box.y + 1.5, Math.max(1, box.width - 1), Math.max(1, box.height - 3));
    }

    if (chosen) {
      ctx.strokeStyle = palette.text;
      ctx.lineWidth = 1;
      ctx.strokeRect(x + 0.5, box.y + 1.5, box.width - 1, Math.max(1, box.height - 3));
    }

    // ⛔ TASK-437T: a slide note wears a ramp along its top, a portamento note a hook at its
    // start — FL Studio marks both on the note, and a producer must see which is which.
    if (note.slide === true || note.portamento === true) {
      ctx.save();
      ctx.strokeStyle = chosen ? palette.bg : palette.text;
      ctx.lineWidth = 1;
      ctx.beginPath();
      if (note.slide === true) {
        ctx.moveTo(x + 1, box.y + box.height - 2);
        ctx.lineTo(x + Math.max(3, box.width - 1), box.y + 2);
      } else {
        const reach = Math.min(8, box.width / 2);
        ctx.moveTo(x + 1, box.y + box.height - 2);
        ctx.quadraticCurveTo(x + 1, box.y + 2, x + reach, box.y + 2);
      }
      ctx.stroke();
      ctx.restore();
    }

    // ⛔ TASK-437R (FL Studio's note labels): its name on the note, where there is room
    // to read it — never on a sliver, and never at a zoom where a row is a line.
    if (box.width >= LABEL_MIN_WIDTH && box.height >= LABEL_MIN_HEIGHT && x >= GUTTER_WIDTH) {
      ctx.save();
      ctx.globalAlpha = muted ? 0.6 : 0.9;
      ctx.fillStyle = muted && !chosen ? own : palette.bg;
      ctx.font = '9px ui-monospace, monospace';
      ctx.textBaseline = 'middle';
      ctx.fillText(pitchName(note.pitch), x + 3, box.y + box.height / 2);
      ctx.restore();
    }
  }
}

/** ⛔ How wide a note must be to carry its name — three characters at nine pixels. */
const LABEL_MIN_WIDTH = 26;
/** ⛔ How tall its row must be. */
const LABEL_MIN_HEIGHT = 14;

/**
 * ⛔ **The keyboard gutter**, drawn LAST so notes scrolled under it are hidden.
 *
 * ⚠ It is the one part of the roll a producer reads rather than looks at, so it
 * carries the note name at every C and the key colours everywhere.
 */
function paintGutter(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const { layout, palette, height } = frame;

  ctx.fillStyle = palette.surface;
  ctx.fillRect(0, 0, GUTTER_WIDTH, height);

  layout.rows.forEach((pitch, row) => {
    const y = row * layout.rowHeight - layout.scrollY;
    if (y + layout.rowHeight < 0 || y > height) return;

    ctx.fillStyle = isBlack(pitch) ? palette.border : palette.text;
    ctx.fillRect(0, y, GUTTER_WIDTH - 6, Math.max(1, layout.rowHeight - 1));

    // ⚠ The name only where there is room for it, and only at each C: a label
    // on every row at a four-pixel zoom is a grey smear.
    if (pitch % 12 === 0 && layout.rowHeight >= 9) {
      ctx.fillStyle = palette.textMuted;
      ctx.font = '9px ui-monospace, monospace';
      ctx.textBaseline = 'middle';
      ctx.fillText(pitchName(pitch), 2, y + layout.rowHeight / 2);
    }
  });

  ctx.fillStyle = palette.border;
  ctx.fillRect(GUTTER_WIDTH - 1, 0, 1, height);
}

/** The marquee. */
function paintMarquee(ctx: CanvasRenderingContext2D, frame: RollFrame): void {
  const box = frame.marquee;
  if (box === null) return;
  ctx.save();
  // ⚠ The wash is the lime; the dashed frame is a line, so the green ink.
  ctx.strokeStyle = frame.palette.primaryInk;
  ctx.fillStyle = frame.palette.primary;
  ctx.globalAlpha = 0.12;
  ctx.fillRect(box.x, box.y, box.width, box.height);
  ctx.globalAlpha = 1;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.strokeRect(box.x + 0.5, box.y + 0.5, box.width, box.height);
  ctx.restore();
}
