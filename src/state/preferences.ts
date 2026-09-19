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

import { LOCALE_CODES } from '../i18n/locales';
import type { ShortcutId } from '../lib/shortcuts';
import type { ExportSettings } from '../bindings/ExportSettings';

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
export const PANEL_IDS = ['explorer', 'patterns', 'editor', 'mixer', 'room'] as const;

/** One of Wavelyne's togglable regions. */
export type PanelId = (typeof PANEL_IDS)[number];

/**
 * ⛔⛔ **WHAT FILLS THE CENTRE: THE TIMELINE, OR THE RACK.**
 *
 * ▶ Owner, 2026-09-16: *"ensure that the patterns and the arrangement view
 * replace each other and that they have toggles like the other buttons at the
 * top right"*. So this is a SWITCH, not two flags — exactly one of the two is
 * on screen, always.
 *
 * ⛔ **That is what keeps the arrangement's old rule intact.** `DETACHABLE_IDS`
 * records why the timeline has no show/hide button: *"hiding it would leave a
 * DAW with nowhere to put a clip"*. A switch never leaves the centre empty —
 * the timeline is one press away and the lit button says which view you are in
 * — so the concern that rule protects against cannot happen here.
 */
export const CENTRE_VIEWS = ['arrangement', 'patterns'] as const;

/** Which of the two the centre is showing. */
export type CentreView = (typeof CENTRE_VIEWS)[number];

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
 */
export const DETACHABLE_IDS = [...PANEL_IDS, 'arrangement', 'prompter'] as const;

/** One of Wavelyne's regions that can live in its own window. */
export type DetachableId = (typeof DETACHABLE_IDS)[number];

/**
 * The four resizable boundaries, and the region each one sizes.
 *
 * ⚠ Explorer and Generators share the left column and there is deliberately no
 * splitter between them: they take half each when both are showing and all of
 * it when one is. A fifth splitter inside a 280 px column is a control nobody
 * can hit and a number nobody wants to choose.
 */
export const SPLIT_IDS = ['explorer', 'room', 'editor', 'mixer'] as const;

/** One of the resizable boundaries. */
export type SplitId = (typeof SPLIT_IDS)[number];

/** How small a region may be dragged before it is simply hidden instead. */
export const SPLIT_MIN = 140;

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
   * ⛔ **Which view fills the centre** — see {@link CENTRE_VIEWS}.
   *
   * ⚠ Remembered, because a producer who works in the rack should not be put
   * back on the timeline by every relaunch.
   */
  readonly centreView: CentreView;
  /**
   * The interface language, or `null` to follow the operating system.
   *
   * ⚠ `null` is a real value and it is the default. Storing the resolved
   * language on first run would freeze a user on whatever their machine said
   * that day, which is the opposite of what following the OS means.
   */
  readonly locale: string | null;
  /** Which regions are showing. */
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
   * Go straight to the application, without the splash.
   *
   * ⛔ **Rust decides whether to honour it**, and only once the splash has
   * actually played through once on this machine. The splash is mandatory the
   * first time — the same rule FL Studio has — so this cannot be planted in the
   * file to skip a title card nobody has seen.
   *
   * ⚠ The record it is checked against (`splashSeen`) is **not** in this type
   * on purpose. It is written by Rust when the splash window closes and is
   * preserved through the front end's writes by `window::merge_preferences`,
   * exactly like `window` — one owner per key is what keeps two processes
   * writing one file from erasing each other.
   */
  readonly skipSplash: boolean;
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

/** A TURN server as ICE wants it. */
export interface TurnCredentials {
  readonly url: string;
  readonly username: string;
  readonly credential: string;
}

/**
 * ⚠ `room` opens showing, and it is not empty when it does — it carries
 * § 8.7's "Nobody else is here" state. A panel that defaults to hidden is a
 * feature most users never find.
 */
