/**
 * The mock's drum-kit plan (PRD FR-149, FR-153): while the kit plays the drums the plugin sends
 * the stage `handPlan.kit`, `core::sticking::kit`'s plan. The mock plans nothing itself: its
 * records' drums come with the core's own plan (`ipc-generations.json`, right-handed, by the
 * standard style), mirrored for a left-handed drummer as the core mirrors it (an open-handed
 * one is not told apart). ⚠ Drums edited here — the sequencer's, a take's, an import's — the
 * core never planned: each hit is a stroke of its own, the kick the right foot's, the pedal hat
 * the left's and the rest hand to hand, enough for the stage to stand the drummer at the kit.
 *
 * ⛔ **Carried from Freally Handscore's `src/lib/ipc-mock-kit.ts` at `7949472`** (Phase M3,
 * TASK-371), for the stage's kit tests (`src/stage/drums/*.test.ts`) — with the two functions it
 * called from Handscore's in-page mock, as they were there: `kitPlanOf` (`ipc-mock-studio.ts`)
 * and `gm` (`ipc-mock-drum-map.ts`). ⚠ The in-page mock itself did not come: Wavelyne's page
 * talks to Wavelyne's bridge, and this is a test's stand-in for the core's plan, never the
 * app's (`wavelyne-score`'s `sticking::kit` plans the real one).
 */

import { heard } from '../lib/mix';
import GENERATIONS from './ipc-generations.json';
import type {
  Arrangement,
  KitPiece,
  KitPlan,
  KitSettings,
  Limb,
  PlayedNote,
  Target,
} from '../../bindings/score';

/** The plan's limb order within a moment. */
const LIMBS: Limb[] = ['rightHand', 'leftHand', 'rightFoot', 'leftFoot'];

const MIRROR: Record<Limb, Limb> = {
  rightHand: 'leftHand',
  leftHand: 'rightHand',
  rightFoot: 'leftFoot',
  leftFoot: 'rightFoot',
};

/** Sorted by start, then right hand, left hand, right foot, left foot. */
const sorted = (plan: KitPlan) =>
  plan.events.sort(
    (p, q) => p.startTick - q.startTick || LIMBS.indexOf(p.limb) - LIMBS.indexOf(q.limb),
  );

/** A plan of nothing played (`plan_kit` for drums not heard). */
const none = (): KitPlan => ({
  events: [],
  hats: [],
  implement: 'sticks',
  doublePedal: false,
  notOnKit: [],
  unplayable: [],
});

const piece = (p: KitPiece): Target => ({ type: 'piece', piece: p });
const NOT_ON_KIT: Target = { type: 'notOnKit' };

/** General MIDI's reading of a drum note (`drummap::gm`; Handscore's `ipc-mock-drum-map.ts`). */
function gm(note: number): Target {
  if (note === 35 || note === 36) return piece('kick');
  if (note === 37) return piece('crossStick');
  if (note === 34 || note === 38) return piece('snare');
  if (note === 39 || note === 40) return piece('rimshot');
  if (note === 42) return piece('hatClosed');
  if (note === 44) return piece('hatPedal');
  if (note === 46) return piece('hatOpen');
  if (note === 50) return piece('tom1');
  if (note === 47 || note === 48) return piece('tom2');
  if (note === 43 || note === 45) return piece('tom3');
  if (note === 41) return piece('tom4');
  if (note === 49) return piece('crashLeft');
  if (note === 57) return piece('crashRight');
  if (note === 51 || note === 59) return piece('ride');
  if (note === 53) return piece('rideBell');
  if (note === 52) return piece('china');
  if (note === 55) return piece('splash');
  if (note === 56) return piece('cowbell');
  return NOT_ON_KIT;
}

/** A record's song as made, and the kit plan the core made for it. */
interface RecordLoaded {
  arrangement: Arrangement;
  kit: KitPlan;
}

interface MockRecord {
  playable: RecordLoaded;
  raw: RecordLoaded;
}

const RECORDS = GENERATIONS.records as unknown as MockRecord[];

/**
 * The kit plan the core made for `arrangement`'s drums (PRD FR-149: right-handed, by the
 * standard style), if they are one of the records' as made — ⚠ the mock cannot plan drums
 * edited here, and says so with none (Handscore's `ipc-mock-studio.ts`).
 */
function kitPlanOf(arrangement: Arrangement): KitPlan | null {
  const drums = JSON.stringify(arrangement.drums?.notes ?? null);
  const voiced = RECORDS.flatMap((r) => [r.playable, r.raw]).find(
    (v) =>
      v.arrangement.bpm === arrangement.bpm &&
      JSON.stringify(v.arrangement.drums?.notes ?? null) === drums,
  );
  return voiced ? structuredClone(voiced.kit) : null;
}

/** Drums edited in the mock: each hit on the kit a stroke of its own. */
function rough(notes: readonly PlayedNote[]): KitPlan {
  const plan = none();
  let hand: Limb = 'rightHand';
  for (const n of [...notes].sort((a, b) => a.startTick - b.startTick || a.pitch - b.pitch)) {
    const target = gm(n.pitch);
    if (target.type !== 'piece') {
      plan.notOnKit.push(n.id);
      continue;
    }
    let limb: Limb = target.piece === 'kick' ? 'rightFoot' : 'leftFoot';
    if (target.piece !== 'kick' && target.piece !== 'hatPedal') {
      limb = hand;
      hand = MIRROR[hand];
    }
    plan.events.push({
      noteId: n.id,
      startTick: n.startTick,
      pitch: n.pitch,
      vel: n.vel,
      piece: target.piece,
      limb,
      stroke: 'full',
      technique: 'normal',
      level: 'normal',
      heightCm: 15,
      layered: [],
    });
  }
  sorted(plan);
  plan.notOnKit.sort((p, q) => p - q);
  return plan;
}

/** The kit's plan for `a`'s drums, played as `settings` say (open-handed or not, the same). */
export function mockKitPlan(
  a: Arrangement,
  settings: Pick<KitSettings, 'leftHanded' | 'openHanded'>,
): KitPlan {
  const drums = a.drums;
  if (!drums || !heard(a.parts, drums)) return none();
  const plan = kitPlanOf(a) ?? rough(drums.notes);
  if (settings.leftHanded) {
    for (const e of plan.events) e.limb = MIRROR[e.limb];
    sorted(plan);
  }
  return plan;
}
