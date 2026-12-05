/**
 * What this machine remembers — one document, one reader, one writer.
 *
 * ⛔ **Per machine, never per project.** A layout that came from somebody
 * else's 4K display must not decide what this one opens at
 * (`product-vision.md` § Layout system: "the machine winning when a project's
 * layout does not fit").
 *
 * ## ⚠ Wavelyne is not the only writer of this file
 *
 * `src-tauri` writes the window's geometry into the same document, on the way
 * out, under `window`. So every write here is a **read-modify-write of the
 * whole document**: the raw object is kept and merged into, never replaced.
 * A blind overwrite would drop the window's position every time somebody
 * toggled a panel, and the symptom — "it forgets where the window was, but only
 * sometimes" — is horrible to chase.
 *
 * ## ⚠ A file on disk is untrusted input
 *
 * Not because a user is an attacker, but because a user is an editor: settings
 * files get hand-edited, half-synced between machines, and truncated by a
 * process that died. Every value is validated on the way in and anything
 * unrecognisable falls back to its default — ⛔ never to `undefined`, which is
 * how a missing key becomes a crash three components away.
 *
 * ## ⛔ Every key here is read by something
 *
 * `preferences.read.test.ts` walks the tree and fails on a key nothing reads.
 * Freally MIDI Master shipped authored-but-unread settings three times, and the
 * fix is a gate rather than vigilance — a preference nobody reads is a control
 * that does nothing, and nobody can tell by looking at it.
 */

import { create } from 'zustand';

import { isCountInId } from './countIn';

import { callBackend, hasBackend } from '../lib/backend';
import { MAX_HANDLE_CHARS } from '../lib/room/relay';

import { LOCALE_CODES } from '../i18n/locales';
import type { ShortcutId } from '../lib/shortcuts';
import type { ExportSettings } from '../bindings/ExportSettings';

import { KEY_LABELS, QUALITY_PREFS, type KeyLabels, type QualityPref } from '../score/state/prefs';
// ⚠ Names alone, and no three (TASK-377), as the wire's below.
import { DEFAULT_TONE, TONES, type Tone } from '../stage/hands/tones';
// ⚠ Names alone, and no three (TASK-374): `lazy.test.ts` holds that this is all it brings.
import {
  WIRE_METALS,
  WIRE_NECKS,
  WIRE_PROFILES,
  type WireChosen,
  type WireNeck,
} from '../stage/guitars/ids';

import type { EulaAcceptance } from './eula';
import type { ThemeChoice } from './theme';

/** The regions the titlebar's button row shows and hides. */
// ⛔⛔ **NO `generators`.** Owner's decision, 2026-09-02: *"i don't need
// generators as a part of Freally Wavelyne ... go ahead and take them out
// completely, we don't need them whatsoever"* — Freally MIDI Master ships as
// a stock plugin instead. ⚠ The panel outlived that decision by two days and
// drew *"Nothing here yet — Generators is still being built"* over a feature
// that is not coming, which is worse than absent: it promises.
//
// ⚠ `readFlags` defaults any key it does not know, so a saved preferences
// file still carrying `generators: true` reads fine and simply drops it.
//
// ⛔⛔ **`stage` IS THE SIXTH, APPENDED** — Phase M3, TASK-372 (PRD § 8.10: *"a
// view, beside the arrangement and the mixer"*). Handscore's 3D stage, following
// one MIDI track; `Mod+6`. ⚠ Appended, so `Mod+1…5` keep their regions — and
// **not detachable**: see `DETACHABLE_IDS`.
//
// ⛔⛔ **`sheets` IS THE SEVENTH, APPENDED** — Phase M4, TASK-390's answer
// (owner, 2026-11-02: *"a Sheets panel of its own, like the Stage … a titlebar
// button, View ▸ Sheets, a `Mod+` number, hidden by default"*); `Mod+7`. ⚠ Not
// detachable either, for the stage's reason: the sheets turn their pages on the
// application window's clock.
//
// ⛔⛔ **`lessons` IS THE EIGHTH, APPENDED** — Phase M5, TASK-401 (TASK-400's
// answer, owner 2026-11-04: *"A Lessons panel of its own, like the Stage and
// Sheets: a titlebar key, View ▸ Lessons, a `Mod+` number, hidden by
// default"*); `Mod+8`. ⚠ Appended, so `Mod+1…7` keep their regions — and not
// detachable, for the stage's and the sheets' reason: the lesson listens and
// grades on the application window's clock, and the stage it drives is that
// window's.
//
// ⛔⛔ **`finalcheck` IS THE NINTH, APPENDED** — Phase M6, TASK-418/419
// (TASK-410's answer, owner 2026-11-04: *"One Final check window, like the
// Mixer: a titlebar key and View ▸ Final check"*); `Mod+9`. ⚠ Appended, so
// `Mod+1…8` keep their regions — and a window of its own like the Mixer
// (`POPPABLE_IDS`): it measures and renders off the session, on no clock of
// the application window's.
export const PANEL_IDS = [
  'explorer',
  'patterns',
  'editor',
  'mixer',
  'room',
  'stage',
  'sheets',
  'lessons',
  'finalcheck',
] as const;

/** One of Wavelyne's togglable regions. */
export type PanelId = (typeof PANEL_IDS)[number];

/**
 * ⛔⛔ **WHERE THE LAYOUT IS AT, SO AN OLD INSTALL MOVES TO THE NEW ONE ONCE** —
 * TASK-398B.
 *
 * ▶ Owner, 2026-10-31: *"right now it looks too packed in and atrocious"*; his
 * answer, 2026-11-02: the Mixer, the Explorer, the Editor and the Room start in
 * windows of their own, hidden until toggled, and the rack docks above the
 * arrangement. ⚠ **A stored value beats a default**, and his own install had
 * every region docked and showing — so without a move he would never see the
 * layout he asked for.
 *
 * ⛔ **Version 2 is that layout.** A document below it (or with none: every
 * document before M4) is read with `DEFAULTS.panels` and `DEFAULTS.poppedOut`
 * in place of its own — sizes, theme and every other key kept — and
 * `loadPreferences` writes the version with them, so it happens once. ⚠ A
 * version above it (a later build's) is never moved backwards.
 *
 * ⛔ **A key of the DOCUMENT, not a `Preferences` field.** Nothing but the move
 * reads it, and `preferences.read.test.ts` holds every field to a reader.
 */
export const LAYOUT_VERSION = 2;

/** Whether `raw` was written before the current layout — see [`LAYOUT_VERSION`]. */
function layoutMoved(raw: unknown): boolean {
  const version = isRecord(raw) ? raw.layoutVersion : undefined;
  return !(typeof version === 'number' && version >= LAYOUT_VERSION);
}

/**
 * ⛔⛔ **THE REGIONS THAT CAN BE MOVED INTO A WINDOW OF THEIR OWN, WHICH IS NOT
 * THE SAME LIST.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i want the arrangment view to be able to
 * pop out ... by pop out, i mean detach from the app"*.
 *
 * ⚠ **The arrangement is here and deliberately NOT in `PANEL_IDS`**, and the
 * distinction is the whole point: hiding it would leave a DAW with nowhere to
 * put a clip, so it has no titlebar button and never will. *Detaching* takes it
 * to another display instead of taking it away — which is what a producer with
 * two screens wants for the timeline above everything else.
 *
 * ⛔ **In the same order as `window.rs`'s `DETACHABLE`**, because the backend
 * builds the detached-region bitmask by position in that list. A list that
 * disagreed would light the wrong region's bit in every window — and
 * `awayFromMask` reads this one.
 *
 * ⛔⛔ **`prompter` IS THE SIXTH AND IT IS APPENDED** — TASK-119, § F-14.
 *
 * § F-14's three display modes are *"inline in the lane · a large floating
 * prompter · a detached window for a second display"*, and only the third one
 * needs a region: the words on the screen the singer is actually looking at.
 *
 * ⚠ **Not in `PANEL_IDS`**, for the same reason the arrangement is not — the
 * prompter has no titlebar show/hide button. It is opened from the transport
 * bar, where a vocalist's hand already is, and § F-14's ⛔ *"never require the
 * second window"* is what makes that safe: the floating mode is the full-size
 * answer on one screen and is reachable without ever pressing it.
 *
 * ⛔ **Appended, never inserted.** The mask is positional, so a `prompter`
 * slipped in before `arrangement` would hide the timeline in every window —
 * ▶ and `across.test.ts`'s *"the arrangement's own bit"* assertion went red on
 * this change, because it had been reading "the last one" rather than the
 * arrangement by name.
 *
 * ⛔⛔ **WRITTEN OUT SINCE TASK-372, AND `stage` IS NOT IN IT.** It was
 * `[...PANEL_IDS, 'arrangement', 'prompter']`, so the stage's panel, appended to
 * `PANEL_IDS`, would have taken the arrangement's bit. ⚠ And the stage cannot be
 * a window of its own: the clock it plays by and the track it follows are fed in
 * the application window alone (`score/mount.ts`: *"a detached panel's window
 * draws no score view"*), the arrangement's hover preview draws the stage that
 * window holds, and `window.rs`' `DETACHABLE` would need a seventh bit. So the
 * region machinery does not give it for free, and it stays in.
 *
 * ⛔ **And `sheets` is not in it, for the same reason** (TASK-390, 2026-11-02):
 * the reader turns its pages and lights the sounding note on the application
 * window's clock, which a detached window does not have.
 *
 * ⛔ **Nor `lessons`** (TASK-401, 2026-11-04): a lesson's Day plays, listens and
 * grades on the application window's clock, and drives the stage that window
 * holds (TASK-400: *"the stage follows the lesson's track"*) — neither of which
 * a detached window has.
 */
export const DETACHABLE_IDS = [
  'explorer',
  'patterns',
  'editor',
  'mixer',
  'room',
  'arrangement',
  'prompter',
  // ⛔⛔ **The Final check window** — Phase M6 (TASK-410's answer: *"like the
  // Mixer"*). ⚠ APPENDED, on both sides at once (`window.rs`' `DETACHABLE`):
  // the mask is positional, and an insert would move the arrangement's bit.
  'finalcheck',
] as const;

/** One of Wavelyne's regions that can live in its own window. */
export type DetachableId = (typeof DETACHABLE_IDS)[number];

/** ⛔ Whether `id` can be a window of its own — every region but the stage, the sheets and the lessons. */
export function isDetachable(id: string): id is DetachableId {
  return (DETACHABLE_IDS as readonly string[]).includes(id);
}

/**
 * ⛔⛔ **THE PANELS THAT CAN LIVE IN A WINDOW OF THEIR OWN — AND WHOSE HOME IS
 * REMEMBERED** — TASK-398B.
 *
 * ▶ Owner, 2026-11-02: the Mixer, the Explorer, the Editor and the Room *"start
 * as their own windows"*, each toggle opens its window, the window's own close
 * hides it, and each *"can still be docked back in, and popped out again"* —
 * remembered per machine. So a panel's HOME (docked, or its own window) is a
 * preference: `Preferences.poppedOut`.
 *
 * ⚠ **`PANEL_IDS` that are also `DETACHABLE_IDS`**, in `PANEL_IDS`' order: the
 * five with a titlebar toggle that can be a window. The arrangement and the
 * prompter detach too but have no toggle, so where they are stays the session
 * gesture it always was; the stage, the sheets and the lessons are never windows.
 */
