/**
 * ⛔ **The touched families on stage** (Phase M14.2, TASK-950): an instrument the keyboard and the
 * fretted layers do not play, by its model (`public/models/<id>.glb`) and its plan's touches.
 * The mallets first (TASK-956): the four mallets placed from where their heads are
 * (`mallets.ts`), each struck bar dipping under its head, a vibraphone's fans turning while it
 * plays, and each hand holding its inner mallet in the kit's own stick grip
 * (`drums/pose.ts`' `holdStick`).
 *
 * The music stand stands beyond the instrument, facing the player, its sheets' anchors as the
 * guitar's (`frets/load.ts`).
 */
import * as THREE from 'three';

import type { HandPlan } from '../../bindings/score';
import { holdStick } from '../drums/pose';
import { reach, type HandDriver } from '../hands/pose';
import { FINGERS } from '../hands/rig';
import { mergeCase, original, stageCopy } from '../pianos/load';
import { heldOf, heldSong, placeHeld, poseHeld, type HeldModel, type HeldSong } from './held';
import {
  MALLETS,
  malletSong,
  malletsAt,
  newHeads,
  normalAt,
  type MalletHeads,
  type MalletId,
  type MalletSong,
} from './mallets';

import type { TouchModelId } from './ids';

export { MALLET_MODELS, isTouchModel, type TouchModelId } from './ids';

/** The parts a touched model moves, kept whole when its case is merged. */
const MOVES =
  /^(bar_|c_bar_|mallet_|fan_|damper_|valve_\d$|c_valve_|wkey_|c_wkey_|slide$|slide_end$|stretch_|moves_|hand_|f_[LR]_)/;
/** How far a hand reaches from its wrist, fingertips included (m): what the shots leave room for. */
const HAND_REACH = 0.22;
/** How far a struck bar dips (m), and how long it takes to come back (ms). */
const DIP = 0.0025;
const DIP_MS = 90;
/** How fast a vibraphone's fans turn while it plays (turns a second). */
const FAN_HZ = 4;
/** Each mallet's lean: toward the middle (x), down (y), away from the player (−z); the outer splays. */
const LEAN: Record<MalletId, readonly [number, number, number]> = {
  L1: [0.16, -0.42, -1],
  L2: [0.03, -0.42, -1],
  R1: [-0.16, -0.42, -1],
  R2: [-0.03, -0.42, -1],
};
/** Where a hand grips its mallet: this far up the shaft from its butt (m). */
const GRIP_FROM_BUTT = 0.09;
/** The music stand beyond the instrument (m past its far edge), facing the player. */
const STAND_BEYOND = 0.35;

export interface TouchModel {
  id: TouchModelId;
  root: THREE.Object3D;
  /** Each part by name (`bar_060` …) and its strike point (`c_bar_060`). */
  parts: Map<string, THREE.Object3D>;
  contacts: Map<string, THREE.Object3D>;
  /** The four mallets, on a mallet instrument; none on a held one. */
  mallets: Record<MalletId, { node: THREE.Object3D; length: number }> | null;
  /**
   * ⛔ The hand percussion (TASK-960, the model's `hands_strike`): no mallets — each hand falls
   * flat onto its zone where a mallet's head would.
   */
  strikeHands: boolean;
  fans: THREE.Object3D[];
  /** ⛔ A held instrument's hands and pressed parts (the brass, TASK-959); none on the mallets. */
  held: HeldModel | null;
  /** The sheets' anchors, square to the stand. */
  anchors: THREE.Group;
}

/** The parsed models whose case is merged already. */
const merged = new WeakSet<THREE.Object3D>();

