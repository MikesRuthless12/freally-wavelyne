/**
 * For the unit tests: every guitar and bass plan the core wrote for the mock's records
 * (`ipc-generations.json`, `records[].guitars["asset:part"]`, `"asset5:part"` on a 5-string),
 * timed as the stage times them — the plans the stage's fretted tests play. Never imported by
 * the app.
 *
 * ⛔ **Carried as-is from Freally Handscore's `src/test/guitars.ts` at `7949472`**
 * (Phase M3, TASK-371) for the stage's tests (`src/stage/**`), its paths moved to
 * Wavelyne's tree and nothing else.
 */

import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

import GENERATIONS from './ipc-generations.json';
import type { StageSong } from '../../stage/input';
import type { NeckId } from '../../stage/frets/layout';
import { guitarFrom, type GuitarModel } from '../../stage/frets/load';
import { guitarSong, palmMuteOf, palmMuted, type GuitarSong } from '../../stage/frets/song';
import { modelBytes, withoutImages } from './glb';

interface MockRecord {
  styleId: string;
  guitars: Record<string, StageSong>;
}

interface MockCard {
  asset: string;
  model: string;
  family: string;
  fretted: { defaultTechnique: string } | null;
}

/** The cards: on four strings, and the bass guitars' on five. */
const CARDS = GENERATIONS.instruments as unknown as MockCard[];
const FIVE = GENERATIONS.fiveStrings as unknown as MockCard[];

/** One record on one guitar: its name ("trap electric:melody"), its neck, its song and plan. */
export interface RecordSong {
  name: string;
  asset: string;
  id: NeckId;
  song: GuitarSong;
  loaded: StageSong;
}

/** Every plan of the mock's records on `family`'s instruments (the guitars', the basses'), as
 * songs — each on its card's model. */
export function recordSongs(family: 'guitars' | 'basses' = 'guitars'): RecordSong[] {
  const out: RecordSong[] = [];
  for (const record of GENERATIONS.records as unknown as MockRecord[]) {
    for (const [key, loaded] of Object.entries(record.guitars)) {
      const named = key.split(':')[0]!;
      const five = named.endsWith('5') && !CARDS.some((c) => c.asset === named);
      const asset = five ? named.slice(0, -1) : named;
      const card = (five ? FIVE : CARDS).find((c) => c.asset === asset);
      if (!card || card.family !== family) continue;
      const id = card.model as NeckId;
      out.push({
        name: `${record.styleId} ${key}`,
        asset,
        id,
        // Palm-muted as the stage mutes it: the muted guitar, the distortion guitar's Chords.
        song: guitarSong(loaded, id, palmMuted(palmMuteOf(card), loaded)),
        loaded,
      });
    }
  }
  return out;
}

/** Guitar `id` with its pick and stand, parsed from disk as `loadGuitar` would make them. */
export async function parseGuitar(id: NeckId): Promise<GuitarModel> {
  const loader = new GLTFLoader();
  const parse = async (model: string) =>
    (await loader.parseAsync(withoutImages(modelBytes(model)), '')).scene;
  return guitarFrom(id, await parse(id), await parse('pick'), await parse('musicstand'));
}
