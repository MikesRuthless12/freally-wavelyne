/**
 * The stage (roadmap TASK-012): one WebGL2 renderer, one `requestAnimationFrame`
 * loop, resized with its element, paused while the window is hidden.
 *
 * `v0.1.0` stands a placeholder keyboard at the real dimensions (PRD § 9) under
 * the grands' front camera — the measured stage every piano model of Phase 1
 * replaces. Every key carries its name on its front face, facing the player
 * (owner, 2026-10-12: *"the notes of the actual keys … need to be placed on the
 * front of the keys facing the end user"*; black keys in white), and a name
 * hides while its key is down and comes back as it lifts (the owner's first
 * instruction for this product).
 *
 * ⛔ **Time drives the stage** (the charter): what is drawn is a pure function
 * of the clock and the scene's inputs; the loop owns no musical state.
 *
 * ▶ **The GPU spike** (Ctrl+Alt+Shift+P in the app): two placeholder hands,
 * cut off at the wrist, play a five-finger pattern and the keys under them go
 * down on their balance rail (`spike.ts`), with every frame's time kept, so the
 * owner can measure the webview inside FL Studio and Ableton. Those numbers
 * decide Phase 1's quality presets.
 *
 * ⛔⛔ **In Freally Wavelyne since Phase M3 (TASK-371)**, carried from Freally
 * Handscore's `src/scene/Stage.ts` at `7949472` with three changes, each said
 * where it is made:
 *
 * - ⛔ **This module is three's, and only `open.ts` imports it** — by a dynamic
 *   `import()`, the first time the stage opens, so Wavelyne's cold start never
 *   pays for three (`lazy.test.ts` holds it). `webgl2Available`, which the view
 *   asks before anything loads, moved out to `webgl.ts` for that reason.
 * - ⛔ **What it plays is a [`StageSong`]** (`input.ts`), Handscore's `Loaded`
 *   without the melody check it never read — the door TASK-372 feeds.
 * - ⛔ **The sheets' engraver is Phase M4's** (TASK-391): the paper reads its page
 *   size from `src/sheets/page.ts` and its types from the engraver and the
 *   highlighter, and `StageView` hands it the followed track's sheet
 *   (`setSheetBuilder`) and the page-turn pace (`setPageTurn`) — the engraver
 *   loaded through its own door (`src/sheets/open.ts`), never with three.
 */

import * as THREE from 'three';

import type { PartKind } from '../bindings/score';
import type { InstrumentInfo } from '../score/lib/bridge-types';
import type { KeyLabels, QualityPref } from '../score/state/prefs';
import type { VisualClock } from '../score/state/transport';
import type { StageSong } from './input';
import { Follower } from './camera/follow';
import {
  handFraming,
  handShotPose,
  isHandShot,
  type HandShot,
  type HandStand,
} from './camera/handShots';
import { ViewRig } from './camera/rig';
import {
  FRONT_VIEW,
  frontPose,
  frontViewFor,
  pianoFace,
  guitarShotPose,
  kitShotPose,
  padsShotPose,
  touchShotPose,
  shotPose,
  type CameraPose,
  type Shot,
} from './camera/shots';
import { VIEW_MS, type Motion } from './camera/transition';
import { NoteIndex, songIndex } from './noteIndex';
import {
  BLACK_FRONT_Z,
  BLACK_RISE,
  KEYTOP_HEIGHT,
  KEY_DIP,
  KEYBOARD_WIDTH,
  PIVOT_DEPTH,
  RELEASE_MS,
  WHITE_FRONT,
  attackMs,
  keyName,
  keyboard,
  pivotAngle,
  pressAt,
  type KeyPlace,
} from './pianos/keys';
import {
  KeyLabelSet,
  LABEL_IN_MS,
  LABEL_OUT_MS,
  labelOnKey,
  labelOpacityAt,
} from './pianos/labels';
import { letGo, loadPiano, sharedModels, type PianoId, type PianoModel } from './pianos/load';
import { PianoDressing, caseBox } from './pianos/viewState';
import { setClearcoat } from './pianos/materials';
import { pitchOf } from './pianos/pick';
import { createPipeline, type Pipeline } from './pipeline';
import { GpuTimer } from './gpuTimer';
import { AutoProbe, QUALITY, STEPS, SlowWatch, percentile, type Quality } from './quality';
import { loadStudio, studioEnvironment, studioFromFile } from './studio';
import { buildHand, keyPress, pose, type Hand } from './spike';
import { HandsLayer } from './hands/layer';
import { DrumKitLayer, type KitReport } from './drums/layer';
import { kitSong } from './drums/pose';
import type { NeckGuide } from './frets/dots';
import type { WireChoice } from './frets/fretwire';
import { GuitarLayer, type GuitarReport, type LiveFret } from './frets/layer';
import { NECKS, NECK_IDS, type NeckId } from './frets/layout';
import type { FretReport } from './frets/pose';
import type { PickReport } from './frets/pick';
import { guitarSong, palmMuteOf, palmMuted, type GuitarSong, type PalmMute } from './frets/song';
import { guitarAt, nearestFret, type NeckHit } from './guitars/play';
import { trayLevel } from './sheets/fold';
import { PadsLayer, type PadsGuide } from './pads/layer';
import { SynthPanel } from './synth/panel';
import { TouchLayer } from './touch/layer';
import type { TouchModelId } from './touch/ids';
import type { PadHit } from './pads/layout';
import type { PadsReport } from './pads/pose';
import type { FrameReport } from './hands/pose';
import type { Tone } from './hands/rig';
import { SHEET_H, SheetsLayer } from './sheets/paper';
import type { SheetKind } from '../sheets/engrave';
import type { SheetView } from '../sheets/highlight';
import { silencesOthers, stageTagged, type Plays } from './sounding';
import { HeardFeed, readHeard } from '../lib/notesBridge';
import { pageEnds, playedOn, standAt, type TaggedNote } from '../sheets/played';
import { msAt, songMsAt } from './time';
import { cancelFrame, requestFrame } from '../lib/frameClock';

/**
 * ⛔ The focus ring the canvas draws (TASK-385), in CSS pixels: the page's ring — the kit's 2 px of
 * `--color-focus`, inside the stage's edge (`stage.css`) — where the engine would hide that one.
 */
const RING_PX = 2;

/** FR-007's crossfade between two pianos (`stage.css` fades the still over the same 600 ms). */
const CROSSFADE_MS = 600;

/** The drummer on the throne, whom the kit's music stand faces (stage coordinates). */
const KIT_READER: CameraPose = {
  position: new THREE.Vector3(0, 1.2, 0.1),
  target: new THREE.Vector3(0, 0.8, -0.4),
  fov: 40,
  up: new THREE.Vector3(0, 1, 0),
};

/** Whether a card's stage model (`InstrumentInfo.model`) is one of the guitars' necks. */
export const isNeck = (model: string): model is NeckId =>
  (NECK_IDS as readonly string[]).includes(model);

/**
 * A guitar as the stage stands it: its model, how it is palm-muted (the muted guitar all
 * through, the distortion guitar its Chords: `palmMuteOf`), its strings, and the hand it is held
 * in (Wavelyne's TASK-374).
 */
export interface GuitarOnStage {
  id: NeckId;
  palmMute: PalmMute;
  tuning: number[];
  frets: number;
  /** ⛔ Held by a left-handed player: the guitar and the hands mirrored, the plan the same. */
  leftHanded: boolean;
}

/** What stands on the stage: a piano, a guitar, the pad controller or the drum kit. */
export type StandId = HandStand;

/**
 * Where a piano's hand shot looks, under the hand: just before the keys' fronts and a little
 * below the keytops (m) — so the hand stands in the frame's upper half and the keys' names on
 * their fronts show above the sheet tray.
 */
const HAND_SHOT_Z = -0.035;
const HAND_SHOT_DROP = 0.01;

/** The sheet reader's frame: the clock's tick, the notes sounding at it, and the time (TASK-378). */
export type ReaderDraw = (tick: number, sounding: Set<number>, now: number) => void;

/** Frames kept for the spike's statistics: four seconds at 60 fps. */
const KEPT_FRAMES = 240;

export interface FrameStats {
  frames: number;
  /** Median and 95th-percentile frame time, ms. */
  p50: number;
  p95: number;
  /** The GPU's own median time for a frame, ms, where it can time itself. */
  gpu: number | null;
  /** What the last frame drew: draw calls and triangles (PRD § 7's budgets). */
  calls: number;
  triangles: number;
  /** The 95th-percentile time of a frame's own work on the page (ms), while measured. */
  tick: number | null;
}

/** A white key's front face is 12 mm tall (PRD § 9); a black key stands 12 mm above the whites. */
const WHITE_THICKNESS = WHITE_FRONT;
const BLACK_THICKNESS = 0.024;
/** The key slip in front of the keys: its size, and the gap under the keys' fronts. */
export const KEY_SLIP = { height: 0.045, depth: 0.014, overhang: 0.02, gap: 0.0012 };

/** A name hides once its key is this far down — as soon as the press is seen. */
export const LABEL_HIDES_AT = 0.15;

/** A key's turn on its balance rail when pressed (0–1): the front edge goes down KEY_DIP at a full press. */
const PIVOT_IN = new THREE.Matrix4().makeTranslation(0, KEYTOP_HEIGHT, -PIVOT_DEPTH);
const PIVOT_OUT = new THREE.Matrix4().makeTranslation(0, -KEYTOP_HEIGHT, PIVOT_DEPTH);
const TURN = new THREE.Matrix4();
export function keyPivot(press: number, out = new THREE.Matrix4()): THREE.Matrix4 {
  return out
    .copy(PIVOT_IN)
    .multiply(TURN.makeRotationX(pivotAngle(press * KEY_DIP)))
    .multiply(PIVOT_OUT);
}

/** Where a model key's name sits in the key's own frame, white and black (`labelOnKey`). */
const LABEL_ON = [false, true].map((black) => {
  const at = labelOnKey(black);
  return new THREE.Matrix4().makeRotationX(at.tilt).setPosition(0, at.y, at.z);
});

/** Scratch for placeKeys, so a frame allocates nothing. */
const PIVOT = new THREE.Matrix4();
const BOX = new THREE.Matrix4();
const PLACED = new THREE.Matrix4();
const OFFSET = new THREE.Matrix4();
const SIZE = new THREE.Vector3();

/** A mouse-played key, struck this hard (FR-008: no velocity from a click). */
export const MOUSE_VELOCITY = 100;
/** After a key moves, the stage keeps drawing this long: its attack, its name's fade. */
const SETTLE_MS = Math.max(attackMs(1), LABEL_OUT_MS, RELEASE_MS, LABEL_IN_MS) + 20;

/** How brightly a key the learner is to play glows (a part's tint at full press is 1). */
const LIT_GLOW = 0.8;