/** Touched model `id` for the stage: its own copy, its still parts merged, its music stand placed. */
export async function loadTouch(id: TouchModelId): Promise<TouchModel> {
  const parsed = await original(id);
  if (!merged.has(parsed)) {
    mergeCase(parsed, MOVES);
    merged.add(parsed);
  }
  const root = await stageCopy(id);
  const standModel = (await original('musicstand')).clone(true);
  const parts = new Map<string, THREE.Object3D>();
  const contacts = new Map<string, THREE.Object3D>();
  const fans: THREE.Object3D[] = [];
  root.traverse((node) => {
    if (/^bar_\d+$/.test(node.name)) parts.set(node.name, node);
    else if (/^c_bar_\d+$/.test(node.name)) contacts.set(node.name.slice(2), node);
    else if (/^fan_\d+$/.test(node.name)) fans.push(node);
  });
  const held = heldOf(root);
  let mallets: TouchModel['mallets'] = null;
  const strikeHands = !held && !!root.getObjectByName('hands_strike');
  if (!held && !strikeHands) {
    const found = {} as NonNullable<TouchModel['mallets']>;
    for (const m of MALLETS) {
      const node = root.getObjectByName(`mallet_${m}`);
      const head = root.getObjectByName(`mallet_${m}_head`);
      if (!node || !head) throw new Error(`the ${id} model has no mallet_${m}`);
      node.matrixAutoUpdate = true;
      found[m] = { node, length: head.position.length() };
    }
    mallets = found;
  }
  // The stand beyond the bars, facing the player.
  const box = new THREE.Box3().setFromObject(root);
  const stand = new THREE.Group();
  stand.name = 'stand_placed';
  stand.position.set((box.min.x + box.max.x) / 2, 0, box.min.z - STAND_BEYOND);
  stand.add(standModel);
  root.add(stand);
  const anchors = new THREE.Group();
  anchors.name = 'touch_anchors';
  anchors.position.copy(stand.position);
  anchors.rotation.y = Math.PI;
  root.add(anchors);
  root.updateMatrixWorld(true);
  const toAnchors = anchors.matrixWorld.clone().invert();
  for (const name of ['sheet_anchor_front', 'sheet_anchor_top']) {
    const from = standModel.getObjectByName(name);
    if (!from) continue;
    const anchor = new THREE.Object3D();
    anchor.name = name;
    new THREE.Matrix4()
      .multiplyMatrices(toAnchors, from.matrixWorld)
      .decompose(anchor.position, anchor.quaternion, anchor.scale);
    anchors.add(anchor);
  }
  anchors.updateMatrixWorld(true);
  root.traverse((obj) => {
    if ((obj as THREE.Mesh).isMesh) obj.castShadow = obj.receiveShadow = true;
  });
  return { id, root, parts, contacts, mallets, strikeHands, fans, held, anchors };
}

// Scratch.
const dir = new THREE.Vector3();
const butt = new THREE.Vector3();
const xAxis = new THREE.Vector3();
const yAxis = new THREE.Vector3();
const zAxis = new THREE.Vector3();
const basis = new THREE.Matrix4();
const UP = new THREE.Vector3(0, 1, 0);

/** Mallet `id`'s lean: from its butt toward its head (unit, stage frame). */
export function leanOf(id: MalletId, out: THREE.Vector3): THREE.Vector3 {
  const [x, y, z] = LEAN[id];
  return out.set(x, y, z).normalize();
}

const flatQ = new THREE.Quaternion();
const handBasis = new THREE.Matrix4();
const hx = new THREE.Vector3();
const hz = new THREE.Vector3();
const AWAY = new THREE.Vector3(0, 0, -1);
const strikeTip = new THREE.Vector3();
const STRIKE_FINGERS = ['index', 'middle', 'ring'] as const;

/**
 * ⛔ A hand striking a drum (TASK-960): flat, its back along the face's `normal`, its fingers away
 * from the player across the face — placed so its fingers' pads meet `head`, each finger laid on
 * the face's plane through it (an open tone's flat hand).
 */
export function strikeWith(drive: HandDriver, head: THREE.Vector3, normal: THREE.Vector3): void {
  const { rig } = drive;
  // Its fingers away from the player, across the face (up a face toward the player).
  hz.copy(AWAY).addScaledVector(normal, -AWAY.dot(normal));
  if (hz.lengthSq() < 1e-4) hz.set(0, 1, 0).addScaledVector(normal, -normal.y);
  hz.normalize().negate();
  hx.crossVectors(normal, hz).normalize();
  handBasis.makeBasis(hx, normal, hz);
  flatQ.setFromRotationMatrix(handBasis);
  rig.root.quaternion.copy(flatQ).multiply(drive.rest);
  // The three long fingers' relaxed pads, a little toward the palm: what meets the head.
  strikeTip.set(0, 0, 0);
  for (const f of STRIKE_FINGERS) strikeTip.add(drive.fingers[f].relaxed);
  strikeTip.multiplyScalar(0.8 / STRIKE_FINGERS.length).applyQuaternion(rig.root.quaternion);
  rig.root.position.copy(head).sub(strikeTip);
  rig.root.updateMatrixWorld(true);
  for (const f of FINGERS) {
    const tip = drive.fingers[f].relaxed.clone().applyMatrix4(rig.root.matrixWorld);
    if (f !== 'thumb') tip.addScaledVector(normal, -tip.clone().sub(head).dot(normal));
    reach(drive, f, tip, new THREE.Vector3());
  }
  rig.root.updateMatrixWorld(true);
}