/**
 * ⛔ **An export block from a stored document, shape-checked.**
 *
 * ⚠ **Field by field with a default each**, rather than accepting the object
 * whole. A settings file written by a later version carries fields this one has
 * never heard of, and one written by a hand carries whatever was typed —
 * neither should stop the section opening.
 */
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
    writes: isTheOldWritesDefault(writes)
      ? { ...DEFAULTS.export.writes }
      : {
          // ⚠ `!== false` rather than `=== true` for the master: a document
          // missing the field entirely should still bounce a mix, which is what
          // somebody means by "export" when they have not said otherwise.
          master: writes.master !== false,
          stems: writes.stems === true,
          midi: writes.midi === true,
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
  // ⛔ **The timeline, on a fresh install.** It is what a DAW opens on, and
  // the rack is a place you go rather than a place you start.
  centreView: 'arrangement',
  locale: null,
  // ⚠ **Every region opens showing, the rack included.** ▶ It was `false` for
  // one CI run on a width argument — a fifth region takes room from the
  // arrangement — and `panel-buttons.spec`'s *"every region opens showing, so
  // every button opens lit"* is the product's own rule, stated as a gate. ⛔ A
  // feature the owner asked for by name is not one to hide behind a button they
  // have to find; `Region` already collapses below the design width, which is
  // the mechanism that answers the width argument.
  panels: { explorer: true, patterns: true, editor: true, mixer: true, room: true },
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
  panelSizes: { explorer: 280, room: 240, editor: 260, mixer: 160 },
  // ⚠ The splash plays by default. Whether the setting above is honoured is
  // decided in Rust, which also owns the `splashSeen` record it depends on —
  // see the note on `skipSplash`.
  skipSplash: false,
  // ⛔ Off. See the field.
  countIn: 'off',
  // ⚠ **Open**, so the board is found. See the field's own note.
  keyboardOpen: true,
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
  // ⛔ **Not yet asked**, which is what a fresh install is. The first run puts
  // the question up; every run after that reads the answer.
  updateCheckAsked: false,
  updateLastChecked: null,
};

/** Where the document lives when there is no Rust side — `vite dev`, Playwright. */
const BROWSER_KEY = 'freally-wavelyne.preferences';

/**
 * ⛔ **The longest handle a peer may announce.**
 *
 * ⚠ **Bounded here as well as in the room**, because this one is bounded against
 * a *file* rather than against a peer: a hand-edited preferences document with a
 * megabyte in this field would be broadcast to everybody the moment a room
 * opened. ▶ The relay's own `MAX_BODY_BYTES` is the check that matters for
 * somebody else's handle; this is the check for your own.
 */
