/**
 * The pad controller on the stage (PRD FR-136, FR-137): its model loaded once, each pad lit
 * by every hit — the song's on its own clock, the live ones (the mouse, a controller) on the
 * page's — in its kit piece's colour, and pressed down a little under each strike.
 *
 * In a finger-drumming lesson's take (FR-143) the song's hits are the learner's to play: they
 * do not light. A due pad glows faintly instead — from a beat before it is due until it is
 * struck, or, in Wait mode, until it is — and a pad struck when none is due flashes red.
 */
import * as THREE from 'three';

import type { HandPlan } from '../../bindings/score';
import { stageCopy } from '../pianos/load';
import { DEFAULT_PAD_NOTES, padLightNode, padNode, PAD_COUNT } from './layout';
import {
  GUIDE,
  guide,
  level,
  LIT_MS,
  nextDue,
  PAD_COLOURS,
  PadHits,
  pieceOf,
  pieceToken,
  WRONG_TOKEN,
  wrong,
} from './lights';
import { PAD_TRAVEL } from './pose';

/** How bright a fully lit ring glows, and how much of it shows through its pad. */
const RING_GAIN = 2.2;
const PAD_GAIN = 0.35;
/** How long a pad stays pressed after it is struck (ms). */
const PRESS_MS = 60;
/** A live hit this near a due one (ms either side) is that hit; further off, a wrong pad. */
const DUE_MS = 150;

/** A lesson's guide on the pads: none, Wait mode's (`next` the pads waited for), or in tempo. */
export type PadsGuide =
  { mode: 'off' } | { mode: 'wait'; next: readonly number[] } | { mode: 'tempo' };

export interface PadController {
  root: THREE.Object3D;
  /** Each pad's node, from the bottom-left, and where it rests. */
  pads: THREE.Object3D[];
  rest: number[];
  /** Each pad's ring of light and its rubber, each with its own material. */
  rings: THREE.MeshStandardMaterial[];
  rubbers: THREE.MeshStandardMaterial[];
  /** The music stand, which Top lays down. */
  desk: THREE.Object3D | null;
}

/** Each mesh under `node` given a copy of its material, which it alone lights. */
function ownMaterial(node: THREE.Object3D): THREE.MeshStandardMaterial {
  let mine: THREE.MeshStandardMaterial | null = null;
  node.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (!mesh.isMesh) return;
    mine ??= (mesh.material as THREE.MeshStandardMaterial).clone();
    mesh.material = mine;
  });
  return mine ?? new THREE.MeshStandardMaterial();
}

/** The pad controller for the stage: its own copy of the model. */
export async function loadPadController(): Promise<PadController> {
  const root = await stageCopy('padcontroller');
  const pads: THREE.Object3D[] = [];
  const rings: THREE.MeshStandardMaterial[] = [];
  const rubbers: THREE.MeshStandardMaterial[] = [];
  for (let i = 0; i < PAD_COUNT; i++) {
    const pad = root.getObjectByName(padNode(i));
    const ring = root.getObjectByName(padLightNode(i));
    if (!pad || !ring) throw new Error(`the pad controller has no ${padNode(i)}`);
    pads.push(pad);
    rings.push(ownMaterial(ring));
    rubbers.push(ownMaterial(pad));
  }
  return {
    root,
    pads,
    rest: pads.map((p) => p.position.y),
    rings,
    rubbers,
    desk: root.getObjectByName('music_desk') ?? null,
  };
}