export class TouchLayer {
  private model: TouchModel | null = null;
  private loading: Promise<TouchModel> | null = null;
  private song: MalletSong | null = null;
  /** A held instrument's song (the brass), and the moment last placed, for the hands. */
  private held: HeldSong | null = null;
  private at: number | null = null;
  private readonly heads: MalletHeads = newHeads();
  /** Each mallet's butt and lean as last placed, for the hands. */
  private readonly placed = {} as Record<MalletId, { butt: THREE.Vector3; dir: THREE.Vector3 }>;

  constructor() {
    for (const m of MALLETS)
      this.placed[m] = { butt: new THREE.Vector3(), dir: new THREE.Vector3() };
  }

  /** Model `id` loaded (once), standing in for what was. */
  async load(id: TouchModelId): Promise<TouchModel> {
    if (this.model?.id === id) return this.model;
    const pending = loadTouch(id);
    this.loading = pending;
    const model = await pending;
    if (this.loading !== pending) return model;
    this.model = model;
    this.rest();
    return model;
  }

  get root(): THREE.Object3D | null {
    return this.model?.root ?? null;
  }

  get anchors(): THREE.Group | null {
    return this.model?.anchors ?? null;
  }

  get current(): TouchModel | null {
    return this.model;
  }

  /** The instrument's box (its stand left out), for the camera. */
  body(): THREE.Box3 | null {
    const model = this.model;
    if (!model) return null;
    const stand = model.root.getObjectByName('stand_placed');
    const was = stand?.visible ?? false;
    if (stand) stand.visible = false;
    const box = new THREE.Box3().setFromObject(model.root, true);
    if (stand) stand.visible = was;
    return box;
  }

  /**
   * ⛔ **What the shots frame** (TASK-950; the owner, 2026-11-18: *"ensure that all the
   * instruments look right with their views and where the hands are"*): the instrument's box and
   * where its hands reach — around each hand's frame on a held instrument, each mallet's butt on a
   * struck one, above the heads and toward the player on a hand drum. Steady: a camera never
   * chases the hands from note to note.
   */
  framed(): THREE.Box3 | null {
    const model = this.model;
    const box = this.body();
    if (!model || !box) return box;
    model.root.updateMatrixWorld(true);
    const around = (point: THREE.Vector3, reach: number) => {
      box.expandByPoint(point.clone().addScalar(reach));
      box.expandByPoint(point.clone().addScalar(-reach));
    };
    if (model.held) {
      for (const frame of [model.held.frames.left, model.held.frames.right])
        if (frame) around(frame.getWorldPosition(new THREE.Vector3()), HAND_REACH);
    } else if (model.mallets) {
      for (const m of MALLETS)
        around(model.mallets[m].node.getWorldPosition(new THREE.Vector3()), HAND_REACH / 2);
    } else if (model.strikeHands) {
      box.max.y += HAND_REACH;
      box.max.z += HAND_REACH;
    }
    return box;
  }

  /** Where each mallet rests with nothing to play: each hand over its third of the bars. */
  private restAt(): Record<MalletId, THREE.Vector3> {
    const box =
      this.body() ??
      new THREE.Box3(new THREE.Vector3(-0.5, 0.8, -0.5), new THREE.Vector3(0.5, 0.9, 0));
    const width = box.max.x - box.min.x;
    const cx = (box.min.x + box.max.x) / 2;
    const y = box.max.y + 0.09;
    // Over the front row: a little in from the player's edge.
    const z = box.max.z - 0.12;
    return {
      L1: new THREE.Vector3(cx - width * 0.12, y, z),
      L2: new THREE.Vector3(cx - width * 0.12 - 0.075, y + 0.03, z),
      R1: new THREE.Vector3(cx + width * 0.12, y, z),
      R2: new THREE.Vector3(cx + width * 0.12 + 0.075, y + 0.03, z),
    };
  }

