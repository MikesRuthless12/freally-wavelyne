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
} as const satisfies Record<string, readonly Primitive[]>;

/** Every glyph's name. */
export type GlyphName = keyof typeof GLYPHS;

/** Every glyph's name, in § F-34's order. */
export const GLYPH_NAMES = Object.keys(GLYPHS) as readonly GlyphName[];
