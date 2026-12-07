/**
 * The twelve panel glyphs, as geometry — § F-34.
 *
 * ⛔ **Glyphs, the way FL Studio's toolbar has glyphs**: a row of small
 * pictograms you learn once and then hit without reading. Drawn in-house and
 * unique to Wavelyne. No emoji, no icon font, no raster, and ⛔ **no lucide icon**
 * — lucide is fine elsewhere, this row is the app's signature.
 *
 * ## ⚠ Why this is data and not JSX
 *
 * The silhouette gate has to **rasterise** every glyph at 16 px and compare the
 * shapes. jsdom does not render SVG at all, and a test that parsed the
 * component's JSX back out would be a second reader of the same geometry — the
 * exact drift Build Philosophy §5 is about. So the geometry lives here, once:
 * `Glyph.tsx` turns it into SVG and `glyphs.silhouette.test.ts` turns the same
 * numbers into pixels. Neither can be right about a shape the other is wrong
 * about.
 *
 * ## The drawing rules — § F-34
 *
 * 24 × 24 grid · 2 px stroke · 2 px padding · square caps · `currentColor`,
 * which lives in `Glyph.tsx` so no glyph can name a colour of its own.
 * ⛔ No fills except where the shape genuinely is one: a black piano key, a
 * step that is on, the prompter's caret, the automation curve's control points.
 * A glyph that mixes stroke weights reads as a different icon at 16 px.
 */

/** The grid every glyph is drawn on. */
export const GRID = 24;

/** The stroke every glyph shares. ⛔ One weight, or the set stops looking like a set. */
export const STROKE = 2;

/** A straight segment. */
export interface Line {
  readonly kind: 'line';
  readonly x1: number;
  readonly y1: number;
  readonly x2: number;
  readonly y2: number;
}

/** A run of segments, optionally closed back to the start. */
export interface Polyline {
  readonly kind: 'polyline';
  readonly points: readonly (readonly [number, number])[];
  readonly closed?: boolean;
  readonly fill?: boolean;
}

/** A rectangle, optionally rounded, optionally filled. */
export interface Rect {
  readonly kind: 'rect';
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly radius?: number;
  readonly fill?: boolean;
}

/** A circle, optionally filled. */
export interface Circle {
  readonly kind: 'circle';
  readonly cx: number;
  readonly cy: number;
  readonly r: number;
  readonly fill?: boolean;
}

/** A quadratic curve, stroked. */
export interface Quad {
  readonly kind: 'quad';
  readonly x1: number;
  readonly y1: number;
  readonly cx: number;
  readonly cy: number;
  readonly x2: number;
  readonly y2: number;
}

/** One drawable piece of a glyph. */
export type Primitive = Line | Polyline | Rect | Circle | Quad;

/**
 * The set, in the order § F-34 lists it.
 *
 * ⚠ The order is the documented order, not the order the toolbar happens to
 * use. `PanelButtons` picks the regions it shows; this is the catalogue.
 *
 * ⛔ **Twelve panel glyphs and then the tool glyphs.** `pencil` is not one of
 * § F-34's twelve and is deliberately in the same map: every gate over this
 * file — the 16 px silhouette, the pairwise distinctness, the no-colour rule —
 * walks the map, so a glyph kept somewhere else would be a glyph none of them
 * checks.
 */
