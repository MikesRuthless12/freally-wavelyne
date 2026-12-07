/**
 * ⛔ **The engraving, byte for byte, on Wavelyne's input** (PRD FR-026, FR-105; Phase M4's
 * /simplify, ALT#2). Freally Handscore's styles and classics — its six fixed arrangements — are the
 * music, read as the tracks a project with those parts sends (`test/tracks.ts`): each part's sheet
 * and the full score engrave the same every time (the snapshots), every note headed.
 *
 * ⚠ These snapshots were Handscore's own path (its fixed staff gaps, its ragged last line, no rest
 * runs) until that path was deleted; they are re-pointed at the one path the app takes —
 * `trackInput` / `scoreInput` — on the same music.
 */
import { describe, expect, it } from 'vitest';

import GENERATIONS from '../score/test/ipc-generations.json';
import CLASSICS from '../../crates/wavelyne-score/tests/page/ipc-classics.json';
import SONG from './test/ipc-song.json';
import type { Arrangement } from '../bindings/score';
import { stavesFor, type SheetInput } from './engrave';
import { engraveSvg } from './engraver';
import { fitLines } from '../lyrics/fit';
import { measureAt, playheadX } from './measures';
import { COLOURS, WORDS, trackOf, tracksOf } from './test/tracks';
import { leadInput, scoreInput, trackInput } from './track';

/** A sheet's SVG pages and its element map. */
function svgOf(input: SheetInput) {
  const { pages, engraved } = engraveSvg(input);
  return { svg: pages, map: engraved };
}

const generated = (i: number) =>
  (GENERATIONS.records[i] as unknown as { playable: { arrangement: Arrangement } }).playable
    .arrangement;
const classic = (id: string) =>
  (CLASSICS as unknown as { id: string; title: string; arrangement: Arrangement }[]).find(
    (c) => c.id === id,
  )!;

/** The six fixed arrangements the snapshots hold (PRD FR-026). */
const FIXED: [string, Arrangement, string][] = [
  ['trap-1', generated(0), 'Trap'],
  ['trap-2', generated(1), 'Trap'],
  ['boom-bap-1', generated(2), 'Boom Bap'],
  ['jazz-1', generated(4), 'Jazz'],
  ['ode-to-joy', classic('ode-to-joy').arrangement, classic('ode-to-joy').title],
  ['jingle-bells', classic('jingle-bells').arrangement, classic('jingle-bells').title],
];

/** Every bar a sheet sets is in one of its columns, and its columns cover them once. */
function barsSet(input: SheetInput, map: ReturnType<typeof svgOf>['map']) {
  expect(map.columns.reduce((sum, c) => sum + c.bars, 0)).toBe(input.music.time.bars.length);
  expect(map.measures.length).toBe(map.columns.length);
}

describe('engraving (PRD FR-026)', () => {
  for (const [name, a, title] of FIXED) {
    const { tracks, maps } = tracksOf(a, title);
    for (const part of a.parts) {
      it(`engraves ${name}'s ${part.kind} the same every time`, () => {
        const input = trackInput(trackOf(tracks, part.kind), maps, WORDS, COLOURS);
        const { svg, map } = svgOf(input);
        expect(svg.join('\n')).toMatchSnapshot();
        // Every note of the part has a head on the page.
        for (const note of part.notes) expect(map.heads.get(note.id), `${note.id}`).toBeDefined();
        barsSet(input, map);
      });
    }
  }

  it('puts the playhead at a measure start, rising through it', () => {
    const { tracks, maps } = tracksOf(generated(0), 'Trap');
    const { map } = svgOf(trackInput(trackOf(tracks, 'melody'), maps, WORDS, COLOURS));
    const m = measureAt(map, 0)!;
    let last = -Infinity;
    for (let t = m.start; t < m.end; t += 120) {
      const x = playheadX(m, t);
      expect(x).toBeGreaterThanOrEqual(last);
      last = x;
    }
  });

  for (const [name, a, title] of FIXED) {
    it(`engraves ${name}'s full score the same every time (owner instruction 104)`, () => {
      const { tracks, maps } = tracksOf(a, title);
      const input = scoreInput(tracks, maps, WORDS, COLOURS);
      const { svg, map } = svgOf(input);
      expect(svg.join('\n')).toMatchSnapshot();
      // Every note of every part has a head in the score, by its id there.
      const by = (trackId: string) => input.noteOffsets?.get(trackId) ?? 0;
      for (const part of a.parts)
        for (const note of part.notes)
          expect(map.heads.get(note.id + by(part.kind)), `${part.kind} ${note.id}`).toBeDefined();
      for (const note of a.drums?.notes ?? [])
        expect(map.heads.get(note.id + by('drums')), `drums ${note.id}`).toBeDefined();
      barsSet(input, map);
      // Each column holds every track's staves, the drums' last, each named at the first system.
      const { lines, time } = input.music;
      expect(lines.at(-1)!.kind).toBe(a.drums?.notes.length ? 'drums' : lines.at(-1)!.kind);
      const perColumn = lines.flatMap((line) => stavesFor(line, time)).length;
      const staves = svg.join('').match(/class="vf-stave"/g)?.length ?? 0;
      expect(staves).toBe(perColumn * map.columns.length);
      for (const { trackId } of tracks) expect(svg[0]).toContain(`>${trackId}<`);
    });
  }
});