export const POPPABLE_IDS = [
  'explorer',
  'patterns',
  'editor',
  'mixer',
  'room',
  // ⛔ Phase M6: the Final check window starts in a window of its own, like the
  // Mixer, and docks back in as a band under it.
  'finalcheck',
] as const satisfies readonly (PanelId & DetachableId)[];

/** A panel that can live in a window of its own. */
export type PoppableId = (typeof POPPABLE_IDS)[number];

/** ⛔ Whether `id` is a panel that can live in a window of its own — see [`POPPABLE_IDS`]. */
export function isPoppable(id: string): id is PoppableId {
  return (POPPABLE_IDS as readonly string[]).includes(id);
}

/**
 * The resizable boundaries, and the region each one sizes.
 *
 * ⛔ **`stage` is the fifth** (TASK-372): a band under the arrangement, as tall
 * as its splitter leaves it.
 *
 * ⛔⛔ **`patterns` is the sixth** (TASK-398B/C, owner 2026-10-31: *"the pattern
 * rack docks above the arrangement just like FL Studio's"*). ▶ Until then the
 * rack and the timeline replaced each other in the centre (`CENTRE_VIEWS`, owner
 * 2026-09-16), so the rack had no size of its own. Now both show, the rack a
 * compact band over the timeline with a splitter between them, and the
 * timeline takes what is left — it still has no hide.
 *
 * ⛔ **`sheets` is the seventh** (TASK-390): the Sheets panel's band, between
 * the stage and the editor — see `AppFrame`.
 *
 * ⛔ **`lessons` is the eighth** (TASK-401): the Lessons panel's COLUMN, sized
 * by its width, on the left of the centre beside the File Explorer's — see
 * `AppFrame`. ⚠ A key column, so its floor is one command key's (`splitMin`).
 *
 * ⚠ Appended, so a stored size keeps its region.
 */
export const SPLIT_IDS = [
  'explorer',
  'room',
  'editor',
  'mixer',
  'stage',
  'patterns',
  'sheets',
  'lessons',
  // ⛔ The Final check window's band, when it is docked in under the Mixer
  // (Phase M6) — see `AppFrame`.
  'finalcheck',
] as const;

/** One of the resizable boundaries. */
export type SplitId = (typeof SPLIT_IDS)[number];

/** How small a region may be dragged before it is simply hidden instead. */
export const SPLIT_MIN = 140;

/**
 * ⛔ **A side column never narrower than one command key.** Every key is one
 * width, the Freally UI kit's `--hard-key-w` (260 px; owner, 2026-10-06: *"the
 * same width for every single button"*), and the room and the explorer pad
 * their bodies by `--space-4` (16 px) each side inside a 1 px border: 260 + 32
 * + 2. `layout.css` holds the same floor in CSS (scaled with the type), and
 * `preferences.read.test.ts` holds this number to the kit and the tokens.
 * ⚠ The Lessons column (TASK-401) is the third: its course map and day player
 * are command keys too.
 */
export const KEY_COLUMN_MIN = 294;

/** How small `id` may be dragged: a key column's floor, or the common one. */
export function splitMin(id: SplitId): number {
  return id === 'explorer' || id === 'room' || id === 'lessons' ? KEY_COLUMN_MIN : SPLIT_MIN;
}

/** ⛔ TASK-437D: the editor's lanes' floor — one velocity lane — and their ceiling. */
export const EDITOR_LANES_MIN = 72;
/** See [[EDITOR_LANES_MIN]]. */
export const EDITOR_LANES_MAX = 900;

/** The lanes' height, whole and in its bounds — the splitter's and a stored one's alike. */
export function clampEditorLanes(height: number): number {
  return Math.min(EDITOR_LANES_MAX, Math.max(EDITOR_LANES_MIN, Math.round(height)));
}

/** ⚠ A stored lanes height, in its bounds, or the default. */
function readLanes(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) return DEFAULTS.editorLanes;
  return clampEditorLanes(value);
}

/** How large a region may be dragged, so one panel cannot eat the window. */
export const SPLIT_MAX = 900;

/**
 * What this machine remembers.
 *
 * ⛔ **A key arrives here on the task that reads it, never before** — a
 * preference nothing reads is a control that does nothing, which is the defect
 * `preferences.read.test.ts` exists to catch. `panelSizes` was held back from
 * TASK-017 for exactly that reason and arrives here with the splitters that
 * read it.
 */
