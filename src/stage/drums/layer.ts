/**
 * The drum kit on the stage (PRD FR-148, FR-150; roadmap TASK-205): `drumkit.glb` loaded once,
 * every node it moves found by name, and posed every frame from the kit's song at the song's
 * moment — the heads dipping under their strokes, the cymbals swinging and settling (none under
 * Reduce motion), the hats riding their pedal, the kick's footboard and beater, the feet on the
 * pedals, and the sticks (or brushes, or rods) in the hands' places (`pose.ts`).
 *
 * For a left-handed drummer the whole kit is its mirror image — its wordmark still reading the
 * right way — and its music stand's sheets stand the right way round too: they hang from anchors
 * of their own, outside the mirror.
 */

import * as THREE from 'three';

import type { Implement, KitPiece } from '../../bindings/score';
import { stageCopy } from '../pianos/load';
import {
  DRUM_IDS,
  HIHAT_PEDAL,
  IMPLEMENT_IDS,
  KICK_PEDAL,
  headNode,
  type DrumId,
  type ImplementId,
} from './layout';
import {
  SWINGING,
  beaterAngle,
  beaterFace,
  footPose,
  hatsBoard,
  hatsHeight,
  hatsOpen,
  headDip,
  inLoop,
  heelLift,
  kickBoard,
  kickPress,
  swing,
  swingAxes,
  type SwingingId,
} from './motion';
import { lastStroke, stickFrame, sticksAt, zoneAt, type KitSong } from './pose';

const DEG = Math.PI / 180;
const XA = new THREE.Vector3(1, 0, 0);
/** Each implement's nodes in the model (`stick_left`, `brush_right` …). */
const HELD: Record<Implement, 'stick' | 'brush' | 'rods'> = {
  sticks: 'stick',
  brushes: 'brush',
  rods: 'rods',
};
/** x → −x. */
const MIRROR = new THREE.Matrix4().makeScale(-1, 1, 1);

/** A node and where it stands as built. */
interface Posed {
  node: THREE.Object3D;
  position: THREE.Vector3;
  quaternion: THREE.Quaternion;
}

const posed = (node: THREE.Object3D): Posed => ({
  node,
  position: node.position.clone(),
  quaternion: node.quaternion.clone(),
});

export interface DrumKitModel {
  /** What stands on the stage, never mirrored: the kit and the sheets' anchors. */
  root: THREE.Group;
  /** The kit itself, mirrored for a left-handed drummer. */
  model: THREE.Object3D;
  /** The sheets' anchors (`sheet_anchor_front`, `sheet_anchor_top`), outside the mirror. */
  anchors: THREE.Group;
  /** The music stand's desk, which Top lays down. */
  desk: THREE.Object3D | null;
  heads: Record<DrumId, THREE.Object3D>;
  cymbals: Record<SwingingId, Posed & { axes: [THREE.Vector3, THREE.Vector3] }>;
  hatsPedal: THREE.Object3D;
  kickPedal: THREE.Object3D;
  beater: THREE.Object3D;
  feet: Record<'right' | 'left', Posed & { toes: THREE.Object3D }>;
  implements: Record<ImplementId, Posed>;
  /** The kick's front-head wordmark: un-mirrored with the kit, it reads the right way. */
  wordmark: THREE.Object3D | null;
  /** The model's own anchors the stage's copies follow. */
  sources: { front: THREE.Object3D; top: THREE.Object3D };
}

/** The drum kit for the stage: its own copy of the model, every node it moves found. */
export async function loadDrumKit(): Promise<DrumKitModel> {
  const model = await stageCopy('drumkit');
  const need = (name: string) => {
    const node = model.getObjectByName(name);
    if (!node) throw new Error(`the drum kit has no ${name}`);
    return node;
  };
  const root = new THREE.Group();
  root.name = 'drumkit_stage';
  root.add(model);
  const anchors = new THREE.Group();
  anchors.name = 'drumkit_anchors';
  for (const name of ['sheet_anchor_front', 'sheet_anchor_top']) {
    const anchor = new THREE.Object3D();
    anchor.name = name;
    anchors.add(anchor);
  }
  root.add(anchors);
  const heads = Object.fromEntries(DRUM_IDS.map((id) => [id, need(headNode(id))])) as Record<
    DrumId,
    THREE.Object3D
  >;
  const cymbals = Object.fromEntries(
    SWINGING.map((id) => {
      const node = need(id);
      return [id, { ...posed(node), axes: swingAxes(id, node.quaternion) }];
    }),
  ) as DrumKitModel['cymbals'];
  const foot = (side: 'right' | 'left') => ({
    ...posed(need(`foot_${side}`)),
    toes: need(`foot_${side}_toes`),
  });
  const kit: DrumKitModel = {
    root,
    model,
    anchors,
    desk: model.getObjectByName('music_desk') ?? null,
    heads,
    cymbals,
    hatsPedal: need('hihat_pedal'),
    kickPedal: need('kick_pedal'),
    beater: need('kick_beater'),
    feet: { right: foot('right'), left: foot('left') },
    implements: Object.fromEntries(IMPLEMENT_IDS.map((id) => [id, posed(need(id))])) as Record<
      ImplementId,
      Posed
    >,
    wordmark: model.getObjectByName('kick_wordmark') ?? null,
    sources: { front: need('sheet_anchor_front'), top: need('sheet_anchor_top') },
  };
  handed(kit, false);
  return kit;
}

