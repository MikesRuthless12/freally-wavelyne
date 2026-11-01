/**
 * Dots on the neck (owner instruction 50; roadmap TASK-314, TASK-315, TASK-335): in a guitar or a
 * bass lesson each coming note is a coloured dot on its string between its frets before it
 * sounds — on the upright's fretless board, at the note's own 12-TET place — its finger's number
 * inside, fading in over the lead time the learner sets, lit on the beat — and a scale or a
 * chord can show its whole shape; with the hands off, each note played names itself on the
 * neck. The lesson's own panel (TASK-265) says which guide is on; the stage only draws it.
 *
 * `dotsAt` is a pure function of the moment, as everything the stage draws is.
 */

import * as THREE from 'three';

import { keyName } from '../pianos/keys';
import { fontTexture } from '../pianos/labels';
import { MM, NECKS, fretX, isBass, stringPoint, stringZ, type Neck, type NeckId } from './layout';
import { firstSounding, type GuitarNote, type GuitarSong } from './song';

/** A place on the neck: a string, a fret (0 open) and the finger that plays it (0 open). */
export interface NeckSpot {
  string: number;
  fret: number;
  finger: number;
}

/** A note played now by hand (a click, a MIDI key), its pitch's name shown on the neck. */
export interface LiveSpot extends NeckSpot {
  name: string;
}

/**
 * A lesson's guide on the neck: none; Wait mode's next notes — at their places, or by their
 * pitches, found where the song plays them next; in tempo, every coming note from `leadMs`
 * before it; a shape (a scale's, a chord's) or the song's whole one; or each sounding note's
 * name.
 */
export type NeckGuide =
  | { mode: 'off' }
  | { mode: 'wait'; next: readonly NeckSpot[] }
  | { mode: 'next'; pitches: readonly number[] }
  | { mode: 'whole' }
  | { mode: 'tempo'; leadMs: number }
  | { mode: 'shape'; spots: readonly NeckSpot[] }
  | { mode: 'names' };

/** One dot as drawn: its place, what it says, how much of it shows, and whether it is lit. */
export interface Dot extends NeckSpot {
  label: string;
  opacity: number;
  lit: boolean;
}

/** The most dots the neck shows at once. */
export const MOST_DOTS = 24;
/** A shape's dots show this much (lit ones in full). */
const SHAPE_OPACITY = 0.7;
/** Where an open string's dot sits: this far beyond the nut, over the headstock (mm). */
const OPEN_X = -7;
/** A dot floats this far over its string's top (mm), this wide. */
const ABOVE_MM = 1.6;
const RADIUS_MM = 3.3;

/** A finger's label inside its dot: 1–4, T the thumb, O an open string. */
const fingerLabel = (spot: NeckSpot) =>
  spot.fret === 0 ? 'O' : spot.finger === 5 ? 'T' : String(Math.min(4, Math.max(1, spot.finger)));

const smooth = (s: number) => THREE.MathUtils.smoothstep(s, 0, 1);

const shapes = new WeakMap<GuitarSong, NeckSpot[] | null>();

/** Every place `song` plays, once — or none past the most the neck shows (no shape). */
function wholeShape(song: GuitarSong): NeckSpot[] | null {
  let spots = shapes.get(song);
  if (spots === undefined) {
    const places = new Map<string, NeckSpot>();
    for (const n of song.notes)
      places.set(`${n.string}:${n.fret}:${n.finger}`, {
        string: n.string,
        fret: n.fret,
        finger: n.finger,
      });
    spots = places.size > MOST_DOTS ? null : [...places.values()];
    shapes.set(song, spots);
  }
  return spots;
}

/**
 * The dots at `t` (ms on the song's clock) for `guide` over `song`, and the hand-played `live`
 * notes (named). `tuning`: the strings' open pitches, for the names.
 */