export interface Preferences {
  /**
   * The theme the user chose — `system`, `light` or `dark`.
   *
   * ⚠ The **choice**, not the resolved appearance. Storing "light" for a user
   * who picked `system` on a light machine would freeze them there the day they
   * switch their OS to dark.
   */
  readonly theme: ThemeChoice;
  /**
   * ⛔⛔ **WHICH PANELS LIVE IN A WINDOW OF THEIR OWN** — TASK-398B, see
   * [`POPPABLE_IDS`].
   *
   * ⚠ **Where a panel lives, never whether its window is open.** A panel that
   * lives in a window is shown and hidden by its window (Rust's answer, the
   * panel mask — `state/panels.ts`); whether that window was open when
   * Wavelyne last closed is `openWindows` below. `panels` below is what a
   * DOCKED panel shows by.
   *
   * ⛔ Per machine, as the rest of the layout (owner, 2026-11-02).
   */
  readonly poppedOut: Readonly<Record<PoppableId, boolean>>;
  /**
   * ⛔⛔ **WHICH PANEL WINDOWS WERE OPEN WHEN WAVELYNE LAST CLOSED** — TASK-408A
   * (owner, 2026-11-04: *"reopened as left"*).
   *
   * ▶ Until 0.12 every launch opened with the windows hidden. Now each that
   * was open comes back where it was, and one that was hidden stays hidden —
   * see `state/reopen.ts`, its one writer and its one reader. ⚠ Written as the
   * windows open and hide (their own ✕ and Alt+F4 too), never only at a clean
   * quit, so a crash keeps the last state; and never by the walkthrough's
   * borrowing. ⚠ A document from before it has none: every window hidden, as
   * before. ⛔ Read only for a panel whose home is a window (`poppedOut`).
   */
  readonly openWindows: Readonly<Record<PoppableId, boolean>>;
  /**
   * The interface language, or `null` to follow the operating system.
   *
   * ⚠ `null` is a real value and it is the default. Storing the resolved
   * language on first run would freeze a user on whatever their machine said
   * that day, which is the opposite of what following the OS means.
   */
  readonly locale: string | null;
  /**
   * Which regions are showing — ⚠ docked, in the main window. A panel that
   * lives in a window of its own (`poppedOut`) shows by its window instead.
   */
  readonly panels: Readonly<Record<PanelId, boolean>>;
  /**
   * ⛔ **The defaults a bounce starts from** — TASK-097A.
   *
   * ⚠ **Per machine, like every other preference.** Where somebody's bounces
   * go is a fact about their disk, not about the song — a session opened on a
   * collaborator's computer must not try to write into a folder that is on
   * yours.
   *
   * ⚠ **Sanitised on the way in by `ExportSettings::sanitised` in Rust**, not
   * here: a rate of zero is a division and a format token nothing knows is a
   * picker with nothing selected, and the encoder is the one that knows which
   * values are real.
   */
  readonly export: ExportSettings;
  /**
   * Remapped keyboard shortcuts — **only the ones the user changed**.
   *
   * ⚠ Sparse on purpose. Storing every default alongside them would freeze this
   * machine on the bindings that shipped the day the file was written: change a
   * default in a later version and every existing user keeps the old one, with
   * nothing to tell them a new default exists.
   */
  readonly shortcuts: Readonly<Partial<Record<ShortcutId, string>>>;
  /**
   * The agreement this machine accepted, or `null`.
   *
   * ⛔ It records the **hash of the text**, not a flag. § F-27: a materially
   * changed agreement has to ask again, and a boolean cannot tell the
   * difference between "agreed" and "agreed to something else".
   */
  readonly eula: EulaAcceptance | null;
  /**
   * The crash report whose notice has been dismissed, by **name**.
   *
   * ⛔ Not a boolean. F-28: dismissal is recorded against that specific
   * crash, because a notice that never comes back is a notice that never tells
   * anybody about the next one.
   */
  readonly dismissedCrash: string | null;
  /** How big each resizable region is, in CSS pixels. */
  readonly panelSizes: Readonly<Record<SplitId, number>>;
  /**
   * ⛔ **How long the count-in is** — owner's requirement, TASK-045H.
   *
   * ⚠ **Off by default**, because Record means record on the press. A count-in
   * is a thing a producer asks for, not a thing that happens to them.
   *
   * ⚠ Stored as the choice's id (`off`, `seconds-4`, `bars-2`) rather than as a
   * mode and an amount. Two fields is two things a hand-edited file can put out
   * of step — `"mode": "off", "amount": 4` has no defensible meaning — and the
   * list of choices IS the specification. See `RecordingSection`.
   *
   * ⚠ **Per machine, like every other preference.** A session opened on
   * somebody else's machine must not silently start counting them in.
   */
  readonly countIn: string;
  /**
   * ⛔⛔ **WHETHER THE VIRTUAL KEYBOARD IS SHOWING.**
   *
   * ▶ TASK-195 § 2 asks for it *"shown and hidden the same way — persisted,
   * open by default"*, which is how `Freally MIDI Master` carries it.
   *
   * ⚠ **Open by default, and that is the point of the default.** A board that
   * defaults to hidden is a feature most producers never find — the same
   * reasoning `panels` above is written with. A producer who closes it means it,
   * and it stays closed across restarts.
   *
   * ⚠ **Not in `panels`.** The board belongs to the roll rather than to the
   * panel list: it closes when the roll closes and travels with the region when
   * it is detached to a second window. Putting it in `panels` would give it a
   * panel shortcut that toggled a thing the producer may not be looking at.
   */
  readonly keyboardOpen: boolean;
  /**
   * ⛔⛔ **THE LANES UNDER THE PIANO ROLL'S NOTES, IN PIXELS** — TASK-437D (the owner,
   * 2026-11-04: *"it's piano roll is too small, the Automation lanes are great"*). The
   * automation lane, the takes, velocity and the rest sit behind one splitter the
   * producer drags; the roll takes the rest. Per machine, like every size here.
   * ⚠ Not a `panelSizes` entry: those name regions, and the lanes are inside one.
   */
  readonly editorLanes: number;
  /**
   * ⛔⛔ **THE STAGE'S OWN SETTINGS** — Phase M3, TASK-373: Freally Handscore's
   * key labels (FR-012) and finger numbers (FR-019) — and, TASK-374, a
   * left-handed player (FR-066) and each neck's fret wire (FR-068) — set in the
   * stage's header (`stage/StagePanel.tsx`, `stage/settings.ts`).
   *
   * ⚠ **Per machine, as Handscore kept them** (its `localStorage`, beside the
   * theme): how a producer likes the keyboard drawn is the view's choice, never
   * the song's. ⚠ Handscore's defaults: every key named (owner, 2026-10-12,
   * Handscore's PRD Open Question 7) and no numbers until asked (FR-019's aids
   * are off by default).
   */
  readonly stage: StagePrefs;
  /**
   * ⛔⛔ **WHETHER THE MIXER SHOWS ITS STRIPS' KNOB GRIDS** — Low, Mid, High,
   * Room, Echo, Heat and Pitch Mod on every strip.
   *
   * ▶ Owner, 2026-10-10: *"do i really need all these knobs here on the mixer
   * panels … that's taking up a lot of room for my actual app"*. Seven knobs on
   * every strip made the mixer mostly knobs, so the grid folds away until the
   * rack's **Knobs** key asks for it, one key for every strip.
   *
   * ⚠ **Off by default** — the opposite default to `keyboardOpen`, because here
   * the owner asked for the room back; the effects themselves keep working and
   * stay automatable while folded. Remembered like every other preference.
   */
  readonly mixerKnobs: boolean;
  /**
   * ⛔⛔ **WHAT THE MIXER'S METERS ARE** — TASK-865 (the owner, 2026-11-14:
   * *"view meters for built in"*; 2026-11-15: *"i want realistic vu meters …
   * they need to look "Ultra-realistic""*): the peak ladder beside each fader,
   * a VU needle over each strip, or both.
   *
   * ⚠ **Both by default**: he asked for the VU meters built in, and a meter
   * that has to be found in a menu is not built in. The ladder stays beside
   * it because a VU is slow by design and a peak is what a level is set with.
   */
  readonly mixerMeters: MeterStyle;
  /** ⛔ The level 0 VU stands for, in dBFS — see [[VU_REFERENCE_DB]]. */
  readonly vuReferenceDb: number;
  /**
   * ⛔⛔ **WHETHER THE INTERFACE SOUNDS PLAY** — a dialog opening and closing,
   * a panel shown and hidden, popped out and back in.
   *
   * ▶ Owner, 2026-10-06: *"ensure that in the Settings modal you have a toggle
   * for On & Off to turn the sounds off for the animations"*. Settings ▸
   * General ▸ *Interface sounds* (in Appearance until 2026-10-10).
   *
   * ⚠ **On by default**, and it switches these sounds and nothing else: the
   * metronome and the preview are not interface sounds.
   *
   * ⛔ **Rust reads this key out of the document itself**
   * (`wavelyne_app::uisfx::PREFERENCE_KEY`), at startup and on every write, and
   * sets the engine's switch from it — so the name is load-bearing, exactly as
   * `updateCheckAtLaunch`'s is. The page also asks for nothing while it is off
   * (`lib/interfaceSounds.ts`).
   */
  readonly interfaceSounds: boolean;
  /**
   * ⛔⛔ **SPEED AND REDUCED MOTION** — the Freally family's pair, ported from
   * Freally Flipcopy (`src/lib/motion.ts`; roadmap TASK-F01 and TASK-F02).
   *
   * ▶ Owner, 2026-10-06, for every Freally app: *"when you click the 'Reduce'
   * button … it actually straightens the titlebar label so that it is flat"*
   * and *"when you press the 'Quick' button … it actually goes quicker instead
   * of the same pace as normal does for the rotations"*. Settings ▸ Appearance.
   *
   * ⚠ `reduce: 'followSystem'` is the default and changes nothing: the
   * system's `prefers-reduced-motion` is still honoured on its own. `'reduce'`
   * adds the producer's own switch on top of it, it never removes the system's.
   * ⛔ Reduced motion wins over both speeds. `state/motion.ts` writes the pair
   * onto `<html>`.
   */
  readonly motion: MotionPrefs;
  /** ⛔ Settings ▸ Accessibility (TASK-1343): see [`AccessibilityPrefs`]. */
  readonly accessibility: AccessibilityPrefs;
  /**
   * ⛔⛔ **HOW OFTEN WHAT MOVES IS DRAWN** — TASK-679D (the owner, 2026-11-16, of his
   * 240 Hz screen, with the release build's baseline in hand: *"60 fps
   * everywhere"*). `'sixty'`: every loop that draws is given about sixty frames a
   * second whatever the display (`lib/frameClock.ts`), a quarter of the drawing on
   * his. `'display'`: the display's own rate, for anyone who wants it. Settings ▸
   * Appearance ▸ Frame rate. ⚠ Its own key, beside the family's motion pair and
   * not inside it: `MotionPrefs` is Freally Flipcopy's shape, field for field.
   */
  readonly frameRate: FrameRate;
  /**
   * ⛔⛔ **THE ROOM'S NETWORK SETTINGS** — TASK-103 and TASK-104.
   *
   * ▶ § F-07: the STUN list is *"user-substitutable in Settings"* and ⛔ *"which
   * server was contacted is displayed in Settings"*. A product that advertises
   * offline cannot make a silent network request.
   */
  readonly collaboration: CollaborationSettings;
  /**
   * ⛔⛔ **HOW THE PROMPTER IS DRAWN** — TASK-119, § F-14.
   *
   * ▶ § F-14 asks for *"font size, scroll speed, mirror, and a high-contrast
   * mode"*. ⚠ **Per machine, like every other preference, and that is the right
   * side of the line here more than anywhere else**: the type size a singer
   * needs is a fact about the room, the screen and their eyes, not about the
   * song. A collaborator opening the same project on a laptop must not inherit
   * 120 px type chosen for a television across a live room.
   */
  readonly prompter: PrompterSettings;
  /**
   * ⛔⛔ **THE ONE OUTBOUND CONNECTION, AND WHETHER IT MAY HAPPEN AT LAUNCH** —
   * TASK-128, § F-32.
   *
   * ⛔ **Off, and it stays off until somebody switches it on.** This is charter
   * rule 3's single exception and the default is the whole of the promise: a
   * fresh install contacts nothing, ever, unless the producer presses *Check
   * for updates*.
   *
   * ⛔⛔ **Rust reads this key out of the document itself** — it is not passed
   * across the seam. See `wavelyne_app::update::may_check` and
   * `CHECK_AT_LAUNCH_KEY`: a front end that lied about the toggle still could
   * not open the socket. ⚠ **So the name of this field is load-bearing.**
   * Renaming it here without renaming the constant there turns the toggle into
   * a decoration that silently always refuses, which looks exactly like the
   * network being down.
   */
  readonly updateCheckAtLaunch: boolean;
  /**
   * ⛔⛔ **MAY A HEADPHONE'S CORRECTION CURVE BE DOWNLOADED?** — TASK-868 (the
   * owner, 2026-11-16: *"Opt-in download + files"*). Wavelyne carries only the
   * names of headphones; a picked model's curve is fetched once from the open
   * AutoEq project, and only while this is on.
   *
   * ⚠ **Off by default**, and the one that decides is Rust: `headphones_pick`
   * reads this key from the STORED document (`wavelyne_app::headphones::
   * may_fetch`), never from the page, exactly as the updater reads
   * `updateCheckAtLaunch`. The page writes it through
   * `headphones_allow_downloads`, so the answer is on disk before the fetch
   * that follows it asks.
   */
  readonly headphoneDownloads: boolean;
  /**
   * ⛔⛔ **WHETHER THE PRODUCER HAS BEEN ASKED ABOUT THE LAUNCH CHECK.**
   *
   * ▶ Owner's decision, 2026-09-16: ask once, on first run, rather than
   * defaulting the check on. That is what lets the About page go on saying *"no
   * automatic connections of any kind"* literally rather than with an asterisk
   * -- nothing is contacted before somebody answers.
   *
   * ⚠ **This is NOT the answer, it is whether one was given.** `false` here
   * with `updateCheckAtLaunch: false` is "never asked"; `true` with `false` is
   * "asked, and they said no" -- and those must not be the same state, or
   * somebody who declined is asked again at every launch until they give in.
   *
   * ⛔ It is never read by Rust. `may_check` reads `updateCheckAtLaunch` and
   * nothing else, so a document where this is wrong changes what a producer is
   * *shown* and can never change what is *sent*.
   */
  readonly updateCheckAsked: boolean;
  /**
   * When a check last actually reached the network, as an ISO 8601 instant, or
   * `null` for never.
   *
   * ⛔ **Written only when a request really happened.** A refusal does not stamp
   * it — see `state/updates.ts`. A "last checked" date recorded on a day nothing
   * was contacted would be a false statement on the one screen whose job is to
   * be exact about what this application does on the network.
   */
  readonly updateLastChecked: string | null;
  /**
   * ⛔⛔ **WHETHER THE WALKTHROUGH HAS BEEN TAKEN TO THE END** — TASK-361G.
   *
   * ▶ Owner, 2026-10-28/29: an in-app tutorial for MIDI Master, Flipcopy and
   * Takelight inside Wavelyne, opened from Help. ⚠ **A mark, never a lock**:
   * Help ▸ *Tutorial* opens it again whenever it is asked for, and the item
   * carries a ✓ once it has been finished (`MenuBar`). ⛔ Only *Finish* writes
   * it — a walkthrough closed half way is not one somebody has been through.
   *
   * ⚠ **Per machine, like every other preference**: it is a fact about this
   * producer at this desk, not about the song.
   */
  readonly tutorialFinished: boolean;
  /**
   * ⛔⛔ **THE LYRIC LANE'S SPELLING SWITCH** — TASK-395 (owner, 2026-11-02: *"ON
   * by default when the app's language is English and OFF otherwise; the
   * producer's choice is remembered per machine"*). `null` until the producer
   * flips it, so the default keeps following the language
   * (`lyrics/words.ts`' `spellingDefault`).
   *
   * ⚠ **A preference, not a file of its own** (M4's `/simplify`, 2026-11-02): it
   * had its own `lyrics.json` and two bridge commands, with no cross-window
   * sync — a detached window's lane never heard a flip.
   */
  readonly lyricSpelling: boolean | null;
  /**
   * ⛔⛔ **THE TITLEBAR'S PERFORMANCE METER** — TASK-638 (the owner, 2026-11-12:
   * *"put a ram usage/cpu usage/out of total … to the left of the toggles"*).
   * Settings ▸ Appearance hides it or picks which of its three figures show;
   * its ▾ detail picks whether the figures are the last second's mean or its
   * peak, as Live's ▾ does.
   *
   * ⚠ **Shown, with all three, the mean, by default** — the owner asked for it
   * on the bar. Per machine, like every other preference.
   */
  readonly perfMeter: PerfMeterPrefs;
}