export const MAX_HANDLE_CHARS = 40;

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
): Record<K, number> {
  const source = isRecord(raw) ? raw : {};
  return Object.fromEntries(
    keys.map((key) => {
      const value = source[key];
      const usable = typeof value === 'number' && Number.isFinite(value);
      return [key, usable ? Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, value)) : fallback[key]];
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
  return {
    // ⛔ An unrecognised value falls back to `system`. A hand-edited
    // `"theme": "midnight"` must not reach `applyTheme`, which would write it
    // straight onto `<html>` and match no selector at all — an application with
    // no colours.
    theme: theme === 'light' || theme === 'dark' || theme === 'system' ? theme : DEFAULTS.theme,
    // ⚠ Checked against the shipped list, like `theme` and `locale` above: a
    // hand-edited value must fall back rather than leave the centre drawing
    // neither view.
    centreView: CENTRE_VIEWS.includes(source.centreView as CentreView)
      ? (source.centreView as CentreView)
      : DEFAULTS.centreView,
    // ⚠ Checked against the shipped list rather than merely being a string. A
    // hand-edited `"locale": "klingon"` would otherwise be handed to i18next,
    // which falls back to English — leaving Settings showing a language the
    // application is not in.
    locale: typeof locale === 'string' && LOCALE_CODES.includes(locale) ? locale : null,
    panels: readFlags(source.panels, PANEL_IDS, DEFAULTS.panels),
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
    panelSizes: readSizes(source.panelSizes, SPLIT_IDS, DEFAULTS.panelSizes),
    // ⚠ `=== true` rather than truthiness: a hand-edited `"skipSplash": "yes"`
    // is not a yes, and the default is the safe direction — show the splash.
    skipSplash: source.skipSplash === true,
    // ⚠ Checked against the shipped list rather than merely being a string: a
    // hand-edited `"countIn": "bars-97"` would otherwise reach the engine as a
    // ninety-seven-bar count-in, which the transport would bound but which
    // nothing in the interface could explain.
    countIn: isCountInId(source.countIn) ? source.countIn : DEFAULTS.countIn,
    // ⛔ **`!== false`, not `=== true`, and the asymmetry with `skipSplash`
    // above is deliberate.** The safe direction for the splash is to show it, so
    // anything that is not exactly `true` means show. The safe direction here is
    // the opposite: the board is open by default, so anything that is not
    // exactly `false` — a missing key, a file written by an older build, a
    // hand-edited `"keyboardOpen": "no"` — leaves it open rather than hiding a
    // feature the producer never chose to hide.
    keyboardOpen: source.keyboardOpen !== false,
    collaboration: readCollaboration(source.collaboration),
    prompter: readPrompter(source.prompter),
    // ⛔⛔ **`=== true`, and the safe direction is the one that contacts
    // nobody.** The same rule `skipSplash` carries, for a sharper reason: this
    // is the difference between an application that opens a socket at launch
    // and one that does not. ⚠ **Rust applies exactly this rule to exactly this
    // key** (`prefs::flag_in`), so a document the two read differently is a
    // document that cannot exist.
    updateCheckAtLaunch: source.updateCheckAtLaunch === true,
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

/** Writes the merged document, wherever this build keeps it. */
function write(): void {
  const text = JSON.stringify(document, null, 2);
  if (hasBackend()) {
    void callBackend('preferences_write', { document: text });
    return;
  }
  try {
    localStorage.setItem(BROWSER_KEY, text);
  } catch {
    // ⚠ Private browsing, a full quota, storage disabled by policy. There is
    // nothing useful to do and nothing to tell the user: the application works,
    // it just will not remember. Failing louder than this would be a modal
    // about a preference.
  }
}

function scheduleWrite(): void {
  if (writeTimer !== undefined) clearTimeout(writeTimer);
  writeTimer = setTimeout(write, WRITE_DELAY_MS);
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
 */
export function flushPreferences(): void {
  if (writeTimer === undefined) return;
  clearTimeout(writeTimer);
  writeTimer = undefined;
  write();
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
}

export const usePreferences = create<PreferencesState>((set, get) => ({
  ...DEFAULTS,
  loaded: false,
  update: (patch) => {
    set(patch);
    const state = get();
    // ⛔ **Derived from `DEFAULTS`, not listed again.** `DEFAULTS` is already
    // this module's declaration of what the document contains; a second
    // hand-kept list here is a preference that applies live and never reaches
    // disk, and `preferences.read.test.ts` gates that every key is *read*, not
    // that every key is *written*.
    const persisted = Object.fromEntries(
      (Object.keys(DEFAULTS) as (keyof Preferences)[]).map((key) => [key, state[key]]),
    );
    // ⛔ Merge into the document rather than replacing it — `window` is Rust's.
    document = { ...document, ...persisted };
    scheduleWrite();
  },
}));

/**
 * Reads the stored document and applies it.
 *
 * ⚠ Called once, from `main.tsx`, **before the first render**. Rendering at
 * defaults and then correcting is a visible flash of the wrong layout on every
 * launch, and on a slow disk it is a long one.
 */
export async function loadPreferences(): Promise<void> {
  let text: string | undefined;
  if (hasBackend()) {
    text = await callBackend<string | null>('preferences_read').then((value) => value ?? undefined);
  } else {
    try {
      text = localStorage.getItem(BROWSER_KEY) ?? undefined;
    } catch {
      text = undefined;
    }
  }

  if (text !== undefined) {
    try {
      const parsed: unknown = JSON.parse(text);
      if (isRecord(parsed)) document = parsed;
    } catch {
      // ⛔ A corrupt file is a first run, not a crash. It is also not silently
      // deleted: the next write replaces it, and until then the bad bytes are
      // still there for anybody debugging.
      document = {};
    }
  }

  usePreferences.setState({ ...parsePreferences(document), loaded: true });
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
  usePreferences.setState({ ...DEFAULTS, loaded: false });
}