export class PadsLayer {
  private model: PadController | null = null;
  private loading: Promise<PadController> | null = null;
  /** The song's hits and the live ones. */
  private readonly hits = new PadHits();
  /** Each pad's note (its layout's), for its colour. */
  private notes: readonly number[] = DEFAULT_PAD_NOTES;
  private readonly colours = Array.from({ length: PAD_COUNT }, () => new THREE.Color(0xffffff));
  private readonly wrongColour = new THREE.Color(0xef4444);
  /** Until when a light still fades (the page's clock): frames keep coming until then. */
  litUntil = 0;
  private guiding: PadsGuide = { mode: 'off' };
  private beatMs = 500;
  /** Where the song's clock was at the last frame (ms), for a live hit's place against it. */
  private songAt: number | null = null;
  /** The loop's passes so far: a strike's place counts on through them, never last pass's. */
  private laps = 0;
  /**
   * Each pad's last live strike on the song's clock, the passes counted in, and when a wrong
   * one flashed (the page's clock).
   */
  private readonly struck: number[] = Array.from({ length: PAD_COUNT }, () => -Infinity);
  private readonly wrongAt: number[] = Array.from({ length: PAD_COUNT }, () => -Infinity);

  /** The model, loaded once. */
  load(): Promise<PadController> {
    this.loading ??= loadPadController().then((model) => {
      this.model = model;
      return model;
    });
    return this.loading;
  }

  get root(): THREE.Object3D | null {
    return this.model?.root ?? null;
  }

  get desk(): THREE.Object3D | null {
    return this.model?.desk ?? null;
  }

  /** The hits the song strikes, from the plan's pad events. */
  setSong(plan: HandPlan | null, bpm: number, loopTicks: number): void {
    this.hits.setSong(plan?.pads ?? [], bpm, loopTicks);
    this.beatMs = 60_000 / Math.max(bpm, 1);
  }

  /** Each pad's note, for its colour (the layout's). */
  setNotes(notes: readonly number[]): void {
    this.notes = notes;
  }

  /** ⛔ The note pad `pad` plays (TASK-376): its layout's, what a press on it sounds. */
  noteOf(pad: number): number {
    return this.notes[pad] ?? DEFAULT_PAD_NOTES[pad]!;
  }

  /**
   * ⛔ The pads a held note lights (TASK-376): every pad the layout gives that note — both of a
   * mirrored pair. ⚠ A note no pad plays lights none (`padmap`'s folds are the planner's, for the
   * song; a key held live is the note it is).
   */
  padsOf(pitches: readonly number[]): number[] {
    const out: number[] = [];
    this.notes.forEach((note, pad) => {
      if (pitches.includes(note)) out.push(pad);
    });
    return out;
  }

  /** ⛔ The pad `raycaster` meets first (TASK-376), from the bottom-left — or none. */
  hit(raycaster: THREE.Raycaster): number | null {
    const model = this.model;
    if (!model) return null;
    const first = raycaster.intersectObjects(model.pads, true)[0];
    for (let at: THREE.Object3D | null = first?.object ?? null; at; at = at.parent) {
      const pad = model.pads.indexOf(at);
      if (pad >= 0) return pad;
    }
    return null;
  }

  /** Pad `pad`'s top's centre in the world, into `out` — `null` before the model has loaded. */
  top(pad: number, out: THREE.Vector3): THREE.Vector3 | null {
    const node = this.model?.pads[pad];
    if (!node) return null;
    const box = new THREE.Box3().setFromObject(node);
    return box.getCenter(out).setY(box.max.y);
  }

  /** The pieces' colours as the theme has them now (`--pad-*`), and the wrong pad's. */
  readColours(style: CSSStyleDeclaration): void {
    this.notes.forEach((note, i) => {
      const piece = pieceOf(note);
      // ⚠ A theme with no `--pad-*` of its own (Wavelyne's, TASK-376): Handscore's colours.
      const value = style.getPropertyValue(pieceToken(piece)).trim() || PAD_COLOURS[piece];
      this.colours[i]!.set(value);
    });
    const wrongValue = style.getPropertyValue(WRONG_TOKEN).trim();
    if (wrongValue) this.wrongColour.set(wrongValue);
  }