export function dotsAt(
  song: GuitarSong | null,
  t: number,
  guide: NeckGuide,
  live: readonly LiveSpot[] = [],
  tuning: readonly number[] = [40, 45, 50, 55, 59, 64],
): Dot[] {
  const dots: Dot[] = [];
  const add = (spot: NeckSpot, label: string, opacity: number, lit: boolean) => {
    if (dots.length < MOST_DOTS && opacity > 0)
      dots.push({
        string: spot.string,
        fret: spot.fret,
        finger: spot.finger,
        label,
        opacity,
        lit,
      });
  };
  switch (guide.mode) {
    case 'wait':
      for (const spot of guide.next) add(spot, fingerLabel(spot), 1, false);
      break;
    case 'next': {
      // Each pitch where the song plays it next: the note the clock waits at, or the one after.
      if (!song) break;
      const from = firstSounding(song, t);
      for (const pitch of guide.pitches) {
        let best: GuitarNote | null = null;
        for (let i = from; i < song.notes.length; i++) {
          const note = song.notes[i]!;
          if (best && note.on - t > Math.abs(best.on - t)) break;
          if (note.off <= t || tuning[note.string]! + note.fret !== pitch) continue;
          if (!best || Math.abs(note.on - t) < Math.abs(best.on - t)) best = note;
        }
        if (best) add(best, fingerLabel(best), 1, false);
      }
      break;
    }
    case 'shape':
      for (const spot of guide.spots) add(spot, fingerLabel(spot), SHAPE_OPACITY, false);
      break;
    case 'whole': {
      // Every place the song plays, once — a scale's or a chord's shape; none past the most
      // the neck shows (a song's every place is no shape).
      if (!song) break;
      for (const spot of wholeShape(song) ?? []) add(spot, fingerLabel(spot), SHAPE_OPACITY, false);
      break;
    }
    case 'tempo':
    case 'names': {
      if (!song) break;
      const lead = guide.mode === 'tempo' ? Math.max(1, guide.leadMs) : 0;
      for (let i = firstSounding(song, t); i < song.notes.length; i++) {
        const note = song.notes[i]!;
        if (note.on - lead > t) break;
        if (t >= note.off) continue;
        if (guide.mode === 'names' && t < note.on) continue;
        const coming = t < note.on;
        const opacity = coming ? smooth((t - (note.on - lead)) / lead) : 1;
        const label =
          guide.mode === 'names' ? keyName(tuning[note.string]! + note.fret) : fingerLabel(note);
        add(note, label, opacity, !coming);
      }
      break;
    }
    case 'off':
      break;
  }
  for (const spot of live) add(spot, spot.name, 1, true);
  return dots;
}

/**
 * Where a dot for `fret` on string `s` sits along the neck (mm): between wires `fret − 1` and
 * `fret` — on a fretless neck, on the note's place itself (no wires to sit between).
 */
export function dotX(neck: Neck, fret: number): number {
  if (fret <= 0) return OPEN_X;
  if (neck.wire === null) return fretX(neck.scaleMm, fret);
  const before = fret > 1 ? fretX(neck.scaleMm, fret - 1) : 0;
  return (before + fretX(neck.scaleMm, fret)) / 2;
}

/** A dot's place on the neck (the neck's frame, metres), into `out`. */
export function dotPoint(neck: Neck, s: number, fret: number, out: THREE.Vector3): THREE.Vector3 {
  const x = dotX(neck, fret);
  const at = stringPoint(neck, s, Math.max(0, x));
  return out.set(
    x * MM,
    (at[1] + neck.gaugesMm[s]! / 2 + ABOVE_MM) * MM,
    stringZ(neck, s, Math.max(0, x)) * MM,
  );
}

/** The dots' colours: a finger's (1–4, the thumb's as the index's), an open string's, a name's. */
export interface DotColours {
  fingers: [string, string, string, string];
  open: string;
}

/**
 * ⚠ Until the theme's own are read (`readColours`, the `--fret-dot-*` tokens): Handscore's, as
 * its theme set them. ⛔ Wavelyne's `tokens.css` has no `--fret-dot-*` yet — the guitars bring
 * them (TASK-374) — so these stand in, which is why the hard-coded-colour rule is waived here.
 */
const DEFAULT_COLOURS: DotColours = {
  // eslint-disable-next-line no-restricted-syntax -- the fallback above, until TASK-374's tokens
  fingers: ['#e0a526', '#3f9be0', '#4cb860', '#c75fd0'],
  // eslint-disable-next-line no-restricted-syntax -- the fallback above, until TASK-374's tokens
  open: '#9aa39a',
};

/**
 * The dot face: the dot's local x reads along the neck toward the nut, its up toward the bass
 * side, its face out of the board — upright for a reader facing the player.
 */
const FACE = new THREE.Quaternion().setFromRotationMatrix(
  new THREE.Matrix4().makeBasis(
    new THREE.Vector3(-1, 0, 0),
    new THREE.Vector3(0, 0, 1),
    new THREE.Vector3(0, 1, 0),
  ),
);

/**
 * The upright's, its neck standing (TASK-315): the dot's up toward the nut (up the neck), its x
 * across the board from the G string to the E (left to right for the audience), its face out of
 * the board.
 */
const STANDING_FACE = new THREE.Quaternion().setFromRotationMatrix(
  new THREE.Matrix4().makeBasis(
    new THREE.Vector3(0, 0, -1),
    new THREE.Vector3(-1, 0, 0),
    new THREE.Vector3(0, 1, 0),
  ),
);