export class Stage {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly pipeline: Pipeline;
  private readonly scene = new THREE.Scene();
  private readonly camera: THREE.PerspectiveCamera;
  private readonly keys: KeyPlace[] = keyboard();
  private readonly whites: THREE.InstancedMesh;
  private readonly blacks: THREE.InstancedMesh;
  /** Each instance's pitch, white and black, in the order placeKeys sets them. */
  private readonly whitePitches: number[] = [];
  private readonly blackPitches: number[] = [];
  /** The rail in front of the keys a pressed key's front goes down behind. */
  private readonly keySlip: THREE.Mesh;
  private readonly keyLight: THREE.DirectionalLight;
  /** Every key's name on its front face. */
  private readonly labels: KeyLabelSet;
  /** Bakes every environment map; made at the first room, so a stage never lit bakes nothing. */
  private pmrem: THREE.PMREMGenerator | null = null;
  /** The room built in three, lighting the stage until its theme's studio file has loaded. */
  private builtRoom: THREE.Texture | null = null;
  /** Each theme's studio file, baked once and kept. */
  private readonly studios = new Map<'dark' | 'light', THREE.Texture>();
  /**
   * ⛔ The studio files this stage baked from (R1-2): `loadStudio` keeps them for every stage, so
   * this one lets them go in its renderer as it goes (`dispose`).
   */
  private readonly files = new Set<THREE.Texture>();
  /** The theme whose studio is wanted. */
  private theme: 'dark' | 'light' | null = null;
  private disposed = false;
  /**
   * The view (PRD FR-030): the shot the camera is in or gliding to, and with
   * it the piano opening or closing and the sheets moving, in step.
   */
  private readonly rig = new ViewRig(
    (shot) => this.shotPose(shot),
    () => this.body,
  );
  /** The piano's lid, prop and desk, which the view opens and closes. */
  private dressing: PianoDressing | null = null;
  /** The piano's case without what opens: no camera passes through it. */
  private body: THREE.Box3 | null = null;
  /** Where the sheets lie in Top: the piano's lid. */
  private topAnchor = new THREE.Vector3(0, 1.003, -0.95);
  /** Side seen from the bass end. */
  private mirror = false;
  /** A test's camera of its own (`overhead`): the view leaves it be. */
  private manual = false;
  private readonly floor: THREE.Mesh;
  private readonly handMaterial = new THREE.MeshStandardMaterial({
    color: 0xd9a78a,
    roughness: 0.62,
  });
  private spikeHands: Hand[] | null = null;
  /** The piano on the stage, once its model has loaded; until then, the placeholder keys. */
  private piano: PianoModel | null = null;
  /** The latest piano asked for: a slower, older load never replaces it. */
  private wanted: PianoId | null = null;
  /**
   * Notes played now — the mouse, host MIDI, a preview — on the page's clock
   * (`performance.now()`, ms). The keys and their names read it every frame.
   */
  private live = new NoteIndex();
  /**
   * The arrangement the hands play, its notes on the song's own clock (ms from
   * the loop's start), and the clock that says where the song is.
   */
  private song: { loaded: StageSong; index: NoteIndex } | null = null;
  private clock: VisualClock | null = null;
  /** The realistic hands (Phase 2), playing the song. */
  private readonly hands = new HandsLayer();
  /** The pad controller (PRD FR-136), on stage in the piano's place while `padsOn`. */
  private readonly pads = new PadsLayer();
  private padsOn = false;
  /**
   * ⛔ The pads held live (Wavelyne's TASK-376): by the mouse (`pressPad`), and by every door the
   * armed track has (`setHostPitches`, by the layout's notes) — lit together.
   */
  private readonly mousePads = new Set<number>();
  private hostPads: readonly number[] = [];
  /**
   * The drum kit (PRD FR-148), in the pad controller's place while the kit plays the drums
   * (`kitOn`, FR-153); mirrored for a left-handed drummer. What its song was timed from: the
   * plan, the tempo, the loop and the hand.
   */
  private readonly drumKit = new DrumKitLayer();
  private kitOn = false;
  private leftHanded = false;
  private kitFrom: readonly unknown[] = [];
  /**
   * What stands now (PRD FR-062, FR-136, FR-153): the piano, a guitar (while one is the
   * instrument), the pad controller or the kit (while the drums are on stage).
   */
  private stand: StandId = 'piano';
  /** A guitar (PRD FR-060): the one asked for, its song (timed from the plan), what it was made from. */
  private readonly guitar = new GuitarLayer();
  private guitarWanted: GuitarOnStage | null = null;
  /** ⛔ A touched family on stage (Phase M14.2, TASK-950): the mallets first. */
  private readonly touch = new TouchLayer();
  private touchWanted: TouchModelId | null = null;
  /** The touched model standing in the scene, so a new one takes its place. */
  private touchRoot: THREE.Object3D | null = null;
  private guitarSong: GuitarSong | null = null;
  private guitarFrom: readonly unknown[] = [];
  /** What the instrument plays (PRD FR-063): with Backing off, the other parts are silent and dimmed. */
  private plays: Plays | null = null;
  /** ⛔⛔ Step 4: what the engine says it is playing, asked while the song plays. */
  private readonly heard = new HeardFeed(readHeard);
  /** The song's notes by tag, for the song and the parts played they were found for. */
  private tagged: {
    song: StageSong;
    plays: Plays | null;
    notes: Map<number, TaggedNote>;
    view: SheetView | null;
    ends: Map<number, number>;
  } | null = null;
  /** The last note of the song the engine started: where the stand stands. */
  private lastPlayed: TaggedNote | null = null;
  /** Notes played on the guitar by hand (a click, MIDI), on the page's clock. */
  private liveFrets: LiveFret[] = [];
  private readonly hostFrets = new Map<number, LiveFret>();
  /** The notes the mouse holds on the neck (`pluck`): held keys of theirs are theirs already. */
  private readonly mouseOnNeck = new Set<number>();
  private lastFret: { string: number; fret: number } | null = null;
  private readonly neckScratch = new THREE.Matrix4();
  /** Reduce motion (the pad lights keep their colours and drop their fades). */
  private reduced = false;
  /**
   * ⛔ **Standing still** (TASK-385, `setStill`): where the engine cannot be trusted to draw in 3D,
   * the music's moments draw no frame.
   */
  private still = false;
  /** ⛔ The focus ring the canvas draws itself (TASK-385, `setFocusRing`), or none. */
  private ring: THREE.Color | null = null;
  /** The sheets on the music desk (PRD FR-028), and what engraves them at a size. */
  private readonly sheets = new SheetsLayer();
  private sheetBuilder: ((height: number) => Map<SheetKind, SheetView> | null) | null = null;
  private sheetPx = 0;
  /**
   * The sheet up close (PRD FR-029, TASK-378): read flat across the window by the sheet reader,
   * which is drawn from each frame's tick and sounding notes, as the paper on the desk is.
   */
  private reading: { kind: SheetKind; draw: ReaderDraw } | null = null;
  /** A hand shot's point, following its hand (TASK-380), and where the hand is now. */
  private readonly follow = new Follower();
  private readonly handAim = new THREE.Vector3();
  private readonly otherHand = new THREE.Vector3();
  private handsWanted = true;
  /** Settings → Tint pressed keys (FR-019): each pressed key in its part's colour. */
  private tint = false;
  private readonly partColours = new Map<PartKind, THREE.Color>();
  /** Each model key's own material while tinting (cloned once), and the one it had. */
  private readonly tinted = new Map<
    number,
    { mesh: THREE.Mesh; own: THREE.Material; mine: THREE.MeshStandardMaterial }
  >();
  /** The keys held now, by whom: the mouse, or the host. */
  private readonly mouseHeld = new Set<number>();
  private readonly hostHeld = new Set<number>();
  /** Until when something is still moving (ms): frames keep coming until then. */
  private settleUntil = 0;
  private qualityPref: QualityPref = 'auto';
  private quality: Quality | null = null;
  private readonly probe = new AutoProbe();
  /** Auto's watch once it has chosen: too slow for five seconds steps down. */
  private readonly slow = new SlowWatch();
  /** Told when Auto has lowered the quality to keep the stage smooth (its toast). */
  onQualityLowered: (() => void) | null = null;
  /** The GPU's own time for the readout's frames, where it can time itself. */
  private readonly gpu: GpuTimer | null;
  private readonly gpuTimes: number[] = [];
  /** What the last frame drew. */
  private readonly drawn = { calls: 0, triangles: 0 };
  /** Whether the view was moving at the last frame: its arrival is measured again. */
  private wasViewing = false;
  private size = { width: 1, height: 1 };
  private readonly raycaster = new THREE.Raycaster();
  private readonly pointer = new THREE.Vector2();
  /** The piano's key nodes, for picking. */
  private pianoKeys: THREE.Object3D[] = [];
  /** ⛔ The synth's panel while the synth stands (TASK-951): its octave lamps. */
  private synthPanel: SynthPanel | null = null;
  private frame = 0;
  private last = 0;
  private readonly times: number[] = [];
  /**
   * The app leg's frame benchmark (TASK-375): each drawn frame's interval and its own work kept
   * while measured (`measureFrames`), the readout's spike or not.
   */
  private measuring = false;
  private readonly tickTimes: number[] = [];
  /** The first frame drawn, marked once (`handscore:first-stage-frame`) for the start-up benchmark. */
  private firstDrawn = false;
  private running = false;
  /** A frame is asked for and not yet drawn. */
  private scheduled = false;
  private readonly onVisibility = () => (document.hidden ? this.pause() : this.resume());
  /** A lost context comes back empty: draw into it, or a still stage stays blank. */
  private readonly onRestored = () => this.invalidate();
  private readonly canvas: HTMLCanvasElement;
  /**
   * ⛔ Resolves once the hands stand — the last step of the panel's loading bar (TASK-372) —
   * or rejects if their model could not load (the stage plays on, handless).
   */
  readonly handsReady: Promise<void>;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    // ⚠ No context antialiasing: the preset's MSAA or FXAA is the pipeline's (FR-013).
    // ⛔ **Transparent where nothing is drawn**: the pipeline tone-maps everything
    // in its target, and AgX lifts a near-black clear colour to grey. The room is
    // the canvas's own CSS background (`--stage-room`), so it stays the theme's
    // ground exactly — the fleet's "a rendered machine follows the theme".
    this.renderer = new THREE.WebGLRenderer({
      canvas,
      alpha: true,
      antialias: false,
      powerPreference: 'high-performance',
    });
    this.renderer.setClearColor(0x000000, 0);
    // Every pass of a frame counted together (the readout's calls and triangles).
    this.renderer.info.autoReset = false;
    this.gpu = GpuTimer.of(this.renderer.getContext() as WebGL2RenderingContext);
    this.renderer.toneMapping = THREE.AgXToneMapping;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;

    this.camera = new THREE.PerspectiveCamera(FRONT_VIEW.fov, 16 / 9, 0.05, 50);
    this.rig.apply(this.camera, performance.now());
    this.pipeline = createPipeline(this.renderer, this.scene, this.camera);

    // PRD § 9 *Lighting*: our own studio at 0.6 (`setRoom`), a 6,500 K key above
    // and in front of the keys casting soft shadows, a 4,000 K rim behind, a
    // fill at 20 %.
    this.scene.environmentIntensity = 0.6;
    const key = new THREE.DirectionalLight(0xffffff, 2.4);
    key.position.set(0, KEYTOP_HEIGHT + 1.9, 0.4 + 1.2);
    key.target.position.set(0, KEYTOP_HEIGHT, -0.6);
    key.castShadow = true;
    key.shadow.bias = -0.0004;
    Object.assign(key.shadow.camera, {
      left: -1.8,
      right: 1.8,
      top: 1.8,
      bottom: -1.8,
      near: 0.5,
      far: 6,
    });
    shadowSize(key.shadow, 2048);
    this.keyLight = key;
    const rim = new THREE.DirectionalLight(0xffe2c4, 0.8);
    // High behind the piano: its glare off flat lacquer passes over the camera.
    rim.position.set(-1.5, 5.5, -2.5);
    const fill = new THREE.HemisphereLight(0xffffff, 0x1c201c, 0.2 * 2.4);
    this.scene.add(key, key.target, rim, fill);
    // The floor only catches the piano's shadow; the room is the theme's colour.
    this.floor = new THREE.Mesh(
      new THREE.PlaneGeometry(12, 12),
      new THREE.ShadowMaterial({ opacity: 0.35 }),
    );
    this.floor.rotation.x = -Math.PI / 2;
    this.floor.receiveShadow = true;
    this.scene.add(this.floor);

    for (const k of this.keys) (k.black ? this.blackPitches : this.whitePitches).push(k.pitch);
    this.whites = new THREE.InstancedMesh(
      new THREE.BoxGeometry(1, 1, 1),
      new THREE.MeshStandardMaterial({ color: 0xf2efe6, roughness: 0.35 }),
      this.whitePitches.length,
    );
    this.blacks = new THREE.InstancedMesh(
      new THREE.BoxGeometry(1, 1, 1),
      new THREE.MeshStandardMaterial({ color: 0x111111, roughness: 0.3 }),
      this.blackPitches.length,
    );
    this.scene.add(this.whites, this.blacks);

    // ⛔ The key slip: on a real piano a pressed key's front goes down behind
    // the rail in front of the keys, never below the row in mid-air (seen in the
    // owner's first clip of the spike, 2026-10-12). Its top sits just under the
    // keys' fronts, so a key at rest shows its whole front and its name.
    this.keySlip = new THREE.Mesh(
      new THREE.BoxGeometry(
        KEYBOARD_WIDTH + KEY_SLIP.overhang * 2,
        KEY_SLIP.height,
        KEY_SLIP.depth,
      ),
      new THREE.MeshStandardMaterial({ color: 0x0b0b0b, roughness: 0.28, metalness: 0.1 }),
    );
    this.keySlip.position.set(
      0,
      KEYTOP_HEIGHT - WHITE_FRONT - KEY_SLIP.gap - KEY_SLIP.height / 2,
      KEY_SLIP.depth / 2 + 0.0015,
    );
    this.scene.add(this.keySlip);

    this.labels = new KeyLabelSet(this.keys, () => this.invalidate());
    this.scene.add(this.labels.mesh);