/** ⛔ Which of the meter's figures the compact readout shows — TASK-638. */
export const PERF_FIGURES = ['audio', 'cpu', 'ram'] as const;
export type PerfFigure = (typeof PERF_FIGURES)[number];

/** ⛔ What the compact figures read: the last second's mean or its peak — TASK-638. */
export const PERF_READS = ['mean', 'peak'] as const;
export type PerfRead = (typeof PERF_READS)[number];

/** ⛔ The performance meter's settings — see `Preferences.perfMeter`. */
export interface PerfMeterPrefs {
  /** Whether the meter is on the titlebar at all. */
  readonly show: boolean;
  /** Which of the three figures it shows. */
  readonly figures: Readonly<Record<PerfFigure, boolean>>;
  /** The mean or the peak. */
  readonly reads: PerfRead;
}

/**
 * ⛔ **What the producer set on the prompter itself.**
 *
 * ⚠ Four fields and no `mode`. Which of § F-14's three display modes is open is
 * a *session* fact — the same reasoning `panel_detach` records for detachment —
 * and a stored one would reopen a floating prompter over the arrangement of
 * somebody who closed it last night.
 */
export interface PrompterSettings {
  /**
   * The type size, in CSS pixels, **already through [`clampPrompterSize`]**.
   *
   * ⛔ Branded so it cannot be written from a raw slider value. See the clamp.
   */
  readonly size: PrompterSize;
  /**
   * ⛔ **How long the column takes to travel to the new line, in milliseconds.**
   *
   * ▶ § F-14's *"scroll speed"*, translated rather than transcribed. The
   * transport decides *when* a line becomes current; this decides only how the
   * pixels get there. ⛔ It is a `transition-duration`, never a clock — a
   * "speed" that advanced the words would be § F-14's forbidden *"prompter that
   * lags the transport"* with a control on it.
   */
  readonly glideMs: number;
  /**
   * ⛔ **Mirrored left-to-right**, for a prompter read off beam-splitter glass.
   *
   * ⚠ It is the whole point of the mode that the words come out backwards on
   * the screen: the glass reverses them again on the way to the singer.
   */
  readonly mirror: boolean;
  /** White on black rather than the theme's own colours — see `--prompter-ink`. */
  readonly contrast: boolean;
}

/**
 * ⛔⛔ **THE SMALLEST THE PROMPTER MAY BE, IN CSS PIXELS.**
 *
 * ▶ § F-14: *"a vocalist reads this from two metres away, so the minimum
 * prompter type size is much larger than the app's body size"*. `--text-body`
 * is 15 px; this is 48, which is `--text-prompter-min` at the default scale.
 *
 * ⚠ **Mirrored by hand into `tokens.css` and that is deliberate**, exactly as
 * `MAX_FADER_DB` is: the stylesheet applies the floor a second time with
 * `max()`, so neither side alone can lose it. ⛔ Neither number is gated — the
 * gate measures the *rendered* size, because a constant that agrees with a
 * token proves only that two lines were typed by the same hand.
 */
export const PROMPTER_MIN_PX = 48;

/** The largest the prompter may be — beyond this one word fills a 720 px window. */
export const PROMPTER_MAX_PX = 160;

/** The longest the column may take to travel. See `glideMs`. */
export const PROMPTER_GLIDE_MAX_MS = 400;

/**
 * ⛔ **A type size that has been through the floor**, and there is no other way
 * to make one.
 *
 * ⚠ **A brand rather than a plain `number`.** The failure this removes is not
 * hypothetical: a slider hands back whatever it is dragged to, and one
 * `setState` that forgot the clamp would put 11 px type on a stage with nothing
 * to say so — § F-14's one hard measurement, lost silently. With the brand, the
 * only value `PrompterSettings.size` accepts is one this function made.
 */
export type PrompterSize = number & { readonly prompterFloorApplied: unique symbol };

/** Puts a raw number through the floor and the ceiling. */
export function clampPrompterSize(raw: number): PrompterSize {
  // ⚠ `Number.isFinite` first: a hand-edited `"size": null` arrives as `NaN`
  // through `Math.min`, and `NaN` px is a font-size the browser ignores
  // entirely — which is the app's body size, on a stage.
  if (!Number.isFinite(raw)) return PROMPTER_MIN_PX as PrompterSize;
  return Math.min(Math.max(Math.round(raw), PROMPTER_MIN_PX), PROMPTER_MAX_PX) as PrompterSize;
}

/** How fast the turning things turn: the family's Normal, or Quick at half the time. */
/**
 * ⛔ **What every strip's meter shows** (TASK-865, the owner's *"view meters for
 * built in"*): the peak ladder, a VU needle, or both.
 */
export const METER_STYLES = ['peak', 'vu', 'both'] as const;
export type MeterStyle = (typeof METER_STYLES)[number];

/**
 * ⛔ **The level 0 VU stands for, in dBFS**: a sine tone peaking there reads
 * 0 VU. −18 is where a studio lines a digital desk up (EBU R 68); −20 is the
 * SMPTE line-up, and a hotter reference suits louder material.
 */
export const VU_REFERENCE_DB = { min: -24, max: -8, rest: -18 } as const;

/** Whether to reduce motion: as the system says, or always. */
export type MotionReduce = 'followSystem' | 'reduce';

/** A colour-vision palette (the Freally UI kit's `COLOR_VISION`). */
export type ColorVision = 'none' | 'red-green' | 'blue-yellow' | 'mono';
/** Every palette, in the order Settings lists them. */
export const COLOR_VISIONS: readonly ColorVision[] = ['none', 'red-green', 'blue-yellow', 'mono'];
/** Contrast: as the system says (increased contrast, forced colours), normal, or high. */
export type ContrastChoice = 'system' | 'normal' | 'high';
export const CONTRAST_CHOICES: readonly ContrastChoice[] = ['system', 'normal', 'high'];
/** Text size as a share of the interface's own (the kit's `TEXT_SCALES`): 100 % to 200 %. */
export const TEXT_SCALES: readonly number[] = [1, 1.1, 1.25, 1.5, 1.75, 2];

/**
 * ⛔⛔ **Settings ▸ Accessibility** (TASK-1343, the owner 2026-12-04: *"REALLY GOOD"
 * accessibility for the blind, color blind, etc.*), kept per machine. The Freally UI kit's
 * choices (`src/ui-kit/a11y.js`), less *Reduce motion*, which Wavelyne already keeps in
 * [`MotionPrefs`]. `state/accessibility.ts` writes them onto `<html>`.
 */
export interface AccessibilityPrefs {
  readonly colorVision: ColorVision;
  readonly contrast: ContrastChoice;
  readonly textScale: number;
}

/**
 * Reduced motion, kept per machine — Freally Flipcopy's `MotionPrefs`, less its
 * *Speed*: ⛔ that choice is gone (TASK-1344, the owner 2026-12-04: *"get rid of the
 * speed settings"*). An older file's `speed` is read past and never written back.
 */
export interface MotionPrefs {
  readonly reduce: MotionReduce;
}

/** ⛔ TASK-679D: how often what moves is drawn — about sixty a second, or the display's own rate. */
export const FRAME_RATES = ['sixty', 'display'] as const;
export type FrameRate = (typeof FRAME_RATES)[number];

/** Every reduced-motion choice, in the order Settings lists them. */
export const MOTION_REDUCES: readonly MotionReduce[] = ['followSystem', 'reduce'];

/**
 * ⛔ **What the room is allowed to contact, and who this machine says it is.**
 *
 * ⚠ **Per machine, like every other preference.** Which relay somebody pays for
 * is a fact about their network, not about the song.
 */
export interface CollaborationSettings {
  /**
   * ⛔ **The STUN servers to try**, in the order they are handed to ICE.
   *
   * ⚠ **Empty means the shipped list**, not "contact nobody" — the two are told
   * apart by [`stunDisabled`]. A producer who clears the field wants the default
   * back; one who wants no network at all is saying something else and deserves
   * a control that says it.
   */
  readonly stun: readonly string[];
  /**
   * ⛔⛔ **NO STUN AT ALL.** ⚠ A real choice, and it mostly will not connect —
   * only two machines on the same network will. It exists because "advertises
   * offline" has to be more than a claim: a producer must be able to prove the
   * application contacts nobody.
   */
  readonly stunDisabled: boolean;
  /**
   * ⚠ **The producer's own TURN relay, or `null`** — FR-C09, TASK-104.
   *
   * ⛔ **Not shipped, and never Wavelyne's own.** § F-07: a relay *"costs bandwidth
   * forever, scaling with users, and that bill would be Mike's"*. Roughly one
   * pair in ten needs one, and this is where they put theirs.
   *
   * ⛔⛔ **THE CREDENTIAL IS STORED IN THE PREFERENCES FILE, IN PLAIN TEXT**, and
   * that is written down here rather than discovered. It is the producer's own
   * credential for their own server, kept per machine beside every other
   * preference; Wavelyne has no keychain and inventing one for this single field
   * would be a security mechanism nobody reviewed. ▶ `SECURITY.md` says so too.
   */
  readonly turn: TurnCredentials | null;
  /**
   * ⛔ **The name announced in a room.**
   *
   * ⚠ **User-typed and unverified, and the interface never implies otherwise** —
   * TASK-105's rule. There is no account, so there is nothing that could verify
   * it, and a roster that looked authoritative would be lying.
   */
  readonly handle: string;
}

/** The stage's settings — see `Preferences.stage`. */
export interface StagePrefs {
  /** Which keys carry their name on their front: every key, the white keys, or none. */
  readonly keyLabels: KeyLabels;
  /** Each finger's number, 1–5, over the hands as they play. */
  readonly fingerNumbers: boolean;
  /**
   * ⛔ A left-handed player (TASK-374; Handscore's FR-066): every guitar and bass held and played
   * mirrored. ⚠ The player's, not the song's: per machine, as the hand that holds the instrument.
   */
  readonly leftHanded: boolean;
  /**
   * ⛔ Each neck's fret wire (TASK-374; Handscore's FR-068), by the neck that offers the choice —
   * the electric's (the muted guitar's with it), the bass guitars' on four strings and on five,
   * the rock guitar's. Absent: the wire it is built with. ⚠ A look, never a sound.
   */
  readonly fretWire: Readonly<Partial<Record<WireNeck, WireChosen>>>;
  /**
   * ⛔ A left-handed drummer (TASK-376; Handscore's `KitOptions::left_handed`): the kit mirrored and
   * every limb its other side's. ⚠ Its own, not `leftHanded`'s: Handscore kept the drummer's hand
   * with the kit and the guitarist's with the guitars, and a left-handed guitarist may well drum
   * right-handed.
   */
  readonly kitLeftHanded: boolean;
  /**
   * ⛔ The stage's quality preset (TASK-377; Handscore's FR-013): `auto` — two seconds of frames at
   * each preset from High down once an instrument stands, the highest that holds 55 fps — or one
   * held. ⚠ Per machine: it is the machine's GPU it measures.
   */
  readonly quality: QualityPref;
  /** ⛔ The hands' skin tone, 1 the fairest … 6 the darkest (TASK-377; Handscore's § 8 Settings). */
  readonly skinTone: Tone;
}