/** The kit as a right- or a left-handed drummer has it: mirrored, its anchors and wordmark not. */
function handed(kit: DrumKitModel, left: boolean): void {
  kit.model.scale.x = left ? -1 : 1;
  if (kit.wordmark) kit.wordmark.scale.x = left ? -1 : 1;
  kit.root.updateMatrixWorld(true);
  const toRoot = kit.root.matrixWorld.clone().invert();
  const m = new THREE.Matrix4();
  for (const [name, source] of Object.entries(kit.sources)) {
    const anchor = kit.anchors.getObjectByName(`sheet_anchor_${name}`)!;
    // The mirrored anchor turned the right way round again: a rigid pose.
    m.multiplyMatrices(toRoot, source.matrixWorld);
    if (left) m.multiply(MIRROR);
    m.decompose(anchor.position, anchor.quaternion, anchor.scale);
  }
  kit.anchors.updateMatrixWorld(true);
}

/** Each hand's stick as the test hook reads it (stage coordinates, the drummer's own hands). */
export interface KitStick {
  tip: number[];
  /** The stroke's contact: where the implement meets its zone. */
  contact: number[];
  /** The piece it last struck, and that stroke's zone. */
  piece: KitPiece | null;
  zone: number[] | null;
}

export interface KitReport {
  right: KitStick;
  left: KitStick;
  /** The beater's felt face, and the kick's head's zone. */
  beater: number[];
}

const emptyStick = (): KitStick => ({
  tip: [0, 0, 0],
  contact: [0, 0, 0],
  piece: null,
  zone: null,
});

// Scratch for a frame.
const frame = new THREE.Matrix4();
const scale = new THREE.Vector3();
const point = new THREE.Vector3();
const q1 = new THREE.Quaternion();
const q2 = new THREE.Quaternion();
const swung: [number, number] = [0, 0];

export class DrumKitLayer {
  private model: DrumKitModel | null = null;
  private loading: Promise<DrumKitModel> | null = null;
  private song: KitSong | null = null;
  private leftHanded = false;
  /** What the last frame posed: the same song at the same moment is not posed again. */
  private readonly posed: { song: KitSong | null; t: number; reduced: boolean } = {
    song: null,
    t: NaN,
    reduced: false,
  };

  /** The model, loaded once. */
  load(): Promise<DrumKitModel> {
    this.loading ??= loadDrumKit().then((model) => {
      this.model = model;
      handed(model, this.leftHanded);
      return model;
    });
    return this.loading;
  }

  get root(): THREE.Object3D | null {
    return this.model?.root ?? null;
  }

  /** The sheets' anchors, the right way round however the kit is set. */
  get anchors(): THREE.Object3D | null {
    return this.model?.anchors ?? null;
  }

  get desk(): THREE.Object3D | null {
    return this.model?.desk ?? null;
  }

  /** The kit's box (its pieces, its feet, its stand), which no camera passes through. */
  body(): THREE.Box3 | null {
    const model = this.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    const kit = model.model.getObjectByName('kit');
    return new THREE.Box3().setFromObject(kit ?? model.model);
  }

  /**
   * Where the feet are now: between the two, on their pedals (world space; a left-handed kit's
   * mirror included) — the Feet shot's point (TASK-380). `false` before the kit has loaded.
   */
  feet(out: THREE.Vector3): boolean {
    const model = this.model;
    if (!model) return false;
    model.feet.right.node.getWorldPosition(out);
    model.feet.left.node.getWorldPosition(this.foot);
    out.add(this.foot).multiplyScalar(0.5);
    return true;
  }

