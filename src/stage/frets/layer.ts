/**
 * A guitar on the stage (PRD FR-060, FR-062, FR-065, FR-068; roadmap TASK-079–082, TASK-092,
 * TASK-094, TASK-314, TASK-315, TASK-335, TASK-374): its model loaded once each (the
 * steel-string, the classical, the electric — the muted guitar's too — the bass guitars, the
 * upright, the rock guitar), its strings drawn bending from the song's moment (`strings.ts`), its
 * fret wire as Settings has it (`fretwire.ts`), the pick in the picking hand (`pick.ts`), the
 * lesson's dots on the neck (`dots.ts`), and the notes played on it by hand — a click, a MIDI
 * key — on the page's clock.
 *
 * ⛔ **The strings follow the music, not the hands**: hidden or shown, the hands change nothing
 * a string does — pressed where the plan presses it, ringing while its note sounds.
 */

import * as THREE from 'three';

import type { GuitarFrame } from '../camera/shots';
import { SHEET_H, SHEET_W } from '../sheets/paper';
import { deskPose, sheetPlaces, trayPose } from '../sheets/poses';
import { MAX_STRINGS, MM, NECKS, type NeckId } from './layout';
import { framedBox, loadGuitar, tiltDesk, type GuitarModel } from './load';
import { dotPoint, dotsAt, NeckDots, type Dot, type LiveSpot, type NeckGuide } from './dots';
import {
  builtWire,
  showWire,
  shownWire,
  wireFor,
  wireMaterials,
  wornShown,
  type WireChoice,
} from './fretwire';
import { fingerstyle, pickFrame, pickLine } from './pick';
import { pressX, type GuitarSong } from './song';
import {
  DAMP_MS,
  GuitarStrings,
  amplitude,
  songString,
  stringState,
  swingHz,
  swingOf,
  type StringState,
} from './strings';

/** A note played on the guitar by hand, on the page's clock (ms): down at `start`, up at `end`. */
export interface LiveFret {
  string: number;
  fret: number;
  vel: number;
  start: number;
  end: number;
  /** Its pitch's name, shown on the neck. */
  name: string;
}

/** What the guitar's last frame drew (the test hooks). */
export interface GuitarReport {
  /** Each string's state. */
  strings: StringState[];
  /** The pick's tip (stage, m), and whether it is in hand. */
  pick: number[] | null;
  wire: WireChoice | null;
  /** Nickel-silver drawn worn (High). */
  worn: boolean;
  dots: Dot[];
}

/** A guitar's model and its strings, made once. */
interface Standing {
  model: GuitarModel;
  strings: GuitarStrings;
}

const pickMatrix = new THREE.Matrix4();
const frame = new THREE.Matrix4();
const at = new THREE.Vector3();

export class GuitarLayer {
  private readonly standing = new Map<NeckId, Promise<Standing>>();
  private readonly loaded = new Map<NeckId, Standing>();
  private current: Standing | null = null;
  private song: GuitarSong | null = null;
  private wanted: WireChoice | null = null;
  /** The High preset: nickel-silver drawn worn. */
  private high = true;
  private wire: WireChoice | null = null;
  private guide: NeckGuide = { mode: 'off' };
  private live: LiveFret[] = [];
  private handsShown = true;
  private tuning: readonly number[] = [40, 45, 50, 55, 59, 64];
  private readonly dots = new NeckDots();
  private readonly states: StringState[] = Array.from({ length: MAX_STRINGS }, stringState);
  private readonly liveState = stringState();
  /** What the last frame drew. */
  private readonly posed: { key: string } = { key: '' };
  /** The desk as last turned: on which model, how far. */
  private desk: { model: GuitarModel | null; level: number } = { model: null, level: NaN };
  /** Held by a left-handed player (`setLeftHanded`). */
  private left = false;

  /** Guitar `id`'s model, loaded once and kept; it stands once `use`d. */
  load(id: NeckId): Promise<GuitarModel> {
    let pending = this.standing.get(id);
    if (!pending) {
      pending = loadGuitar(id).then((model) => {
        const strings = new GuitarStrings(NECKS[id], model.stringMaterials);
        model.guitar.children[0]!.add(strings.group);
        const standing = { model, strings };
        this.loaded.set(id, standing);
        return standing;
      });
      // A failed load is not kept: the next asking tries again.
      pending.catch(() => this.standing.delete(id));
      this.standing.set(id, pending);
    }
    return pending.then((s) => s.model);
  }