/** A TURN server as ICE wants it. */
export interface TurnCredentials {
  readonly url: string;
  readonly username: string;
  readonly credential: string;
}

/**
 * ⛔ **Is this the master-only default that nobody chose?** — see the note in
 * [[readExport]], which is where the whole argument is.
 *
 * ⚠ All three fields present and exactly the old triple. A document missing
 * one of them was never written by the old default and is left alone.
 */
function isTheOldWritesDefault(writes: Partial<ExportSettings['writes']>): boolean {
  return writes.master === true && writes.stems === false && writes.midi === false;
}

/** A stored switch if it is one, else its default — a part not written reads as the default. */
function switchOr(stored: unknown, fallback: boolean): boolean {
  return typeof stored === 'boolean' ? stored : fallback;
}

/**
 * ⛔ **An export block from a stored document, shape-checked.**
 *
 * ⚠ **Field by field with a default each**, rather than accepting the object
 * whole. A settings file written by a later version carries fields this one has
 * never heard of, and one written by a hand carries whatever was typed —
 * neither should stop the section opening.
 */
function readExport(source: unknown): ExportSettings {
  if (typeof source !== 'object' || source === null) return DEFAULTS.export;
  const from = source as Partial<ExportSettings>;
  const writes = (from.writes ?? {}) as Partial<ExportSettings['writes']>;
  return {
    format: typeof from.format === 'string' ? from.format : DEFAULTS.export.format,
    sampleRate: typeof from.sampleRate === 'number' ? from.sampleRate : DEFAULTS.export.sampleRate,
    depth: typeof from.depth === 'number' ? from.depth : DEFAULTS.export.depth,
    dither: from.dither === true,
    // ⛔⛔ **A ONE-TIME MIGRATION, AND IT HAS AN EXPIRY DATE.**
    //
    // ▶ `Writes::default()` was master-only until 2026-09-17, when it became
    // all three — the companion folder is the only export this product has and
    // stems and MIDI are its whole specification (§ F-29, *"a collaborator
    // without Wavelyne must never be stuck"*).
    //
    // ⛔ **But `update()` persists EVERY key of `DEFAULTS`**, so the first time
    // a producer changed their theme the old triple was written to disk — and a
    // stored value beats a default. Without this, an install that predates the
    // change would silently start writing a companion folder holding one mixed
    // file, which is precisely the stuck this feature exists to prevent.
    //
    // ⚠ **Keyed on the exact old triple**, which is the only thing that
    // distinguishes a default nobody chose from a choice somebody made. That is
    // imperfect — a producer who deliberately picked master-only gets all three
    // back, once. It is acceptable here and nowhere else: **no release of this
    // product has ever existed**, so the population being migrated is
    // pre-release installs.
    //
    // ⛔ **DELETE THIS AT v1.0.0.** After the first public release a stored
    // value is always somebody's decision, and this would start overriding real
    // ones.
    //
    // ⛔⛔ **A SWITCH NOT WRITTEN IS ITS DEFAULT — `Writes`' rule in Rust**
    // (`#[serde(default)]`, the closeout's release-window probe, 425.5b). ▶ This
    // page writes only the parts that moved (`partsChanged`), so a fresh profile
    // that chose a folder stored an `export` with no `writes` at all — read here
    // as master-only (stems and MIDI `=== true`), while Rust wrote all three.
    writes: isTheOldWritesDefault(writes)
      ? { ...DEFAULTS.export.writes }
      : {
          master: switchOr(writes.master, DEFAULTS.export.writes.master),
          stems: switchOr(writes.stems, DEFAULTS.export.writes.stems),
          midi: switchOr(writes.midi, DEFAULTS.export.writes.midi),
        },
    stemPattern:
      typeof from.stemPattern === 'string' && from.stemPattern.trim() !== ''
        ? from.stemPattern
        : DEFAULTS.export.stemPattern,
    folder: typeof from.folder === 'string' ? from.folder : '',
    normalise: from.normalise === true,
    tailSeconds:
      typeof from.tailSeconds === 'number' && Number.isFinite(from.tailSeconds)
        ? Math.min(Math.max(from.tailSeconds, 0), 30)
        : DEFAULTS.export.tailSeconds,
  };
}

export const DEFAULTS: Preferences = {
  // ⚠ `system` is the default and it is a real choice: it follows the machine,
  // which is what somebody who has never opened Settings expects.
  theme: 'system',
  // ⛔⛔ **THE FOUR WINDOWS THE OWNER NAMED** — TASK-398B (2026-11-02): *"the
  // Mixer, the Explorer, the Editor (piano roll) and the Room"* start as
  // windows of their own; the rack stays docked, above the arrangement.
  poppedOut: {
    explorer: true,
    patterns: false,
    editor: true,
    mixer: true,
    room: true,
    // ⛔ Phase M6: a window of its own, like the Mixer (TASK-410's answer).
    finalcheck: true,
  },
  // ⛔ **None open** — TASK-408A: a first run's windows are *"hidden until
  // toggled"* (TASK-398B). ⚠ Built from `POPPABLE_IDS`, so a panel added there
  // is remembered with nothing here to change.
  openWindows: Object.fromEntries(POPPABLE_IDS.map((id) => [id, false])) as Record<
    PoppableId,
    boolean
  >,
  locale: null,
  // ⛔⛔ **THE MAIN WINDOW OPENS CLEAN** — TASK-398B. ▶ Owner, 2026-10-31:
  // *"right now it looks too packed in and atrocious"*; 2026-11-02: *"Hidden
  // until toggled. The main window opens clean"*. So the transport, the rack
  // and the arrangement show, and nothing else does.
  //
  // ▶ **This reverses the old default**, which was *"every region opens
  // showing"* (a panel that defaults to hidden is a feature most users never
  // find). ⚠ Each one is still found as it was — its titlebar button, View, its
  // `Mod+` number — and those are lit while it shows.
  //
  // ⚠ The four that live in windows are `false` here, and it is not read while
  // they do: their windows say whether they show. It is what they show by if
  // they are docked back in — and docking one in shows it (`dockPanel`).
  //
  // ⛔ `stage` opens hidden as before (TASK-372): three.js and 29 MB of models
  // load the first time it opens, and Wavelyne opens in under 3 s. `sheets`
  // opens hidden by the owner's word (TASK-390: *"hidden by default"*), and
  // `lessons` by the same word again (TASK-400/401, 2026-11-04).
  panels: {
    explorer: false,
    patterns: true,
    editor: false,
    mixer: false,
    room: false,
    stage: false,
    sheets: false,
    lessons: false,
    finalcheck: false,
  },
  // ⚠ **The same defaults `ExportSettings::default()` gives in Rust.** They are
  // written once on each side rather than shared, because this side needs a
  // value before the backend has been asked.
  //
  // ⛔⛔ **AND `src/state/exportdefaults.test.ts` IS WHAT KEEPS THEM IN STEP.**
  // ▶ The comment here used to name a gate called *"an export default the
  // sanitiser would reject"*, and **no such test existed** — a sentence claiming
  // a check that was never written. ⛔ The two sides had duly diverged the
  // moment the Rust default changed: `writes` was `{master, stems, midi}` here
  // and master-only there, so a producer's first export wrote different things
  // depending on whether the panel had been opened.
  export: {
    format: 'wav',
    sampleRate: 48_000,
    depth: 24,
    dither: false,
    writes: { master: true, stems: true, midi: true },
    stemPattern: '{project} - {track}',
    folder: '',
    normalise: false,
    tailSeconds: 2,
  },
  shortcuts: {},
  eula: null,
  dismissedCrash: null,
  // ⚠ The two column widths are `product-vision.md` § Layout system's own
  // numbers. The two heights are chosen so the arrangement still has the
  // majority of a 720 px window.
  // ⚠ The stage's 320 is a keyboard's width of hands at a laptop's width: a
  // grand seen from the front is wide, not tall.
  // ⛔ The rack's 220 is compact on purpose (TASK-398B/C, FL Studio's Channel
  // Rack): its chooser, a handful of one-line rows and its "+" — the
  // arrangement under it keeps the room. The sheets' 320 is a system of staves
  // and its tray, as the stage's band is. The lessons' 380 is a column's WIDTH
  // (TASK-401): a lesson's text reads in a measure, and its keys need one key's
  // width at least (`KEY_COLUMN_MIN`).
  panelSizes: {
    explorer: 320,
    room: 300,
    editor: 260,
    mixer: 160,
    stage: 320,
    patterns: 220,
    sheets: 320,
    lessons: 380,
    // ⚠ The Final check's band, docked: room for its destinations and a tab.
    finalcheck: 420,
  },
  // ⛔ Off. See the field.
  countIn: 'off',
  // ⚠ **Open**, so the board is found. See the field's own note.
  keyboardOpen: true,
  // ⛔ TASK-437D: the automation lane, a take and its retake, and velocity (340 px).
  editorLanes: 340,
  // ⚠ **Every key named, no numbers, right-handed, every neck its own wire**: Handscore's
  // defaults. See the field.
  stage: {
    keyLabels: 'all',
    fingerNumbers: false,
    leftHanded: false,
    fretWire: {},
    kitLeftHanded: false,
    quality: 'auto',
    skinTone: DEFAULT_TONE,
  },
  // ⚠ **Folded away**: the owner asked for the room back. See the field.
  mixerKnobs: false,
  // ⚠ **Both**: the VU meters are built in, and the peak ladder stays.
  mixerMeters: 'both',
  vuReferenceDb: VU_REFERENCE_DB.rest,
  // ⚠ **On**: the owner asked for the sounds, and the switch is for turning
  // them off.
  interfaceSounds: true,
  // ⚠ **Normal, and the system decides**, as Freally Flipcopy ships it.
  motion: { reduce: 'followSystem' },
  // ⛔ TASK-1343: the system decides, no palette, the interface's own size.
  accessibility: { colorVision: 'none', contrast: 'system', textScale: 1 },
  // ⛔ TASK-679D: sixty a second on any display — the owner's answer.
  frameRate: 'sixty',
  // ⚠ **The shipped STUN list, no relay, no handle.** An empty handle is drawn
  // as the peer's own short id — see `RoomPanel` — rather than as "Anonymous",
  // which would look like an account somebody chose not to make.
  collaboration: { stun: [], stunDisabled: false, turn: null, handle: '' },
  // ⚠ **64 px, which is a third again over the floor**, so the very first thing
  // a producer sees is already a prompter rather than a size they have to go and
  // fix. ⛔ Mirror and high contrast are OFF: both are answers to a specific
  // rig — beam-splitter glass, a bright live room — and neither is what somebody
  // who has never opened the control wants.
  prompter: { size: clampPrompterSize(64), glideMs: 120, mirror: false, contrast: false },
  // ⛔ **Off.** Charter rule 3's exception is opt-in, and this is where "opt-in"
  // is actually a value rather than a sentence in a document.
  updateCheckAtLaunch: false,
  // ⚠ **Off**: nothing is downloaded until the producer says so. See the field.
  headphoneDownloads: false,
  // ⛔ **Not yet asked**, which is what a fresh install is. The first run puts
  // the question up; every run after that reads the answer.
  updateCheckAsked: false,
  updateLastChecked: null,
  // ⚠ **Not yet**, which is what a fresh install is.
  tutorialFinished: false,
  // ⚠ **No choice made**: the language decides. See the field.
  lyricSpelling: null,
  // ⛔ TASK-638: **on the bar, all three, the mean** — the owner asked for it there.
  perfMeter: { show: true, figures: { audio: true, cpu: true, ram: true }, reads: 'mean' },
};