describe('words on the sheets (owner instruction 92)', () => {
  const ode = classic('ode-to-joy');
  const { tracks, maps } = tracksOf(ode.arrangement, ode.title);
  const melody = trackOf(tracks, 'melody');
  const placed = fitLines(melody.sheet.lyrics!.lines, melody.sheet.notes);

  it('sets every placed syllable of a classic under its note, the same every time', () => {
    expect(placed.length).toBeGreaterThan(40);
    for (const input of [
      trackInput(melody, maps, WORDS, COLOURS),
      scoreInput(tracks, maps, WORDS, COLOURS),
    ]) {
      const { svg, map } = svgOf(input);
      expect(svg.join('\n')).toMatchSnapshot();
      const by = input.noteOffsets?.get('melody') ?? 0;
      expect(map.syllables.map((s) => s.text)).toEqual(placed.map((p) => p.text));
      // Each under its own note — centred on its head, or moved less than a
      // letter so it touches no other — and none on a line overlapping the next.
      for (const [i, s] of map.syllables.entries()) {
        const head = map.heads.get(placed[i]!.noteId + by)![0]!;
        expect(Math.abs(s.x + s.w / 2 - (head.x + head.w / 2)), s.text).toBeLessThan(4);
        expect(s.y, s.text).toBeGreaterThan(head.y);
        const next = map.syllables[i + 1];
        if (next && next.page === s.page && Math.abs(next.y - s.y) < 1 && next.x > s.x) {
          expect(next.x, `${s.text} | ${next.text}`).toBeGreaterThanOrEqual(s.x + s.w - 0.5);
        }
      }
    }
  });
});

