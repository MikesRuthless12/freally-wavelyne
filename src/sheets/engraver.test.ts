/**
 * A page painted when it is wanted (PRD FR-116): a sheet engraved once, each page's calls recorded
 * (`RecordedPage`) and made again on a canvas when the page is wanted — call for call the page as
 * it was drawn there and then.
 */
import { Flow } from 'vexflow/bravura';
import { describe, expect, it } from 'vitest';

import SONG from './test/ipc-song.json';
import type { Arrangement } from '../bindings/score';
import { engrave } from './engrave';
import { RecordedPage } from './engraver';
import { WORDS, tracksOf } from './test/tracks';
import { scoreInput } from './track';

/** A 2D context that writes down every call made on it and every value set. */
function logger() {
  const calls: string[] = [];
  const kept: Record<string, unknown> = {};
  const ctx = new Proxy(kept, {
    get(target, key) {
      if (typeof key !== 'string' || key === 'canvas') return undefined;
      if (key in target) return target[key];
      if (key === 'measureText') return (text: string) => ({ width: text.length * 6 });
      return (...args: unknown[]) => void calls.push(`${key}(${args.map(String).join(',')})`);
    },
    set(target, key, value) {
      target[String(key)] = value;
      calls.push(`${String(key)}=${String(value)}`);
      return true;
    },
  });
  return { calls, ctx: ctx as unknown as CanvasRenderingContext2D };
}

describe('a page painted when it is wanted (PRD FR-116)', () => {
  it('is the page as drawn there and then, call for call, on every page of a song', () => {
    const song = SONG as unknown as {
      doc: { song: { sections: { type: string; startBar: number; bars: number }[] } };
      stage: { arrangement: Arrangement };
    };
    const sections = song.doc.song.sections.map((s) => ({
      startBar: s.startBar,
      bars: s.bars,
      label: s.type,
    }));
    const { tracks, maps } = tracksOf(song.stage.arrangement, 'Song', sections);
    const input = scoreInput(tracks, maps, WORDS, { paper: '#fff', ink: '#000' });
    const direct = logger();
    const map = engrave(input, () => new Flow.CanvasContext(direct.ctx));
    const pages: RecordedPage[] = [];
    engrave(input, (n) => {
      pages[n] = new RecordedPage();
      return new Flow.CanvasContext(pages[n].context);
    });
    expect(pages.length).toBe(map.pages);
    const replayed = logger();
    for (const page of pages) page.paint(replayed.ctx);
    expect(direct.calls.length).toBeGreaterThan(10_000);
    expect(replayed.calls).toEqual(direct.calls);
  });
});