/** A bass's dots are this much larger: its strings lie wider apart, its frets longer. */
const BASS_SCALE = 1.35;

/** The dots on the stage: a pool of discs, each drawn with its label and colour. */
export class NeckDots {
  readonly group = new THREE.Group();
  private readonly discs: THREE.Mesh<THREE.CircleGeometry, THREE.MeshBasicMaterial>[] = [];
  private readonly textures = new Map<string, THREE.Texture>();
  private colours: DotColours = DEFAULT_COLOURS;
  /** What the last frame drew (the test hook `neckDots`). */
  shown: Dot[] = [];
  private readonly at = new THREE.Vector3();
  /**
   * ⛔ The neck is mirrored (a left-handed player, Wavelyne's TASK-374): each disc is turned
   * over across its own face's width, so the mirror and the turn make a rotation and its name
   * reads the right way round.
   */
  private mirrored = false;

  constructor() {
    this.group.name = 'neck_dots';
    const geometry = new THREE.CircleGeometry(RADIUS_MM * MM, 28);
    for (let i = 0; i < MOST_DOTS; i++) {
      const disc = new THREE.Mesh(
        geometry,
        new THREE.MeshBasicMaterial({
          transparent: true,
          depthWrite: false,
          toneMapped: false,
        }),
      );
      disc.name = `neck_dot_${i}`;
      disc.visible = false;
      disc.renderOrder = 5;
      disc.quaternion.copy(FACE);
      this.discs.push(disc);
      this.group.add(disc);
    }
  }

  /** The theme's colours (`--fret-dot-1` … `--fret-dot-4`, `--fret-dot-open`). */
  readColours(style: CSSStyleDeclaration): void {
    const read = (name: string, fallback: string) =>
      style.getPropertyValue(name).trim() || fallback;
    this.colours = {
      fingers: [1, 2, 3, 4].map((n, i) =>
        read(`--fret-dot-${n}`, DEFAULT_COLOURS.fingers[i]!),
      ) as DotColours['fingers'],
      open: read('--fret-dot-open', DEFAULT_COLOURS.open),
    };
    for (const texture of this.textures.values()) texture.dispose();
    this.textures.clear();
  }

  /** A dot's face: its colour and its label, drawn once and kept. */
  private texture(dot: Dot): THREE.Texture {
    const colour =
      dot.fret === 0 || /[A-G]/.test(dot.label)
        ? this.colours.open
        : this.colours.fingers[Math.min(4, Math.max(1, dot.finger === 5 ? 1 : dot.finger)) - 1]!;
    const key = `${dot.label} ${colour}`;
    let texture = this.textures.get(key);
    if (!texture) {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = 64;
      texture = fontTexture(canvas, (ctx) => {
        ctx.fillStyle = colour;
        ctx.beginPath();
        ctx.arc(32, 32, 30, 0, Math.PI * 2);
        ctx.fill();
        // eslint-disable-next-line no-restricted-syntax -- a dot's label is printed white on it, in either theme
        ctx.fillStyle = '#ffffff';
        const size = dot.label.length > 2 ? 22 : dot.label.length > 1 ? 28 : 38;
        ctx.font = `600 ${size}px 'Noto Sans', sans-serif`;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(dot.label, 32, 34);
      });
      this.textures.set(key, texture);
    }
    return texture;
  }

  /** The neck under the dots is mirrored (a left-handed player): their names turned to read. */
  setMirrored(on: boolean): void {
    this.mirrored = on;
  }

  /** Draw `dots` on neck `id`. */
  draw(dots: Dot[], id: NeckId): void {
    const neck = NECKS[id];
    const face = id === 'uprightBass' ? STANDING_FACE : FACE;
    const size = isBass(neck) ? BASS_SCALE : 1;
    this.shown = dots;
    this.discs.forEach((disc, i) => {
      const dot = dots[i];
      disc.visible = dot !== undefined;
      if (!dot) return;
      const map = this.texture(dot);
      if (disc.material.map !== map) {
        disc.material.map = map;
        disc.material.needsUpdate = true;
      }
      disc.material.opacity = dot.opacity;
      dotPoint(neck, dot.string, dot.fret, this.at);
      disc.position.copy(this.at);
      disc.quaternion.copy(face);
      const scale = size * (dot.lit ? 1.15 : 1);
      disc.scale.set(this.mirrored ? -scale : scale, scale, scale);
    });
  }

  dispose(): void {
    this.discs[0]?.geometry.dispose();
    for (const disc of this.discs) disc.material.dispose();
    for (const texture of this.textures.values()) texture.dispose();
  }
}