export const GLYPHS = {
  /** Three stacked bars of differing length, left-aligned — clips on a timeline. */
  arrangement: [
    { kind: 'line', x1: 3, y1: 6, x2: 21, y2: 6 },
    { kind: 'line', x1: 3, y1: 12, x2: 13, y2: 12 },
    { kind: 'line', x1: 3, y1: 18, x2: 17, y2: 18 },
  ],

  /**
   * A piano keyboard — four white keys with three black keys on top.
   *
   * ⚠ **Owner instruction, 2026-08-24: it has to read as an actual piano.**
   * The earlier version was § F-34's "two white keys and one black, with a note
   * block above", and the note block was doing most of the damage: at 16 px it
   * and the keyboard merged into two stacked rectangles that read as a form
   * field, not an instrument. § F-34's table has been amended to match.
   *
   * ⚠ The black keys hang from the top edge and are **filled**, which is what
   * makes the shape a piano rather than a grid: the eye reads the alternating
   * black-and-white before it reads any of the lines.
   *
   * ⚠ **Full height, and the gate is why.** A shallow keyboard and `devices`
   * are both “a wide box with three things inside it” — 0.369 apart against a
   * floor of 0.45. A keyboard that fills the grid and a rack unit that occupies
   * the middle third are two different masses, which is what a silhouette can
   * still see.
   */
  pianoRoll: [
    { kind: 'rect', x: 2.5, y: 3, width: 19, height: 18, radius: 1 },
    { kind: 'line', x1: 7.25, y1: 3, x2: 7.25, y2: 21 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 21 },
    { kind: 'line', x1: 16.75, y1: 3, x2: 16.75, y2: 21 },
    { kind: 'rect', x: 5.9, y: 3, width: 2.7, height: 10, fill: true },
    { kind: 'rect', x: 10.65, y: 3, width: 2.7, height: 10, fill: true },
    { kind: 'rect', x: 15.4, y: 3, width: 2.7, height: 10, fill: true },
  ],

  /** A 4 × 4 dot matrix with the first row filled — steps. */
  drumGrid: [
    { kind: 'circle', cx: 4.5, cy: 4.5, r: 1.9, fill: true },
    { kind: 'circle', cx: 10.5, cy: 4.5, r: 1.9, fill: true },
    { kind: 'circle', cx: 16.5, cy: 4.5, r: 1.9, fill: true },
    { kind: 'circle', cx: 21, cy: 4.5, r: 1.9, fill: true },
    { kind: 'circle', cx: 4.5, cy: 11, r: 1.1, fill: true },
    { kind: 'circle', cx: 10.5, cy: 11, r: 1.1, fill: true },
    { kind: 'circle', cx: 16.5, cy: 11, r: 1.1, fill: true },
    { kind: 'circle', cx: 21, cy: 11, r: 1.1, fill: true },
    { kind: 'circle', cx: 4.5, cy: 16, r: 1.1, fill: true },
    { kind: 'circle', cx: 10.5, cy: 16, r: 1.1, fill: true },
    { kind: 'circle', cx: 16.5, cy: 16, r: 1.1, fill: true },
    { kind: 'circle', cx: 21, cy: 16, r: 1.1, fill: true },
    { kind: 'circle', cx: 4.5, cy: 21, r: 1.1, fill: true },
    { kind: 'circle', cx: 10.5, cy: 21, r: 1.1, fill: true },
    { kind: 'circle', cx: 16.5, cy: 21, r: 1.1, fill: true },
    { kind: 'circle', cx: 21, cy: 21, r: 1.1, fill: true },
  ],

  /** Three vertical faders at different heights — a console. */
  mixer: [
    { kind: 'line', x1: 5, y1: 3, x2: 5, y2: 21 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 21 },
    { kind: 'line', x1: 19, y1: 3, x2: 19, y2: 21 },
    { kind: 'line', x1: 2.5, y1: 8, x2: 7.5, y2: 8 },
    { kind: 'line', x1: 9.5, y1: 16, x2: 14.5, y2: 16 },
    { kind: 'line', x1: 16.5, y1: 11, x2: 21.5, y2: 11 },
  ],

  /** A folder with a waveform inside it — samples on disk. */
  fileExplorer: [
    {
      kind: 'polyline',
      points: [
        [3, 20],
        [3, 5],
        [9, 5],
        [11.5, 8],
        [21, 8],
        [21, 20],
      ],
      closed: true,
    },
    { kind: 'line', x1: 7.5, y1: 12.5, x2: 7.5, y2: 15.5 },
    { kind: 'line', x1: 11, y1: 10.5, x2: 11, y2: 17.5 },
    { kind: 'line', x1: 14.5, y1: 12.5, x2: 14.5, y2: 15.5 },
    { kind: 'line', x1: 18, y1: 11.5, x2: 18, y2: 16.5 },
  ],

  /** Five short strokes fanning from a point — the five parts. */
  generators: [
    { kind: 'line', x1: 12, y1: 20, x2: 3.6, y2: 12.9 },
    { kind: 'line', x1: 12, y1: 20, x2: 7.4, y2: 10 },
    { kind: 'line', x1: 12, y1: 20, x2: 12, y2: 9 },
    { kind: 'line', x1: 12, y1: 20, x2: 16.6, y2: 10 },
    { kind: 'line', x1: 12, y1: 20, x2: 20.4, y2: 12.9 },
  ],

  /**
   * A rectangle with three knob circles — a device panel.
   *
   * ⚠ Deliberately shallow. A full-height box's top and bottom edges land on
   * `lyrics`' top and bottom lines, which is most of what either glyph is at
   * 16 px; pulling the panel in to the middle third is what separates them.
   */
  devices: [
    { kind: 'rect', x: 2.5, y: 7.5, width: 19, height: 9, radius: 1.5 },
    { kind: 'circle', cx: 7, cy: 12, r: 1.9 },
    { kind: 'circle', cx: 12, cy: 12, r: 1.9 },
    { kind: 'circle', cx: 17, cy: 12, r: 1.9 },
  ],

  /**
   * ⛔ **Three stacked rows with filled cells — a pattern rack.**
   *
   * ⚠ Deliberately NOT `drumGrid`'s dense lattice: that glyph is an editor of
   * one part, and this one is a list of parts. ▶ The rows are wide and few, and
   * the filled cells sit at different places on each row, which is what a rack
   * looks like and what a grid does not.
   */
  /**
   * ⛔ **A name column with a bar of material beside each row** — a pattern rack.
   *
   * ⚠ **Vertical structure, deliberately.** The first draft was three horizontal
   * lines with filled cells on them, and `is pairwise distinct at 16 px` scored
   * it **0.396 against `arrangement`** — at sixteen pixels the rows blur into
   * the arrangement's single wide bar. ▶ A vertical divider with bars of
   * different LENGTHS beside it is a rack and cannot be mistaken for a timeline.
   */
  patterns: [
    { kind: 'line', x1: 8.5, y1: 3, x2: 8.5, y2: 21 },
    { kind: 'rect', x: 11, y: 4, width: 10, height: 3.6, radius: 1, fill: true },
    { kind: 'rect', x: 11, y: 10.2, width: 5, height: 3.6, radius: 1, fill: true },
    { kind: 'rect', x: 11, y: 16.4, width: 8, height: 3.6, radius: 1, fill: true },
  ],

  /** Two overlapping camera tiles — two people. */
  room: [
    { kind: 'rect', x: 3, y: 3, width: 12, height: 12, radius: 2.5 },
    { kind: 'rect', x: 9, y: 9, width: 12, height: 12, radius: 2.5 },
  ],

  /** Three lines with the middle one highlighted, and a prompter caret. */
  lyrics: [
    // ⚠ The caret is what keeps this out of `arrangement`'s silhouette. Three
    // horizontal bars is three horizontal bars however they are weighted, and
    // the gate says so.
    {
      kind: 'polyline',
      points: [
        [2.5, 8.5],
        [6, 12],
        [2.5, 15.5],
      ],
      closed: true,
      fill: true,
    },
    { kind: 'line', x1: 9, y1: 4, x2: 21, y2: 4 },
    { kind: 'rect', x: 8, y: 10, width: 13, height: 4, fill: true },
    { kind: 'line', x1: 9, y1: 20, x2: 21, y2: 20 },
  ],

  /** A rising curve with two control points — an envelope. */
  automation: [
    { kind: 'quad', x1: 4, y1: 19, cx: 14, cy: 19.5, x2: 20, y2: 5 },
    { kind: 'circle', cx: 4, cy: 19, r: 2.2, fill: true },
    { kind: 'circle', cx: 20, cy: 5, r: 2.2, fill: true },
  ],

  /**
   * A circle with a recording dot and clock hands — capture over time.
   *
   * ⚠ **Two hands, and neither of them vertical.** One vertical hand rising
   * out of a filled centre dot inside a ring is the international power symbol,
   * and that is what the first version read as at every size — a glyph that
   * says “quit” on a toolbar is worse than one that says nothing. Two hands at
   * an angle is unambiguously a clock, and the dot they pivot on is the record
   * light.
   */
  timelapse: [
    { kind: 'circle', cx: 12, cy: 12, r: 8.5 },
    { kind: 'line', x1: 12, y1: 12, x2: 16.5, y2: 7.5 },
    { kind: 'line', x1: 12, y1: 12, x2: 12, y2: 17.5 },
    { kind: 'circle', cx: 12, cy: 12, r: 2.2, fill: true },
  ],

  /**
   * A gear — six flat-topped teeth around a hub.
   *
   * ⚠ **Owner instruction, 2026-08-24, and it overrides § F-34's table**,
   * which called for the Wavelyne's crossguard seen end-on. § F-34 has been
   * amended to match rather than left to disagree with the code. The reasoning
   * behind the change is the one that beats brand distinctiveness on a toolbar:
   * a gear is the shape a hand goes to for settings without reading anything,
   * and a tsuba is not — however much more the tsuba belongs to Wavelyne.
   *
   * ⚠ **Six teeth, not eight.** At 16 px an eight-tooth gear's teeth are about
   * a pixel and a half wide and thin away to a plain disc, which is the shape
   * `timelapse` already owns.
   */
  settings: [
    {
      kind: 'polyline',
      points: [
        [9.38, 2.87],
        [14.62, 2.87],
        [14.42, 6.29],
        [15.73, 7.05],
        [18.6, 5.17],
        [21.22, 9.7],
        [18.15, 11.24],
        [18.15, 12.76],
        [21.22, 14.3],
        [18.6, 18.83],
        [15.73, 16.95],
        [14.42, 17.71],
        [14.62, 21.13],
        [9.38, 21.13],
        [9.58, 17.71],
        [8.27, 16.95],
        [5.4, 18.83],
        [2.78, 14.3],
        [5.85, 12.76],
        [5.85, 11.24],
        [2.78, 9.7],
        [5.4, 5.17],
        [8.27, 7.05],
        [9.58, 6.29],
      ],
      closed: true,
    },
    { kind: 'circle', cx: 12, cy: 12, r: 3.2 },
  ],

  /**
   * ⛔ **The stage** — Phase M3, TASK-372: a lamp above, its light falling in a
   * cone onto a pool on the boards. The 3D stage's region, where the hands play
   * the track it follows.
   *
   * ⚠ **A cone from a point at the TOP**, opening downward onto a floor line —
   * `generators`' strokes fan UP from a point at the bottom, and the pool's
   * curve and the floor keep the two apart at 16 px.
   */
  stage: [
    { kind: 'circle', cx: 12, cy: 4.5, r: 2.2, fill: true },
    { kind: 'line', x1: 10.4, y1: 6.6, x2: 5, y2: 16.5 },
    { kind: 'line', x1: 13.6, y1: 6.6, x2: 19, y2: 16.5 },
    { kind: 'quad', x1: 5, y1: 16.5, cx: 12, cy: 19.5, x2: 19, y2: 16.5 },
    { kind: 'line', x1: 2.5, y1: 21, x2: 21.5, y2: 21 },
  ],

  /**
   * ⛔ **The sheets** — Phase M4, TASK-390: a page of music, its corner turned
   * down, a staff across it and a note on the staff. The Sheets panel's region,
   * where a MIDI track is engraved and read.
   *
   * ⚠ **A page, not a folder and not a list.** `fileExplorer` is a box with a
   * tab and strokes inside; `lyrics` is three lines of words. The turned corner
   * is what reads as paper at 16 px, and the filled head and its stem are what
   * read as music — two lines alone would be `lyrics` again.
   */
  sheets: [
    {
      kind: 'polyline',
      points: [
        [4.5, 2.5],
        [14, 2.5],
        [19.5, 8],
        [19.5, 21.5],
        [4.5, 21.5],
      ],
      closed: true,
    },
    // The corner, turned down.
    {
      kind: 'polyline',
      points: [
        [14, 2.5],
        [14, 8],
        [19.5, 8],
      ],
    },
    // Two lines of the staff.
    { kind: 'line', x1: 7, y1: 12.5, x2: 17, y2: 12.5 },
    { kind: 'line', x1: 7, y1: 17, x2: 17, y2: 17 },
    // ⚠ Filled: a note's head is a solid shape, which § F-34 allows.
    { kind: 'circle', cx: 10, cy: 17, r: 1.6, fill: true },
    { kind: 'line', x1: 11.6, y1: 17, x2: 11.6, y2: 7.5 },
  ],

  /**
   * ⛔ **The lessons** — Phase M5, TASK-401: a mortarboard. Its flat board seen
   * from the front and above (a diamond), the cap's band under it, and the
   * tassel hanging from the board's right corner. The Lessons panel's region,
   * where a course is followed day by day.
   *
   * ⚠ **A diamond over a cup, not a box with things in it.** `devices` is the
   * nearest silhouette (a shallow box across the middle third); the board's
   * points at both ends and the band's rounded foot are what keep the two apart
   * at 16 px, and the tassel is what reads as a cap rather than a lampshade.
   */
  lessons: [
    // The board, its front corner nearest.
    {
      kind: 'polyline',
      points: [
        [2.5, 9],
        [12, 4],
        [21.5, 9],
        [12, 14],
      ],
      closed: true,
    },
    // The cap's band under the board, and its rounded foot.
    { kind: 'line', x1: 6.5, y1: 11.5, x2: 6.5, y2: 16 },
    { kind: 'line', x1: 17.5, y1: 11.5, x2: 17.5, y2: 16 },
    { kind: 'quad', x1: 6.5, y1: 16, cx: 12, cy: 20.5, x2: 17.5, y2: 16 },
    // The tassel's cord, from the right corner.
    { kind: 'line', x1: 21.5, y1: 9, x2: 21.5, y2: 15 },
    // ⚠ Filled: a tassel's fringe is a solid mass, which § F-34 allows.
    { kind: 'rect', x: 20.5, y: 15, width: 2, height: 4.5, fill: true },
  ],

  /**
   * ⛔ **The final check** — Phase M6, TASK-417–419: a staircase of three steps
   * rising to the right, and a tick over its top step. The Final check window's
   * region, where a master is measured against its destination, section by
   * section, and passed.
   *
   * ⚠ **Steps and a tick, not bars.** `mixer` is upright faders and `devices` a
   * box; the staircase's single stepped outline and the tick standing clear of
   * it above are what keep it apart at 16 px.
   */
  finalcheck: [
    // The staircase, rising left to right on its floor.
    {
      kind: 'polyline',
      points: [
        [2.5, 21.5],
        [2.5, 17],
        [8, 17],
        [8, 12.5],
        [13.5, 12.5],
        [13.5, 21.5],
      ],
    },
    { kind: 'line', x1: 2.5, y1: 21.5, x2: 21.5, y2: 21.5 },
    // The tick, over the top step.
    {
      kind: 'polyline',
      points: [
        [12, 6],
        [15, 9],
        [21.5, 2.5],
      ],
    },
  ],

  /**
   * ⛔ **The TOOL glyph, and the thirteenth** — a pencil lying at 45°, its
   * barrel a parallelogram, its tip a filled triangle and a rule under it.
   *
   * ⚠ **Not one of § F-34's twelve panel glyphs**, and it is here anyway
   * rather than in a set of its own. The reason is the gates: the silhouette
   * test rasterises everything in this map and asserts every pair is distinct
   * at 16 px, and the tokens test asserts no primitive names a colour. A
   * second map would be a second set of glyphs those two gates do not see —
   * which is the shape this project keeps finding.
   */
  pencil: [
    // The barrel.
    {
      kind: 'polyline',
      points: [
        [8.5, 15.5],
        [16.5, 7.5],
        [19, 10],
        [11, 18],
      ],
      closed: true,
    },
    // ⚠ Filled, because a pencil whose tip is an outline reads as an arrow at
    // 16 px — § F-34 allows a fill exactly where the shape genuinely is one.
    {
      kind: 'polyline',
      points: [
        [8.5, 15.5],
        [11, 18],
        [7, 19],
      ],
      closed: true,
      fill: true,
    },
    // The ferrule, so the barrel is not a bare bar.
    { kind: 'line', x1: 14.5, y1: 9.5, x2: 17, y2: 12 },
    // The rule it is drawing on.
    { kind: 'line', x1: 4, y1: 21.5, x2: 20, y2: 21.5 },
  ],

  // ── THE LAYOUT PASS's tool glyphs (TASK-437C/437G) — original drawings,
  //    each held to every gate in `glyphs.silhouette.test.ts`. ─────────────
  /** ⛔ Compare against flat (the A/B): two overlapping rings. */
  compare: [
    { kind: 'rect', x: 3, y: 5, width: 8, height: 14, fill: true },
    { kind: 'rect', x: 13, y: 5, width: 8, height: 14 },
  ],

  // ── The editor's (TASK-437G): the owner, *"a small icon for "Quantize",
  //    "Humanize", etc. not a bunch of long buttons"*. ──────────────────────
  /** The Select tool: a pointer's arrow. */
  select: [
    {
      kind: 'polyline',
      points: [
        [6, 3],
        [6, 19],
        [10, 15.5],
        [13, 21],
        [15.5, 19.5],
        [12.5, 14],
        [18, 14],
      ],
      closed: true,
    },
  ],
  /** The Erase tool: an eraser on its rule. */
  erase: [
    {
      kind: 'polyline',
      points: [
        [3, 15],
        [12, 6],
        [19, 13],
        [10, 22],
      ],
      closed: true,
    },
    { kind: 'line', x1: 7.5, y1: 10.5, x2: 14.5, y2: 17.5 },
    { kind: 'line', x1: 14, y1: 21, x2: 21, y2: 21 },
  ],
  /** Quantize: notes landing on the grid's lines. */
  quantize: [
    { kind: 'line', x1: 4, y1: 3, x2: 4, y2: 21 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 21 },
    { kind: 'line', x1: 20, y1: 3, x2: 20, y2: 21 },
    { kind: 'rect', x: 4, y: 6, width: 5, height: 3, fill: true },
    { kind: 'rect', x: 12, y: 11, width: 5, height: 3, fill: true },
    { kind: 'rect', x: 4, y: 16, width: 5, height: 3, fill: true },
  ],
  /** Humanize: a wave, the notes off the grid either side. */
  humanize: [
    { kind: 'quad', x1: 3, y1: 12, cx: 7.5, cy: 3, x2: 12, y2: 12 },
    { kind: 'quad', x1: 12, y1: 12, cx: 16.5, cy: 21, x2: 21, y2: 12 },
    { kind: 'rect', x: 4, y: 17, width: 4, height: 3, fill: true },
    { kind: 'rect', x: 16, y: 4, width: 4, height: 3, fill: true },
  ],
  /** Legato: each note running on to the next. */
  legato: [
    { kind: 'rect', x: 3, y: 5, width: 9, height: 4 },
    { kind: 'rect', x: 12, y: 15, width: 9, height: 4 },
    {
      kind: 'polyline',
      points: [
        [12, 9],
        [12, 15],
      ],
    },
  ],
  /** Reverse: one arrow out, one arrow back. */
  reverse: [
    { kind: 'line', x1: 4, y1: 8, x2: 19, y2: 8 },
    {
      kind: 'polyline',
      points: [
        [15, 4],
        [19, 8],
        [15, 12],
      ],
    },
    { kind: 'line', x1: 5, y1: 16, x2: 20, y2: 16 },
    {
      kind: 'polyline',
      points: [
        [9, 12],
        [5, 16],
        [9, 20],
      ],
    },
  ],
  /** To the scale: a staircase of steps. */
  toScale: [
    {
      kind: 'polyline',
      points: [
        [3, 20],
        [3, 15],
        [9, 15],
        [9, 10],
        [15, 10],
        [15, 5],
        [21, 5],
      ],
    },
    { kind: 'line', x1: 3, y1: 20, x2: 21, y2: 20 },
  ],
  /** Invert: two arrows, each the other turned over. */
  invert: [
    { kind: 'line', x1: 8, y1: 20, x2: 8, y2: 4 },
    {
      kind: 'polyline',
      points: [
        [4, 8],
        [8, 4],
        [12, 8],
      ],
    },
    { kind: 'line', x1: 16, y1: 4, x2: 16, y2: 20 },
    {
      kind: 'polyline',
      points: [
        [12, 16],
        [16, 20],
        [20, 16],
      ],
    },
  ],
  /** Flam: two strikes a hair apart. */
  flam: [
    { kind: 'line', x1: 7, y1: 3, x2: 7, y2: 15 },
    { kind: 'line', x1: 14, y1: 3, x2: 14, y2: 15 },
    { kind: 'circle', cx: 7, cy: 18, r: 2, fill: true },
    { kind: 'circle', cx: 14, cy: 18, r: 3, fill: true },
  ],
  /** Glue: two notes joined into one. */
  glue: [
    { kind: 'rect', x: 2, y: 9, width: 8, height: 6 },
    { kind: 'rect', x: 14, y: 9, width: 8, height: 6 },
    { kind: 'line', x1: 10, y1: 12, x2: 14, y2: 12 },
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 7 },
    { kind: 'line', x1: 12, y1: 17, x2: 12, y2: 20 },
  ],
  /** Stretch: a note pulled out both ways. */
  stretch: [
    { kind: 'line', x1: 3, y1: 15, x2: 21, y2: 15 },
    {
      kind: 'polyline',
      points: [
        [7, 11],
        [3, 15],
        [7, 19],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [17, 11],
        [21, 15],
        [17, 19],
      ],
    },
    { kind: 'rect', x: 8, y: 4, width: 8, height: 4, fill: true },
  ],
  /** Arpeggiate: a chord's notes rising one after another. */
  arpeggiate: [
    { kind: 'circle', cx: 5, cy: 19, r: 2, fill: true },
    { kind: 'circle', cx: 10, cy: 14, r: 2, fill: true },
    { kind: 'circle', cx: 15, cy: 9, r: 2, fill: true },
    { kind: 'circle', cx: 20, cy: 4, r: 2, fill: true },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** Strum: strokes across the strings. */
  strum: [
    { kind: 'line', x1: 3, y1: 20, x2: 9, y2: 4 },
    { kind: 'line', x1: 9, y1: 20, x2: 15, y2: 4 },
    { kind: 'line', x1: 15, y1: 20, x2: 21, y2: 4 },
  ],
  /** Chop: one note cut into pieces. */
  chop: [
    { kind: 'rect', x: 3, y: 9, width: 18, height: 6 },
    { kind: 'line', x1: 9, y1: 5, x2: 9, y2: 19 },
    { kind: 'line', x1: 15, y1: 5, x2: 15, y2: 19 },
  ],
  /** Chord: notes stacked on one beat. */
  chord: [
    { kind: 'circle', cx: 10, cy: 6, r: 2.5, fill: true },
    { kind: 'circle', cx: 10, cy: 12, r: 2.5, fill: true },
    { kind: 'circle', cx: 10, cy: 18, r: 2.5, fill: true },
    { kind: 'line', x1: 13.5, y1: 3, x2: 13.5, y2: 19 },
  ],
  /** Repeat: the loop's two arrows. */
  repeat: [
    {
      kind: 'polyline',
      points: [
        [4, 14],
        [4, 7],
        [18, 7],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [15, 4],
        [18, 7],
        [15, 10],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [20, 10],
        [20, 17],
        [6, 17],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [9, 14],
        [6, 17],
        [9, 20],
      ],
    },
  ],
  /** Lock to key: a padlock. */
  scaleLock: [
    { kind: 'rect', x: 5, y: 11, width: 14, height: 10, radius: 2 },
    {
      kind: 'polyline',
      points: [
        [8, 11],
        [8, 7],
        [10, 4.5],
        [14, 4.5],
        [16, 7],
        [16, 11],
      ],
    },
    { kind: 'line', x1: 12, y1: 15, x2: 12, y2: 17 },
  ],
  /** Fold to scale: the rows closing up. */
  fold: [
    { kind: 'line', x1: 4, y1: 4, x2: 20, y2: 4 },
    { kind: 'line', x1: 4, y1: 20, x2: 20, y2: 20 },
    {
      kind: 'polyline',
      points: [
        [8, 7],
        [12, 11],
        [16, 7],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [8, 17],
        [12, 13],
        [16, 17],
      ],
    },
  ],
  /** Velocity: stems of different heights, a head on each. */
  velocity: [
    { kind: 'line', x1: 5, y1: 21, x2: 5, y2: 10 },
    { kind: 'line', x1: 10, y1: 21, x2: 10, y2: 5 },
    { kind: 'line', x1: 15, y1: 21, x2: 15, y2: 13 },
    { kind: 'line', x1: 20, y1: 21, x2: 20, y2: 8 },
    { kind: 'circle', cx: 5, cy: 9, r: 1.5, fill: true },
    { kind: 'circle', cx: 10, cy: 4, r: 1.5, fill: true },
    { kind: 'circle', cx: 15, cy: 12, r: 1.5, fill: true },
    { kind: 'circle', cx: 20, cy: 7, r: 1.5, fill: true },
  ],
  /** Chance: a die. */
  chance: [
    { kind: 'rect', x: 4, y: 4, width: 16, height: 16, radius: 3 },
    { kind: 'circle', cx: 8.5, cy: 8.5, r: 1.5, fill: true },
    { kind: 'circle', cx: 12, cy: 12, r: 1.5, fill: true },
    { kind: 'circle', cx: 15.5, cy: 15.5, r: 1.5, fill: true },
  ],
  /** Velocity range: a stem and the span it may wander. */
  deviation: [
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 20 },
    { kind: 'line', x1: 7, y1: 4, x2: 17, y2: 4 },
    { kind: 'line', x1: 7, y1: 20, x2: 17, y2: 20 },
    { kind: 'circle', cx: 12, cy: 12, r: 3, fill: true },
  ],
  /** Add a lane: a lane and a plus over it. */
  addLane: [
    { kind: 'line', x1: 3, y1: 19, x2: 21, y2: 19 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 14 },
    { kind: 'line', x1: 6.5, y1: 8.5, x2: 17.5, y2: 8.5 },
  ],
  /** Erase the curve: an automation curve struck through. */
  eraseCurve: [
    { kind: 'quad', x1: 3, y1: 17, cx: 9, cy: 3, x2: 15, y2: 12 },
    { kind: 'line', x1: 15, y1: 12, x2: 21, y2: 9 },
    { kind: 'line', x1: 4, y1: 21, x2: 20, y2: 5 },
  ],
  /** Save as a preset: a ribbon bookmark. */
  savePreset: [
    {
      kind: 'polyline',
      points: [
        [6, 3],
        [18, 3],
        [18, 21],
        [12, 16],
        [6, 21],
      ],
      closed: true,
    },
  ],
  /** Detach into its own window: a frame and an arrow leaving it. */
  detach: [
    {
      kind: 'polyline',
      points: [
        [10, 5],
        [3, 5],
        [3, 21],
        [19, 21],
        [19, 14],
      ],
    },
    { kind: 'line', x1: 11, y1: 13, x2: 21, y2: 3 },
    {
      kind: 'polyline',
      points: [
        [14, 3],
        [21, 3],
        [21, 10],
      ],
    },
  ],

  // ── The arrangement's glyphs (TASK-437O/437P/437Q/437I) — original drawings,
  //    each held to every gate in `glyphs.silhouette.test.ts`. ─────────────
  /** The blade: a clip, cut by a slanted stroke. */
  blade: [
    { kind: 'rect', x: 3, y: 8, width: 18, height: 8 },
    { kind: 'line', x1: 15, y1: 3, x2: 9, y2: 21 },
  ],
  /** Paint: a roller, its frame and its handle. */
  paint: [
    { kind: 'rect', x: 3, y: 3, width: 15, height: 6 },
    {
      kind: 'polyline',
      points: [
        [18, 6],
        [21, 6],
        [21, 12],
        [12, 12],
        [12, 15],
      ],
    },
    { kind: 'rect', x: 10, y: 15, width: 4, height: 6, fill: true },
  ],
  /** Mute a clip: a speaker, crossed out. */
  muteClip: [
    {
      kind: 'polyline',
      points: [
        [3, 9],
        [7, 9],
        [12, 5],
        [12, 19],
        [7, 15],
        [3, 15],
      ],
      closed: true,
    },
    { kind: 'line', x1: 15, y1: 9, x2: 21, y2: 15 },
    { kind: 'line', x1: 21, y1: 9, x2: 15, y2: 15 },
  ],
  /** Slip: a clip, and its content sliding either way beneath it. */
  slip: [
    { kind: 'rect', x: 3, y: 3, width: 18, height: 10 },
    { kind: 'line', x1: 5, y1: 19, x2: 19, y2: 19 },
    {
      kind: 'polyline',
      points: [
        [8, 16],
        [5, 19],
        [8, 22],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [16, 16],
        [19, 19],
        [16, 22],
      ],
    },
  ],
  /** Zoom in: a lens with a plus. */
  zoomIn: [
    { kind: 'circle', cx: 10, cy: 10, r: 6.5 },
    { kind: 'line', x1: 15, y1: 15, x2: 21, y2: 21 },
    { kind: 'line', x1: 7, y1: 10, x2: 13, y2: 10 },
    { kind: 'line', x1: 10, y1: 7, x2: 10, y2: 13 },
  ],
  /** Zoom out: a lens with a minus, held the other way round. */
  zoomOut: [
    { kind: 'circle', cx: 14, cy: 10, r: 6.5 },
    { kind: 'line', x1: 9, y1: 15, x2: 3, y2: 21 },
    { kind: 'line', x1: 11, y1: 10, x2: 17, y2: 10 },
  ],
  /** Fit the song: two ends, and the span pushed out to meet them. */
  zoomFit: [
    { kind: 'line', x1: 3, y1: 4, x2: 3, y2: 20 },
    { kind: 'line', x1: 21, y1: 4, x2: 21, y2: 20 },
    { kind: 'line', x1: 7, y1: 12, x2: 17, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [10, 9],
        [7, 12],
        [10, 15],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [14, 9],
        [17, 12],
        [14, 15],
      ],
    },
  ],
  /** Follow the playhead: the playhead's line, and an arrow running on. */
  follow: [
    { kind: 'line', x1: 7, y1: 6, x2: 7, y2: 21 },
    {
      kind: 'polyline',
      points: [
        [4, 3],
        [10, 3],
        [7, 7],
      ],
      closed: true,
      fill: true,
    },
    { kind: 'line', x1: 11, y1: 14, x2: 20, y2: 14 },
    {
      kind: 'polyline',
      points: [
        [17, 11],
        [20, 14],
        [17, 17],
      ],
    },
  ],
  /** Re-roll the seed: a seed, and the arrow turning round it. */
  reroll: [
    {
      kind: 'polyline',
      points: [
        [18.1, 17.1],
        [13.4, 19.9],
        [8, 18.9],
        [4.5, 14.7],
        [4.5, 9.3],
        [8, 5.1],
        [13.4, 4.1],
        [18.1, 6.9],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [14.5, 7],
        [18.1, 6.9],
        [18.8, 3.3],
      ],
    },
    { kind: 'circle', cx: 12, cy: 12, r: 2, fill: true },
  ],
  /** A marker: a pennant on its pole. */
  marker: [
    { kind: 'line', x1: 6, y1: 3, x2: 6, y2: 21 },
    {
      kind: 'polyline',
      points: [
        [6, 4],
        [19, 8],
        [6, 12],
      ],
      closed: true,
    },
  ],
  /** Bring a recording in: an arrow down into a tray. */
  importAudio: [
    {
      kind: 'polyline',
      points: [
        [3, 14],
        [3, 20],
        [21, 20],
        [21, 14],
      ],
    },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 15 },
    {
      kind: 'polyline',
      points: [
        [8, 11],
        [12, 15],
        [16, 11],
      ],
    },
  ],
  /** The picker: a tray of four entries, the current one lit. */
  picker: [
    { kind: 'rect', x: 3, y: 3, width: 7, height: 7, fill: true },
    { kind: 'rect', x: 14, y: 3, width: 7, height: 7 },
    { kind: 'rect', x: 3, y: 14, width: 7, height: 7 },
    { kind: 'rect', x: 14, y: 14, width: 7, height: 7 },
  ],
  /** Bounce to audio: a note, then the wave it becomes. */
  bounce: [
    { kind: 'circle', cx: 6, cy: 17, r: 3, fill: true },
    { kind: 'line', x1: 9, y1: 17, x2: 9, y2: 4 },
    {
      kind: 'polyline',
      points: [
        [12, 12],
        [14, 6],
        [17, 18],
        [19, 9],
        [21, 12],
      ],
    },
  ],
  /** Insert time: a place in the song, and everything pushed away from it. */
  insertTime: [
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 21 },
    { kind: 'line', x1: 3, y1: 12, x2: 9, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [6, 9],
        [3, 12],
        [6, 15],
      ],
    },
    { kind: 'line', x1: 15, y1: 12, x2: 21, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [18, 9],
        [21, 12],
        [18, 15],
      ],
    },
  ],
  /** Drag it out: a grip of six studs, the handle a hand takes hold of. */
  grip: [
    { kind: 'circle', cx: 9, cy: 5, r: 1.75, fill: true },
    { kind: 'circle', cx: 15, cy: 5, r: 1.75, fill: true },
    { kind: 'circle', cx: 9, cy: 12, r: 1.75, fill: true },
    { kind: 'circle', cx: 15, cy: 12, r: 1.75, fill: true },
    { kind: 'circle', cx: 9, cy: 19, r: 1.75, fill: true },
    { kind: 'circle', cx: 15, cy: 19, r: 1.75, fill: true },
  ],
  /** A track's colour: a swatch, half of it filled. */
  colour: [
    { kind: 'rect', x: 4, y: 4, width: 16, height: 16 },
    {
      kind: 'polyline',
      points: [
        [4, 20],
        [20, 4],
        [20, 20],
      ],
      closed: true,
      fill: true,
    },
  ],
  /** One step fewer: a step, and the row drawn back towards it. */
  stepLess: [
    {
      kind: 'polyline',
      points: [
        [10, 5],
        [4, 12],
        [10, 19],
      ],
    },
    { kind: 'rect', x: 13, y: 8, width: 8, height: 8, fill: true },
  ],
  /** One step more: a step, and the row pushed on past it. */
  stepMore: [
    { kind: 'rect', x: 3, y: 8, width: 8, height: 8, fill: true },
    {
      kind: 'polyline',
      points: [
        [14, 5],
        [20, 12],
        [14, 19],
      ],
    },
  ],
  /** A new pattern: a block of steps and a plus beside it. */
  addPattern: [
    { kind: 'rect', x: 3, y: 3, width: 6, height: 6, fill: true },
    { kind: 'rect', x: 3, y: 15, width: 6, height: 6, fill: true },
    { kind: 'rect', x: 11, y: 3, width: 6, height: 6 },
    { kind: 'line', x1: 13, y1: 18, x2: 23, y2: 18 },
    { kind: 'line', x1: 18, y1: 13, x2: 18, y2: 23 },
  ],
  /** Rename: a text cursor over the name's line. */
  rename: [
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 17 },
    { kind: 'line', x1: 9, y1: 3, x2: 15, y2: 3 },
    { kind: 'line', x1: 9, y1: 17, x2: 15, y2: 17 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** Delete time: two halves closed up over a gap. */
  deleteTime: [
    { kind: 'rect', x: 3, y: 7, width: 8, height: 10 },
    { kind: 'rect', x: 13, y: 7, width: 8, height: 10 },
    { kind: 'line', x1: 9, y1: 21, x2: 15, y2: 21 },
    { kind: 'line', x1: 9, y1: 3, x2: 15, y2: 3 },
  ],
  /** Move the pitch: a note and its arrows up and down. */
  pitchMove: [
    { kind: 'line', x1: 15, y1: 3, x2: 15, y2: 21 },
    {
      kind: 'polyline',
      points: [
        [11, 7],
        [15, 3],
        [19, 7],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [11, 17],
        [15, 21],
        [19, 17],
      ],
    },
    { kind: 'rect', x: 3, y: 10, width: 7, height: 4, fill: true },
  ],
  /** Silence: a wave that runs flat. */
  silence: [
    {
      kind: 'polyline',
      points: [
        [3, 12],
        [5, 6],
        [7, 18],
        [9, 9],
        [11, 12],
      ],
    },
    { kind: 'line', x1: 11, y1: 12, x2: 21, y2: 12 },
  ],
  /** Use this take: the comp's chosen one, a star. */
  useTake: [
    {
      kind: 'polyline',
      points: [
        [12, 3],
        [14.5, 9.5],
        [21, 9.5],
        [15.8, 13.6],
        [17.8, 20.5],
        [12, 16.3],
        [6.2, 20.5],
        [8.2, 13.6],
        [3, 9.5],
        [9.5, 9.5],
      ],
      closed: true,
    },
  ],
  /** Delete: a bin. */
  trash: [
    { kind: 'line', x1: 4, y1: 7, x2: 20, y2: 7 },
    { kind: 'line', x1: 10, y1: 4, x2: 14, y2: 4 },
    {
      kind: 'polyline',
      points: [
        [6, 7],
        [7, 21],
        [17, 21],
        [18, 7],
      ],
    },
    { kind: 'line', x1: 10, y1: 11, x2: 10, y2: 17 },
    { kind: 'line', x1: 14, y1: 11, x2: 14, y2: 17 },
  ],
  /** Yes: a tick. */
  confirm: [
    {
      kind: 'polyline',
      points: [
        [4, 12],
        [10, 18],
        [20, 6],
      ],
    },
  ],
  /** No: a cross. */
  cancel: [
    { kind: 'line', x1: 6, y1: 6, x2: 18, y2: 18 },
    { kind: 'line', x1: 18, y1: 6, x2: 6, y2: 18 },
  ],

  // ── THE LAYOUT PASS, every other panel (TASK-437I) — the shared verbs, original
  //    drawings, each held to every gate in `glyphs.silhouette.test.ts`. ──────
  /** Add one: a plus, its arms ending in posts. */
  add: [
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 20 },
    { kind: 'line', x1: 4, y1: 12, x2: 20, y2: 12 },
    { kind: 'line', x1: 8, y1: 3, x2: 16, y2: 3 },
    { kind: 'line', x1: 8, y1: 21, x2: 16, y2: 21 },
    { kind: 'line', x1: 3, y1: 8, x2: 3, y2: 16 },
    { kind: 'line', x1: 21, y1: 8, x2: 21, y2: 16 },
  ],
  /** Copy: a written page, and the copy of it behind. */
  copy: [
    {
      kind: 'polyline',
      points: [
        [10, 7],
        [3, 7],
        [3, 21],
        [14, 21],
        [14, 17],
      ],
    },
    { kind: 'rect', x: 10, y: 3, width: 11, height: 14 },
    { kind: 'line', x1: 13, y1: 8, x2: 18, y2: 8 },
    { kind: 'line', x1: 13, y1: 12, x2: 18, y2: 12 },
  ],
  /** Show it on disk: an open folder. */
  folder: [
    {
      kind: 'polyline',
      points: [
        [3, 19],
        [3, 5],
        [9, 5],
        [11, 8],
        [19, 8],
        [19, 11],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [3, 19],
        [6, 11],
        [22, 11],
        [19, 19],
      ],
      closed: true,
    },
  ],
  /** Look again: two arrows chasing each other round. */
  refresh: [
    {
      kind: 'polyline',
      points: [
        [4.5, 9.3],
        [6.9, 5.9],
        [10.6, 4.1],
        [14.7, 4.5],
        [18.1, 6.9],
        [19.9, 10.6],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [21.9, 7.1],
        [19.9, 10.6],
        [16.8, 8],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [19.5, 14.7],
        [17.1, 18.1],
        [13.4, 19.9],
        [9.3, 19.5],
        [5.9, 17.1],
        [4.1, 13.4],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [2.1, 16.9],
        [4.1, 13.4],
        [7.2, 16],
      ],
    },
  ],
  /** Link it: two links of a chain, on the slant. */
  link: [
    {
      kind: 'polyline',
      points: [
        [8.5, 20.5],
        [14.5, 14.5],
        [14.5, 9.5],
        [9.5, 9.5],
        [3.5, 15.5],
        [3.5, 20.5],
      ],
      closed: true,
    },
    {
      kind: 'polyline',
      points: [
        [14.5, 14.5],
        [20.5, 8.5],
        [20.5, 3.5],
        [15.5, 3.5],
        [9.5, 9.5],
        [9.5, 14.5],
      ],
      closed: true,
    },
  ],
  /** Send it: a paper dart, flying. */
  send: [
    {
      kind: 'polyline',
      points: [
        [3, 11],
        [21, 3],
        [14, 21],
        [11, 13],
      ],
      closed: true,
    },
    { kind: 'line', x1: 11, y1: 13, x2: 21, y2: 3 },
  ],
  /** Print it: the printer, a page coming out. */
  print: [
    {
      kind: 'polyline',
      points: [
        [7, 9],
        [7, 3],
        [17, 3],
        [17, 9],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [7, 17],
        [3, 17],
        [3, 9],
        [21, 9],
        [21, 17],
        [17, 17],
      ],
    },
    { kind: 'rect', x: 7, y: 13, width: 10, height: 8 },
  ],
  /** Take it back: an arrow that turns round. */
  undo: [
    {
      kind: 'polyline',
      points: [
        [8, 4],
        [4, 8],
        [8, 12],
      ],
    },
    { kind: 'line', x1: 4, y1: 8, x2: 14, y2: 8 },
    { kind: 'quad', x1: 14, y1: 8, cx: 22, cy: 14, x2: 14, y2: 20 },
    { kind: 'line', x1: 14, y1: 20, x2: 7, y2: 20 },
  ],
  // ── The transport's (TASK-437I): the play wedge and the stop block, in outline. ──
  /** Play: the wedge — the one shape every transport shares. */
  play: [
    {
      kind: 'polyline',
      points: [
        [6, 4],
        [20, 12],
        [6, 20],
      ],
      closed: true,
    },
  ],
  /** Stop: the block. */
  stop: [{ kind: 'rect', x: 5, y: 5, width: 14, height: 14, radius: 1.5 }],

  // ── The Room's and Session Rewind's (TASK-437I) — original drawings. ───────
  /** Talk: a microphone on its stand. */
  mic: [
    { kind: 'rect', x: 9, y: 3, width: 6, height: 11, radius: 3 },
    { kind: 'quad', x1: 5, y1: 11, cx: 12, cy: 23, x2: 19, y2: 11 },
    { kind: 'line', x1: 12, y1: 17, x2: 12, y2: 21 },
    { kind: 'line', x1: 8, y1: 21, x2: 16, y2: 21 },
  ],
  /** Camera: a video camera's body and its lens hood. */
  camera: [
    { kind: 'rect', x: 3, y: 7, width: 12, height: 10, radius: 2 },
    {
      kind: 'polyline',
      points: [
        [15, 10],
        [21, 7],
        [21, 17],
        [15, 14],
      ],
      closed: true,
    },
  ],
  /** Share your screen: a monitor, an arrow rising out of it. */
  screen: [
    { kind: 'rect', x: 3, y: 4, width: 18, height: 12 },
    { kind: 'line', x1: 12, y1: 16, x2: 12, y2: 20 },
    { kind: 'line', x1: 8, y1: 20, x2: 16, y2: 20 },
    { kind: 'line', x1: 12, y1: 13, x2: 12, y2: 7 },
    {
      kind: 'polyline',
      points: [
        [9, 10],
        [12, 7],
        [15, 10],
      ],
    },
  ],
  /** A battle: two arrows pushing at each other. */
  battle: [
    { kind: 'line', x1: 3, y1: 8, x2: 14, y2: 8 },
    {
      kind: 'polyline',
      points: [
        [10, 4],
        [14, 8],
        [10, 12],
      ],
    },
    { kind: 'line', x1: 21, y1: 16, x2: 10, y2: 16 },
    {
      kind: 'polyline',
      points: [
        [14, 12],
        [10, 16],
        [14, 20],
      ],
    },
  ],
  /** Hand it over: an arrow reaching a person. */
  handOver: [
    { kind: 'circle', cx: 16, cy: 7, r: 3 },
    { kind: 'quad', x1: 10, y1: 21, cx: 16, cy: 9, x2: 22, y2: 21 },
    { kind: 'line', x1: 2, y1: 14, x2: 10, y2: 14 },
    {
      kind: 'polyline',
      points: [
        [7, 11],
        [10, 14],
        [7, 17],
      ],
    },
  ],
  /** Session Rewind: the tape wound back, two triangles pointing behind. */
  rewind: [
    {
      kind: 'polyline',
      points: [
        [12, 6],
        [3, 12],
        [12, 18],
      ],
      closed: true,
    },
    {
      kind: 'polyline',
      points: [
        [21, 6],
        [12, 12],
        [21, 18],
      ],
      closed: true,
    },
  ],
  /** Branch from here: a line, and a second one forking off it. */
  branch: [
    { kind: 'line', x1: 7, y1: 3, x2: 7, y2: 21 },
    { kind: 'quad', x1: 7, y1: 16, cx: 17, cy: 16, x2: 17, y2: 8 },
    { kind: 'circle', cx: 17, cy: 5.5, r: 2.5 },
  ],
  // ── end of the Room's and Session Rewind's ──
  // ── The Sheets panel's and the Lyric Lane's (TASK-437I) — original drawings. ──
  /** Back: the way the reading came from, an arrow turning back. */
  back: [
    {
      kind: 'polyline',
      points: [
        [20, 4],
        [20, 14],
        [5, 14],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [10, 9],
        [5, 14],
        [10, 19],
      ],
    },
  ],
  /** Export a PDF: a page, and an arrow carrying it out. */
  exportPdf: [
    {
      kind: 'polyline',
      points: [
        [13, 7],
        [13, 3],
        [3, 3],
        [3, 21],
        [13, 21],
        [13, 17],
      ],
    },
    { kind: 'line', x1: 8, y1: 12, x2: 21, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [17, 8],
        [21, 12],
        [17, 16],
      ],
    },
  ],
  /** Spelling: a word's line, and the squiggle under a misspelled one. */
  spelling: [
    { kind: 'line', x1: 4, y1: 7, x2: 20, y2: 7 },
    {
      kind: 'polyline',
      points: [
        [3, 17],
        [6, 13],
        [9, 17],
        [12, 13],
        [15, 17],
        [18, 13],
        [21, 17],
      ],
    },
  ],
  /** Stress marks: a syllable, and the accent over it. */
  stress: [
    { kind: 'rect', x: 4, y: 12, width: 16, height: 8 },
    { kind: 'line', x1: 13, y1: 3, x2: 10, y2: 9 },
  ],
  /** Rhymes: two lines whose ends match. */
  rhyme: [
    { kind: 'line', x1: 3, y1: 7, x2: 14, y2: 7 },
    { kind: 'circle', cx: 19, cy: 7, r: 2.5, fill: true },
    { kind: 'line', x1: 3, y1: 17, x2: 14, y2: 17 },
    { kind: 'circle', cx: 19, cy: 17, r: 2.5, fill: true },
  ],
  /** The flow grid: a bar's beats and sixteenths, a syllable on one. */
  flowGrid: [
    { kind: 'line', x1: 3, y1: 20, x2: 21, y2: 20 },
    { kind: 'line', x1: 4, y1: 10, x2: 4, y2: 20 },
    { kind: 'line', x1: 12, y1: 10, x2: 12, y2: 20 },
    { kind: 'line', x1: 20, y1: 10, x2: 20, y2: 20 },
    { kind: 'line', x1: 8, y1: 16, x2: 8, y2: 20 },
    { kind: 'line', x1: 16, y1: 16, x2: 16, y2: 20 },
    { kind: 'circle', cx: 8, cy: 6, r: 2.5, fill: true },
  ],
  /** A line a bar earlier: its block, and the arrow under it going back. */
  nudgeEarlier: [
    { kind: 'rect', x: 9, y: 3, width: 12, height: 8 },
    { kind: 'line', x1: 4, y1: 17, x2: 20, y2: 17 },
    {
      kind: 'polyline',
      points: [
        [8, 13],
        [4, 17],
        [8, 21],
      ],
    },
  ],
  /** A line a bar later: its block, and the arrow under it going on. */
  nudgeLater: [
    { kind: 'rect', x: 3, y: 3, width: 12, height: 8 },
    { kind: 'line', x1: 4, y1: 17, x2: 20, y2: 17 },
    {
      kind: 'polyline',
      points: [
        [16, 13],
        [20, 17],
        [16, 21],
      ],
    },
  ],
  /** Unlink: the chain's two links, pulled apart. */
  unlink: [
    {
      kind: 'polyline',
      points: [
        [3, 15],
        [3, 21],
        [9, 21],
        [12, 18],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [21, 9],
        [21, 3],
        [15, 3],
        [12, 6],
      ],
    },
    { kind: 'line', x1: 4, y1: 4, x2: 8, y2: 8 },
    { kind: 'line', x1: 16, y1: 16, x2: 20, y2: 20 },
  ],
  /** Mirror: the words flipped across the line between them. */
  mirror: [
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 7 },
    { kind: 'line', x1: 12, y1: 10.5, x2: 12, y2: 13.5 },
    { kind: 'line', x1: 12, y1: 17, x2: 12, y2: 21 },
    {
      kind: 'polyline',
      points: [
        [3, 6],
        [9, 12],
        [3, 18],
      ],
      closed: true,
    },
    {
      kind: 'polyline',
      points: [
        [21, 6],
        [15, 12],
        [21, 18],
      ],
      closed: true,
    },
  ],
  /** High contrast: a disc cut on the slant, one half dark, and its four rays. */
  contrast: [
    { kind: 'circle', cx: 12, cy: 12, r: 6.5 },
    {
      kind: 'polyline',
      points: [
        [16.6, 7.4],
        [13.7, 5.7],
        [10.3, 5.7],
        [7.4, 7.4],
        [5.7, 10.3],
        [5.7, 13.7],
        [7.4, 16.6],
      ],
      closed: true,
      fill: true,
    },
    { kind: 'line', x1: 12, y1: 1.5, x2: 12, y2: 3.5 },
    { kind: 'line', x1: 12, y1: 20.5, x2: 12, y2: 22.5 },
    { kind: 'line', x1: 1.5, y1: 12, x2: 3.5, y2: 12 },
    { kind: 'line', x1: 20.5, y1: 12, x2: 22.5, y2: 12 },
  ],
  // ── end of the Sheets panel's and the Lyric Lane's ──
  // ── The mixer's and the device rack's (TASK-437I) — original drawings, each held to every gate in
  //    `glyphs.silhouette.test.ts`. ─────────────────────────────────────────
  /** The strips' knobs: two knobs, each with its pointer. */
  knobs: [
    { kind: 'circle', cx: 7, cy: 13, r: 4.5 },
    { kind: 'line', x1: 7, y1: 13, x2: 7, y2: 8.5 },
    { kind: 'circle', cx: 17, cy: 13, r: 4.5 },
    { kind: 'line', x1: 17, y1: 13, x2: 20.2, y2: 9.8 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** Loudness: a gauge, its needle well up the scale. */
  loudness: [
    {
      kind: 'polyline',
      points: [
        [3, 18],
        [4.2, 13.5],
        [7.5, 10.2],
        [12, 9],
        [16.5, 10.2],
        [19.8, 13.5],
        [21, 18],
      ],
    },
    { kind: 'line', x1: 12, y1: 18, x2: 16, y2: 12.3 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
    { kind: 'circle', cx: 12, cy: 18, r: 1.5, fill: true },
  ],
  /** The masking radar: a quarter of the dish, and the sweep across it. */
  radar: [
    {
      kind: 'polyline',
      points: [
        [4, 4],
        [8.1, 4.5],
        [12, 6.1],
        [15.3, 8.7],
        [17.9, 12],
        [19.5, 15.9],
        [20, 20],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [4, 11],
        [6.3, 11.3],
        [8.5, 12.2],
        [10.4, 13.6],
        [11.8, 15.5],
        [12.7, 17.7],
        [13, 20],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [4, 4],
        [4, 20],
        [20, 20],
      ],
    },
    { kind: 'line', x1: 4, y1: 20, x2: 15, y2: 7 },
  ],
  /** Fold it away: two chevrons closing on each other. */
  collapse: [
    {
      kind: 'polyline',
      points: [
        [6, 3],
        [12, 9],
        [18, 3],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [6, 21],
        [12, 15],
        [18, 21],
      ],
    },
  ],
  /** Unfold it: two chevrons opening away from each other. */
  expand: [
    {
      kind: 'polyline',
      points: [
        [6, 9],
        [12, 3],
        [18, 9],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [6, 15],
        [12, 21],
        [18, 15],
      ],
    },
  ],
  /**
   * Expand a device's card to its face: an arrow up (the owner, 2026-11-17, with Ableton's EQ
   * Eight: the small card's up arrow beside its light). ⚠ No ring of its own: the cap it sits on
   * is the ring, and two ringed arrows share their silhouette at 16 px.
   */
  expandCard: [
    { kind: 'line', x1: 12, y1: 20, x2: 12, y2: 5 },
    {
      kind: 'polyline',
      points: [
        [5.5, 11.5],
        [12, 5],
        [18.5, 11.5],
      ],
    },
  ],
  /** Retract it to its card: the arrow down (the expanded card's). */
  retractCard: [
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 19 },
    {
      kind: 'polyline',
      points: [
        [5.5, 12.5],
        [12, 19],
        [18.5, 12.5],
      ],
    },
  ],
  /** Group: two devices held in one bracket. */
  group: [
    {
      kind: 'polyline',
      points: [
        [7, 3],
        [3, 3],
        [3, 21],
        [7, 21],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [17, 3],
        [21, 3],
        [21, 21],
        [17, 21],
      ],
    },
    { kind: 'circle', cx: 12, cy: 8, r: 2.5, fill: true },
    { kind: 'circle', cx: 12, cy: 16, r: 2.5, fill: true },
  ],
  /** Ungroup: the bracket opened, the two devices let out of it. */
  ungroup: [
    {
      kind: 'polyline',
      points: [
        [7, 3],
        [3, 3],
        [3, 9],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [17, 21],
        [21, 21],
        [21, 15],
      ],
    },
    { kind: 'rect', x: 7, y: 7, width: 6, height: 4, fill: true },
    { kind: 'rect', x: 11, y: 13, width: 6, height: 4, fill: true },
  ],
  /** Open it bigger: four corners pulled outward. */
  open: [
    {
      kind: 'polyline',
      points: [
        [3, 9],
        [3, 3],
        [9, 3],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [15, 3],
        [21, 3],
        [21, 9],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [21, 15],
        [21, 21],
        [15, 21],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [9, 21],
        [3, 21],
        [3, 15],
      ],
    },
    { kind: 'line', x1: 8, y1: 8, x2: 16, y2: 16 },
  ],
  /** Suggest: a wand, and the spark at its tip. */
  suggest: [
    { kind: 'line', x1: 3, y1: 21, x2: 14, y2: 10 },
    { kind: 'line', x1: 17, y1: 3, x2: 17, y2: 11 },
    { kind: 'line', x1: 13, y1: 7, x2: 21, y2: 7 },
    { kind: 'line', x1: 6, y1: 4, x2: 6, y2: 8 },
    { kind: 'line', x1: 4, y1: 6, x2: 8, y2: 6 },
  ],
  /** Put it on the pad: an arrow down onto a pad. */
  place: [
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [7.5, 8],
        [12, 12.5],
        [16.5, 8],
      ],
    },
    { kind: 'rect', x: 4, y: 15, width: 16, height: 6, radius: 1.5, fill: true },
  ],
  // ── end of the mixer's and the device rack's ──

  // ── The piano roll's, at FL Studio's piano roll's bar (TASK-437R) — original drawings,
  //    each held to every gate in `glyphs.silhouette.test.ts`. ─────────────────────────────
  /** The roll's Edit menu: a clipboard, its clip and two lines on it. */
  rollEdit: [
    { kind: 'rect', x: 5, y: 4, width: 14, height: 17, radius: 1.5 },
    { kind: 'rect', x: 9, y: 2, width: 6, height: 4, fill: true },
    { kind: 'line', x1: 8, y1: 11, x2: 16, y2: 11 },
    { kind: 'line', x1: 8, y1: 15, x2: 16, y2: 15 },
  ],
  /** The roll's More tools menu: three notes of three lengths, from one line. */
  noteTools: [
    { kind: 'line', x1: 3, y1: 3, x2: 3, y2: 21 },
    { kind: 'rect', x: 5, y: 4, width: 16, height: 3, fill: true },
    { kind: 'rect', x: 5, y: 10.5, width: 10, height: 3, fill: true },
    { kind: 'rect', x: 5, y: 17, width: 5, height: 3, fill: true },
  ],
  /** The chord stamp: a rubber stamp, and the mark it leaves. */
  stamp: [
    { kind: 'circle', cx: 12, cy: 5, r: 2.5 },
    { kind: 'line', x1: 12, y1: 7.5, x2: 12, y2: 11 },
    {
      kind: 'polyline',
      points: [
        [6, 11],
        [18, 11],
        [20, 16],
        [4, 16],
      ],
      closed: true,
    },
    { kind: 'line', x1: 5, y1: 20, x2: 19, y2: 20 },
  ],
  // ── The clip launcher's (TASK-437S) — an original drawing, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** The clip launcher: a launch arrow before a stack of scenes. */
  launcher: [
    {
      kind: 'polyline',
      points: [
        [3, 5],
        [11, 12],
        [3, 19],
      ],
      closed: true,
      fill: true,
    },
    { kind: 'line', x1: 14, y1: 5, x2: 21, y2: 5 },
    { kind: 'line', x1: 14, y1: 12, x2: 21, y2: 12 },
    { kind: 'line', x1: 14, y1: 19, x2: 21, y2: 19 },
  ],
  // ── The piano roll's last gaps (TASK-437T) — original drawings, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** A slide note: a low note, and a straight ramp up to where it slides. */
  slide: [
    { kind: 'rect', x: 2, y: 16, width: 8, height: 4, fill: true },
    { kind: 'line', x1: 10, y1: 18, x2: 20, y2: 6 },
    {
      kind: 'polyline',
      points: [
        [15, 6],
        [20, 6],
        [20, 11],
      ],
    },
  ],
  /** A portamento note: a curve gliding into a held note. */
  portamento: [
    { kind: 'quad', x1: 3, y1: 19, cx: 5, cy: 7, x2: 12, y2: 7 },
    { kind: 'rect', x: 12, y: 5, width: 9, height: 4, fill: true },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** An LFO for a lane: a wave over the lane's floor. */
  lfo: [
    { kind: 'quad', x1: 2, y1: 12, cx: 6.5, cy: 1, x2: 11, y2: 12 },
    { kind: 'quad', x1: 11, y1: 12, cx: 15.5, cy: 23, x2: 20, y2: 12 },
    { kind: 'line', x1: 2, y1: 21, x2: 22, y2: 21 },
  ],
  /** The note properties: a note, and the numbers under it. */
  noteProps: [
    { kind: 'rect', x: 3, y: 3, width: 18, height: 6, radius: 1.5, fill: true },
    { kind: 'line', x1: 3, y1: 14, x2: 9, y2: 14 },
    { kind: 'line', x1: 13, y1: 14, x2: 21, y2: 14 },
    { kind: 'line', x1: 3, y1: 19, x2: 9, y2: 19 },
    { kind: 'line', x1: 13, y1: 19, x2: 21, y2: 19 },
  ],
  // ── The explorer's Find Similar (TASK-484) — an original drawing, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** Find Similar: two rings overlapping — a sound and its look-alike — over the row they rank on. */
  findSimilar: [
    { kind: 'circle', cx: 8.5, cy: 10, r: 5.5 },
    { kind: 'circle', cx: 15.5, cy: 10, r: 5.5 },
    { kind: 'line', x1: 4, y1: 20.5, x2: 20, y2: 20.5 },
  ],
  // ── The explorer's and the browser's (TASK-437I) — original drawings, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** Pause: the two bars the transport holds on. */
  pause: [
    { kind: 'rect', x: 6, y: 5, width: 4, height: 14, radius: 1 },
    { kind: 'rect', x: 14, y: 5, width: 4, height: 14, radius: 1 },
  ],
  /** Play backwards: the play wedge, turned to face the start. */
  playBackwards: [
    {
      kind: 'polyline',
      points: [
        [18, 4],
        [4, 12],
        [18, 20],
      ],
      closed: true,
    },
  ],
  // ── Wavelyne Storm (TASK-467) — an original drawing, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** A bolt: lightning, a crooked stroke from the cloud to the ground. */
  bolt: [
    {
      kind: 'polyline',
      points: [
        [14, 2],
        [6, 13],
        [11.5, 13],
        [9, 22],
        [18, 10],
        [12.5, 10],
        [16, 2],
      ],
      closed: true,
    },
  ],
  // ── The clip launcher's Record the performance (TASK-437S) — an original drawing, held to
  //    every gate in `glyphs.silhouette.test.ts`. ─────────────────────────────────────────
  /** Record the performance: the record dot over the timeline it writes onto, a clip on it. */
  recordPerformance: [
    { kind: 'circle', cx: 12, cy: 8, r: 4.5, fill: true },
    { kind: 'line', x1: 3, y1: 19, x2: 21, y2: 19 },
    { kind: 'line', x1: 3, y1: 15.5, x2: 3, y2: 22 },
    { kind: 'line', x1: 21, y1: 15.5, x2: 21, y2: 22 },
  ],
  // ── Wavelyne Grain Layers (TASK-466) — an original drawing, held to every gate in
  //    `glyphs.silhouette.test.ts`. ──────────────────────────────────────────────────────
  /** Embed: a sound's wave dropped into an open tray — the project that keeps it. */
  embed: [
    {
      kind: 'polyline',
      points: [
        [2.5, 11],
        [2.5, 21],
        [21.5, 21],
        [21.5, 11],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [6, 17],
        [8.5, 14],
        [11, 18],
        [13.5, 14],
        [16, 18],
        [18, 15.5],
      ],
    },
    { kind: 'line', x1: 12, y1: 1.5, x2: 12, y2: 9 },
    {
      kind: 'polyline',
      points: [
        [8, 5.5],
        [12, 9.5],
        [16, 5.5],
      ],
    },
  ],
} as const satisfies Record<string, readonly Primitive[]>;

/** Every glyph's name. */
export type GlyphName = keyof typeof GLYPHS;

/** Every glyph's name, in § F-34's order. */
export const GLYPH_NAMES = Object.keys(GLYPHS) as readonly GlyphName[];
