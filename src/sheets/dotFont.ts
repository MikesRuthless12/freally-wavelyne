// Freally Flipcopy's dot-matrix page font (`src/fx/print/dotFont.ts`), copied as it is
// for the sheets' printed look (owner instruction 58); read from Flipcopy, never written to.

/**
 * An original 5x7 dot-matrix font (uppercase, digits, a few symbols) - the
 * same glyphs the Blender print generator uses, so paper printed in the video
 * and paper printed in the plugin match. Drawn dot by dot, it looks like a
 * real impact/thermal printer head wrote it.
 */
const G: Record<string, string> = {
  A: '.###.|#...#|#...#|#####|#...#|#...#|#...#',
  B: '####.|#...#|#...#|####.|#...#|#...#|####.',
  C: '.###.|#...#|#....|#....|#....|#...#|.###.',
  D: '####.|#...#|#...#|#...#|#...#|#...#|####.',
  E: '#####|#....|#....|####.|#....|#....|#####',
  F: '#####|#....|#....|####.|#....|#....|#....',
  G: '.###.|#...#|#....|#.###|#...#|#...#|.####',
  H: '#...#|#...#|#...#|#####|#...#|#...#|#...#',
  I: '.###.|..#..|..#..|..#..|..#..|..#..|.###.',
  J: '..###|...#.|...#.|...#.|...#.|#..#.|.##..',
  K: '#...#|#..#.|#.#..|##...|#.#..|#..#.|#...#',
  L: '#....|#....|#....|#....|#....|#....|#####',
  M: '#...#|##.##|#.#.#|#.#.#|#...#|#...#|#...#',
  N: '#...#|#...#|##..#|#.#.#|#..##|#...#|#...#',
  O: '.###.|#...#|#...#|#...#|#...#|#...#|.###.',
  P: '####.|#...#|#...#|####.|#....|#....|#....',
  Q: '.###.|#...#|#...#|#...#|#.#.#|#..#.|.##.#',
  R: '####.|#...#|#...#|####.|#.#..|#..#.|#...#',
  S: '.####|#....|#....|.###.|....#|....#|####.',
  T: '#####|..#..|..#..|..#..|..#..|..#..|..#..',
  U: '#...#|#...#|#...#|#...#|#...#|#...#|.###.',
  V: '#...#|#...#|#...#|#...#|#...#|.#.#.|..#..',
  W: '#...#|#...#|#...#|#.#.#|#.#.#|#.#.#|.#.#.',
  X: '#...#|#...#|.#.#.|..#..|.#.#.|#...#|#...#',
  Y: '#...#|#...#|.#.#.|..#..|..#..|..#..|..#..',
  Z: '#####|....#|...#.|..#..|.#...|#....|#####',
  '0': '.###.|#...#|#..##|#.#.#|##..#|#...#|.###.',
  '1': '..#..|.##..|..#..|..#..|..#..|..#..|.###.',
  '2': '.###.|#...#|....#|...#.|..#..|.#...|#####',
  '3': '####.|....#|....#|.###.|....#|....#|####.',
  '4': '...#.|..##.|.#.#.|#..#.|#####|...#.|...#.',
  '5': '#####|#....|####.|....#|....#|#...#|.###.',
  '6': '..##.|.#...|#....|####.|#...#|#...#|.###.',
  '7': '#####|....#|...#.|..#..|.#...|.#...|.#...',
  '8': '.###.|#...#|#...#|.###.|#...#|#...#|.###.',
  '9': '.###.|#...#|#...#|.####|....#|...#.|.##..',
  ' ': '.....|.....|.....|.....|.....|.....|.....',
  '-': '.....|.....|.....|#####|.....|.....|.....',
  '>': '#....|.#...|..#..|...#.|..#..|.#...|#....',
  ':': '.....|..#..|..#..|.....|..#..|..#..|.....',
  '.': '.....|.....|.....|.....|.....|.##..|.##..',
  '/': '....#|....#|...#.|..#..|.#...|#....|#....',
  '#': '.#.#.|.#.#.|#####|.#.#.|#####|.#.#.|.#.#.',
  '(': '...#.|..#..|.#...|.#...|.#...|..#..|...#.',
  ')': '.#...|..#..|...#.|...#.|...#.|..#..|.#...',
  '+': '.....|..#..|..#..|#####|..#..|..#..|.....',
  _: '.....|.....|.....|.....|.....|.....|#####',
  '▼': '.....|#####|.###.|..#..|.....|.....|.....',
  '▲': '.....|.....|.....|..#..|.###.|#####|.....',
  '·': '.....|.....|.....|..#..|.....|.....|.....',
};

export interface DotTextStyle {
  dot: number;
  gap: number;
  round?: boolean;
  jitter?: number;
}

/**
 * Whether the dot font has every character of `text` (it has A–Z, 0–9 and a
 * few symbols). Flipcopy: a translated word it cannot draw (an accent, a CJK
 * or Arabic script) prints in the UI font instead of as blanks
 * (`renderPrint`'s `printText`).
 */
export function canDotDraw(text: string): boolean {
  return [...text.toUpperCase()].every((ch) => ch in G);
}

/** Width in px of `text` at this style. */
export function dotTextWidth(text: string, s: DotTextStyle): number {
  return text.length * 6 * (s.dot + s.gap) - (s.dot + s.gap);
}

/** Draw `text` with the current fillStyle. Returns the x after the text. */
export function drawDotText(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  s: DotTextStyle,
  rand = Math.random,
): number {
  let cx = x;
  const step = s.dot + s.gap;
  for (const ch of text.toUpperCase()) {
    const rows = (G[ch] ?? G[' ']!).split('|');
    for (let r = 0; r < 7; r++) {
      for (let c = 0; c < 5; c++) {
        if (rows[r]![c] !== '#') continue;
        const jx = s.jitter ? (rand() - 0.5) * s.jitter : 0;
        const jy = s.jitter ? (rand() - 0.5) * s.jitter : 0;
        if (s.round) {
          ctx.beginPath();
          ctx.arc(
            cx + c * step + s.dot / 2 + jx,
            y + r * step + s.dot / 2 + jy,
            s.dot / 2,
            0,
            Math.PI * 2,
          );
          ctx.fill();
        } else {
          ctx.fillRect(cx + c * step + jx, y + r * step + jy, s.dot, s.dot);
        }
      }
    }
    cx += 6 * step;
  }
  return cx;
}
