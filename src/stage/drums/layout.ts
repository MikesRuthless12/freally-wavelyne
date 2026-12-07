/**
 * The drum kit's layout (PRD FR-148, FR-150; roadmap TASK-202), number for number as
 * `art/blender/drums/kit.py` builds it — `scripts/models.test.mjs` holds every piece, pivot,
 * pedal, implement, foot and zone of `drumkit.glb` to it within a millimetre.
 *
 * The numbers are in the kit's frame, the PRD's setup table's (and Blender's): metres, the origin
 * the floor under the throne's centre, x to the drummer's right, y away from the drummer, z up.
 * The stage's three is y-up with the drummer toward +z: `toStage` turns a kit point into it,
 * (x, y, z) → (x, z, -y), as the model's export does.
 */

import * as THREE from 'three';

import type { KitEvent } from '../../bindings/score';

/** An inch (m). */
const IN = 0.0254;

/** A point (or a direction) in the kit's frame: x right, y away from the drummer, z up (m). */
export type KitPoint = readonly [x: number, y: number, z: number];

/** Kit point `p` in the stage's frame: three's, y up, the drummer toward +z. */
export function toStage([x, y, z]: KitPoint): THREE.Vector3 {
  return new THREE.Vector3(x, z, -y);
}

/**
 * How a piece sits: turned `yaw` degrees about z (its local -y toward the drummer), then tipped
 * `tilt` degrees about its own x (its face toward the drummer); `flip` hangs it upside down
 * (turned half round its own x first).
 */
export interface Pose {
  readonly yaw: number;
  readonly tilt: number;
  readonly flip?: boolean;
}

/** The unit normal of a piece's face — a head's, or a cymbal's bell side — in the kit's frame. */
export function faceNormal({ yaw, tilt, flip }: Pose): KitPoint {
  const y = (yaw * Math.PI) / 180;
  const t = (tilt * Math.PI) / 180;
  const s = flip ? -1 : 1;
  return [s * Math.sin(y) * Math.sin(t), -s * Math.cos(y) * Math.sin(t), s * Math.cos(t)];
}

/** `value`, and everything in it, frozen. */
function frozen<T>(value: T): T {
  if (value && typeof value === 'object') {
    for (const v of Object.values(value)) frozen(v);
    Object.freeze(value);
  }
  return value;
}

/** The throne's seat: its diameter and its top's height, over the origin (m). */
export const THRONE = frozen({ diameter: 0.36, top: 0.56 });

/** The drums, each a node of that name in the model, its batter head `<id>_head`. */
export const DRUM_IDS = ['kick', 'snare', 'tom_1', 'tom_2', 'tom_3', 'tom_4'] as const;
export type DrumId = (typeof DRUM_IDS)[number];

/** A drum: its batter head's centre (its node's origin), the head's diameter, the shell's depth. */
export interface Drum extends Pose {
  readonly centre: KitPoint;
  readonly diameter: number;
  readonly depth: number;
}

/**
 * The drums as set up (the kick's head faces the drummer: tipped all the way). Rack toms angled
 * 12° and the snare 6° toward the drummer; the floor toms near level (3°).
 */
export const DRUMS: Readonly<Record<DrumId, Drum>> = frozen({
  kick: { centre: [0.08, 0.6, 0.29], diameter: 22 * IN, depth: 18 * IN, tilt: 90, yaw: 0 },
  snare: { centre: [-0.04, 0.37, 0.66], diameter: 14 * IN, depth: 5.5 * IN, tilt: 6, yaw: 6.2 },
  tom_1: { centre: [-0.1, 0.68, 0.82], diameter: 10 * IN, depth: 7 * IN, tilt: 12, yaw: 8.4 },
  tom_2: { centre: [0.22, 0.7, 0.83], diameter: 12 * IN, depth: 8 * IN, tilt: 12, yaw: -17.4 },
  tom_3: { centre: [0.46, 0.38, 0.62], diameter: 14 * IN, depth: 14 * IN, tilt: 3, yaw: -50.4 },
  tom_4: { centre: [0.61, -0.02, 0.6], diameter: 16 * IN, depth: 16 * IN, tilt: 3, yaw: -91.9 },
});

/** The cymbals, each a node of that name pivoted at its bell's top centre. */
export const CYMBAL_IDS = [
  'hihat_top',
  'hihat_bottom',
  'crash_left',
  'crash_right',
  'ride',
  'splash',
  'china',
] as const;
export type CymbalId = (typeof CYMBAL_IDS)[number];

/** A cymbal: its bell's top centre (the pivot it wobbles about) and its diameter. */
export interface Cymbal extends Pose {
  readonly pivot: KitPoint;
  readonly diameter: number;
}