  /** The plan's touches as the mallets' song (none: at rest). */
  setSong(plan: HandPlan | null, bpm: number): void {
    const model = this.model;
    if (!model) {
      this.song = null;
      return;
    }
    model.root.updateMatrixWorld(true);
    this.held = model.held && plan ? heldSong(plan.touches ?? [], bpm) : null;
    const box = this.body();
    const top = box ? box.max.y : 0.9;
    const contact = (part: string) => {
      const node = model.contacts.get(part);
      return node ? node.getWorldPosition(new THREE.Vector3()) : null;
    };
    // Each face's way out: the contact's own up (a bar's is the world's).
    const normalOf = (part: string) => {
      const node = model.contacts.get(part);
      return node
        ? new THREE.Vector3(0, 1, 0).applyQuaternion(
            node.getWorldQuaternion(new THREE.Quaternion()),
          )
        : null;
    };
    this.song = malletSong(plan?.touches ?? [], bpm, contact, this.restAt(), top, normalOf);
  }

  /** At rest: no song. */
  private rest(): void {
    this.song = null;
    this.held = null;
    this.update(null);
  }

  /** Every moving part at `songMs` (`null`: at rest). */
  update(songMs: number | null): void {
    const model = this.model;
    if (!model) return;
    this.at = songMs;
    // ⛔ A held instrument: its valves and its slide where the song has them.
    if (model.held) {
      placeHeld(model.held, this.held, songMs);
      model.root.updateMatrixWorld(true);
      return;
    }
    if (!model.mallets && !model.strikeHands) return;
    const song = this.song;
    if (song && songMs !== null) malletsAt(song, songMs, this.heads);
    else {
      const rest = this.restAt();
      for (const m of MALLETS) this.heads[m].copy(rest[m]);
    }
    const toRoot = model.root.matrixWorld.clone().invert();
    for (const m of model.mallets ? MALLETS : []) {
      const { node, length } = model.mallets![m];
      leanOf(m, dir);
      butt.copy(this.heads[m]).addScaledVector(dir, -length);
      this.placed[m].butt.copy(butt);
      this.placed[m].dir.copy(dir);
      // The mallet's −z along its lean (its Blender +y), its y as near up as it can be.
      zAxis.copy(dir).negate();
      yAxis.copy(UP).addScaledVector(zAxis, -UP.dot(zAxis)).normalize();
      xAxis.crossVectors(yAxis, zAxis).normalize();
      basis.makeBasis(xAxis, yAxis, zAxis).setPosition(butt).premultiply(toRoot);
      basis.decompose(node.position, node.quaternion, node.scale);
    }
    // Each struck bar dips under its head and comes back.
    if (song && songMs !== null) {
      const at = songMs;
      const dips = new Map<string, number>();
      for (const m of MALLETS) {
        for (const s of song.strikes[m]) {
          const since = at - s.ms;
          if (since < 0 || since > DIP_MS) continue;
          dips.set(s.part, Math.max(dips.get(s.part) ?? 0, 1 - since / DIP_MS));
        }
      }
      for (const [name, node] of model.parts) {
        const base = (node.userData.restY as number | undefined) ?? node.position.y;
        node.userData.restY = base;
        node.position.y = base - DIP * (dips.get(name) ?? 0);
      }
      // A vibraphone's motor turns its fans while it plays.
      const turn = ((at / 1000) * FAN_HZ * Math.PI * 2) % (Math.PI * 2);
      for (const fan of model.fans) fan.rotation.y = turn;
    }
  }

  /** Each hand holding its inner mallet where it was last placed: the kit's stick grip. */
  poseHands(drivers: { right: HandDriver; left: HandDriver }): void {
    const model = this.model;
    if (model?.held) {
      poseHeld(model.held, this.held, this.at, drivers);
      return;
    }
    if (model?.strikeHands) {
      for (const [side, m] of [
        ['left', 'L1'],
        ['right', 'R1'],
      ] as const) {
        const normal = this.song && this.at !== null ? normalAt(this.song, m, this.at) : UP;
        strikeWith(drivers[side], this.heads[m], normal);
      }
      return;
    }
    for (const [side, m] of [
      ['left', 'L1'],
      ['right', 'R1'],
    ] as const) {
      const { butt: b, dir: d } = this.placed[m];
      holdStick(drivers[side], side, b.clone().addScaledVector(d, GRIP_FROM_BUTT), d);
    }
  }

  /** Where mallet `m`'s head is now (the tests' window). */
  head(m: MalletId): THREE.Vector3 {
    return this.heads[m];
  }
}