    this.scene.add(this.hands.group);
    // The kit's drummer at rest until a song comes (their sticks in their hands, not the bag).
    this.planKit();
    this.sheets.setAnisotropy(this.renderer.capabilities.getMaxAnisotropy());
    this.sheets.setRenderer(this.renderer);
    this.handsReady = this.hands.load().then(() => this.invalidate());
    this.handsReady.catch((error: unknown) => console.error('the hands could not load', error));

    this.setQuality('auto');
    this.placeKeys(performance.now());
    document.addEventListener('visibilitychange', this.onVisibility);
    canvas.addEventListener('webglcontextrestored', this.onRestored);
  }

  /**
   * The room behind the piano: the theme's ground (`--stage-room`), and the
   * studio it lights from — the rendered `studio_<theme>.hdr` once it has
   * loaded, the same room built here until then.
   */
  setRoom(colour: string, theme: 'dark' | 'light'): void {
    this.theme = theme;
    const studio = this.studios.get(theme);
    if (studio) {
      this.light(studio, false);
      return;
    }
    this.pmrem ??= new THREE.PMREMGenerator(this.renderer);
    this.light(studioEnvironment(this.pmrem, colour), true);
    void loadStudio(theme)
      .then((hdr) => {
        if (this.disposed || !this.pmrem) return;
        if (!this.studios.has(theme)) {
          this.files.add(hdr);
          this.studios.set(theme, studioFromFile(this.pmrem, hdr));
        }
        // A theme changed again while this one loaded: the newer one wins.
        if (this.theme === theme) this.light(this.studios.get(theme)!, false);
      })
      .catch(() => {
        // The built room stays: the stage is lit either way.
      });
  }

  /** Light the stage from `map`; a built room is the stage's to free when replaced. */
  private light(map: THREE.Texture, built: boolean): void {
    this.builtRoom?.dispose();
    this.builtRoom = built ? map : null;
    this.scene.environment = map;
    this.invalidate();
  }

  /** Fit the drawing to its element, in CSS pixels. */
  resize(width: number, height: number): void {
    if (width <= 0 || height <= 0) return;
    this.size = { width, height };
    this.renderer.setSize(width, height, false);
    this.pipeline.setSize(width, height);
    this.camera.aspect = width / height;
    if (!this.manual) this.rig.apply(this.camera, performance.now());
    this.invalidate();
  }

  /**
   * Stand piano `id` on the stage: its model replaces the placeholder keys (or
   * the piano before it) when it has loaded, and every key's name moves onto
   * its key. Resolves once it stands, or rejects if the model could not load —
   * the stage keeps what it had.
   *
   * ⛔ **The piano that already stands is not stood again** — F2P-5, M3's
   * closeout round two (2026-10-31). ▶ Every hide, track switch and refusal
   * handed it the same piano, and it was cloned, crossfaded and Auto's ~2 s
   * probe run over, for nothing. ⚠ Still the newest ask: a piano loading for
   * an older one lands unseen. The song is `setSong`'s, set either way.
   *
   * ⛔ **…and asked twice while it loads, it stands once** — F3P-4, round
   * three. ▶ The check ran only before the load: two asks for one piano while
   * it loaded (a hide and a track switch together) each found nothing standing
   * yet, so each stood it — two crossfades, two of Auto's probes. ⚠ So it is
   * asked again once the model is in: the first copy to land stands, and the
   * second goes unseen, as one for an older ask does.
   */
  async setPiano(id: PianoId): Promise<void> {
    this.wanted = id;
    if (this.piano?.id === id) return;
    const next = await loadPiano(id);
    if (this.wanted !== id || this.disposed || this.piano?.id === id) return;
    this.crossfade();
    this.untint();
    if (!this.piano) performance.mark('handscore:instrument-ready');
    if (this.piano) this.scene.remove(this.piano.root);
    this.piano = next;
    this.pianoKeys = [...next.keys.values()];
    this.synthPanel?.dispose();
    this.synthPanel = id === 'synth' ? new SynthPanel(next.root) : null;
    this.synthSong();
    this.scene.add(next.root);
    // With the drums or a guitar on stage the piano waits, unseen, for its turn.
    next.root.visible = this.stand === 'piano';
    if (this.stand === 'piano') {
      this.standSheets(next.root, frontPose(frontViewFor(id), this.camera.aspect));
      this.body = caseBox(next.root);
    }
    // Open or closed as the view has it now.
    this.dressing = new PianoDressing(next.root);
    this.dressing.apply(this.rig.dressingAt(performance.now()).lay);
    if (!this.manual) this.rig.apply(this.camera, performance.now());
    this.whites.visible = this.blacks.visible = this.keySlip.visible = false;
    // The names hang on the piano, each riding its key (`placeKeys`).
    next.root.updateMatrixWorld(true);
    const toRoot = next.root.matrixWorld.clone().invert();
    // ⛔ A shorter keyboard (the synth's 61, TASK-951) has no key past its own: no frame, no name.
    this.keyFrames = this.keys.map((key) => {
      const node = next.keys.get(key.pitch);
      return node ? toRoot.clone().multiply(node.parent!.matrixWorld) : new THREE.Matrix4();
    });
    next.root.add(this.labels.mesh);
    if (this.quality) setClearcoat(next.root, QUALITY[this.quality].clearcoat);
    // A new piano is a new load on the GPU: Auto measures again (FR-013).
    this.measureAgain();
    this.placeKeys(performance.now());
    this.invalidate();
  }

  /**
   * The paper on `root`'s desk, facing the player at `from` — read while the instrument stands
   * open, as modelled — lying on its lid (or the table) in Top, or on a music stand's tray.
   */
  private standSheets(root: THREE.Object3D, from: { position: THREE.Vector3 }, tray = false): void {
    root.updateMatrixWorld(true);
    const anchor = root.getObjectByName('sheet_anchor_front') ?? null;
    const at = anchor ? anchor.getWorldPosition(new THREE.Vector3()) : new THREE.Vector3();
    this.sheets.place(root, from.position.clone().sub(at).normalize(), tray);
    root.getObjectByName('sheet_anchor_top')?.getWorldPosition(this.topAnchor);
  }

  /**
   * The drums on stage in the piano's place (PRD FR-136), or the piano again — the pad
   * controller, or the drum kit while it plays the drums (`setKit`): the hands at its pads or on
   * its sticks, the sheets on its stand, its own three shots.
   */
  async setPads(on: boolean): Promise<void> {
    if (on === this.padsOn) return;
    this.padsOn = on;
    await this.standWanted();
  }

  /**
   * What plays the drums (PRD FR-153): the drum kit (`on`) — mirrored for a left-handed drummer
   * — or the pad controller. With the drums on stage a switch glides from one to the other, as
   * the pianos crossfade; the music never stops for it: only what the stage draws changes.
   */
  async setKit(on: boolean, leftHanded = false): Promise<void> {
    if (leftHanded !== this.leftHanded) {
      this.leftHanded = leftHanded;
      this.drumKit.setLeftHanded(leftHanded);
      this.planKit();
      if (this.stand === 'kit') {
        this.standOn();
        this.shots.clear();
        this.invalidate();
      }
    }
    if (on === this.kitOn) return;
    this.kitOn = on;
    await this.standWanted();
  }

  /**
   * The guitar the instrument is (PRD FR-060, FR-063), or none (`null`: the piano again) — its
   * card from `instruments_list`. It crossfades in in the piano's place, as the pianos do, once
   * its model has loaded; the music never stops for it. With the drums on stage they keep it.
   * Rejects if its model could not load — the stage keeps what it had. ⛔ `leftHanded`
   * (Wavelyne's TASK-374; Handscore's FR-066): held by a left-handed player — the guitar and the
   * hands mirrored across the player's middle, Side looking from the player's left, the plan,
   * the stand and its sheets as they were.
   */
  async setGuitar(
    card: Pick<InstrumentInfo, 'asset' | 'model' | 'fretted'> | null,
    leftHanded = false,
  ): Promise<void> {
    const next: GuitarOnStage | null =
      card && card.fretted && isNeck(card.model)
        ? {
            id: card.model,
            // Played palm-muted — by its spec, or (the distortion guitar) its Chords: its
            // strings barely move.
            palmMute: palmMuteOf(card),
            tuning: [...card.fretted.tuning],
            frets: card.fretted.frets,
            leftHanded,
          }
        : null;
    if (JSON.stringify(next) === JSON.stringify(this.guitarWanted)) return;
    const was = this.guitarWanted;
    this.guitarWanted = next;
    if (
      next &&
      !(await this.guitar.load(next.id).then(
        () => true,
        () => false,
      ))
    ) {
      // Its model would not load: what stood stands on, and the picker is told.
      if (this.guitarWanted === next) this.guitarWanted = was;
      throw new Error(`the ${next.id} model could not load`);
    }
    await this.standWanted();
  }

  /** What should stand now: the drums' controller or kit while they are on stage, else the instrument. */
  private wantedStand(): StandId {
    if (this.padsOn) return this.kitOn ? 'kit' : 'pads';
    if (this.touchWanted) return 'touch';
    return this.guitarWanted ? 'guitar' : 'piano';
  }

  /**
   * ⛔ A touched family's instrument on stage (Phase M14.2, TASK-950) — the mallets first — or
   * none: the piano or the guitar again. Rejects if its model could not load, and then what
   * stood stands on.
   */
  async setTouch(id: TouchModelId | null): Promise<void> {
    if (this.touchWanted === id) return;
    const was = this.touchWanted;
    this.touchWanted = id;
    if (id && !(await this.touch.load(id).catch(() => null))) {
      if (this.touchWanted === id) this.touchWanted = was;
      throw new Error(`the ${id} model could not load`);
    }
    await this.standWanted();
  }

  /** The touched family's song from the song on stage's plan (none: at rest). */
  private planTouch(): void {
    const loaded = this.song?.loaded ?? null;
    this.touch.setSong(loaded?.handPlan ?? null, loaded?.arrangement.bpm ?? 120);
  }

  /** Stand what is wanted — the pads, the kit, a guitar or the piano — crossfading to it. */
  private async standWanted(): Promise<void> {
    let want = this.wantedStand();
    const guitar = this.guitarWanted;
    // A kit that cannot load leaves the pad controller playing; a guitar, the piano.
    if (want === 'kit' && !(await this.drumKit.load().catch(() => null))) want = 'pads';
    if (want === 'pads') await this.pads.load().catch(() => null);
    if (want === 'guitar' && guitar && !(await this.guitar.load(guitar.id).catch(() => null)))
      want = 'piano';
    const touch = this.touchWanted;
    if (want === 'touch' && touch && !(await this.touch.load(touch).catch(() => null)))
      want = 'piano';
    if (this.disposed) return;
    // A newer ask came while this one loaded: it stands what it wants.
    const now = this.wantedStand();
    if (
      now !== want &&
      !(now === 'kit' && want === 'pads') &&
      !(now === 'guitar' && want === 'piano') &&
      !(now === 'touch' && want === 'piano')
    )
      return;
    if (want === 'guitar' && this.guitarWanted !== guitar) return;
    if (want === 'touch' && this.touchWanted !== touch) return;
    const sameGuitar =
      want !== 'guitar' ||
      (this.guitar.model?.id === guitar?.id && this.guitar.root?.parent === this.scene);
    const sameTouch =
      want !== 'touch' || (this.touch.root !== null && this.touch.root === this.touchRoot);
    if (want === this.stand && sameGuitar && sameTouch) {
      // The same model (the electric and the muted guitar): only its song is new — or the hand
      // it is held in, and then what the camera frames, steers clear of and looks from with it.
      if (this.planGuitar()) {
        this.standOn();
        this.shots.clear();
        this.follow.reset();
        if (!this.manual) this.rig.apply(this.camera, performance.now());
      }
      this.invalidate();
      return;
    }
    this.stand = want;
    this.measureAgain();
    this.crossfade();
    for (const [root, mine] of [
      [this.pads.root, 'pads'],
      [this.drumKit.root, 'kit'],
    ] as const) {
      if (root && !root.parent) this.scene.add(root);
      if (root) root.visible = want === mine;
    }
    // One guitar on the stage at a time.
    const before = this.guitar.root;
    if (want === 'guitar' && guitar) this.guitar.use(guitar.id);
    if (before && before !== this.guitar.root) this.scene.remove(before);
    const standing = this.guitar.root;
    if (standing) {
      if (!standing.parent) this.scene.add(standing);
      standing.visible = want === 'guitar';
    }
    // One touched instrument on the stage at a time.
    const touched = this.touch.root;
    if (this.touchRoot && this.touchRoot !== touched) this.scene.remove(this.touchRoot);
    this.touchRoot = touched;
    if (touched) {
      if (!touched.parent) this.scene.add(touched);
      touched.visible = want === 'touch';
    }
    if (this.piano) this.piano.root.visible = want === 'piano';
    // ⛔ The keys drawn until a piano loads stand in for a piano only (the owner, 2026-10-31:
    // opened straight on the drums, no piano ever loaded to hide them, and a bare keyboard stood
    // across the kit).
    this.whites.visible =
      this.blacks.visible =
      this.keySlip.visible =
        want === 'piano' && !this.piano;
    // Their names too, which hang in the scene until a piano takes them (and hides them with it).
    this.labels.mesh.visible = want === 'piano' || this.piano !== null;
    this.hands.setAtPads(want === 'pads');
    this.hands.setAtKit(want === 'kit');
    this.hands.setAtGuitar(want === 'guitar');
    this.hands.setAtTouch(want === 'touch' ? this.touch : null);
    this.planGuitar();
    this.planTouch();
    if (want === 'guitar') this.warmGuitar();
    this.standOn();
    this.shots.clear();
    this.follow.reset();
    if (!this.manual) this.rig.apply(this.camera, performance.now());
    this.invalidate();
  }

  /** The guitars whose fret-wire sets are compiled and uploaded already. */
  private readonly warmed = new WeakSet<THREE.Object3D>();

  /**
   * The guitar standing's every fret-wire set in every material it can be drawn in, compiled
   * with the stage's own lights and uploaded, the first time it stands (PRD FR-068: a switch of
   * wire during playback drops no frame) — so a switch later is only visibility and a material.
   */
  private warmGuitar(): void {
    const root = this.guitar.root;
    if (!root || this.warmed.has(root)) return;
    const warm = this.guitar.warmUp();
    if (!warm) return;
    this.warmed.add(root);
    this.scene.add(warm);
    // Every program of the guitar's — the hidden sets' too — lit as the scene lights them.
    this.renderer.compile(warm, this.camera, this.scene);
    // Every texture and buffer: drawn once, a pixel big, off the screen.
    warm.traverse((obj) => {
      const material = (obj as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined;
      for (const map of [material?.map, material?.normalMap, material?.roughnessMap])
        if (map) this.renderer.initTexture(map);
    });
    const target = new THREE.WebGLRenderTarget(1, 1);
    const was = this.renderer.getRenderTarget();
    // The shadows are the next frame's to draw: this pixel only uploads.
    const shadows = this.renderer.shadowMap.autoUpdate;
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.setRenderTarget(target);
    this.renderer.render(this.scene, this.camera);
    this.renderer.setRenderTarget(was);
    this.renderer.shadowMap.autoUpdate = shadows;
    target.dispose();
    this.scene.remove(warm);
  }

  /** The sheets on what stands — its stand or desk — and the box no camera passes through. */
  private standOn(): void {
    const pads = this.pads.root;
    const anchors = this.drumKit.anchors;
    const guitar = this.guitar.model;
    const reader = this.guitar.reader(new THREE.Vector3());
    if (this.stand === 'guitar' && guitar && reader) {
      // The music stand's sheets face its reader (Front looks from the audience), and lie on
      // its desk turned level in Top.
      this.standSheets(guitar.anchors, { position: reader }, true);
      this.body = this.guitar.body();
    } else if (this.stand === 'kit' && anchors) {
      // The stand's sheets face the drummer on the throne (Front looks from the audience).
      this.standSheets(anchors, KIT_READER);
      this.body = this.drumKit.body();
    } else if (this.stand === 'touch' && this.touch.anchors) {
      // The stand's sheets beyond the instrument face the player, and lie on its desk in Top.
      const box = this.touch.body();
      const reader = new THREE.Vector3(0, 1.55, (box?.max.z ?? 0.4) + 0.45);
      this.standSheets(this.touch.anchors, { position: reader }, true);
      this.body = box;
    } else if (this.stand === 'pads' && pads) {
      this.standSheets(pads, padsShotPose('front', this.camera.aspect, this.topAnchor));
      this.body = new THREE.Box3().setFromObject(pads);
    } else if (this.piano) {
      this.standSheets(this.piano.root, frontPose(frontViewFor(this.piano.id), this.camera.aspect));
      this.body = caseBox(this.piano.root);
    }
  }

  /** The kit's song from the song on stage's plan (none: at rest), for the kit and the hands. */
  private planKit(): void {
    const loaded = this.song?.loaded ?? null;
    const from = [
      loaded?.handPlan.kit ?? null,
      loaded?.arrangement.bpm ?? 120,
      loaded?.arrangement.loopTicks ?? 0,
      this.leftHanded,
    ] as const;
    // The same plan at the same tempo, loop and hand: the song as it is.
    if (from.every((v, i) => v === this.kitFrom[i])) return;
    this.kitFrom = from;
    const song = kitSong(...from);
    this.drumKit.setSong(song);
    this.hands.setKitSong(song);
  }

  /**
   * The guitar's song from the song on stage's plan (none: at rest) for the guitar standing —
   * its strings, its pick and its dots — and the hands on it, held in the hand asked for
   * (TASK-374). Says whether that hand changed: what the camera frames changes with it.
   */
  private planGuitar(): boolean {
    const wanted = this.guitarWanted;
    if (!wanted) return false;
    const turned = this.guitar.leftHanded !== wanted.leftHanded;
    this.guitar.setLeftHanded(wanted.leftHanded);
    const loaded = this.song?.loaded ?? null;
    const from = [loaded, wanted.id, wanted.palmMute] as const;
    if (!from.every((v, i) => v === this.guitarFrom[i])) {
      this.guitarFrom = from;
      this.guitarSong = guitarSong(loaded, wanted.id, palmMuted(wanted.palmMute, loaded));
      this.guitar.setTuning(wanted.tuning);
    }
    if (this.guitar.model?.id !== wanted.id || !this.guitarSong) return turned;
    this.guitar.setSong(this.guitarSong);
    // ⚠ The neck as drawn — mirrored for a left-handed player, which the hands undo to pose.
    const neck = this.guitar.neckWorld(this.neckScratch);
    if (neck)
      this.hands.setGuitarSong(
        this.guitarSong,
        neck,
        this.guitar.wireNow.profile,
        wanted.leftHanded,
      );
    return turned;
  }

  /**
   * Settings → Fret wire (PRD FR-068): the electric's and the muted guitar's crown and metal.
   * At once, in the frame it is asked in, and nothing is sent: it changes how the neck looks,
   * never how it sounds.
   */
  setFretWire(choice: WireChoice | null): void {
    this.guitar.setWire(choice);
    this.planGuitar();
    this.invalidate();
  }

  /**
   * The parts the instrument plays, and Backing (PRD FR-063): with Backing off the parts it
   * does not play are silent, so their notes are never lit and their sheets are dimmed.
   */
  setPlays(plays: Plays | null): void {
    this.plays = plays;
    this.dimSheets();
    this.invalidate();
  }

  /** The sheets of the parts that do not sound, dimmed (the score and the drums never). */
  private dimSheets(): void {
    const a = this.song?.loaded.arrangement;
    const quiet = new Set<SheetKind>();
    const plays = this.plays;
    if (a && silencesOthers(plays))
      for (const part of a.parts) if (!plays.plays.includes(part.kind)) quiet.add(part.kind);
    this.sheets.setDimmed(quiet);
  }

  /** The theme's colours for the dots on a guitar's neck (`--fret-dot-*`). */
  setNeckColours(style: CSSStyleDeclaration): void {
    this.guitar.readColours(style);
    this.invalidate();
  }

  /** A guitar lesson's dots on the neck (TASK-314): each coming note, a shape, or the names. */
  setNeckGuide(guide: NeckGuide): void {
    this.guitar.setGuide(guide);
    this.invalidate();
  }

  /** What stands now, and which guitar (the test hooks). */
  get standing(): { stand: StandId; guitar: NeckId | null; muted: boolean } {
    return {
      stand: this.stand,
      guitar: this.stand === 'guitar' ? (this.guitar.model?.id ?? null) : null,
      muted: this.stand === 'guitar' && (this.guitarSong?.muted ?? false),
    };
  }

  /**
   * What the guitar's last frame did (the test hooks `fretting`, `stringCurve`, `neckDots`,
   * `fretWire`): its strings, its pick, its wire and dots, and both hands on it.
   */
  get guitarState(): (GuitarReport & { fretting: FretReport; picking: PickReport }) | null {
    if (this.stand !== 'guitar') return null;
    return { ...this.guitar.report, ...this.hands.guitarFrame };
  }

  /** String `s`'s curve as last drawn (mm along the neck: x, y, z each). */
  stringCurve(s: number): number[] {
    return this.guitar.curve(s);
  }

  /** Where string `s` at `fret` is on the canvas (CSS pixels from its top left): a click's place. */
  neckPoint(s: number, fret: number): { x: number; y: number } | null {
    if (this.stand !== 'guitar') return null;
    const at = this.guitar.neckPoint(s, fret, new THREE.Vector3());
    if (!at) return null;
    this.camera.updateMatrixWorld();
    at.project(this.camera);
    return { x: ((at.x + 1) / 2) * this.size.width, y: ((1 - at.y) / 2) * this.size.height };
  }

  /** The string and fret under a point of the canvas with a guitar standing (TASK-335), if any. */
  guitarAt(x: number, y: number): NeckHit | null {
    const wanted = this.guitarWanted;
    if (this.stand !== 'guitar' || !wanted) return null;
    const neck = this.guitar.neckWorld(this.neckScratch);
    if (!neck) return null;
    this.pointer.set((x / this.size.width) * 2 - 1, 1 - (y / this.size.height) * 2);
    this.raycaster.setFromCamera(this.pointer, this.camera);
    return guitarAt(this.raycaster, neck, NECKS[wanted.id], wanted.tuning);
  }

  /**
   * A note played on the guitar by hand (TASK-335): `hit` down at `now`, or let go. ⚠ Live
   * (Wavelyne's TASK-374), the same note comes back a moment later among the held keys
   * (`setHostPitches`): it is the mouse's, already on its string, never fretted a second time.
   */
  pluck(hit: NeckHit, down: boolean, now = performance.now()): void {
    if (down) this.mouseOnNeck.add(hit.pitch);
    else this.mouseOnNeck.delete(hit.pitch);
    if (down) {
      this.liveFrets.push({
        string: hit.string,
        fret: hit.fret,
        vel: MOUSE_VELOCITY,
        start: now,
        end: Infinity,
        name: keyName(hit.pitch),
      });
      this.lastFret = { string: hit.string, fret: hit.fret };
    } else {
      for (const live of this.liveFrets)
        if (live.string === hit.string && live.fret === hit.fret && live.end === Infinity)
          live.end = now;
    }
    this.playedFrets(now);
  }

  /** The notes played by hand, the long-gone let go, given to the guitar. */
  private playedFrets(now: number): void {
    this.liveFrets = this.liveFrets.filter(
      (live) => live.end === Infinity || now - live.end < 2000,
    );
    this.guitar.setLive(this.liveFrets);
    this.settleUntil = Math.max(this.settleUntil, now + SETTLE_MS);
    this.invalidate();
  }

  /** Each stick's tip and contact and the piece it last struck, and the beater (the test hook `kitSticks`). */
  kitSticks(): KitReport {
    return this.drumKit.report;
  }

  /** Whether the pad controller stands on stage. */
  /** The notes the layout gives the pads (for their colours), and the theme's `--pad-*` colours. */
  setPadNotes(notes: readonly number[], style: CSSStyleDeclaration): void {
    this.pads.setNotes(notes);
    this.pads.readColours(style);
    this.invalidate();
  }

  /** A finger-drumming lesson's guide on the pads (PRD FR-137, FR-143); `wrong` flash now. */
  setPadsGuide(guiding: PadsGuide, wrong: readonly number[] = [], now = performance.now()): void {
    this.pads.setGuide(guiding, wrong, now);
    // The take is the learner's to play: the hands rest at the pads.
    this.hands.setPadsResting(guiding.mode !== 'off');
    this.invalidate();
  }

  /** Each pad's light as last drawn, 0–1 (the test hook `padLights`). */
  padLights(): number[] {
    return [...this.pads.lights];
  }

  /** The pads held now by the mouse or a controller (`transport_get.livePads`). */
  setHostPads(pads: readonly number[], now = performance.now()): void {
    // ⛔ Called every poll: a frame only when a pad went down or up, and only on stage.
    if (this.pads.setHeld(pads, now) && this.stand === 'pads') this.invalidate();
  }

  /**
   * ⛔ The pad under a point of the canvas (CSS pixels from its top left) and the note it plays,
   * while the pad controller stands (Wavelyne's TASK-376: a press plays it, `liveKeys.ts`).
   */
  padAt(x: number, y: number): PadHit | null {
    if (this.stand !== 'pads') return null;
    this.pointer.set((x / this.size.width) * 2 - 1, 1 - (y / this.size.height) * 2);
    this.raycaster.setFromCamera(this.pointer, this.camera);
    const pad = this.pads.hit(this.raycaster);
    return pad === null ? null : { pad, note: this.pads.noteOf(pad) };
  }

  /** Where pad `pad`'s top's centre is on the canvas (CSS pixels): a click's place, the tests'. */
  padPoint(pad: number): { x: number; y: number } | null {
    if (this.stand !== 'pads') return null;
    const at = this.pads.top(pad, new THREE.Vector3());
    if (!at) return null;
    this.camera.updateMatrixWorld();
    at.project(this.camera);
    return { x: ((at.x + 1) / 2) * this.size.width, y: ((1 - at.y) / 2) * this.size.height };
  }

  /**
   * ⛔ A pad struck by the mouse (Wavelyne's TASK-376), down at `now` or let go: lit and pressed at
   * once, never waiting on the round trip — its note comes back among the held keys a moment
   * later and lights the same pad, which is already held.
   */
  pressPad(pad: number, down: boolean, now = performance.now()): void {
    if (down) this.mousePads.add(pad);
    else this.mousePads.delete(pad);
    this.heldPads(now);
  }

  /** The mouse's pads and the doors', held together. */
  private heldPads(now: number): void {
    this.setHostPads([...new Set([...this.mousePads, ...this.hostPads])], now);
  }

  /** Reduce motion: the pad lights keep their colours and drop their rise and fade. */
  setReducedMotion(on: boolean): void {
    this.reduced = on;
    this.invalidate();
  }

  /**
   * ⛔⛔ **Stand still** (TASK-385; PRD FR-104, § 8.10 — the fleet's WebKit rule: *nothing turns in
   * 3D forever*). Where the engine cannot be trusted to draw in 3D (`lib/paints3d.ts`: every
   * WebKit, which may be drawing on the processor and names every renderer "Apple GPU"), a playing
   * song keeps no frames coming: the stage draws a frame for each change — the music starting or
   * stopping, a seek or a scrub, a view, an instrument, a look — and each shows its moment
   * exactly, because what is drawn is a pure function of the clock (the charter).
   *
   * ⚠ What settles still settles — a key played live going down, a pad's light, a string ringing
   * out, Auto's two-second probe: a moment's frames, never the music's. `StageView` says why on
   * the stage, and sends the views as cuts (reduced motion's way).
   *
   * ⛔ And each change's last frame is drawn twice (`tick`'s echo): WebKit shows a WebGL frame only
   * once the next one is drawn, so a stage that draws one frame a change would show every change
   * one change late there.
   */
  setStill(on: boolean): void {
    this.still = on;
    this.invalidate();
  }

  /**
   * ⛔⛔ **The focus ring, drawn by the canvas itself** (TASK-385; PRD FR-104 — the fleet's WebKit
   * rule: *a focus ring the engine would paint off its element is drawn by the element's own
   * canvas*). The stage's section takes the focus, and the page rings it with an inset outline —
   * which WebKit paints UNDER this canvas: 0 of its 2,784 pixels, measured on 2026-10-31
   * (`lib/paints3d.ts`). So where the engine is WebKit, `StageView` hands the theme's focus colour
   * here while the keyboard's focus is on the stage, and every frame ends with it: 2 px inside the
   * edge, where the page's ring would be ([`RING_PX`]). `null`: none.
   */
  setFocusRing(colour: string | null): void {
    this.ring = colour === null ? null : new THREE.Color(colour);
    this.invalidate();
  }

  /**
   * FR-007's 600 ms crossfade: the stage as it is now, drawn once more and laid
   * over the canvas as a still, fades out over the piano that replaces it
   * (`stage.css`; Reduce motion makes it a cut).
   *
   * ⚠ Its class is Wavelyne's namespace, where Handscore's was `stage__crossfade`: it names
   * the still in the DOM, and `stage.css` styles it by where it stands, after the canvas.
   */
  private crossfade(): void {
    const parent = this.canvas.parentElement;
    const still = document.createElement('canvas');
    still.width = this.canvas.width;
    still.height = this.canvas.height;
    const context = still.getContext('2d');
    if (!parent || !context) return;
    // The drawing buffer is read in the same task it is drawn in.
    this.pipeline.render();
    context.drawImage(this.canvas, 0, 0);
    still.className = 'wavelyne-stage-crossfade';
    still.dataset.testid = 'stage-crossfade';
    parent.insertBefore(still, this.canvas.nextSibling);
    const gone = () => still.remove();
    still.addEventListener('transitionend', gone, { once: true });
    // Hidden, reduced or never transitioned: it goes all the same.
    window.setTimeout(gone, CROSSFADE_MS + 200);
    requestAnimationFrame(() => {
      still.style.opacity = '0';
    });
  }

  /** Settings → Key labels (FR-012). */
  setLabels(mode: KeyLabels): void {
    this.labels.setMode(mode);
    this.invalidate();
  }

  /** Settings → Quality (FR-013): a preset at once, or Auto's probe from High down. */
  setQuality(pref: QualityPref): void {
    this.qualityPref = pref;
    if (pref === 'auto') {
      this.probe.restart();
      this.applyQuality(this.probe.quality);
    } else this.applyQuality(pref);
    this.invalidate();
  }

  /** The preset the stage draws at now. */
  get currentQuality(): Quality | null {
    return this.quality;
  }

  /**
   * Whether Auto is still measuring: two seconds after an instrument stands (FR-013), never before.
   * ⛔ Wavelyne's TASK-377: any instrument — Handscore's waited for a piano, which always stood
   * first there; a drum track's or a guitar's stage here may never load one, and Auto then never
   * chose.
   */
  get probing(): boolean {
    return this.qualityPref === 'auto' && this.instrumentStood && !this.probe.done;
  }

  /** Whether an instrument — a piano, a guitar, the pads or the kit — has stood yet. */
  private instrumentStood = false;

  /**
   * An instrument stood: a new load on the GPU, so Auto measures again (FR-013) — ⛔ whatever
   * stood (Wavelyne's TASK-377), where Handscore measured again for a new piano alone.
   */
  private measureAgain(): void {
    this.instrumentStood = true;
    this.slow.reset();
    if (this.qualityPref === 'auto') this.setQuality('auto');
  }

  private applyQuality(quality: Quality): void {
    if (quality === this.quality) return;
    this.quality = quality;
    // ⛔ TASK-398E: the preset worn on the canvas, so the release window's probe can read what Auto
    // chose with the busiest song playing (the window has no test door until Phase MR).
    this.canvas.dataset.quality = quality;
    // Frames timed at another preset say nothing about this one.
    this.slow.reset();
    const preset = QUALITY[quality];
    const ratio = preset.pixelRatio(window.devicePixelRatio || 1);
    this.renderer.setPixelRatio(ratio);
    this.pipeline.setPixelRatio(ratio);
    this.pipeline.configure(preset.samples, preset.fxaa);
    const shadow = this.keyLight.shadow;
    if (shadow.mapSize.x !== preset.shadowMapSize) {
      shadowSize(shadow, preset.shadowMapSize);
      // The map is remade at its new size on the next frame.
      shadow.map?.dispose();
      shadow.map = null;
    }
    if (this.piano) setClearcoat(this.piano.root, preset.clearcoat);
    this.hands.setDetail(quality === 'high');
    // Nickel-silver's wear flats, at High alone (FR-068).
    this.guitar.setHigh(quality === 'high');
    // The sheets engraved again at the preset's resolution.
    if (preset.sheetPx !== this.sheetPx) {
      this.sheetPx = preset.sheetPx;
      this.rebuildSheets();
    }
    this.resize(this.size.width, this.size.height);
  }

  /**
   * A key played from the page: down at `now`, or let go. The key and its name
   * follow the note (FR-011, FR-012); the sound is the plugin's.
   */
  press(pitch: number, velocity: number, down: boolean, now = performance.now()): void {
    this.strike(this.mouseHeld, pitch, velocity, down, now);
  }

  /**
   * The arrangement the hands play (or none): its plan's notes, timed at its
   * tempo, drive the keys whenever `clock` says the song is playing. A song's
   * drop-outs (`[from, to]` ticks) lift both hands (PRD FR-117).
   */
  setSong(loaded: StageSong | null, dropOuts: [number, number][] = []): void {
    this.song = loaded
      ? {
          loaded,
          index: songIndex(loaded.handPlan, loaded.arrangement.bpm, loaded.arrangement),
        }
      : null;
    this.hands.setSong(loaded, this.song?.index, dropOuts);
    this.synthSong();
    this.planTouch();
    this.pads.setSong(
      loaded?.handPlan ?? null,
      loaded?.arrangement.bpm ?? 120,
      loaded?.arrangement.loopTicks ?? 0,
    );
    // The kit's plan (PRD FR-149), while the kit plays the drums; a guitar's song.
    this.planKit();
    this.planGuitar();
    this.dimSheets();
    this.invalidate();
  }

  /**
   * What engraves the sheets of the song on stage at a page height in pixels
   * (the page supplies it: it has the words and the colours).
   */
  setSheetBuilder(
    build: ((height: number) => Map<SheetKind, SheetView> | null) | null,
    key = '',
  ): void {
    // The same sheets (a mute, a knob, a lock): nothing on the paper changed.
    if (build && this.sheetBuilder && key && key === this.sheetKey) return;
    this.sheetBuilder = build;
    this.sheetKey = key;
    this.rebuildSheets();
  }

  /** What the sheets on the desk were engraved from (`setSheetBuilder`'s key). */
  private sheetKey = '';

  /** How long the last song's sheets took to engrave and stand on the desk (ms). */
  sheetBuildMs = 0;

  /** Engrave the sheets again (a new song, theme, language or resolution). */
  rebuildSheets(): void {
    const height = this.sheetPx || 1024;
    const started = performance.now();
    this.sheets.set(this.sheetBuilder ? this.sheetBuilder(height) : null);
    this.dimSheets();
    // The magic moment's budget (TASK-059): every sheet engraved and on the desk.
    this.sheetBuildMs = performance.now() - started;
    this.invalidate();
  }

  /** The note ids lit on `kind`'s sheet now (the test hook, PRD FR-027). */
  sheetHighlighted(kind: SheetKind): number[] {
    return this.sheets.highlighted(kind);
  }

  /** For the tests: the page each band of `kind`'s sheet shows now, top to bottom (FR-116). */
  sheetPages(kind: SheetKind): number[] {
    return this.sheets.pages(kind);
  }

  /**
   * How long half a page takes to turn (PRD FR-116): the motion setting's pace,
   * a cut at Reduce.
   */
  setPageTurn(ms: number): void {
    this.sheets.setTurnMs(ms);
  }

  /** For the tests: the syllables lit on `kind`'s sheet now. */
  sheetLitWords(kind: SheetKind): string[] {
    return this.sheets.litWords(kind);
  }

  /** For the tests: the sheets on the desk, left to right. */
  sheetKinds(): SheetKind[] {
    return this.sheets.kinds();
  }

  /**
   * ⛔⛔ **What the stand and its reader show: the notes the engine plays** (step 4, the owner's
   * "Follow the played notes", 2026-12-06; Avid US 7,790,975 B2) — underlined, at the score
   * position of the last one started (the next page once it is its page's last); never the
   * clock's tick. The hands still play from the clock: they are not a score.
   */
  private played(): { tick: number; sounding: Set<number> } | null {
    const song = this.song;
    if (!song) return null;
    if (this.clock?.running === true) this.heard.ask();
    else this.heard.hush();
    let tagged = this.tagged;
    if (tagged === null || tagged.song !== song.loaded || tagged.plays !== this.plays) {
      const notes = stageTagged(song.loaded.arrangement, song.loaded.tags ?? [], this.plays);
      tagged = {
        song: song.loaded,
        plays: this.plays,
        notes,
        view: null,
        ends: new Map<number, number>(),
      };
      this.tagged = tagged;
      this.lastPlayed = null;
    }
    const played = playedOn(
      tagged.notes,
      this.heard.now.playing,
      this.heard.started(),
      this.lastPlayed,
      () => true,
    );
    this.lastPlayed = played.last;
    const first = this.sheets.kinds()[0];
    const view = first === undefined ? null : this.sheets.view(first);
    if (view !== tagged.view) {
      tagged.view = view;
      tagged.ends = view ? pageEnds(tagged.notes, view.engraved) : new Map<number, number>();
    }
    const tick = view ? standAt(view.engraved, tagged.ends, played.last) : (played.last?.tick ?? 0);
    return { tick, sounding: played.sounding };
  }

  /**
   * Read sheet `kind` up close in the sheet reader (PRD FR-029, TASK-378), or stop (`null`):
   * `draw` is given every frame's tick and sounding notes — the paper on the desk's — while
   * the stage under the reader is neither drawn nor timed. The camera does not move. A sheet
   * not on the desk is not read.
   */
  setReader(kind: SheetKind | null, draw?: ReaderDraw): void {
    this.reading = kind !== null && draw && this.sheets.view(kind) ? { kind, draw } : null;
    this.invalidate();
  }

  /** Sheet `kind` as the desk has it engraved and lit: what the sheet reader reads from. */
  sheetView(kind: SheetKind): SheetView | null {
    return this.sheets.view(kind);
  }

  /** The sheet under a point of the canvas (CSS pixels from its top left), if any. */
  sheetAt(x: number, y: number): SheetKind | null {
    this.pointer.set((x / this.size.width) * 2 - 1, 1 - (y / this.size.height) * 2);
    this.raycaster.setFromCamera(this.pointer, this.camera);
    return this.sheets.hit(this.raycaster);
  }

  /** For the tests: where sheet `kind`'s middle is, in CSS pixels from the canvas's top left. */
  sheetPoint(kind: SheetKind): { x: number; y: number } | null {
    const mesh = this.sheets.mesh(kind);
    if (!mesh) return null;
    const at = mesh.localToWorld(new THREE.Vector3(0, SHEET_H / 2, 0)).project(this.camera);
    return { x: ((at.x + 1) / 2) * this.size.width, y: ((1 - at.y) / 2) * this.size.height };
  }

  /** For the tests: the sheet being read up close, and where the camera is (it stays put). */
  get focusState(): { sheet: SheetKind | null; camera: number[] } {
    return {
      sheet: this.reading?.kind ?? null,
      camera: this.camera.position.toArray(),
    };
  }

  /**
   * Shot `shot` framed for the stage as it is: worked out once for each piano, window shape,
   * lid and mirror (Top's framing is a search), read every frame. Never changed by a reader.
   */
  private shotPose(shot: Shot): CameraPose {
    // A hand shot: framed around its hand where it is now (a fresh pose each time, never kept);
    // a stand without it, or a hand not yet placed, is seen from the Front.
    if (isHandShot(shot)) {
      const framing = handFraming(this.stand, shot);
      if (!framing || !this.follow.ready) return this.shotPose('front');
      return handShotPose(
        this.shotPose(framing.from),
        framing,
        this.follow.value,
        this.camera.aspect,
      );
    }
    const kit = this.stand === 'kit';
    const pads = this.stand === 'pads';
    const guitar = this.stand === 'guitar' ? this.guitar.model : null;
    // ⛔ The instrument and where its hands reach (TASK-950), not its box alone.
    const touch = this.stand === 'touch' ? this.touch.framed() : null;
    const count = this.sheets.count;
    // ⛔ A left-handed player's picking hand is at their left: Side looks from there (TASK-374).
    const lefty = guitar !== null && this.guitar.leftHanded;
    const piano = guitar
      ? `guitar ${guitar.id} ${count} ${lefty}`
      : touch
        ? `touch ${this.touch.current?.id}`
        : kit
          ? `kit ${this.leftHanded}`
          : pads
            ? 'pads'
            : (this.piano?.id ?? 'grand');
    const a = this.topAnchor;
    const key = `${shot} ${piano} ${this.camera.aspect} ${a.x} ${a.y} ${a.z} ${this.mirror}`;
    const known = this.shots.get(key);
    if (known) return known;
    const frame = guitar ? this.guitar.frame(count) : null;
    const pose = frame
      ? guitarShotPose(shot, this.camera.aspect, frame, this.mirror !== lefty, guitar?.id)
      : touch
        ? touchShotPose(shot, this.camera.aspect, touch, this.mirror)
        : kit
          ? kitShotPose(shot, this.camera.aspect, this.topAnchor, this.mirror, this.leftHanded)
          : pads
            ? padsShotPose(shot, this.camera.aspect, this.topAnchor, this.mirror)
            : shotPose(
                shot,
                this.piano?.id ?? 'grand',
                this.camera.aspect,
                this.topAnchor,
                this.mirror,
                // ⛔ TASK-387E: the piano's face, so a short stage still shows all of it.
                this.piano ? pianoFace(this.piano.root) : null,
              );
    if (this.shots.size > 32) this.shots.clear();
    this.shots.set(key, pose);
    return pose;
  }

  /** The shots worked out so far (`shotPose`). */
  private readonly shots = new Map<string, CameraPose>();

  /**
   * Where hand shot `shot` looks now (TASK-380): the hand's palm — a piano's along the keys only,
   * at the keys' front, so the camera neither bobs as the hand lifts nor leans as it reaches; both
   * hands' middle at the pads and the kit; the feet between their pedals. `false` where the stand
   * has no such shot, or nothing to follow yet.
   */
  private handTarget(shot: HandShot, out: THREE.Vector3): boolean {
    const stand = this.stand;
    if (!handFraming(stand, shot)) return false;
    switch (shot) {
      case 'leftHand':
      case 'rightHand':
        if (!this.hands.centre(shot === 'leftHand' ? 'left' : 'right', out)) return false;
        out.y = KEYTOP_HEIGHT - HAND_SHOT_DROP;
        out.z = HAND_SHOT_Z;
        return true;
      case 'frettingHand':
        return this.hands.centre('left', out);
      case 'pickingHand':
        // Between the palm and the fingertips: the strings it plays.
        if (!this.hands.centre('right', out) || !this.hands.fingertip('right', this.otherHand))
          return false;
        out.add(this.otherHand).multiplyScalar(0.5);
        return true;
      case 'hands':
        if (!this.hands.centre('left', out) || !this.hands.centre('right', this.otherHand))
          return false;
        out.add(this.otherHand).multiplyScalar(0.5);
        return true;
      case 'feet':
        return this.drumKit.feet(out);
    }
  }

  /** The view: Front, Top or Side. */
  get view(): Shot {
    return this.rig.shot;
  }

  /**
   * Go to `shot` (PRD FR-030): the camera glides there over the motion
   * setting's length — or cuts, at Reduce — while the piano opens or closes and
   * the sheets move, and the song, the keys, the hands and the highlights go
   * on untouched. A sheet up close is let go first; a move under way turns
   * from where it is.
   */
  setView(shot: Shot, motion: Motion = 'normal', now = performance.now()): void {
    // A hand shot starts on its hand where it is now; the hands are posed even if hidden.
    this.follow.reset();
    if (isHandShot(shot) && this.handTarget(shot, this.handAim)) this.follow.snap(this.handAim);
    this.hands.setFollowed(isHandShot(shot));
    this.rig.go(shot, this.camera, this.rig.target(now), now, VIEW_MS[motion]);
    // A cut (Reduce, a reopened project) arrives at once, never seen moving: Auto measures the
    // new view here instead of on arrival (PRD § 7).
    if (VIEW_MS[motion] === 0) this.recheck();
    this.invalidate();
  }

  /** Auto measures the view again from where it is, down — and says so if it must go lower. */
  private recheck(): void {
    if (this.qualityPref !== 'auto' || !this.quality) return;
    this.probe.recheck(this.quality);
    this.recheckFrom = this.quality;
  }

  /** The preset a view's measuring set off from (`recheck`), until it has chosen. */
  private recheckFrom: Quality | null = null;

  /** Settings → Side from the bass end. */
  setMirror(on: boolean): void {
    if (on === this.mirror) return;
    this.mirror = on;
    if (this.rig.shot === 'side') this.rig.jump('side');
    this.invalidate();
  }

  /**
   * For the tests: the view's shot, whether it is still moving, the stage's lay
   * and fan, and which end of the keyboard the camera is on (Side's mirror).
   */
  get viewState(): {
    shot: Shot;
    moving: boolean;
    lay: number;
    fan: number;
    end: 'treble' | 'bass';
  } {
    return {
      shot: this.rig.shot,
      moving: this.rig.moving,
      ...this.rig.dressingAt(performance.now()),
      end: this.camera.position.x < 0 ? 'bass' : 'treble',
    };
  }

  /**
   * For the tests: in a hand shot (TASK-380), where the hand is now and where the camera looks —
   * the followed point — and where the camera stands; `null`s in any other view.
   */
  get handShotState(): {
    shot: Shot;
    hand: number[] | null;
    aim: number[] | null;
    camera: number[];
  } {
    const shot = this.rig.shot;
    const at = new THREE.Vector3();
    const hand = isHandShot(shot) && this.handTarget(shot, at) ? at.toArray() : null;
    return {
      shot,
      hand,
      aim: hand && this.follow.ready ? this.follow.value.toArray() : null,
      camera: this.camera.position.toArray(),
    };
  }

  /** Settings → Skin tone. */
  setTone(tone: Tone): void {
    this.hands.setTone(tone);
    this.invalidate();
  }

  /** Settings → Hands visible (hidden too while the GPU spike shows its own). */
  setHandsVisible(on: boolean): void {
    this.handsWanted = on;
    this.hands.setVisible(on && this.spikeHands === null);
    this.guitar.setHandsShown(on && this.spikeHands === null);
    this.invalidate();
  }

  /** Settings → Finger numbers (FR-019). */
  setFingerNumbers(on: boolean): void {
    this.hands.numbers.setVisible(on);
    this.invalidate();
  }

  /** Lesson mode's next keys (Wait, PRD FR-096): lit until played. */
  setLit(pitches: readonly number[]): void {
    // The same keys again draw nothing new.
    if (pitches.length === this.lit.size && pitches.every((p) => this.lit.has(p))) return;
    this.lit = new Set(pitches);
    this.invalidate();
  }

  /** The keys lit for the learner (`setLit`). */
  private lit = new Set<number>();

  /** How much of each key's name shows (FR-098: the names fade as the learner comes on), 0–1. */
  setLabelFade(fade: number): void {
    this.labelFade = Math.min(1, Math.max(0, fade));
    this.invalidate();
  }

  private labelFade = 1;

  /** Each model key's parent frame in the piano's, so its name rides it (`placeKeys`). */
  private keyFrames: THREE.Matrix4[] = [];

  /** Settings → Tint pressed keys (FR-019). */
  setTint(on: boolean): void {
    this.tint = on;
    if (!on) this.untint();
    this.invalidate();
  }

  /** The parts' colours in this theme (`--part-*`), for the tinted keys. */
  setPartColours(colours: Partial<Record<PartKind, string>>): void {
    for (const [part, css] of Object.entries(colours) as [PartKind, string][]) {
      if (!css) continue;
      const colour = this.partColours.get(part);
      if (colour) colour.set(css);
      else this.partColours.set(part, new THREE.Color(css));
    }
    this.invalidate();
  }

  /** Every key's own material back. */
  private untint(): void {
    for (const { mesh, own, mine } of this.tinted.values()) {
      mesh.material = own;
      mine.dispose();
    }
    this.tinted.clear();
  }

  /** Key `pitch` of the piano on stage, `press` down, in `part`'s colour — or its own. */
  private tintKey(pitch: number, part: PartKind | null, press: number): void {
    const node = this.piano?.keys.get(pitch);
    const mesh = node && ((node as THREE.Mesh).isMesh ? (node as THREE.Mesh) : null);
    if (!mesh) return;
    let entry = this.tinted.get(pitch);
    if (!entry) {
      if (!part || press <= 0) return;
      const own = mesh.material as THREE.Material;
      const mine = (own as THREE.MeshStandardMaterial).clone();
      entry = { mesh, own, mine };
      mesh.material = mine;
      this.tinted.set(pitch, entry);
    }
    const colour = part ? this.partColours.get(part) : null;
    if (colour) entry.mine.emissive.copy(colour).multiplyScalar(0.55 * press);
    else entry.mine.emissive.setRGB(0, 0, 0);
  }

  /**
   * The clock the song is drawn by (⛔ in Wavelyne, `StageView` hands it
   * `scoreClock`, which Wavelyne's own transport feeds: `score/state/transport.ts`):
   * set once. The stage redraws when the clock says what it shows has
   * changed — never on a report that changes nothing (a paused stage draws
   * no frame).
   */
  setClock(clock: VisualClock | null): void {
    if (clock === this.clock) return;
    this.clock?.onChange(null);
    this.clock = clock;
    clock?.onChange(() => this.invalidate());
    this.invalidate();
  }

  /** The preview the transport asked for last, drawn by the next frame. */
  private preview: { ms: number; canvas: HTMLCanvasElement } | null = null;

  /**
   * Where the song is now (ms on its own clock) — playing, or paused where the
   * transport left it (owner instruction 57: a paused moment shows its keys
   * down) — or `null` with no song.
   *
   * ⛔ In Wavelyne, the transport's tick on the song's clock, looped or not
   * (TASK-372, `time.ts`): Handscore's read the clock only while it looped, and
   * at the tempo at the playhead.
   */
  private songTime(now: number): number | null {
    return songMsAt(this.song?.loaded ?? null, this.clock, now);
  }

  /**
   * ⛔ The stage at `tick` of the song, drawn small into `canvas` — the
   * arrangement ruler's hover preview (TASK-372), on the clock the song's notes
   * are timed by ([`msAt`]).
   */
  previewTick(tick: number, canvas: HTMLCanvasElement): void {
    if (this.song) this.requestPreview(msAt(this.song.loaded, tick), canvas);
  }

  /**
   * Ask for the stage at moment `ms` of the song, drawn small into `canvas`
   * — the transport's preview window (owner instruction 57). The next frame
   * draws that moment first, copies it, then draws its own over it: the
   * window never shows the preview's moment, a frame renders at most once
   * more, and only the latest moment asked for is drawn.
   */
  requestPreview(ms: number, canvas: HTMLCanvasElement): void {
    this.preview = { ms, canvas };
    this.invalidate();
  }

  /** Draw the moment the transport asked for into its window. */
  private drawPreview(now: number): void {
    const asked = this.preview;
    this.preview = null;
    const context = asked?.canvas.getContext('2d');
    if (!asked || !context || !this.song || this.canvas.width === 0) return;
    // The window's shape, at the preview's width.
    const { canvas, ms } = asked;
    const height = Math.max(1, Math.round((canvas.width * this.canvas.height) / this.canvas.width));
    if (canvas.height !== height) canvas.height = height;
    // The hands' pose and the keys are pure functions of the song's time — and the kit's.
    this.placeKeys(now, ms);
    // ⛔ The mallets before the hands that hold them (Phase M14.2).
    if (this.stand === 'touch') this.touch.update(ms);
    this.hands.update(ms);
    if (this.stand === 'kit') this.drumKit.update(ms, this.reduced);
    if (this.stand === 'guitar') this.guitar.update(ms, now, this.reduced);
    this.pipeline.render();
    context.drawImage(this.canvas, 0, 0, canvas.width, canvas.height);
  }

  /** For the tests: whether the hands stand and show, and what their last frame did. */
  get handsState(): {
    ready: boolean;
    visible: boolean;
    numbers: boolean;
    frame: FrameReport;
    pads: PadsReport;
  } {
    return {
      ready: this.hands.ready,
      visible: this.hands.group.visible,
      numbers: this.hands.numbers.visible,
      frame: this.hands.lastFrame,
      pads: this.hands.lastPads,
    };
  }

  /**
   * For the tests: look straight down on the hands, centred over `x` (or back
   * to the front view, `null`) — so the hands are judged from above before
   * the overhead view exists (owner instruction 30).
   */
  overhead(x: number | null): void {
    this.manual = x !== null;
    if (x === null) {
      this.rig.apply(this.camera, performance.now());
    } else {
      this.camera.up.set(0, 0, -1);
      this.camera.fov = 40;
      this.camera.position.set(x, KEYTOP_HEIGHT + 0.5, -0.02);
      this.camera.lookAt(x, KEYTOP_HEIGHT, -0.03);
      this.camera.updateProjectionMatrix();
    }
    this.invalidate();
  }

  /** The keys the host holds now (`transport_get.livePitches`): new ones go down, gone ones come up. */
  setHostPitches(pitches: readonly number[], now = performance.now()): void {
    // ⛔ Wavelyne's TASK-376: with the pads standing, a held note lights every pad that plays it.
    if (this.stand === 'pads') {
      this.hostPads = this.pads.padsOf(pitches);
      this.heldPads(now);
      return;
    }
    if (this.stand === 'guitar') this.hostOnGuitar(pitches, now);
    if (pitches.length === 0 && this.hostHeld.size === 0) return;
    const wanted = new Set(pitches);
    for (const pitch of [...this.hostHeld]) {
      if (!wanted.has(pitch)) this.strike(this.hostHeld, pitch, 0, false, now);
    }
    for (const pitch of wanted) this.strike(this.hostHeld, pitch, MOUSE_VELOCITY, true, now);
  }

  /** A MIDI key on the guitar (TASK-335): the nearest string and fret that plays it, held with it. */
  private hostOnGuitar(pitches: readonly number[], now: number): void {
    const wanted = this.guitarWanted;
    if (!wanted || (pitches.length === 0 && this.hostFrets.size === 0)) return;
    const held = new Set(pitches);
    let changed = false;
    for (const [pitch, live] of [...this.hostFrets]) {
      if (held.has(pitch)) continue;
      live.end = now;
      this.hostFrets.delete(pitch);
      changed = true;
    }
    for (const pitch of held) {
      if (this.hostFrets.has(pitch) || this.mouseOnNeck.has(pitch)) continue;
      const place = nearestFret(pitch, wanted.tuning, wanted.frets, this.lastFret);
      if (!place) continue;
      const live: LiveFret = {
        ...place,
        vel: MOUSE_VELOCITY,
        start: now,
        end: Infinity,
        name: keyName(pitch),
      };
      this.hostFrets.set(pitch, live);
      this.liveFrets.push(live);
      this.lastFret = place;
      changed = true;
    }
    if (changed) this.playedFrets(now);
  }

  private strike(by: Set<number>, pitch: number, velocity: number, down: boolean, now: number) {
    if (down === by.has(pitch)) return;
    if (down) {
      // Already down for the other (the mouse and the host on one key): no new strike.
      const struck = this.mouseHeld.has(pitch) || this.hostHeld.has(pitch);
      by.add(pitch);
      if (!struck) this.live.add({ pitch, start: now, end: Infinity, velocity });
    } else {
      by.delete(pitch);
      // Still held by the other (the mouse and the host on one key): it stays down.
      if (!this.mouseHeld.has(pitch) && !this.hostHeld.has(pitch)) this.live.release(pitch, now);
    }
    this.settleUntil = Math.max(this.settleUntil, now + SETTLE_MS);
    this.invalidate();
  }

  /** The key under a point of the canvas (CSS pixels from its top left), if any. */
  keyAt(x: number, y: number): number | null {
    // ⛔ Only while the piano stands (R1-1, the M3 review): with a guitar there are no keys to play
    // — the strings are (`guitarAt`) — and with the pads or the kit, their own. ⚠ Not "not a
    // guitar": three's raycaster ignores `visible`, and the hidden piano's keys sit in the pads'
    // frame — a press off a pad played a key nobody could see on the armed drum track.
    if (this.stand !== 'piano') return null;
    this.pointer.set((x / this.size.width) * 2 - 1, 1 - (y / this.size.height) * 2);
    this.raycaster.setFromCamera(this.pointer, this.camera);
    if (this.piano) {
      const hit = this.raycaster.intersectObjects(this.pianoKeys, true)[0];
      return hit ? pitchOf(hit.object) : null;
    }
    const hit = this.raycaster.intersectObjects([this.whites, this.blacks], false)[0];
    if (!hit || hit.instanceId === undefined) return null;
    return (hit.object === this.blacks ? this.blackPitches : this.whitePitches)[hit.instanceId]!;
  }

  /** Where a reader clicks key `pitch`: a point on its top, in CSS pixels from the canvas's top left. */
  keyPoint(pitch: number): { x: number; y: number } | null {
    const key = this.keys.find((k) => k.pitch === pitch);
    if (!key) return null;
    const top = key.black ? BLACK_RISE : 0;
    const front = key.black ? BLACK_FRONT_Z : 0;
    const node = this.piano?.keys.get(pitch);
    const point = node
      ? node.localToWorld(new THREE.Vector3(0, top, PIVOT_DEPTH + front - 0.02))
      : new THREE.Vector3(key.x, KEYTOP_HEIGHT + top, front - 0.02);
    this.camera.updateMatrixWorld();
    point.project(this.camera);
    return {
      x: ((point.x + 1) / 2) * this.size.width,
      y: ((1 - point.y) / 2) * this.size.height,
    };
  }

  /** What a reader sees of `pitch`'s name now (0–1): the test hook FR-012 names. */
  labelOpacity(pitch: number): number {
    return this.labels.opacity(pitch);
  }

  /** The GPU spike on or off: two hands play, and the keys under them go down. */
  setSpike(on: boolean): void {
    if (on && !this.spikeHands) {
      this.spikeHands = [
        buildHand('left', this.handMaterial),
        buildHand('right', this.handMaterial),
      ];
      for (const hand of this.spikeHands) this.scene.add(hand.mesh);
    } else if (!on && this.spikeHands) {
      for (const hand of this.spikeHands) {
        this.scene.remove(hand.mesh);
        hand.mesh.geometry.dispose();
        hand.mesh.skeleton.dispose();
      }
      this.spikeHands = null;
      this.placeKeys(performance.now());
    }
    this.hands.setVisible(this.handsWanted && !this.spikeHands);
    this.times.length = 0;
    this.gpuTimes.length = 0;
    if (!on) this.gpu?.discard();
    this.last = performance.now();
    this.invalidate();
  }

  get spike(): boolean {
    return this.spikeHands !== null;
  }

  /** The kept frames' timing, and what the last frame drew. */
  stats(): FrameStats {
    return {
      frames: this.times.length,
      p50: percentile(this.times, 0.5),
      p95: percentile(this.times, 0.95),
      gpu: this.gpuTimes.length > 0 ? percentile(this.gpuTimes, 0.5) : null,
      ...this.drawn,
      tick: this.tickTimes.length > 0 ? percentile(this.tickTimes, 0.95) : null,
    };
  }

  /** Keep each frame's timing from now (or stop): the app leg's frame benchmark (TASK-375). */
  measureFrames(on: boolean): void {
    this.measuring = on;
    this.times.length = 0;
    this.tickTimes.length = 0;
  }

  start(): void {
    if (this.running) return;
    this.running = true;
    this.last = performance.now();
    this.invalidate();
  }

  private pause(): void {
    cancelFrame(this.frame);
    this.running = false;
    this.scheduled = false;
  }

  /**
   * Draw again at the next frame. The stage draws only when something has
   * changed — a still keyboard costs the host nothing between frames — and
   * every frame while something moves: a key, a name, the spike, Auto's probe.
   */
  private invalidate(): void {
    // Something changed: the frame asked for is new, never only the last again (TASK-385).
    this.echo = false;
    if (this.running && !this.scheduled) {
      this.scheduled = true;
      this.frame = requestFrame(this.tick);
    }
  }

  private resume(): void {
    this.start();
  }

  dispose(): void {
    this.disposed = true;
    this.clock?.onChange(null);
    this.pause();
    document.removeEventListener('visibilitychange', this.onVisibility);
    this.canvas.removeEventListener('webglcontextrestored', this.onRestored);
    this.setSpike(false);
    this.untint();
    this.hands.dispose();
    this.guitar.dispose();
    this.synthPanel?.dispose();
    this.sheets.dispose();
    this.handMaterial.dispose();
    for (const mesh of [this.whites, this.blacks, this.keySlip]) {
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
    this.labels.dispose();
    if (this.piano) this.scene.remove(this.piano.root);
    this.floor.geometry.dispose();
    (this.floor.material as THREE.Material).dispose();
    this.builtRoom?.dispose();
    for (const studio of this.studios.values()) studio.dispose();
    this.pmrem?.dispose();
    // ⛔⛔ R1-2 (the M3 review): what outlives this stage — the cached models every stage's copies
    // share, the studio files — let go in its renderer before the renderer goes, and what is left
    // of its scene with them. three's renderer listens on everything it uploads, so the caches
    // held every old renderer (and its context) alive.
    for (const model of sharedModels()) letGo(model);
    letGo(this.scene);
    for (const file of this.files) file.dispose();
    this.pipeline.dispose();
    this.renderer.dispose();
    // ⛔ …and the context itself given back at once, not when the collector finds it: a panel
    // opened and closed made a new one each time, and Chromium keeps 16 before it drops the oldest.
    this.renderer.forceContextLoss();
  }

  private readonly tick = (now: number) => {
    this.scheduled = false;
    // ⛔ TASK-385: whether this frame only draws the last one again (`echo`).
    const echoing = this.echo;
    this.echo = false;
    if (!this.running) return;
    const began = performance.now();
    const elapsed = now - this.last;
    // Under the sheet reader (TASK-378) the stage is neither posed, drawn nor timed: only the
    // reader's moment and its notes lit — the scene catches up from the clock once it closes.
    if (this.reading) {
      this.last = now;
      const shown = this.played();
      if (shown) this.reading.draw(shown.tick, shown.sounding, now);
      this.idle = this.clock?.running !== true;
      if (!this.idle) this.invalidate();
      return;
    }
    if (this.spikeHands && this.times.push(elapsed) > KEPT_FRAMES) this.times.shift();
    // A hand shot's point after its hand (TASK-380), from the hands as last posed: a glide, or at
    // Reduce motion a jump once the hand has gone a third of the frame.
    const shot = this.rig.shot;
    let following = false;
    if (isHandShot(shot) && this.handTarget(shot, this.handAim)) {
      const width = handFraming(this.stand, shot)?.width ?? 0;
      following = this.follow.follow(this.handAim, elapsed, this.reduced ? width / 3 : undefined);
    }
    // The view (FR-030): the camera in its shot or on its way, the piano and
    // the paper in step — never the song.
    const viewing = !this.manual && this.rig.apply(this.camera, now);
    const { lay, fan } = this.rig.dressingAt(now);
    this.dressing?.apply(lay);
    // The pad controller's stand lies down for Top, where the sheets lie on the table — and the
    // kit's music stand's desk, where they lie on the rug beyond the kick.
    const desk = this.pads.desk;
    if (desk) desk.visible = this.stand !== 'pads' || lay < 0.5;
    const kitDesk = this.drumKit.desk;
    if (kitDesk) kitDesk.visible = this.stand !== 'kit' || lay < 0.5;
    // A guitar's music stand turns its desk level for Top: the tray its sheets lie on.
    if (this.stand === 'guitar') this.guitar.setDeskLevel(trayLevel(lay));
    // Its Side looks from the player's right: the stand's sheets turn toward their left edges.
    this.sheets.pose(lay, fan, this.stand === 'guitar' ? !this.mirror : this.mirror);
    if (this.preview) this.drawPreview(now);
    const songAt = this.songTime(now);
    // Only a playing song or a moving camera keeps the frames coming: a
    // paused song is one moment — drawn, then left alone. ⛔ And a still stage's
    // song none (TASK-385, `setStill`).
    let moving =
      viewing ||
      following ||
      now < this.settleUntil ||
      (this.stand === 'pads' && now < this.pads.litUntil) ||
      (songAt !== null && this.clock?.running === true && !this.still);
    // Every frame places the keys where the clock says: a frame however late,
    // or mid-fade, never leaves a key half-way (TASK-027's slow-frame bug).
    this.placeKeys(now, songAt);
    // ⛔ The mallets before the hands that hold them (Phase M14.2).
    if (this.stand === 'touch') this.touch.update(songAt);
    // The hands: the song where its clock is — paused or stopped too — or at
    // rest with no song.
    this.hands.update(songAt ?? 0);
    // The pads lit by the song's hits and the live ones (PRD FR-137); the kit played (FR-150).
    if (this.stand === 'pads') this.pads.update(songAt, now, this.reduced);
    if (this.stand === 'kit') this.drumKit.update(songAt, this.reduced);
    // The guitar's strings, its pick and its dots (PRD FR-065); its hand-played strings ring on.
    if (this.stand === 'guitar' && this.guitar.update(songAt, now, this.reduced) > now)
      moving = true;
    // ⛔⛔ The sheets: each note head underlined while the engine plays it, the page at the last
    // note played (step 4) — never the clock's tick, which the hands alone read.
    const shown = this.played();
    if (shown) this.sheets.update(shown.tick, shown.sounding, now);
    if (this.spikeHands) for (const hand of this.spikeHands) pose(hand, now / 1000);
    else if (!moving && !this.live.empty && this.mouseHeld.size === 0 && this.hostHeld.size === 0) {
      // Nothing held and everything settled: the record of past notes is let go.
      this.live = new NoteIndex();
    }
    // A view arrived: Auto measures it again, from where it is down (PRD § 7).
    if (this.wasViewing && !viewing) this.recheck();
    this.wasViewing = viewing;
    // After the loop has sat idle, `elapsed` spans the pause, not a frame: it times nothing.
    const timed = !this.idle;
    if (this.probing) {
      if (timed) this.applyQuality(this.probe.frame(elapsed));
      // A view measured lower than it set off at: said, as the watch's lowering is (PRD § 12).
      const from = this.recheckFrom;
      if (from && this.probe.done) {
        this.recheckFrom = null;
        if (this.quality && STEPS.indexOf(this.quality) > STEPS.indexOf(from))
          this.onQualityLowered?.();
      }
    } else if (timed && this.qualityPref === 'auto' && moving && this.slow.frame(elapsed))
      this.lower();
    if (!moving) this.slow.reset();
    this.last = now;
    this.draw();
    if (this.measuring && timed) {
      if (!this.spikeHands && this.times.push(elapsed) > KEPT_FRAMES) this.times.shift();
      if (this.tickTimes.push(performance.now() - began) > KEPT_FRAMES) this.tickTimes.shift();
    }
    if (!this.firstDrawn) {
      this.firstDrawn = true;
      performance.mark('handscore:first-stage-frame');
    }
    // A page half-way through its turn turns on, the song paused or not (FR-116).
    const more = this.spikeHands !== null || moving || this.probing || this.sheets.turning;
    this.idle = !more;
    if (more) this.invalidate();
    else if (this.still && !echoing) {
      // ⛔ TASK-385: a still stage's last frame, drawn once more — WebKit shows a WebGL frame only
      // once the next one is drawn (Playwright's WebKit, 2026-10-31: a single frame was never
      // shown, through idle frames and page changes alike; two were, exactly). Without it a still
      // stage would show each change's moment one change late, and its ring after the focus left.
      this.invalidate();
      this.echo = true;
    }
  };

  /**
   * ⛔ The frame asked for is a still stage's last one again, for WebKit to show (`tick`) — until
   * anything else asks for a frame (`invalidate`), whose own last frame is then drawn again.
   */
  private echo = false;

  /** The last frame asked for no next one: the loop sat still until something woke it. */
  private idle = true;

  /** One frame drawn — timed by the GPU and counted while the readout is up. */
  private draw(): void {
    const { info } = this.renderer;
    info.reset();
    // The GPU's own time, only while the readout is up (the spike).
    const gpu = this.spikeHands ? this.gpu : null;
    gpu?.begin();
    this.pipeline.render();
    this.drawRing();
    if (gpu) {
      gpu.end();
      for (const ms of gpu.read()) if (this.gpuTimes.push(ms) > KEPT_FRAMES) this.gpuTimes.shift();
    }
    this.drawn.calls = info.render.calls;
    this.drawn.triangles = info.render.triangles;
  }

  /**
   * ⛔ The focus ring over the frame just drawn (`setFocusRing`): four strips cleared in its colour
   * on the screen's own frame — a clear, so nothing in the scene, its tone mapping or its
   * antialiasing touches it, and the colour is the theme's exactly. ⚠ Through three's own calls,
   * never the context's: three keeps the clear colour and the scissor in its state, and a frame
   * after a hand-made `gl.clearColor` would clear in the ring's colour.
   */
  private drawRing(): void {
    const ring = this.ring;
    if (ring === null) return;
    const { width, height } = this.size;
    const r = this.renderer;
    r.setRenderTarget(null);
    r.setScissorTest(true);
    r.setClearColor(ring, 1);
    const strips: [number, number, number, number][] = [
      [0, 0, width, RING_PX],
      [0, height - RING_PX, width, RING_PX],
      [0, 0, RING_PX, height],
      [width - RING_PX, 0, RING_PX, height],
    ];
    for (const [x, y, w, h] of strips) {
      r.setScissor(x, y, w, h);
      r.clear(true, false, false);
    }
    r.setScissorTest(false);
    // The canvas's own clear again: transparent, so the room stays the page's (the constructor's).
    r.setClearColor(0x000000, 0);
  }

  /** Auto, too slow for five seconds: a preset lower, and the producer told (PRD § 12). */
  private lower(): void {
    const at = this.quality ? STEPS.indexOf(this.quality) : -1;
    if (at < 0 || at === STEPS.length - 1) return;
    const lower = STEPS[at + 1]!;
    this.probe.recheck(lower);
    this.applyQuality(lower);
    this.onQualityLowered?.();
  }

  /**
   * Every key on its balance rail, turned as far as it is pressed, and its
   * name on its front face, fading as its key goes down (FR-012) — pressed by
   * the mouse or the host (`now`, the page's clock) or by the song (`songAt`,
   * its own clock). In the spike, a key goes down only under a finger
   * (`keyPress`).
   */
  /** The synth's lamps told the song's octave shifts (TASK-951). */
  private synthSong(): void {
    const loaded = this.song?.loaded;
    this.synthPanel?.setSong(loaded?.handPlan.octaves ?? [], loaded?.arrangement.bpm ?? 120);
  }

  private placeKeys(now: number, songAt: number | null = null): void {
    this.synthPanel?.show(songAt);
    let white = 0;
    let black = 0;
    const model = this.piano;
    const spike = this.spikeHands !== null;
    const song = songAt !== null ? this.song : null;
    this.keys.forEach((key, i) => {
      const note = spike ? null : this.live.noteAt(key.pitch, now);
      const played = song ? song.index.noteAt(key.pitch, songAt!) : null;
      const songPress = played ? pressAt(played, songAt!) : 0;
      const press = spike
        ? keyPress(key.pitch, now / 1000)
        : Math.max(note ? pressAt(note, now) : 0, songPress);
      const opacity = spike
        ? Number(press < LABEL_HIDES_AT)
        : Math.min(labelOpacityAt(note, now), labelOpacityAt(played, songAt ?? 0));
      this.labels.setOpacity(i, opacity * this.labelFade);
      if (model) {
        // A model's key turns about its own origin, the balance rail; its name rides on it.
        const node = model.keys.get(key.pitch);
        // ⛔ A key a shorter keyboard does not have (TASK-951): nothing to turn, no name shown.
        if (!node) {
          this.labels.setOpacity(i, 0);
          return;
        }
        node.rotation.x = pivotAngle(press * KEY_DIP);
        node.updateMatrix();
        PLACED.multiplyMatrices(this.keyFrames[i]!, node.matrix);
        this.labels.place(i, PLACED.multiply(LABEL_ON[Number(key.black)]!));
        // A key the learner is to play glows; let go of, it is its own again.
        if (this.lit.has(key.pitch)) this.tintKey(key.pitch, 'melody', LIT_GLOW);
        else if (this.tint)
          this.tintKey(key.pitch, songPress > 0 ? (played?.part ?? null) : null, songPress);
        else if (this.tinted.has(key.pitch)) this.tintKey(key.pitch, null, 0);
        return;
      }
      keyPivot(press, PIVOT);
      const thickness = key.black ? BLACK_THICKNESS : WHITE_THICKNESS;
      const top = KEYTOP_HEIGHT + (key.black ? BLACK_RISE : 0);
      const front = key.black ? BLACK_FRONT_Z : 0;
      BOX.makeTranslation(key.x, top - thickness / 2, front - key.length / 2).scale(
        SIZE.set(key.width, thickness, key.length),
      );
      PLACED.multiplyMatrices(PIVOT, BOX);
      if (key.black) this.blacks.setMatrixAt(black++, PLACED);
      else this.whites.setMatrixAt(white++, PLACED);

      // The name, centred on the front face (a black key's: its part above the whites).
      const labelY = key.black ? KEYTOP_HEIGHT + BLACK_RISE / 2 : top - thickness / 2;
      this.labels.place(
        i,
        PLACED.multiplyMatrices(PIVOT, OFFSET.makeTranslation(key.x, labelY, front + 0.0004)),
      );
    });
    this.whites.instanceMatrix.needsUpdate = true;
    this.blacks.instanceMatrix.needsUpdate = true;
  }
}

/** For the tests: where a white key's front edge is when pressed `press` (0–1). */
export function frontEdgeDrop(press: number): number {
  return KEYTOP_HEIGHT - new THREE.Vector3(0, KEYTOP_HEIGHT, 0).applyMatrix4(keyPivot(press)).y;
}

/**
 * The key light's shadow map at `size` texels a side, lifted one texel off
 * every surface along its normal. ⛔ A depth bias alone is not enough at Low's
 * 512: shadow acne striped the upright's leaning panel (TASK-024).
 */
function shadowSize(shadow: THREE.DirectionalLightShadow, size: number): void {
  shadow.mapSize.set(size, size);
  shadow.normalBias = (shadow.camera.right - shadow.camera.left) / size;
}