// ⚠ A whole song engraved across pages takes about 2.5 s on a quiet machine, half of vitest's
// default 5 s, and ran over it under a full run's load (M11's closeout, 2026-11-12). The
// harness's timeout, as `budget.test.ts` and `frozen.test.ts` give theirs: engraving's speed is
// held by `budget.test.ts` (`ENGRAVE_200_MS`), never by this.
describe('a song across pages (PRD FR-116)', { timeout: 60_000 }, () => {
  const fixture = SONG as unknown as {
    doc: { song: { sections: { type: string; startBar: number; bars: number }[] } };
    stage: { arrangement: Arrangement };
  };
  const a = fixture.stage.arrangement;
  const sections = fixture.doc.song.sections.map((s) => ({
    startBar: s.startBar,
    bars: s.bars,
    label: s.type,
  }));
  const { tracks, maps, bar } = tracksOf(a, 'Song', sections);

  it('marks every section and rests every silent run as one rest, the same every time', () => {
    const counter = a.parts.find((p) => p.kind === 'counter')!;
    const input = trackInput(trackOf(tracks, 'counter'), maps, WORDS, COLOURS);
    const { svg, map } = svgOf(input);
    // The counter sits out the intro and both verses, and its sheet ends where it does.
    expect(svg[0]).toMatchSnapshot();
    const span = input.music.time.loopTicks;
    const inside = sections.filter((s) => s.startBar * bar < span);
    expect(inside.length).toBeLessThan(sections.length);
    for (const s of inside) expect(svg.join('')).toContain(`>${s.label}<`);
    /** Whether the counter plays in bar `b`. */
    const plays = (b: number) =>
      counter.notes.some((n) => n.startTick < (b + 1) * bar && n.startTick + n.lenTicks > b * bar);
    for (const s of inside) {
      const from = s.startBar * bar;
      // The rest a section opens with: every bar it sits out from its start, in one.
      let silent = 0;
      while (silent < s.bars && !plays(s.startBar + silent)) silent++;
      const box = map.measures.find((m) => m.start === from)!;
      expect(box.end - box.start, `${s.label} at bar ${s.startBar}`).toBe(
        silent >= 2 ? silent * bar : bar,
      );
    }
    // Every tick of the sheet is in a measure, the playhead never lost.
    for (let tick = 0; tick < span; tick += bar / 4) {
      expect(measureAt(map, tick), `tick ${tick}`).toBeDefined();
    }
    for (const note of counter.notes) expect(map.heads.get(note.id), `${note.id}`).toBeDefined();
  });

  it("starts a section on the next page rather than on a page's last system, the same every time", () => {
    const { svg, map } = svgOf(scoreInput(tracks, maps, WORDS, COLOURS));
    expect(map.pages).toBeGreaterThan(2);
    // The systems' places down a page, and the last of them.
    const tops = [...new Set(map.measures.map((m) => m.top))].sort((x, y) => x - y);
    const last = tops[tops.length - 1]!;
    let pushed = 0;
    for (const s of sections.slice(1)) {
      const box = map.measures.find((m) => m.start === s.startBar * bar)!;
      expect(box.top, `${s.label} at bar ${s.startBar}`).not.toBe(last);
      // The page before it ends short where the section was moved on.
      const before = map.measures.find((m) => m.end === s.startBar * bar)!;
      if (before.page < box.page && before.top < last) pushed++;
    }
    expect(pushed).toBeGreaterThan(0);
    // The page left short, its last system empty.
    const short = map.measures.find(
      (m) => sections.some((s) => s.startBar * bar === m.end) && m.top < last,
    )!;
    expect(svg[short.page]).toMatchSnapshot();
    // The half-page turn's line: under the page's first systems, above its last.
    expect(map.split).toBeGreaterThan(tops[0]!);
    expect(map.split).toBeLessThan(last);
  });

  it.each(['melody', 'score'] as const)(
    'keeps the %s sheet’s bottom half whole above its high notes: the early turn hides none',
    (kind) => {
      // The melody five ledger lines up (C7), every note: its heads reach toward the system above.
      const high = tracks.map((t) =>
        t.trackId === 'melody'
          ? { ...t, sheet: { ...t.sheet, notes: t.sheet.notes.map((n) => ({ ...n, pitch: 96 })) } }
          : t,
      );
      const input =
        kind === 'score'
          ? scoreInput(high, maps, WORDS, COLOURS)
          : trackInput(trackOf(high, 'melody'), maps, WORDS, COLOURS);
      const { map } = svgOf(input);
      expect(map.split).toBeGreaterThan(0);
      const by = input.noteOffsets?.get('melody') ?? 0;
      let below = 0;
      for (const note of trackOf(high, 'melody').sheet.notes) {
        const m = measureAt(map, note.startTick)!;
        if (m.top < map.split) continue;
        below++;
        for (const head of map.heads.get(note.id + by)!.filter((h) => h.page === m.page))
          expect(head.y, `note ${note.id} in bar at ${m.start}`).toBeGreaterThanOrEqual(map.split);
      }
      expect(below).toBeGreaterThan(0);
    },
  );

  it('halves a tie that runs from one system on into the next', () => {
    // Ode to Joy's melody holds a note over a system's end: half a tie to the
    // line's end, half from the next line's start — never an arc back across the page.
    const ode = tracksOf(classic('ode-to-joy').arrangement, 'Ode');
    const { svg } = svgOf(trackInput(trackOf(ode.tracks, 'melody'), ode.maps, WORDS, COLOURS));
    const ties = [
      ...svg
        .join('')
        .matchAll(/class="vf-stavetie"[^>]*><path[^>]*d="M([\d.]+) [\d.]+Q[\d.]+ [\d.]+,([\d.]+)/g),
    ];
    expect(ties.length).toBeGreaterThan(1);
    for (const [, from, to] of ties) expect(Number(to)).toBeGreaterThan(Number(from));
  });

  it('prints a lead sheet’s chord symbols over the melody where each is struck (PRD FR-131)', () => {
    const melody = trackOf(tracks, 'melody');
    const chords = trackOf(tracks, 'chords');
    const at = Math.floor(melody.sheet.notes[0]!.startTick / bar) * bar;
    const named = {
      ...chords,
      sheet: {
        ...chords.sheet,
        symbols: [
          [at, 'Am'],
          [at + bar / 2, 'F/A'],
        ] as [number, string][],
      },
    };
    const page = svgOf(leadInput(melody, named, maps, WORDS, COLOURS)).svg.join('');
    expect(page).toContain('>Am<');
    expect(page).toContain('>F/A<');
    expect(svgOf(leadInput(melody, chords, maps, WORDS, COLOURS)).svg.join('')).not.toContain(
      '>Am<',
    );
  });
});
