/**
 * The hands on the stage (roadmap TASK-038): loaded once, posed every frame
 * from the song (`pose.ts`) — or, with no song, resting in a five-finger
 * position on C — in the chosen skin tone, at the quality preset's level of
 * detail, shown or hidden (Settings → Hands visible), with the learner's
 * finger numbers above them when asked for. With the pad controller on stage
 * (PRD FR-136) they play the plan's pad events instead (`../pads/pose.ts`), at
 * the drum kit (FR-148, FR-150) they hold its sticks (`../drums/pose.ts`), and at
 * a guitar or a bass (FR-060) the left hand frets (`../frets/pose.ts`) and the
 * right picks, plucks, slaps or plays pizzicato (`../frets/pick.ts`).
 *
 * ⛔ **A left-handed player** (Wavelyne's TASK-374; Handscore's FR-066): the
 * hands are posed exactly as a right-handed player's, against the neck as a
 * right-handed player holds it, and then mirrored whole across the player's
 * middle with the guitar — so the right hand frets and the left picks, every
 * finger on the string and the fret the plan gives it. ⚠ Posed un-mirrored,
 * because the posing decomposes each hand's place into a rotation, which a
 * mirror is not; the mirror is drawn, never solved.
 */

import * as THREE from 'three';

import type { StageSong } from '../input';
import { poseKitHands, type KitSong } from '../drums/pose';
import type { FretProfile } from '../frets/layout';
import { fretDriver, fretReport, poseFrettingHand, type FretReport } from '../frets/pose';
import { pickMode, pickReport, posePickingHand, type PickReport } from '../frets/pick';
import type { GuitarSong } from '../frets/song';
import type { NoteIndex } from '../noteIndex';
import { padsSong, posePads, type PadsReport, type PadsSong } from '../pads/pose';
import { FingerNumbers } from './fingerNumbers';
import {
  driver,
  emptyReport,
  handSong,
  poseHands,
  restSong,
  type FrameReport,
  type HandDriver,
  type HandSong,
} from './pose';
import { FINGERS, loadHands, setDetail, setTone, type HandsModel, type Tone } from './rig';

/** Across the player's middle: the stage's x = 0. Its own inverse. */
const MIRROR = new THREE.Matrix4().makeScale(-1, 1, 1);

export class HandsLayer {
  readonly group = new THREE.Group();
  readonly numbers = new FingerNumbers();
  private model: HandsModel | null = null;
  private drivers: { right: HandDriver; left: HandDriver } | null = null;
  private song: HandSong | null = null;
  private rest: HandSong | null = null;
  /** At the pad controller (PRD FR-136): the hands' song there, its rest, and whether they are. */
  private pads: PadsSong | null = null;
  private padsRest: PadsSong | null = null;
  private atPads = false;
  /** At the pads, resting while the learner plays a lesson's take (FR-143). */
  private resting = false;
  /** At the drum kit (PRD FR-148): its song (the stage's), and whether they are. */
  private kit: KitSong | null = null;
  private atKit = false;
  private atTouch: { poseHands(drivers: { right: HandDriver; left: HandDriver }): void } | null =
    null;
  /**
   * At a guitar (PRD FR-060): its song (the stage's), the neck's frame on the stage, the wire
   * the fingertips press onto, and the hands' drivers there (the thumb's own limits).
   */
  private guitar: GuitarSong | null = null;
  private atGuitar = false;
  /** ⚠ The neck as a right-handed player holds it, always: what the hands are posed against. */
  private readonly neck = new THREE.Matrix4();
  /** At a guitar held by a left-handed player: the posed hands drawn mirrored. */
  private mirrored = false;
  private wire: FretProfile = 'vintage';
  private guitarDrivers: { right: HandDriver; left: HandDriver } | null = null;
  private readonly fretting: FretReport = fretReport();
  private readonly picking: PickReport = pickReport();
  private readonly pickScratch = new THREE.Matrix4();
  private readonly padsReport: PadsReport = {
    right: { thumb: false, index: false, middle: false, ring: false, little: false },
    left: { thumb: false, index: false, middle: false, ring: false, little: false },
  };
  /** What was asked before the model loaded: applied when it has. */
  private loaded: StageSong | null = null;
  private tone: Tone | null = null;
  private high = true;
  private readonly report: FrameReport = emptyReport();
  /** What the last pose was for: the same song at the same moment is not solved again. */
  /** What the last frame posed: a song at the keys, at the pads or at the kit, at which moment. */
  private posed: {
    song: HandSong | PadsSong | KitSong | GuitarSong | null;
    ms: number;
    numbers: boolean;
  } = {
    song: null,
    ms: NaN,
    numbers: false,
  };
  private readonly pad = new THREE.Vector3();
  private disposed = false;

  constructor() {
    this.group.name = 'hands';
    this.group.add(this.numbers.group);
  }