  /** Stand guitar `id` (once loaded): its model is the one the stage shows. */
  use(id: NeckId): GuitarModel | null {
    const standing = this.loaded.get(id);
    if (!standing) return null;
    if (this.current !== standing) {
      this.current = standing;
      standing.model.guitar.children[0]!.add(this.dots.group);
      this.applyWire();
      this.applyHand();
      this.posed.key = '';
    }
    return standing.model;
  }

  /**
   * ⛔⛔ **HELD BY A LEFT-HANDED PLAYER** (Wavelyne's TASK-374; Handscore's FR-066, which it never
   * built for a guitar): the guitar mirrored across the player's middle — the stage's x = 0, so
   * the neck runs to the player's right — its strings, its dots and the pick in the hand with it
   * (`GuitarModel.handed`). The hands mirror with it (`HandsLayer.setGuitarSong`'s `mirrored`),
   * the plan does not: the same fingers on the same strings at the same frets. ⚠ The music stand
   * and its sheets stay where they stand, and read the right way round.
   */
  setLeftHanded(on: boolean): void {
    if (on === this.left) return;
    this.left = on;
    this.applyHand();
  }

  /** Whether the guitar is held left-handed. */
  get leftHanded(): boolean {
    return this.left;
  }

  /** The hand the standing guitar is held in, as asked. */
  private applyHand(): void {
    const model = this.current?.model;
    if (!model) return;
    model.handed.scale.x = this.left ? -1 : 1;
    model.root.updateMatrixWorld(true);
    // The names on the neck turned over, to read the right way round on a mirrored neck.
    this.dots.setMirrored(this.left);
    this.posed.key = '';
  }

  /** The guitar standing now. */
  get model(): GuitarModel | null {
    return this.current?.model ?? null;
  }

  get root(): THREE.Object3D | null {
    return this.current?.model.root ?? null;
  }