/** The cymbals as set up; the bottom hat and the china hang upside down. */
export const CYMBALS: Readonly<Record<CymbalId, Cymbal>> = frozen({
  hihat_top: { pivot: [-0.4, 0.4, 0.88], diameter: 14 * IN, tilt: 0, yaw: 45 },
  hihat_bottom: { pivot: [-0.4, 0.4, 0.8244], diameter: 14 * IN, tilt: 0, yaw: 45, flip: true },
  crash_left: { pivot: [-0.36, 0.78, 1.14], diameter: 16 * IN, tilt: 20, yaw: 24.8 },
  crash_right: { pivot: [0.4, 0.9, 1.2], diameter: 18 * IN, tilt: 20, yaw: -24 },
  ride: { pivot: [0.64, 0.64, 1.0], diameter: 20 * IN, tilt: 10, yaw: -45 },
  splash: { pivot: [-0.14, 0.82, 1.04], diameter: 10 * IN, tilt: 15, yaw: 9.7 },
  china: { pivot: [0.86, 0.34, 1.1], diameter: 18 * IN, tilt: 8, yaw: -68.4, flip: true },
});

/**
 * The hi-hat's top cymbal (`hihat_top`): its bell top's height closed (as built) and fully open.
 * It rises straight up its stand, along +z, carrying its clutch and the pull rod.
 */
export const HIHAT = frozen({ closed: 0.88, open: 0.9 });

/** The cowbell (`cowbell`): its body's centre (its pivot), its length; its mouth toward the drummer. */
export const COWBELL: Readonly<Pose & { centre: KitPoint; length: number }> = frozen({
  centre: [0.05, 0.525, 0.755],
  length: 6 * IN,
  tilt: 15,
  yaw: -5.4,
});

/**
 * A pedal's footboard: its node's origin on the heel hinge, the board running `length` along its
 * local +y and turning about its local x; its angles up from level (degrees).
 */
export interface Footboard {
  readonly hinge: KitPoint;
  readonly length: number;
}

/** The kick's footboard (`kick_pedal`): at rest, and pressed as the beater meets the head. */
export const KICK_PEDAL: Readonly<Footboard & { rest: number; pressed: number }> = frozen({
  hinge: [0.08, 0.27, 0.024],
  length: 0.2912,
  rest: 22,
  pressed: 11,
});

/** The hats' footboard (`hihat_pedal`): pressed, the hats closed (as built), and up, open. */
export const HIHAT_PEDAL: Readonly<Footboard & { closed: number; open: number }> = frozen({
  hinge: [-0.3, 0.18, 0.024],
  length: 0.2454,
  closed: 12,
  open: 16.8,
});

/**
 * The beater (`kick_beater`): its node's origin on the axle, turning about its local x; the shaft
 * up its local +z to the felt's centre (`length`), the felt `felt` deep either side. Its angle
 * from upright (degrees, + leaning back toward the drummer) at rest, the felt 0.10 m from the
 * head, and at contact.
 */
export const KICK_BEATER: Readonly<{
  axle: KitPoint;
  length: number;
  felt: number;
  rest: number;
  contact: number;
}> = frozen({ axle: [0.08, 0.5687, 0.17], length: 0.13, felt: 0.02, rest: 40.2, contact: -5 });

/** An implement: its length and its grip's fulcrum from the butt (a third of a stick) (m). */
export interface Implement {
  readonly length: number;
  readonly fulcrum: number;
}

/** A 16-inch hickory stick, 14.4 mm across, its tip an acorn. */
export const STICK: Readonly<Implement & { diameter: number }> = frozen({
  length: 0.406,
  diameter: 0.0144,
  fulcrum: 0.135,
});
/** A wire brush, and a bundle of rods. */
export const BRUSH: Readonly<Implement> = frozen({ length: 0.397, fulcrum: 0.135 });
export const RODS: Readonly<Implement> = frozen({ length: 0.405, fulcrum: 0.135 });

/** The implements, each a node of that name: at its fulcrum, its tip along its local +y. */
export const IMPLEMENT_IDS = [
  'stick_left',
  'stick_right',
  'brush_left',
  'brush_right',
  'rods_left',
  'rods_right',
] as const;
export type ImplementId = (typeof IMPLEMENT_IDS)[number];

/**
 * Where each implement rests as built — its fulcrum and its tip's direction: the sticks across
 * the 16-inch floor tom's hoops, the brushes and rods standing in the bag on its far side.
 */