  /** Load the hands; resolves once they stand, rejects if they cannot load. */
  async load(): Promise<void> {
    const model = await loadHands();
    if (this.disposed) return;
    this.model = model;
    this.drivers = { right: driver(model.right), left: driver(model.left) };
    this.guitarDrivers = { right: fretDriver(model.right), left: fretDriver(model.left) };
    this.rest = restSong(this.drivers);
    this.padsRest = padsSong([], 100, 0, this.drivers);
    this.group.add(model.root);
    if (this.tone) setTone(model, this.tone);
    setDetail(model, this.high);
    this.setSong(this.loaded, this.keys, this.dropOuts);
  }

  /** Whether the hands have loaded. */
  get ready(): boolean {
    return this.model !== null;
  }

  /**
   * The arrangement the hands play (or none: they rest), with the keys' own index of it and
   * its drop-outs (ticks), where both hands lift.
   */
  setSong(loaded: StageSong | null, keys?: NoteIndex, dropOuts: [number, number][] = []): void {
    this.loaded = loaded;
    this.keys = keys;
    this.dropOuts = dropOuts;
    if (!this.drivers) return;
    // The plan's pad events: what the hands play at the pad controller (PRD FR-136).
    const plan = loaded?.handPlan;
    this.pads =
      loaded && plan && plan.pads.length > 0
        ? padsSong(plan.pads, loaded.arrangement.bpm, loaded.arrangement.loopTicks, this.drivers)
        : null;
    this.song = loaded
      ? handSong(
          loaded.handPlan,
          loaded.arrangement.bpm,
          loaded.arrangement.loopTicks,
          this.drivers,
          this.keys,
          dropOuts,
        )
      : null;
  }

  /** The song's drop-outs, kept for when the model loads. */
  private dropOuts: [number, number][] = [];

  /** The keys' index of the song (`Stage.setSong`): the fingers let go when the keys do. */
  private keys: NoteIndex | undefined;

  /** The pad controller on stage (PRD FR-136): the hands rest at the pads with nothing to play. */
  setAtPads(on: boolean): void {
    this.atPads = on;
    this.posed.song = null;
  }

  /** The drum kit on stage (PRD FR-148): the hands hold its sticks. */
  setAtKit(on: boolean): void {
    this.atKit = on;
    this.posed.song = null;
  }

  /**
   * ⛔ A touched family on stage (Phase M14.2, TASK-950), or none: the hands posed by what it
   * holds — the mallets' grip (`touch/layer.ts`), placed before the hands each frame.
   */
  setAtTouch(
    touch: { poseHands(drivers: { right: HandDriver; left: HandDriver }): void } | null,
  ): void {
    this.atTouch = touch;
    this.posed.song = null;
  }

  /** A guitar on stage (PRD FR-060): the left hand frets, the right picks or plucks. */
  setAtGuitar(on: boolean): void {
    this.atGuitar = on;
    this.numbers.setGuitar(on);
    this.posed.song = null;
    // ⚠ Anywhere but at a guitar the hands are a right-handed player's as posed.
    if (!on) this.drawMirrored(false);
  }

  /**
   * The guitar's song (`Stage` builds it from the plan), the neck's frame on the stage
   * (`neckWorld`, metres, as drawn) and the fret wire's profile the fingertips press onto —
   * ⛔ `mirrored` for a left-handed player, whose neck as drawn is the mirror of the one the
   * hands are posed against (module note).
   */
  setGuitarSong(
    song: GuitarSong,
    neckWorld: THREE.Matrix4,
    wire: FretProfile,
    mirrored = false,
  ): void {
    this.guitar = song;
    this.neck.copy(neckWorld);
    if (mirrored) this.neck.premultiply(MIRROR);
    this.mirrored = mirrored;
    this.wire = wire;
    // A slapping bassist's thumb is numbered T.
    this.numbers.setSlap(pickMode(song) === 'slap');
    this.posed.song = null;
  }

  /** What the hands did at the guitar's last frame (the test hooks `fretting`, `picking`). */
  get guitarFrame(): { fretting: FretReport; picking: PickReport } {
    return { fretting: this.fretting, picking: this.picking };
  }

  /** The kit's song (`Stage` builds it from the plan): what the hands play at the kit. */
  setKitSong(song: KitSong): void {
    this.kit = song;
    this.posed.song = null;
  }

  /** At the pads, resting while the learner plays (a finger-drumming lesson's take). */
  setPadsResting(on: boolean): void {
    if (this.resting === on) return;
    this.resting = on;
    this.posed.song = null;
  }

  /** Settings → Skin tone. */
  setTone(tone: Tone): void {
    this.tone = tone;
    if (this.model) setTone(this.model, tone);
  }

  /** The quality preset: High draws the finer hands. */
  setDetail(high: boolean): void {
    this.high = high;
    if (this.model) setDetail(this.model, high);
  }

  /** Settings → Hands visible. */
  setVisible(visible: boolean): void {
    this.group.visible = visible;
  }