/** Where the document lives when there is no Rust side — `vite dev`, Playwright. */
const BROWSER_KEY = 'freally-wavelyne.preferences';

/**
 * ⛔ **The longest handle a peer may announce** — the room's own bound, one
 * number for both sides.
 *
 * ⚠ **Bounded here as well as in the room**, because this one is bounded against
 * a *file* rather than against a peer: a hand-edited preferences document with a
 * megabyte in this field would be broadcast to everybody the moment a room
 * opened. ▶ The relay's own `MAX_BODY_BYTES` is the check that matters for
 * somebody else's handle; this is the check for your own.
 */
export { MAX_HANDLE_CHARS };

/**
 * How long a burst of changes is allowed to settle before it reaches the disk.
 *
 * ⚠ A splitter drag is a hundred changes a second. Writing each one is a
 * hundred file writes a second on four numbers, and on Windows that is enough
 * to make a drag stutter.
 */
const WRITE_DELAY_MS = 250;

/**
 * The document as it was last read, including keys this module knows nothing
 * about — `window` belongs to Rust.
 */
let document: Record<string, unknown> = {};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Reads a boolean map, keeping the default for anything missing or wrong-typed. */
function readFlags<K extends string>(
  raw: unknown,
  keys: readonly K[],
  fallback: Readonly<Record<K, boolean>>,
): Record<K, boolean> {
  const source = isRecord(raw) ? raw : {};
  return Object.fromEntries(
    keys.map((key) => [key, typeof source[key] === 'boolean' ? source[key] : fallback[key]]),
  ) as Record<K, boolean>;
}

/**
 * Reads a size map.
 *
 * ⚠ **Clamped, not merely type-checked.** A hand-edited `0` is a region that
 * cannot be grabbed to reopen and a `999999` is a region that has eaten the
 * window — both reachable with a text editor, and neither has a way back
 * through the interface.
 */
function readSizes<K extends string>(
  raw: unknown,
  keys: readonly K[],
  fallback: Readonly<Record<K, number>>,
  floor: (key: K) => number,
): Record<K, number> {
  const source = isRecord(raw) ? raw : {};
  return Object.fromEntries(
    keys.map((key) => {
      const value = source[key];
      const usable = typeof value === 'number' && Number.isFinite(value);
      return [key, usable ? Math.min(SPLIT_MAX, Math.max(floor(key), value)) : fallback[key]];
    }),
  ) as Record<K, number>;
}

/**
 * Reads the remapped shortcuts.
 *
 * ⚠ Anything that is not a non-empty string is dropped rather than coerced. A
 * chord is matched by string comparison, so a number here would simply never
 * fire and the action would be silently unreachable.
 */
function readShortcuts(raw: unknown): Partial<Record<ShortcutId, string>> {
  if (!isRecord(raw)) return {};
  const out: Partial<Record<ShortcutId, string>> = {};
  for (const [id, chord] of Object.entries(raw)) {
    if (typeof chord === 'string' && chord.trim() !== '') out[id as ShortcutId] = chord;
  }
  return out;
}

/**
 * Reads the stored acceptance.
 *
 * ⛔ Every field has to be there and be the right type. A half-written record
 * — a hash with no date, a date that is a string — must read as **no
 * acceptance**, because the failure it guards against is showing somebody a
 * usable application they never agreed to use.
 */
function readEula(raw: unknown): EulaAcceptance | null {
  if (!isRecord(raw)) return null;
  const { versionHash, acceptedAt, appVersion } = raw;
  if (typeof versionHash !== 'string' || versionHash === '') return null;
  if (typeof acceptedAt !== 'number' || !Number.isFinite(acceptedAt)) return null;
  if (typeof appVersion !== 'string') return null;
  return { versionHash, acceptedAt, appVersion };
}

/** Turns whatever was on disk into a `Preferences` that every field of is valid. */
export function parsePreferences(raw: unknown): Preferences {
  const source = isRecord(raw) ? raw : {};
  const theme = source.theme;
  const locale = source.locale;
  const moved = layoutMoved(source);
  return {
    // ⛔ An unrecognised value falls back to `system`. A hand-edited
    // `"theme": "midnight"` must not reach `applyTheme`, which would write it
    // straight onto `<html>` and match no selector at all — an application with
    // no colours.
    theme: theme === 'light' || theme === 'dark' || theme === 'system' ? theme : DEFAULTS.theme,
    // ⛔⛔ **WHERE EACH PANEL LIVES, AND WHETHER IT SHOWS — MOVED ONCE** (TASK-398B,
    // see [`LAYOUT_VERSION`]). A document from before the owner's new layout
    // is read with the new layout's two maps in place of its own; every other
    // key below is read as it always was. ⚠ A document that once carried
    // `centreView` (the rack/arrangement switch, retired with this) simply has
    // it ignored, as `readFlags` drops a key it does not know.
    poppedOut: moved
      ? DEFAULTS.poppedOut
      : readFlags(source.poppedOut, POPPABLE_IDS, DEFAULTS.poppedOut),
    // ⛔ TASK-408A: which windows were open, each a boolean or closed — a
    // document from before it reads with every window hidden, as it opened then.
    // ⚠ Moved with the map above: a layout moved once opens clean.
    openWindows: moved
      ? DEFAULTS.openWindows
      : readFlags(source.openWindows, POPPABLE_IDS, DEFAULTS.openWindows),
    // ⚠ Checked against the shipped list rather than merely being a string. A
    // hand-edited `"locale": "klingon"` would otherwise be handed to i18next,
    // which falls back to English — leaving Settings showing a language the
    // application is not in.
    locale: typeof locale === 'string' && LOCALE_CODES.includes(locale) ? locale : null,
    panels: moved ? DEFAULTS.panels : readFlags(source.panels, PANEL_IDS, DEFAULTS.panels),
    // ⛔ **Shape-checked here, VALUE-checked in Rust.** This side only has to
    // know it is an object with the right fields; whether 12 345 Hz is a rate
    // the engine will open is the encoder's question, and
    // `ExportSettings::sanitised` is where it is asked. ⚠ Splitting it the
    // other way — validating rates here — would be a second list of rates,
    // which is the thing TASK-097A exists to prevent.
    export: readExport(source.export),
    shortcuts: readShortcuts(source.shortcuts),
    eula: readEula(source.eula),
    dismissedCrash:
      typeof source.dismissedCrash === 'string' && source.dismissedCrash !== ''
        ? source.dismissedCrash
        : null,
    panelSizes: readSizes(source.panelSizes, SPLIT_IDS, DEFAULTS.panelSizes, splitMin),
    // ⛔ No `skipSplash` (TASK-1342, the owner 2026-12-04): the intro plays on the first run only,
    // decided in Rust from its own `splashSeen` record (`wavelyne_app::prefs::splash_plays`), so an
    // older file's choice is read past here and, not kept, never written back.
    // ⚠ Checked against the shipped list rather than merely being a string: a
    // hand-edited `"countIn": "bars-97"` would otherwise reach the engine as a
    // ninety-seven-bar count-in, which the transport would bound but which
    // nothing in the interface could explain.
    countIn: isCountInId(source.countIn) ? source.countIn : DEFAULTS.countIn,
    // ⛔ **`!== false`, not `=== true`, and the asymmetry with a `=== true` flag
    // above is deliberate.** The safe direction for the splash is to show it, so
    // anything that is not exactly `true` means show. The safe direction here is
    // the opposite: the board is open by default, so anything that is not
    // exactly `false` — a missing key, a file written by an older build, a
    // hand-edited `"keyboardOpen": "no"` — leaves it open rather than hiding a
    // feature the producer never chose to hide.
    keyboardOpen: source.keyboardOpen !== false,
    editorLanes: readLanes(source.editorLanes),
    stage: readStage(source.stage),
    // ⚠ **`=== true`**: folded is the default, so a missing key — a document
    // from before the key existed — keeps the room the owner asked for.
    mixerKnobs: source.mixerKnobs === true,
    // ⚠ A style this build knows, or both: a document from before the VU
    // meters gets them, as a new one does.
    mixerMeters: METER_STYLES.find((style) => style === source.mixerMeters) ?? 'both',
    // ⚠ A whole number inside the range, or the line-up level.
    vuReferenceDb:
      typeof source.vuReferenceDb === 'number' &&
      Number.isInteger(source.vuReferenceDb) &&
      source.vuReferenceDb >= VU_REFERENCE_DB.min &&
      source.vuReferenceDb <= VU_REFERENCE_DB.max
        ? source.vuReferenceDb
        : VU_REFERENCE_DB.rest,
    // ⚠ **`!== false`, like `keyboardOpen`**: on is the default, so a document
    // from before the switch existed leaves them on. ⛔ And it is the rule
    // `wavelyne_app::uisfx::on_in` applies to the same key, so the page and
    // the engine cannot read one document two ways.
    interfaceSounds: source.interfaceSounds !== false,
    motion: readMotion(source.motion),
    accessibility: readAccessibility(source.accessibility),
    // ⚠ Against its list: an unknown value draws at sixty, never at a rate nobody chose.
    frameRate: FRAME_RATES.find((rate) => rate === source.frameRate) ?? 'sixty',
    collaboration: readCollaboration(source.collaboration),
    prompter: readPrompter(source.prompter),
    // ⛔⛔ **`=== true`, and the safe direction is the one that contacts
    // nobody.** The same rule a `=== true` flag carries, for a sharper reason: this
    // is the difference between an application that opens a socket at launch
    // and one that does not. ⚠ **Rust applies exactly this rule to exactly this
    // key** (`prefs::flag_in`), so a document the two read differently is a
    // document that cannot exist.
    updateCheckAtLaunch: source.updateCheckAtLaunch === true,
    // ⚠ **`=== true`**: off unless the document says otherwise, word for word.
    headphoneDownloads: source.headphoneDownloads === true,
    // ⚠ **`=== true`, the same rule as the key above.** A missing key is "not
    // asked", so a document written by an older build asks the question once --
    // which is right: that producer never was asked.
    updateCheckAsked: source.updateCheckAsked === true,
    // ⚠ A non-string, an empty string and a missing key are all `null` — "never
    // checked" — rather than something that renders as an invalid date.
    updateLastChecked:
      typeof source.updateLastChecked === 'string' && source.updateLastChecked !== ''
        ? source.updateLastChecked
        : null,
    // ⚠ **`=== true`**: a hand-edited `"tutorialFinished": "yes"` is not a yes,
    // and the safe direction is the one that leaves the ✓ off.
    tutorialFinished: source.tutorialFinished === true,
    // ⚠ A yes or a no; anything else — a missing key, a hand-edited `"no"` — is
    // no choice made, and the language decides.
    lyricSpelling: typeof source.lyricSpelling === 'boolean' ? source.lyricSpelling : null,
    perfMeter: readPerfMeter(source.perfMeter),
  };
}