  /**
   * The guitar's frame on the stage: the neck's, in metres — ⚠ as drawn, so mirrored for a
   * left-handed player (a click finds its string there); the hands un-mirror it to pose against.
   */
  neckWorld(out: THREE.Matrix4): THREE.Matrix4 | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    return out.copy(model.guitar.children[0]!.matrixWorld);
  }

  /** Where the music stand's reader is: in front of its desk (the sheets face it). */
  reader(out: THREE.Vector3): THREE.Vector3 | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    return model.stand.localToWorld(out.set(0, 1.15, 2.5));
  }

  /**
   * What the shots frame (`guitarShotPose`): the guitar's box as held, and `count` sheets'
   * corners standing on the stand (facing its reader, and turned for Side) and on its tray.
   */
  frame(count: number): GuitarFrame | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    const { min, max } = framedBox(model.id);
    const toWorld = model.guitar.children[0]!.matrixWorld;
    const guitar: THREE.Vector3[] = [];
    for (const x of [min[0], max[0]])
      for (const y of [min[1], max[1]])
        for (const z of [min[2], max[2]])
          guitar.push(new THREE.Vector3(x * MM, y * MM, z * MM).applyMatrix4(toWorld));
    const reader = this.reader(new THREE.Vector3())!;
    const anchor = model.anchors.getObjectByName('sheet_anchor_front')!;
    const toward = reader.sub(anchor.getWorldPosition(new THREE.Vector3())).normalize();
    const places = sheetPlaces(model.anchors, toward, true);
    const desk: THREE.Vector3[] = [];
    const tray: THREE.Vector3[] = [];
    if (places) {
      const n = Math.max(1, count);
      const m = new THREE.Matrix4();
      const corners = (into: THREE.Vector3[]) => {
        for (const x of [-SHEET_W / 2, SHEET_W / 2])
          for (const y of [0, SHEET_H])
            into.push(
              new THREE.Vector3(x, y, 0).applyMatrix4(m).applyMatrix4(model.anchors.matrixWorld),
            );
      };
      for (let i = 0; i < n; i++) {
        for (const fan of [0, 1]) {
          deskPose(places, i, n, fan, true, m);
          corners(desk);
        }
        trayPose(places, i, n, m);
        corners(tray);
      }
    }
    return { guitar, desk, tray };
  }

  /** What no camera passes through: the guitar and the stand. */
  body(): THREE.Box3 | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    return new THREE.Box3()
      .setFromObject(model.guitar)
      .union(new THREE.Box3().setFromObject(model.stand));
  }

  /** The song the guitar plays (`song.ts`), or none. */
  setSong(song: GuitarSong | null): void {
    this.song = song;
    this.posed.key = '';
  }

  /** The theme's dot colours (`--fret-dot-1` … `--fret-dot-4`, `--fret-dot-open`). */
  readColours(style: CSSStyleDeclaration): void {
    this.dots.readColours(style);
    this.posed.key = '';
  }

  /** The strings' open pitches (the card's tuning): what the names on the neck say. */
  setTuning(tuning: readonly number[]): void {
    this.tuning = tuning;
  }

  /** Settings → Fret wire (the electric's and the muted guitar's; the others keep their own). */
  setWire(choice: WireChoice | null): void {
    this.wanted = choice;
    this.applyWire();
  }

  private applyWire(): void {
    const model = this.current?.model;
    if (!model) return;
    this.wire = wireFor(model.id, this.wanted);
    showWire(model, this.wire, this.high);
    this.posed.key = '';
  }

  /** The quality preset (FR-013): at High, nickel-silver's crowns show their wear flats. */
  setHigh(on: boolean): void {
    if (on === this.high) return;
    this.high = on;
    this.applyWire();
  }

  /** Whether the wire is drawn worn now (High, nickel-silver; the test hook's). */
  get worn(): boolean {
    const model = this.current?.model;
    return model ? wornShown(model) : false;
  }

  /**
   * Every fret-wire set of the guitar standing, each in every material it can be drawn in (both
   * metals, nickel-silver worn), as meshes of their own sharing its geometry and the stage's
   * place of it — what the stage compiles and uploads when the guitar stands, so a switch later
   * is only visibility and a material.
   */
  warmUp(): THREE.Object3D | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    const group = new THREE.Group();
    group.name = 'fret_wire_warm_up';
    for (const mesh of Object.values(model.wires)) {
      if (!mesh) continue;
      for (const material of wireMaterials(model)) {
        const proxy = new THREE.Mesh(mesh.geometry, material);
        proxy.matrixAutoUpdate = false;
        proxy.matrix.copy(mesh.matrixWorld);
        proxy.frustumCulled = false;
        group.add(proxy);
      }
    }
    return group;
  }

  /** The fret wire on the neck now: Settings' on the electric, the neck's own on the others. */
  get wireShown(): WireChoice | null {
    const model = this.current?.model;
    return model ? shownWire(model) : null;
  }

  /** The wire the strings and the fingertips press onto. */
  get wireNow(): WireChoice {
    return this.wire ?? builtWire(this.current?.model.id ?? 'guitar');
  }

  /** A lesson's dots on the neck (TASK-314). */
  setGuide(guide: NeckGuide): void {
    this.guide = guide;
    this.posed.key = '';
  }

  /** The notes played by hand now (a click or MIDI), on the page's clock. */
  setLive(live: LiveFret[]): void {
    this.live = live;
    this.posed.key = '';
  }

  /** Whether the hands show: the pick is in a hand, or not drawn. */
  setHandsShown(on: boolean): void {
    this.handsShown = on;
    this.posed.key = '';
  }

  /** The music stand's desk turned `level` toward its tray (Top) — posed again only on a change. */
  setDeskLevel(level: number): void {
    const model = this.current?.model;
    if (!model || (this.desk.model === model && this.desk.level === level)) return;
    this.desk = { model, level };
    tiltDesk(model, level);
  }

  /**
   * Every string, the pick and the dots for moment `songMs` of the song (none: no song) and
   * `now` on the page's clock (the hand-played notes); Reduce motion: no swing. Returns until
   * when the hand-played strings still move (ms on the page's clock).
   */
  update(songMs: number | null, now: number, reduced: boolean): number {
    const standing = this.current;
    if (!standing) return 0;
    const { model, strings } = standing;
    const song = this.song;
    const t = songMs ?? 0;
    const neck = NECKS[model.id];
    let until = 0;
    const liveKey = this.live.length ? `${now}` : '';
    const key = `${t} ${liveKey} ${reduced}`;
    if (this.posed.key === key) return until;
    this.posed.key = key;
    const profile = this.wireNow.profile;
    for (let s = 0; s < neck.strings; s++) {
      const state = this.states[s]!;
      if (song && songMs !== null) songString(song, s, t, reduced, state);
      else {
        state.pressed = false;
        state.amp = 0;
        state.phase = 0;
      }
      // A note played by hand on this string: pressed while held, ringing from its pluck.
      const live = this.liveOn(s);
      if (live) {
        const held = now < live.end;
        const lv = this.liveState;
        lv.pressed = held && live.fret > 0;
        lv.tip = lv.pressed ? pressX(neck, live.fret) : 0;
        lv.wire = lv.pressed ? live.fret : 0;
        const since = now - live.start;
        const len = Number.isFinite(live.end) ? live.end - live.start : Math.max(since, 4000);
        const swing = swingOf(neck);
        lv.amp = reduced ? 0 : amplitude(live.vel, since, len, song?.muted ?? false, swing);
        lv.phase = (2 * Math.PI * swingHz(s, lv.wire, swing) * since) / 1000;
        if (lv.pressed || lv.amp > 0 || !state.pressed) {
          state.pressed = lv.pressed || state.pressed;
          if (lv.pressed) {
            state.tip = lv.tip;
            state.wire = lv.wire;
          }
          if (lv.amp >= state.amp) {
            state.amp = lv.amp;
            state.phase = lv.phase;
          }
        }
        if (!reduced) until = Math.max(until, held ? now + 50 : live.end + DAMP_MS + 20);
      }
      strings.draw(s, state, profile);
    }
    // The pick in the picking hand, where the song has it (a classical's hand has none).
    const pick = model.pick;
    pick.visible = this.handsShown && !!song && !fingerstyle(song);
    if (pick.visible && song) {
      pickFrame(pickLine(song), t, frame);
      model.guitar.children[0]!.updateMatrixWorld(true);
      pickMatrix.multiplyMatrices(model.guitar.children[0]!.matrixWorld, frame);
      pick.matrix.copy(pickMatrix);
      pick.matrixWorldNeedsUpdate = true;
    }
    // The dots: the lesson's, and every note played by hand, named.
    const live: LiveSpot[] = this.live
      .filter((l) => now < l.end)
      .map((l) => ({ string: l.string, fret: l.fret, finger: 0, name: l.name }));
    this.dots.draw(dotsAt(song, t, this.guide, live, this.tuning), model.id);
    return until;
  }

  /** The latest note played by hand on string `s`, still held or ringing. */
  private liveOn(s: number): LiveFret | null {
    let found: LiveFret | null = null;
    for (const live of this.live)
      if (live.string === s && (!found || live.start > found.start)) found = live;
    return found;
  }

  /** What the last frame drew (the test hooks). */
  get report(): GuitarReport {
    const model = this.current?.model;
    let pick: number[] | null = null;
    if (model?.pick.visible) {
      at.copy(model.pickTip).applyMatrix4(model.pick.matrix);
      pick = at.toArray();
    }
    // The standing neck's strings (a guitar's six, a bass's four or five).
    const strings = model ? NECKS[model.id].strings : MAX_STRINGS;
    return {
      strings: this.states.slice(0, strings).map((s) => ({ ...s })),
      pick,
      wire: this.wireShown,
      worn: this.worn,
      dots: this.dots.shown.map((d) => ({ ...d })),
    };
  }

  /** String `s`'s curve as last drawn (mm, the neck's frame): x, y, z each. */
  curve(s: number): number[] {
    return [...(this.current?.strings.curves[s] ?? [])];
  }

  /** Where string `s` at fret `fret` is on the stage (m): the dot's place, for a click. */
  neckPoint(s: number, fret: number, out: THREE.Vector3): THREE.Vector3 | null {
    const model = this.current?.model;
    if (!model) return null;
    model.root.updateMatrixWorld(true);
    return dotPoint(NECKS[model.id], s, fret, out).applyMatrix4(
      model.guitar.children[0]!.matrixWorld,
    );
  }

  dispose(): void {
    this.dots.dispose();
    void Promise.all(this.standing.values())
      .then((all) => {
        for (const s of all) s.strings.dispose();
      })
      .catch(() => {});
  }
}