  /**
   * Posed even while hidden (a hand shot follows them, TASK-380): with the hands off, the camera
   * still goes where the hand would be.
   */
  setFollowed(followed: boolean): void {
    this.followed = followed;
  }

  private followed = false;

  /**
   * Where hand `side` is now: between its wrist and its middle knuckle, the middle of the palm
   * (world space). `false` before the hands have loaded.
   */
  centre(side: 'right' | 'left', out: THREE.Vector3): boolean {
    const hand = this.model?.[side];
    if (!hand) return false;
    hand.root.getWorldPosition(out);
    hand.fingers.middle.bones[0].getWorldPosition(this.knuckle);
    out.add(this.knuckle).multiplyScalar(0.5);
    return true;
  }

  private readonly knuckle = new THREE.Vector3();

  /** Where hand `side`'s middle fingertip is now, its pad (world space). */
  fingertip(side: 'right' | 'left', out: THREE.Vector3): boolean {
    const chain = this.model?.[side].fingers.middle;
    if (!chain) return false;
    out.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld);
    return true;
  }

  /**
   * Pose the hands for moment `songMs` of the song (ms from its loop's start),
   * or at rest when there is no song.
   */
  update(songMs: number): void {
    if (!this.drivers || !this.rest || !(this.group.visible || this.followed)) return;
    if (this.atGuitar) {
      // At the guitar: the left hand on the neck, the right on the pick or the strings.
      const at = this.guitar;
      const drivers = this.guitarDrivers;
      if (!at || !drivers) return;
      const numbers = this.numbers.visible;
      if (this.posed.song === at && this.posed.ms === songMs && this.posed.numbers === numbers)
        return;
      this.posed.song = at;
      this.posed.ms = songMs;
      this.posed.numbers = numbers;
      // ⛔ Posed as a right-handed player, then drawn as the player is (module note).
      this.drawMirrored(false);
      poseFrettingHand(at, songMs, drivers.left, this.neck, this.wire, this.fretting);
      posePickingHand(at, songMs, drivers.right, this.neck, this.pickScratch, this.picking);
      if (numbers) {
        for (const side of ['right', 'left'] as const) {
          const rig = drivers[side].rig;
          for (const finger of FINGERS) {
            const chain = rig.fingers[finger];
            this.pad.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld);
            const down = side === 'left' && this.fretting.pads[finger].pressing;
            this.numbers.place(side, finger, this.pad, down);
          }
        }
      }
      this.drawMirrored(this.mirrored);
      return;
    }
    if (this.atTouch) {
      // ⛔ At a touched family's instrument: each hand on what it holds, where it was placed.
      this.atTouch.poseHands(this.drivers);
      return;
    }
    if (this.atKit) {
      // At the kit: each hand on its stick, wherever the song has it (at rest with none).
      const at = this.kit;
      if (!at || (this.posed.song === at && this.posed.ms === songMs)) return;
      this.posed.song = at;
      this.posed.ms = songMs;
      poseKitHands(at, songMs, this.drivers);
      return;
    }
    if (this.atPads) {
      // A lesson's take is the learner's to play: the hands rest at the pads.
      const playing = this.resting ? null : this.pads;
      const at = playing ?? this.padsRest;
      const ms = playing ? songMs : 0;
      if (!at || (this.posed.song === at && this.posed.ms === ms)) return;
      this.posed.song = at;
      this.posed.ms = ms;
      posePads(at, ms, this.drivers, this.padsReport);
      return;
    }
    const song = this.song ?? this.rest;
    const ms = this.song ? songMs : 0;
    const posed = this.posed;
    if (posed.song === song && posed.ms === ms && posed.numbers === this.numbers.visible) return;
    posed.song = song;
    posed.ms = ms;
    posed.numbers = this.numbers.visible;
    poseHands(song, ms, this.drivers, this.report);
    if (!this.numbers.visible) return;
    for (const side of ['right', 'left'] as const) {
      const rig = this.drivers[side].rig;
      for (const finger of FINGERS) {
        const chain = rig.fingers[finger];
        this.pad.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld);
        this.numbers.place(side, finger, this.pad, this.report.down[side][finger]);
      }
    }
  }

  /**
   * The hands drawn mirrored across the player's middle, or not — and their bones' frames at
   * once, so what is read of them next (a hand shot's aim, the numbers) is where they are drawn.
   */
  private drawMirrored(on: boolean): void {
    const x = on ? -1 : 1;
    if (this.group.scale.x === x) return;
    this.group.scale.x = x;
    this.group.updateMatrixWorld(true);
  }

  /** What the last frame did (the tests' window). */
  get lastFrame(): FrameReport {
    return this.report;
  }

  /** Which fingers are on a pad now, at the pad controller (the tests' window). */
  get lastPads(): PadsReport {
    return this.padsReport;
  }

  dispose(): void {
    this.disposed = true;
    this.numbers.dispose();
    if (this.model) this.group.remove(this.model.root);
  }
}