  private readonly foot = new THREE.Vector3();

  /** The kit's song: its plan's strokes, timed (`pose.ts`'s `kitSong`). */
  setSong(song: KitSong | null): void {
    this.song = song;
  }

  /** The kit mirrored for a left-handed drummer. */
  setLeftHanded(on: boolean): void {
    this.leftHanded = on;
    if (this.model) handed(this.model, on);
  }

  /** Every moving part for moment `songMs` of the song (ms; none: at rest), Reduce motion or not. */
  update(songMs: number | null, reduced: boolean): void {
    const kit = this.model;
    const song = this.song;
    if (!kit || !song) return;
    const m = song.motion;
    const t = inLoop(songMs ?? 0, m.loopMs);
    const posed = this.posed;
    if (posed.song === song && posed.t === t && posed.reduced === reduced) return;
    posed.song = song;
    posed.t = t;
    posed.reduced = reduced;
    for (const id of DRUM_IDS) kit.heads[id].position.y = -headDip(m, id, t);
    for (const id of SWINGING) {
      const c = kit.cymbals[id];
      swing(m, id, t, reduced, swung);
      c.node.quaternion
        .copy(c.quaternion)
        .multiply(q1.setFromAxisAngle(c.axes[0], swung[0]))
        .multiply(q2.setFromAxisAngle(c.axes[1], swung[1]));
    }
    // The hats ride their pedal; the left foot rides its board.
    const open = hatsOpen(m, t);
    kit.cymbals.hihat_top.node.position.y = hatsHeight(open);
    const hatsAngle = hatsBoard(open);
    kit.hatsPedal.quaternion.setFromAxisAngle(XA, hatsAngle * DEG);
    // The kick's board and beater, the right foot on the board, heel up or down.
    const press = kickPress(m, t);
    const kickAngle = kickBoard(press);
    kit.kickPedal.quaternion.setFromAxisAngle(XA, kickAngle * DEG);
    kit.beater.quaternion.setFromAxisAngle(XA, beaterAngle(press) * DEG);
    const heel = heelLift(m, t);
    const right = kit.feet.right;
    footPose(
      'right',
      kickAngle - KICK_PEDAL.rest,
      heel,
      right,
      right.node.position,
      right.node.quaternion,
    );
    right.toes.quaternion.setFromAxisAngle(XA, heel * DEG);
    const left = kit.feet.left;
    footPose(
      'left',
      hatsAngle - HIHAT_PEDAL.closed,
      0,
      left,
      left.node.position,
      left.node.quaternion,
    );
    left.toes.quaternion.set(0, 0, 0, 1);
    // The implements in hand; the others where they rest.
    for (const id of IMPLEMENT_IDS) {
      const rest = kit.implements[id];
      rest.node.position.copy(rest.position);
      rest.node.quaternion.copy(rest.quaternion);
    }
    const held = HELD[song.implement];
    const sticks = sticksAt(song, t);
    for (const hand of ['right', 'left'] as const) {
      const stick = sticks[hand];
      const node = kit.implements[`${held}_${hand}`].node;
      stickFrame(stick.fulcrum, stick.dir, frame);
      frame.decompose(node.position, node.quaternion, scale);
    }
  }

  /** What the last frame drew (the test hook `kitSticks`): worked out when it is read. */
  get report(): KitReport {
    const { song, t } = this.posed;
    const report: KitReport = {
      right: emptyStick(),
      left: emptyStick(),
      beater: [0, 0, 0],
    };
    if (!song) return report;
    const sticks = sticksAt(song, t);
    for (const hand of ['right', 'left'] as const) {
      const stick = sticks[hand];
      // The drummer's own hand: the mirror's other for a left-handed one.
      const out = report[song.leftHanded ? (hand === 'right' ? 'left' : 'right') : hand];
      out.tip = this.world(stick.tip);
      out.contact = this.world(stick.contact);
      const last = lastStroke(song, hand, t);
      out.piece = last?.piece ?? null;
      out.zone = last ? this.world(zoneAt(last.zone, hatsOpen(song.motion, last.at), point)) : null;
    }
    report.beater = this.world(beaterFace(kickPress(song.motion, t), point));
    return report;
  }

  /** A point of the kit's own (right-handed) frame where it stands on the stage. */
  private world(p: THREE.Vector3): number[] {
    return [this.leftHanded ? -p.x : p.x, p.y, p.z];
  }
}