  /** A lesson's guide (FR-137, FR-143); `wrongPads` flash now (Wait mode's wrong key). */
  setGuide(guiding: PadsGuide, wrongPads: readonly number[], now: number): void {
    this.guiding = guiding;
    for (const pad of wrongPads) this.wrongAt[pad] = now;
    this.litUntil = Math.max(this.litUntil, now + LIT_MS);
  }

  /** In tempo: whether a hit on `pad` at `t` (song ms) is one the song has due there. */
  private due(pad: number, t: number): boolean {
    const { song, loopMs } = this.hits;
    const near = (at: number) => Math.abs(at - t) <= DUE_MS;
    // Either side of the loop's end: a hit due at its top struck early, or at its end late.
    return song[pad]!.some(
      (h) => near(h.at) || (loopMs > 0 && (near(h.at + loopMs) || near(h.at - loopMs))),
    );
  }

  /**
   * The pads held now (`transport_get.livePads`, the mouse's), at `now` on the page's clock;
   * whether any went down or up (only then is there a light to draw).
   */
  setHeld(pads: readonly number[], now: number): boolean {
    const struck = this.hits.setHeld(pads, now);
    if (!struck) return false;
    // In a lesson's take, a strike against the song's clock: due, or a wrong pad.
    if (this.guiding.mode === 'tempo' && this.songAt !== null)
      for (const pad of struck) {
        this.struck[pad] = this.songAt + this.laps * this.hits.loopMs;
        if (!this.due(pad, this.songAt)) this.wrongAt[pad] = now;
      }
    this.litUntil = Math.max(this.litUntil, now + LIT_MS);
    return true;
  }

  /** Each pad's light as last drawn, 0–1 (the test hook `padLights`). */
  readonly lights: number[] = Array.from({ length: PAD_COUNT }, () => 0);

  /** Every pad's light and press for `songMs` (or none playing) and `now`. */
  update(songMs: number | null, now: number, reduced: boolean): void {
    const model = this.model;
    if (!model) return;
    // A new pass: the loop come round (more than a beat back) or the song set going again.
    if (songMs !== null && (this.songAt === null || songMs < this.songAt - this.beatMs))
      this.laps++;
    this.songAt = songMs;
    const guiding = this.guiding;
    for (let pad = 0; pad < PAD_COUNT; pad++) {
      // In a lesson's take the song's hits are the learner's: they do not light.
      const song = songMs === null || guiding.mode !== 'off' ? [] : this.hits.songHits(pad, songMs);
      let glowing = 0;
      if (guiding.mode === 'wait') glowing = guiding.next.includes(pad) ? GUIDE : 0;
      else if (guiding.mode === 'tempo' && songMs !== null) {
        // The next hit due: one a little late still counts.
        const due = nextDue(this.hits, pad, songMs - DUE_MS);
        const struck =
          due !== null &&
          this.struck[pad]! >= due + this.laps * this.hits.loopMs - this.beatMs - DUE_MS;
        glowing = due === null ? 0 : guide(songMs, due, this.beatMs, struck);
      }
      const flashing = wrong(now, this.wrongAt[pad]!) > 0;
      const lit = flashing
        ? 1
        : Math.max(
            level(song, songMs ?? 0, reduced),
            this.hits.liveLight(pad, now, reduced),
            glowing,
          );
      this.lights[pad] = lit;
      const colour = flashing ? this.wrongColour : this.colours[pad];
      model.rings[pad]!.emissive.copy(colour!).multiplyScalar(lit * RING_GAIN);
      model.rubbers[pad]!.emissive.copy(colour!).multiplyScalar(lit * PAD_GAIN);
      const since = Math.min(
        song.length && songMs !== null ? songMs - song[0]!.at : Infinity,
        this.hits.held.has(pad) ? 0 : Infinity,
      );
      const press = since >= 0 && since < PRESS_MS ? 1 - since / PRESS_MS : 0;
      model.pads[pad]!.position.y = model.rest[pad]! - press * PAD_TRAVEL;
    }
  }
}