/**
 * ⛔ **The performance meter's settings from a stored document** — TASK-638.
 *
 * ⚠ **`!== false` for each switch**, like `keyboardOpen`: the meter and its three figures are
 * on by default, so a missing key — a document from before the meter — shows them, and only an
 * exact `false` hides one. A `reads` the list does not have is the mean.
 */
function readPerfMeter(source: unknown): PerfMeterPrefs {
  if (!isRecord(source)) return DEFAULTS.perfMeter;
  const figures = isRecord(source.figures) ? source.figures : {};
  return {
    show: source.show !== false,
    figures: {
      audio: figures.audio !== false,
      cpu: figures.cpu !== false,
      ram: figures.ram !== false,
    },
    reads: PERF_READS.find((known) => known === source.reads) ?? 'mean',
  };
}

/**
 * ⛔ **The prompter's settings from a stored document, clamped rather than
 * merely type-checked.**
 *
 * ⚠ **The same care `readSizes` takes, and for the sharper reason.** A
 * hand-edited `"size": 9` is a prompter a singer cannot read with nothing on
 * screen to say why, and a `"glideMs": 90000` is words that arrive a minute and
 * a half after the bar they belong to. Both are reachable with a text editor and
 * neither has a way back through the interface.
 */
function readPrompter(source: unknown): PrompterSettings {
  if (!isRecord(source)) return DEFAULTS.prompter;
  const glide = source.glideMs;
  return {
    // ⛔ Through the one clamp, which is the only thing that can make a
    // `PrompterSize` — see [`clampPrompterSize`].
    size: clampPrompterSize(typeof source.size === 'number' ? source.size : DEFAULTS.prompter.size),
    glideMs:
      typeof glide === 'number' && Number.isFinite(glide)
        ? Math.min(Math.max(Math.round(glide), 0), PROMPTER_GLIDE_MAX_MS)
        : DEFAULTS.prompter.glideMs,
    // ⚠ `=== true`, so a hand-edited `"mirror": "yes"` is not a yes. The safe
    // direction is the plain picture.
    mirror: source.mirror === true,
    contrast: source.contrast === true,
  };
}

/**
 * ⛔ **The stage's settings from a stored document, field by field** — TASK-373.
 *
 * ⚠ Each against its own list, as `readMotion` below: a hand-edited
 * `"keyLabels": "some"` must not reach the stage's labels, which draw a mode
 * they do not know as no name at all — and a key named for nobody looks broken.
 */
function readStage(source: unknown): StagePrefs {
  if (!isRecord(source)) return DEFAULTS.stage;
  return {
    keyLabels: KEY_LABELS.find((known) => known === source.keyLabels) ?? 'all',
    // ⚠ `=== true`: off is the default, and a `"yes"` is not a yes.
    fingerNumbers: source.fingerNumbers === true,
    leftHanded: source.leftHanded === true,
    fretWire: readFretWire(source.fretWire),
    kitLeftHanded: source.kitLeftHanded === true,
    // ⚠ Each against its own list: a hand-edited `"quality": "ultra"` is Auto, a tone of 7 the third.
    quality: QUALITY_PREFS.find((known) => known === source.quality) ?? 'auto',
    skinTone: TONES.find((known) => known === source.skinTone) ?? DEFAULT_TONE,
  };
}

/**
 * ⛔ **Each neck's fret wire from a stored document** — TASK-374: only a neck that offers the
 * choice, only a profile and a metal the stage has; ⚠ anything else is that neck's built wire,
 * so a hand-edited `"profile": "huge"` never reaches the frets the fingertips press onto.
 */
function readFretWire(source: unknown): StagePrefs['fretWire'] {
  if (!isRecord(source)) return {};
  const out: Partial<Record<WireNeck, WireChosen>> = {};
  for (const neck of WIRE_NECKS) {
    const wire = source[neck];
    if (!isRecord(wire)) continue;
    const profile = WIRE_PROFILES.find((known) => known === wire.profile);
    const material = WIRE_METALS.find((known) => known === wire.material);
    if (profile !== undefined && material !== undefined) out[neck] = { profile, material };
  }
  return out;
}

/** Reduced motion from a stored document, shape-checked. */
/** Settings ▸ Accessibility from a stored document, each field against its list. */
function readAccessibility(source: unknown): AccessibilityPrefs {
  if (!isRecord(source)) return DEFAULTS.accessibility;
  const vision = COLOR_VISIONS.find((v) => v === source.colorVision);
  const contrast = CONTRAST_CHOICES.find((c) => c === source.contrast);
  const scale = TEXT_SCALES.find((v) => v === source.textScale);
  return {
    colorVision: vision ?? DEFAULTS.accessibility.colorVision,
    contrast: contrast ?? DEFAULTS.accessibility.contrast,
    textScale: scale ?? DEFAULTS.accessibility.textScale,
  };
}

function readMotion(source: unknown): MotionPrefs {
  // ⚠ An unknown `reduce` leaves the system in charge — never the other way round.
  // ⛔ An older file's `speed` is read past (TASK-1344): not kept, so never written back.
  if (!isRecord(source)) return DEFAULTS.motion;
  return { reduce: source.reduce === 'reduce' ? 'reduce' : 'followSystem' };
}

/**
 * ⛔ **The room's network settings from a stored document, shape-checked.**
 *
 * ⚠ **Field by field**, the same care `readExport` takes and for a sharper
 * reason: these values are handed straight to `RTCPeerConnection`, so a
 * hand-edited `"stun": "everything"` would be a string where ICE wants a list
 * and a room that never opens with nothing on screen to say why.
 */
function readCollaboration(source: unknown): CollaborationSettings {
  if (!isRecord(source)) return DEFAULTS.collaboration;
  const stun = Array.isArray(source.stun)
    ? source.stun.filter((url): url is string => typeof url === 'string' && url.trim() !== '')
    : DEFAULTS.collaboration.stun;
  return {
    stun,
    stunDisabled: source.stunDisabled === true,
    turn: readTurn(source.turn),
    handle: typeof source.handle === 'string' ? source.handle.slice(0, MAX_HANDLE_CHARS) : '',
  };
}

/**
 * ⛔ **A TURN entry, or nothing.**
 *
 * ⚠ **All three fields or none.** A URL with no credentials is not a relay ICE
 * can use, and handing over a half-filled entry would make every gathering wait
 * out that server's timeout for a connection it was never going to get.
 */
function readTurn(source: unknown): TurnCredentials | null {
  if (!isRecord(source)) return null;
  const { url, username, credential } = source;
  if (typeof url !== 'string' || url.trim() === '') return null;
  if (typeof username !== 'string' || typeof credential !== 'string') return null;
  return { url: url.trim(), username, credential };
}

interface PreferencesState extends Preferences {
  /** Has the stored document been read yet? */
  readonly loaded: boolean;
  /** Merges a patch, applies it, and schedules the write. */
  readonly update: (patch: Partial<Preferences>) => void;
}

let writeTimer: ReturnType<typeof setTimeout> | undefined;

/**
 * ⛔⛔ **WHAT THIS WINDOW CHANGED AND HAS NOT WRITTEN YET** — CRS4/CRB3, code
 * review 2026-09-24.
 *
 * ▶ `update()` used to write EVERY key of `DEFAULTS`, from this window's own
 * copy. Each detached panel is its own webview with its own copy, read once at
 * startup — so a producer who changed the theme in the main window and then
 * dragged a splitter in the detached mixer got the OLD theme back: the mixer's
 * write carried the theme it had read at launch. Locale, shortcuts, sizes, the
 * prompter's size: every setting, lost to whichever window wrote last.
 *
 * ⛔ **So a window writes the keys it CHANGED and nothing else**, onto the
 * document as it is on disk at that moment — see [[write]].
 */
let pending: Record<string, unknown> = {};

/**
 * ⚠ **The keys a write has taken and Rust has not yet answered for**, so a
 * re-read racing it does not put their old values back on screen — see
 * [[rereadPreferences]] — and a flush while its read is out is carried by it
 * rather than overwritten.
 *
 * ⛔ **Kept until `preferences_write` ANSWERS, not until it is sent** — fix-dock,
 * M4's release window (2026-11-02). Rust answers reads and writes in the order
 * they were asked, so a re-read asked while the write was reading is answered
 * with the document from before it; forgotten on sending, nothing was laid over
 * that, and the main window's own ⇱ went back to docked until the next
 * `prefs` counter (`preferences.crossing.test.ts`).
 */
let landing: Record<string, unknown> = {};

/** ⚠ Whether a [[write]] is between its read and its store. */
let reading = false;

/**
 * ⛔⛔ **THE PARTS OF ONE SETTING THAT CHANGED** — #15, sync/session review of
 * 2026-09-25.
 *
 * ▶ The splits, the panels, the shortcuts, the export defaults, the room's and
 * the prompter's settings are each ONE key holding an object, and a window
 * sent the whole object — its own copy of it. A detached mixer dragging its
 * own split sent the explorer's width it had read at launch, and put it back
 * over the one the main window had just set.
 *
 * ⛔ **So an object that was an object is sent as the parts that moved**, and a
 * part that is gone is sent as `null` — a shortcut put back to its default.
 * `prefs::merge_patch` in Rust merges them one level deep; [[patched]] is the
 * same rule on this side.
 */
function partsChanged(
  before: Record<string, unknown>,
  after: Record<string, unknown>,
): Record<string, unknown> {
  const changed: Record<string, unknown> = {};
  for (const [part, value] of Object.entries(after)) {
    if (JSON.stringify(value) !== JSON.stringify(before[part])) changed[part] = value;
  }
  for (const part of Object.keys(before)) {
    if (!(part in after)) changed[part] = null;
  }
  return changed;
}

/**
 * ⚠ **Two patches as one**, the newer winning — part by part inside an object,
 * so a second drag of one split does not forget the first drag of another.
 * A `null` part stays: it is the instruction to take that part away.
 */
function laterPatch(
  older: Record<string, unknown>,
  newer: Record<string, unknown>,
): Record<string, unknown> {
  const out = { ...older };
  for (const [key, value] of Object.entries(newer)) {
    const had = out[key];
    out[key] = isRecord(value) && isRecord(had) ? { ...had, ...value } : value;
  }
  return out;
}