export const REST: Readonly<Record<ImplementId, { at: KitPoint; tip: KitPoint }>> = frozen({
  stick_left: { at: [0.4909, -0.0458, 0.6145], tip: [0.3725, 0.9279, 0.0179] },
  stick_right: { at: [0.5206, -0.0577, 0.6161], tip: [0.3725, 0.9279, 0.0179] },
  brush_left: { at: [0.8762, 0.0147, 0.5738], tip: [0.0523, -0.0017, -0.9986] },
  brush_right: { at: [0.8753, -0.0143, 0.5738], tip: [0.0523, -0.0017, -0.9986] },
  rods_left: { at: [0.8733, -0.0432, 0.5938], tip: [0.0523, -0.0017, -0.9986] },
  rods_right: { at: [0.8723, -0.0722, 0.5938], tip: [0.0523, -0.0017, -0.9986] },
});

/**
 * The drummer's feet at rest, in plain shoes ending at the ankle (owner instruction 116): each
 * `foot_<side>` (heel and arch) at its ankle joint, its child `foot_<side>_toes` at the ball
 * joint, both turning about their local x. The right rests on the kick's footboard, its heel at
 * the hinge; the left on the hats', pressing them closed.
 */
export const FEET: Readonly<Record<'left' | 'right', { ankle: KitPoint; ball: KitPoint }>> = frozen(
  {
    right: { ankle: [0.08, 0.2806, 0.1313], ball: [0.08, 0.4334, 0.1348] },
    left: { ankle: [-0.3, 0.1768, 0.1209], ball: [-0.3, 0.3279, 0.0979] },
  },
);

/** The playing zones, each a node `zone_<id>` in the model. */
export const ZONE_IDS = [
  'snare',
  'snare_rim',
  'cross_stick',
  'tom_1',
  'tom_2',
  'tom_3',
  'tom_4',
  'hihat_bow',
  'hihat_edge',
  'ride_bow',
  'ride_bell',
  'crash_left',
  'crash_right',
  'splash',
  'china',
  'cowbell',
  'kick',
] as const;
export type ZoneId = (typeof ZONE_IDS)[number];

/**
 * Where a stick tip lands on each piece, on its surface: the snare's centre; for a rimshot the
 * near hoop's top, for a cross-stick the hoop's top at two o'clock, where the stick lies across
 * it; a tom a quarter of its radius off-centre toward the drummer; the hats' bow and edge and the
 * ride's bow and bell toward the drummer; a crash's, the splash's and the china's near edge; the
 * cowbell's top near its mouth. `kick` is where the beater's felt meets the head.
 */
export const ZONES: Readonly<Record<ZoneId, KitPoint>> = frozen({
  snare: [-0.04, 0.37, 0.66],
  snare_rim: [-0.0204, 0.1898, 0.6545],
  cross_stick: [0.1061, 0.4749, 0.6829],
  tom_1: [-0.0955, 0.6493, 0.8134],
  tom_2: [0.2089, 0.6644, 0.8221],
  tom_3: [0.4258, 0.3517, 0.6177],
  tom_4: [0.5593, -0.0183, 0.5973],
  hihat_bow: [-0.3309, 0.3309, 0.8602],
  hihat_edge: [-0.2771, 0.2771, 0.8543],
  ride_bow: [0.5351, 0.5351, 0.9347],
  ride_bell: [0.6151, 0.6151, 0.9875],
  crash_left: [-0.2882, 0.6246, 1.0338],
  crash_right: [0.3207, 0.7218, 1.085],
  splash: [-0.1213, 0.7105, 0.987],
  china: [0.651, 0.2573, 1.0999],
  cowbell: [0.0448, 0.4699, 0.7682],
  kick: [0.08, 0.6, 0.2978],
});

/** The zone a stroke of `piece` lands on, played as `technique` says; none for the feet's. */
export function zoneOf(e: Pick<KitEvent, 'piece' | 'technique'>): ZoneId | null {
  switch (e.piece) {
    case 'kick':
    case 'hatPedal':
      return null;
    case 'snare':
      return 'snare';
    case 'rimshot':
      return 'snare_rim';
    case 'crossStick':
      return 'cross_stick';
    case 'hatClosed':
      return e.technique === 'edge' ? 'hihat_edge' : 'hihat_bow';
    case 'hatOpen':
      return e.technique === 'bow' ? 'hihat_bow' : 'hihat_edge';
    case 'tom1':
      return 'tom_1';
    case 'tom2':
      return 'tom_2';
    case 'tom3':
      return 'tom_3';
    case 'tom4':
      return 'tom_4';
    case 'ride':
      return e.technique === 'bell' ? 'ride_bell' : 'ride_bow';
    case 'rideBell':
      return 'ride_bell';
    case 'crashLeft':
      return 'crash_left';
    case 'crashRight':
      return 'crash_right';
    case 'china':
      return 'china';
    case 'splash':
      return 'splash';
    case 'cowbell':
      return 'cowbell';
  }
}

/** Zone `id`'s node in the model. */
export const zoneNode = (id: ZoneId) => `zone_${id}`;
/** Drum `id`'s batter head's node in the model. */
export const headNode = (id: DrumId) => `${id}_head`;