/**
 * ⛔ **A patch applied to a document — the rule `prefs::merge_patch` applies
 * in Rust**, so what this window believes is on disk is what is on disk. Each
 * key it names is set; an object into an object is merged one level deep, a
 * `null` part taking that part away.
 */
function patched(
  base: Record<string, unknown>,
  patch: Record<string, unknown>,
): Record<string, unknown> {
  const out = { ...base };
  for (const [key, value] of Object.entries(patch)) {
    if (!isRecord(value)) {
      out[key] = value;
      continue;
    }
    const had = out[key];
    const parts: Record<string, unknown> = isRecord(had) ? { ...had } : {};
    for (const [part, next] of Object.entries(value)) {
      if (next === null) delete parts[part];
      else parts[part] = next;
    }
    out[key] = parts;
  }
  return out;
}

/**
 * ⚠ **The write in flight**, so the next one starts after it. Two reads before
 * either write would each miss the other's keys.
 */
let writing: Promise<void> = Promise.resolve();

/** Reads the stored document's text, wherever this build keeps it. */
async function readStored(): Promise<string | undefined> {
  if (hasBackend()) {
    return callBackend<string | null>('preferences_read').then((value) => value ?? undefined);
  }
  try {
    return localStorage.getItem(BROWSER_KEY) ?? undefined;
  } catch {
    return undefined;
  }
}

/** A stored document's text as an object, or `undefined` for none or garbage. */
function documentOf(text: string | undefined): Record<string, unknown> | undefined {
  if (text === undefined) return undefined;
  try {
    const parsed: unknown = JSON.parse(text);
    return isRecord(parsed) ? parsed : undefined;
  } catch {
    return undefined;
  }
}

/**
 * Puts a document where this build keeps it.
 *
 * ⛔⛔ **Rust is sent the PATCH, not the document** — CRS4/CRB3. `patch` is only
 * the keys this window changed; `preferences_write` merges them into the file
 * one key at a time under one lock, so two windows writing at the same instant
 * both keep their keys — the race [[write]] could only narrow. ⚠ The browser
 * build has no second writer and keeps the whole document.
 *
 * ⚠ Settles when Rust has answered — see [[landing]] for who waits on it.
 */
async function store(next: Record<string, unknown>, patch: Record<string, unknown>): Promise<void> {
  if (hasBackend()) {
    await callBackend('preferences_write', { document: JSON.stringify(patch) });
    return;
  }
  const text = JSON.stringify(next, null, 2);
  try {
    localStorage.setItem(BROWSER_KEY, text);
  } catch {
    // ⚠ Private browsing, a full quota, storage disabled by policy. There is
    // nothing useful to do and nothing to tell the user: the application works,
    // it just will not remember. Failing louder than this would be a modal
    // about a preference.
  }
}

/**
 * ⛔ **Writes what this window changed onto what is on disk NOW.**
 *
 * ⚠ **Re-read just before the write**, so this window's own copy of the
 * document carries another window's keys written since it started. ⛔ What
 * reaches Rust is the patch alone — see [[store]]: `preferences_write` merges it
 * per key under one lock, which is what closes the race between two windows
 * writing in the same instant (CRS4).
 */
function write(): Promise<void> {
  writing = writing.then(async () => {
    if (Object.keys(pending).length === 0) return;
    landing = { ...pending };
    pending = {};
    reading = true;
    try {
      // ⚠ A missing or unreadable file is not a reason to lose the change: what
      // this window last read stands in for it.
      const base = documentOf(await readStored()) ?? document;
      // ⚠ `landing`, read AFTER the await: a flush while the read was out
      // added its keys to it — see [[flushPreferences]]. ⛔ #15: part by part.
      document = patched(base, landing);
      const sent = store(document, landing);
      reading = false;
      // ⛔ And `landing` stands until Rust has it — see its note (fix-dock).
      await sent;
    } finally {
      reading = false;
      landing = {};
    }
  });
  return writing;
}

function scheduleWrite(): void {
  if (writeTimer !== undefined) clearTimeout(writeTimer);
  writeTimer = setTimeout(() => {
    writeTimer = undefined;
    void write();
  }, WRITE_DELAY_MS);
}

/**
 * Writes now, if a write is pending.
 *
 * ⛔ **Without this the debounce eats the last change before a quit.** Drag a
 * splitter and close the window inside 250 ms — which is what closing a window
 * feels like — and the timer never fires: the size is correct on screen, gone
 * on disk, and back to the default next launch. Found by `resize.spec.ts`,
 * which reloaded the page straight after a drag and got 280 px where it had
 * just set 370.
 *
 * ⛔ **Sent AT ONCE, with no read in front of it** — which is the whole point
 * of a flush: a page being torn down may never see a read come back, and
 * `UpdateConsent` (CRB7) needs the write on the wire before the check that
 * reads it. ⚠ So it is written onto what this window last read — refreshed on
 * every focus by [[rereadPreferences]] and after every [[write]] — and carries
 * only the keys this window changed (CRS4).
 */
export function flushPreferences(): void {
  if (writeTimer === undefined) return;
  clearTimeout(writeTimer);
  writeTimer = undefined;
  // ⚠ A write whose read is still out stores after this one: it must carry
  // these keys too, or it puts their old values back.
  if (reading) landing = laterPatch(landing, pending);
  const patch = laterPatch(landing, pending);
  document = patched(document, patch);
  pending = {};
  void store(document, patch);
}

/**
 * ⚠ `pagehide` rather than `beforeunload`. `beforeunload` is unreliable in
 * webviews and on mobile, and it is the one browsers increasingly ignore;
 * `pagehide` fires on the paths that actually happen here — the window closing,
 * a reload, and the webview being torn down.
 *
 * ⚠ Registered at module scope rather than in a component. A React effect's
 * cleanup does not run when the process goes, which is precisely the case this
 * covers.
 */
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', flushPreferences);
  // A minimised or backgrounded window may be killed without another event.
  window.addEventListener('visibilitychange', () => {
    if (window.document.visibilityState === 'hidden') flushPreferences();
  });
  // ⛔ **A window coming to the front reads what the others changed** — CRS4.
  // See [[rereadPreferences]].
  window.addEventListener('focus', () => {
    void rereadPreferences();
  });
  // ⚠ And, since layout 8, whenever another window writes — `state/windows.ts`
  // watches the `prefs` counter on the meter snapshot.
}

export const usePreferences = create<PreferencesState>((set, get) => ({
  ...DEFAULTS,
  loaded: false,
  update: (patch) => {
    const before: Record<string, unknown> = { ...get() };
    set(patch);
    // ⛔ **Only the keys this patch names, and only keys the document has** —
    // CRS4, see [[pending]]. ⚠ `DEFAULTS` is still the one declaration of what
    // the document contains, so a key not in it cannot reach the disk.
    for (const [key, value] of Object.entries(patch)) {
      if (!(key in DEFAULTS)) continue;
      // ⛔ #15: of an object, only the parts that moved — see [[partsChanged]].
      const had = before[key];
      const change = isRecord(had) && isRecord(value) ? partsChanged(had, value) : value;
      pending = laterPatch(pending, { [key]: change });
    }
    scheduleWrite();
  },
}));

/**
 * ⛔ **What is told when another window's preferences arrive** — the theme is
 * put on `<html>` by `state/theme.ts`, the language by whoever owns i18next.
 * ⚠ Registered rather than imported: `theme.ts` imports this module.
 */
type Follower = (next: Preferences, before: Preferences) => void;
const followers = new Set<Follower>();

/** Registers a [[Follower]]. Returns the unregister. */
export function whenPreferencesArrive(follow: Follower): () => void {
  followers.add(follow);
  return () => {
    followers.delete(follow);
  };
}

/**
 * ⛔⛔ **READS THE DOCUMENT AGAIN, AND TAKES WHAT OTHER WINDOWS CHANGED** —
 * CRS4, 2026-09-24.
 *
 * ▶ Every window read the file once, at startup, and never again — so a theme
 * chosen in the main window never reached a detached one. ⚠ **On focus**, the
 * cheap interim: a producer changes a setting in one window and then looks at
 * another. ⛔ And now the real signal too: the `prefs` serial on the meter
 * snapshot, bumped by `preferences_write` the way the seam's is — see
 * `state/windows.ts` (layout 8).
 *
 * ⚠ **This window's own unwritten changes win** over the file: they are newer
 * than anything on it. ⚠ Only keys whose value actually changed are set, so a
 * focus that found nothing new re-renders nothing.
 */
export async function rereadPreferences(): Promise<void> {
  if (!usePreferences.getState().loaded) return;
  const stored = documentOf(await readStored());
  if (stored === undefined) return;
  document = stored;
  const before = usePreferences.getState();
  // ⛔ #15: part by part, so this window's unwritten split does not bring its
  // stale copy of every other split with it.
  const next = parsePreferences(patched(stored, laterPatch(landing, pending)));
  const changed = Object.fromEntries(
    (Object.keys(next) as (keyof Preferences)[])
      .filter((key) => JSON.stringify(next[key]) !== JSON.stringify(before[key]))
      .map((key) => [key, next[key]]),
  );
  if (Object.keys(changed).length === 0) return;
  usePreferences.setState(changed);
  for (const follow of followers) follow(next, before);
}

/**
 * Reads the stored document and applies it.
 *
 * ⚠ Called once, from `main.tsx`, **before the first render**. Rendering at
 * defaults and then correcting is a visible flash of the wrong layout on every
 * launch, and on a slow disk it is a long one.
 *
 * ⛔ A corrupt file is a first run, not a crash. It is also not silently
 * deleted: the next write replaces it, and until then the bad bytes are still
 * there for anybody debugging.
 */
export async function loadPreferences(): Promise<void> {
  const text = await readStored();
  if (text !== undefined) document = documentOf(text) ?? {};
  const read = parsePreferences(document);
  usePreferences.setState({ ...read, loaded: true });
  // ⛔⛔ **THE LAYOUT'S ONE MOVE IS WRITTEN ON THE LAUNCH THAT MAKES IT** —
  // TASK-398B, see [`LAYOUT_VERSION`]. Unwritten, the next launch would move
  // the producer's own changes away again. ⚠ A first run too: its document has
  // no version either, and its first toggle must not be undone at the next
  // launch. ⚠ The patch names only the version and the two maps, so a size, a
  // theme or Rust's `window` is never rewritten by it.
  if (layoutMoved(document)) {
    pending = laterPatch(pending, {
      layoutVersion: LAYOUT_VERSION,
      panels: read.panels,
      poppedOut: read.poppedOut,
    });
    scheduleWrite();
  }
}

/**
 * Forgets everything, in memory and on disk.
 *
 * ⚠ Exists for the tests, which otherwise leak state between files through a
 * module-level `document` and a pending timer.
 */
export function resetPreferencesForTest(): void {
  if (writeTimer !== undefined) clearTimeout(writeTimer);
  writeTimer = undefined;
  document = {};
  pending = {};
  landing = {};
  reading = false;
  writing = Promise.resolve();
  usePreferences.setState({ ...DEFAULTS, loaded: false });
}
