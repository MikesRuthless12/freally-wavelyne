/**
 * ⛔⛔ **THE FILE EXPLORER, THE WAY ABLETON'S BROWSER IS SET UP.**
 *
 * ▶ Owner instruction: *"it should have a list like Plugins, Instruments, then
 * a button to Add Folder … you click that folder's name, and it shows only
 * what's in that folder in the file browser (root folder, subfolders, samples,
 * midi) … just like Ableton's browser is set up"*, with the arrows above it —
 * forward into the selected or last folder, back to the categories.
 *
 * ⛔ **Places, not one flat list.** The home screen is a short list of things
 * you navigate *into*, and the folders a producer has added are places too,
 * drawn by **name** rather than by path.
 */

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import {
  addFolder,
  forgetFolder,
  go,
  goBack,
  goForward,
  isFactory,
  refreshHome,
  laneOf,
  reloadWhereWeAre,
  useBrowser,
} from '../../state/browser';
import type { BrowseEntry } from '../../bindings/BrowseEntry';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { PluginFormat } from '../../bindings/PluginFormat';
import type { Unread } from '../../bindings/Unread';
import {
  dragMember,
  PLUGIN_DRAG_GROUP,
  startPointerDrag,
  type PointerDrag,
} from '../../lib/pointerDrag';
import { isBundledPlugin } from '../../state/bundledPlugins';
import { importPicked } from '../../state/intake';
import { addDevice, gapRefusal, pickUpPlugin, usePlugins, useRack } from '../../state/plugins';
import {
  clearTagFilter,
  hearInstrument,
  keepTagged,
  previewEntry,
  previewSetReverse,
  previewStop,
  refreshAxes,
  setPitchModFilter,
  toggleTagFamily,
  toggleTagRole,
  usePreview,
} from '../../state/preview';
import { addToPack, refreshPack, usePack } from '../../state/pack';
import { useRoom } from '../../state/room';
import { useMixer } from '../../state/seam';
import { refreshSoundbook, toggleStar, useSoundbook } from '../../state/soundbook';
import { IconButton, IconToggle } from '../kit/IconButton';
import { InsertPairButton } from '../devices/LowEndFaces';
import { tipOf } from '../kit/layer';
import { Segmented } from '../kit/Segmented';
import { IntakeMenu, type IntakeMenuTarget } from './IntakeMenu';
import { LocationBar } from './LocationBar';
import { ChainsPlace } from './ChainsPlace';
import { GridCell } from './GridCell';
import { PlaceFolders } from './PlaceFolders';
import { SoundsPlace } from './SoundsPlace';
import { TagFilter } from './TagFilter';
import {
  cellAt,
  focusCell,
  focusColumn,
  gridKeyDown,
  holding,
  NAME_COL,
  tabIndexAt,
  tabStop,
  type HeldCell,
} from './grid';
import { current, foldersOf } from './navigation';
import { useVirtualRows } from './virtualRows';
import { HardButton } from '../hardware/HardButton';

/**
 * ⛔⛔ **HOW LONG THE POINTER RESTS ON AN INSTRUMENT BEFORE IT PLAYS** —
 * TASK-382, *"moving onto an instrument plays the track's own MIDI through
 * it"*.
 *
 * ⚠ **A dwell, not the first pixel.** Crossing the list on the way to the rack
 * passes over a dozen rows, and a sound per row crossed is a browser that
 * shouts while the producer is going somewhere else. A third of a second is
 * long enough to mean *"this one"* and short enough to feel immediate. ⚠ The
 * keyboard and the click need no dwell: each is a decision already.
 */
const HOVER_AUDITION_MS = 350;

/**
 * ⛔ **What each format is called**, never translated — `VST3` and `CLAP` are
 * the formats' own names.
 *
 * ⚠ **A record rather than a ternary**, so a fourth format is a TypeScript
 * error here instead of silently rendering as whichever branch loses.
 */
const BADGE: Record<PluginFormat, string> = {
  stock: 'Wavelyne',
  vst3: 'VST3',
  clap: 'CLAP',
};

/**
 * ⛔ **What the browser says for each reason the library was not read**
 * (`Soundbook::unread`, F2-10). ⚠ A record, so a reason Rust adds is a
 * TypeScript error here rather than the damaged sentence: `unreadable` (F3P-8,
 * round three — a copy another program held as it was read) is not damaged,
 * and told to move it aside a producer would lose it for nothing.
 */
const LIBRARY_UNREAD: Record<Unread, string> = {
  damaged: 'browser.libraryDamaged',
  newer: 'browser.libraryNewer',
  unreadable: 'browser.libraryUnreadable',
};

/**
 * ⛔⛔ **THE MARK ON EVERY ROW THAT HAS PITCH MODULATION.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i also want to ensure that this app
 * actually 'filters' the 'pitch modulateable' instruments by a pill just like
 * 'Freally MIDI Master' does, so that way you know exactly which instruments
 * you can modulate the pitch within"*.
 *
 * ⚠ **The pill is half the answer and this is the other half.** A filter only
 * helps a producer who already knows to look for one; the mark tells the
 * producer who is just scrolling. Drawn on the 91 that **have** it rather than
 * the 157 that do not, because a mark's job is to say what a control will do —
 * and an absent mark beside an inert knob reads the same way.
 *
 * ⛔ **An inline SVG, not a text glyph.** `∿` (U+223F, the sine wave) is
 * absent from Noto Sans and drew an empty box — the same defect, found the same
 * way, in the other product. `currentColor` so it follows the row's own colour
 * into both themes.
 */
function PitchModMark({ label }: { label: string }) {
  return (
    <svg
      className="wavelyne-browser-pitchmod"
      viewBox="0 0 16 8"
      role="img"
      aria-label={label}
      focusable="false"
    >
      <title>{label}</title>
      <path
        d="M1 4c1.5-3 3.5-3 5 0s3.5 3 5 0"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

/**
 * ⛔⛔ **THE INSTRUMENT LIST'S COLUMNS** — TASK-437I's axe pass: the list is an ARIA grid
 * (`grid.ts`), its name and each action a cell, numbered the same in every row.
 *
 * ⚠ **One answer for the drawing and the walk.** A row draws exactly the cells `columnsOf` names,
 * and ↑/↓ ask it of rows the virtual window has not drawn — so an effect (no voice: no Hear) and
 * somebody else's plugin (no star, no PACK) are ragged rows the arrows and the eyes agree about.
 */
const COL = { name: NAME_COL, hear: 2, star: 3, pack: 4, add: 5, pair: 6 } as const;

/** ⚠ The grid's columns, said to a reader as `aria-colcount`. */
const COLUMN_COUNT = 6;

/**
 * ⛔ **The devices that come in as a pair** — TASK-610: Wavelyne Sub and Wavelyne Width, each
 * row with *Insert the pair* as a cell of its own (`pair`), so the keyboard's walk reaches it.
 */
const PAIRED = new Set(['sub', 'width']);

/** ⛔ The columns `device`'s row has, ascending. */
function columnsOf(device: DeviceRow): number[] {
  // ⚠ Only where there is something to hear (an effect has no voice); a sampler keeps its ▶,
  // whose refusal — *load a sample* — is a real answer. The star and PACK are the factory's.
  const factory = isFactory(device.typeId);
  return [
    COL.name,
    ...(device.canHear || device.needsSample ? [COL.hear] : []),
    ...(factory ? [COL.star, COL.pack] : []),
    COL.add,
    ...(PAIRED.has(device.typeId) ? [COL.pair] : []),
  ];
}

/**
 * ⛔⛔ **A FILTER WITH NO VISIBLE CONTROL MUST NOT ACT — AND THAT IS ONE VALUE,
 * NOT TWO `if`s THAT AGREE TODAY.**
 *
 * ▶ Owner, 2026-09-05: *"none of the MIDI effects are showing when i click to
 * add a MIDI effect, even though it says there are 16"*, and: *"the MIDI effects
 * list is completely empty, even though it shows i have 16 MIDI effects for the
 * count, there are no MIDI effects to drag in."*
 *
 * ⛔⛔ **THE COUNT AND THE LIST CAME FROM TWO PLACES AND ONLY ONE WAS FILTERED.**
 * The count is Rust's — `browser_home` → `PlaceRow.count` →
 * `devices_in(place).len()`, unfiltered, and it was right. The list ran through
 * `keepPitchMod` and `keepTagged` in **every** place, while the pitch-mod pills
 * and `TagFilter` were only ever DRAWN over the instruments. The filter state
 * lives in `usePreview` — module-level zustand — so it survives navigating away,
 * and every MIDI effect, audio effect and plugin row carries `pitchMod: false`,
 * `family: ''` and `roles: []`. So a producer who pressed one family pill while
 * browsing Instruments and then opened MIDI Effects met **zero rows and no
 * control that explained why**, beside a count still saying 16.
 *
 * ⛔ **Which is why the question is asked ONCE, here.** `drawn` decides both
 * halves: when the control is not on screen the predicate handed back is
 * `keepAll`, and there is no longer any way to spell *"narrow here, no pill
 * here"*. Two booleans agreeing today is the shape that produced the defect —
 * `devices.some(pitchMod)` and `place === 'instruments'` each already read like
 * a rule about the CONTROL, and nothing tied them to the predicates below.
 *
 * ⚠ **Not by clearing the filters on navigation.** Not applying a narrowing is
 * not the same as forgetting it: a producer glancing at another category and
 * coming back must find their pills exactly where they left them.
 */
interface Narrowing {
  /** The control, or `null` where it has nothing to say. */
  readonly control: ReactNode;
  /** ⛔ `keepAll` whenever `control` is `null` — that is the whole invariant. */
  readonly keep: (device: DeviceRow) => boolean;
}

/** ⚠ A control that is not on screen narrows nothing. */
const keepAll = (): boolean => true;

/** ⚠ No family chosen — one array, so a memo keyed on it does not churn. */
const NO_FAMILIES: readonly string[] = [];

/**
 * ⛔ **Builds the pair from one condition.**
 *
 * ⚠ **The control is a thunk**, so the branch that does not draw it does not
 * build it either — and, more to the point, so the reader cannot write a
 * `control` that ignores `drawn`.
 */
function narrowing(
  drawn: boolean,
  control: () => ReactNode,
  keep: (device: DeviceRow) => boolean,
): Narrowing {
  return drawn ? { control: control(), keep } : { control: null, keep: keepAll };
}

export function Browser() {
  const { t, i18n } = useTranslation();
  const home = useBrowser((store) => store.home);
  const history = useBrowser((store) => store.history);
  const devices = useBrowser((store) => store.devices);
  const listing = useBrowser((store) => store.listing);
  // ⚠ **Derived, never a second field.** § 2's closing rule — a `view` stored
  // beside the cursor is the value that can disagree with it.
  const view = current(history);
  /**
   * ⛔⛔ **WHICH OF THESE FOLDERS THE ROOM ALSO HAS** — TASK-106C.
   *
   * ⚠ **Empty outside a room**, which is what makes the badge absent rather
   * than wrong: a mark that said *"nobody else has this"* to a producer working
   * alone would be answering a question they had not asked.
   */
  const packs = useRoom((store) => store.packs);
  const packMark = useMemo(() => {
    const byPack = new Map(packs.map((each) => [each.root, each.verdict]));
    // ⚠ **Resolved once per row.** The first draft called the lookup four times
    // and `t()` twice per folder, and carried two `?? 'alone'` fallbacks that
    // could not be reached inside the branch that had already null-checked.
    return function mark(path: string) {
      const verdict = byPack.get(path);
      if (verdict === undefined) return null;
      const label = t(`folders.pack.${verdict}`);
      return (
        <span
          className="wavelyne-browser-pack"
          data-testid="browser-root-pack"
          data-verdict={verdict}
          data-tip={label}
        >
          {label}
        </span>
      );
    };
  }, [packs, t]);
  const filter = usePreview((store) => store.filter);
  const pitchMod = usePreview((store) => store.pitchMod);
  const tagFamilies = usePreview((store) => store.families);
  const tagRoles = usePreview((store) => store.roles);
  const axes = usePreview((store) => store.axes);

  // ⛔ **Asked for once**, not per navigation. The taxonomy is compiled in.
  // ⚠ The producer's stars and sounds (TASK-382) and the PACK rack with it:
  // each is Rust's, and each re-answers in full whenever it changes.
  useEffect(() => {
    void refreshAxes();
    void refreshSoundbook();
    void refreshPack();
  }, []);

  /** ⛔ The stars, as a set — a row asks once per render, 1,648 rows deep. */
  const starList = useSoundbook((store) => store.book.stars);
  const stars = useMemo(() => new Set(starList), [starList]);
  const starProblem = useSoundbook((store) => store.problem);
  /**
   * ⛔ F2-10 (M3's closeout, round two): **why the library on disk was not
   * read**, said the moment the browser opens — never an empty library in
   * silence. Rust names the reason (`Soundbook::unread`); the words are ours.
   */
  const libraryUnread = useSoundbook((store) => store.book.unread);
  const packFull = usePack((store) => store.view.slots.length >= store.view.max);
  const packMax = usePack((store) => store.view.max);
  const packBusy = usePack((store) => store.busy);

  // ⛔⛔ **THE SELECTED ROW, AND WHY IT EXISTS.**
  //
  // ▶ Owner instruction: *"left arrow plays the instrument backwards and right
  // arrow plays it forward when you click on it, and you should be able to
  // select the instrument to be able to do that as well"*.
  //
  // ⚠ **The list is a grid of rows, not a set of buttons** (TASK-437I; it was a
  // listbox until its rows' actions became cells). Clicking a name selects it;
  // ↑ and ↓ move that selection; on a name → plays it forwards and ← backwards.
  // That is what makes a browser of a hundred and ninety-seven instruments
  // something you can work through with one hand.
  const [selected, setSelected] = useState<string | null>(null);

  /**
   * ⛔ **The selected FILE, which is a different selection from the device
   * one above.** ⚠ One piece of state for both would make walking a folder
   * change which device the device list thinks is selected, and the two lists
   * are never on screen together — so a shared field could only ever be a
   * source of stale values, never of shared meaning.
   */
  const [selectedFile, setSelectedFile] = useState<string | null>(null);

  /**
   * ⛔ **The file row whose menu is open** — *Import as parts* (TASK-362). ⚠ A
   * right-click asks; a plain click still plays the file.
   */
  const [intakeAt, setIntakeAt] = useState<IntakeMenuTarget | null>(null);
  const closeIntake = useCallback(() => setIntakeAt(null), []);

  const allPlugins = usePlugins((store) => store.state?.index.plugins);
  // ⛔⛔ **`Plugins` MEANS SOMEBODY ELSE'S PLUGINS.**
  //
  // ▶ The scan index carries Wavelyne's own seventy-five too — that is the fix
  // that made the roster reachable at all. Now that they have their own places,
  // leaving them here would list every one of them twice and make *Plugins* the
  // only place a producer ever needed. ⚠ Ableton draws the same line.
  //
  // ⚠ **Filtered in a memo, not inside the selector.** A selector that builds a
  // new array on every call returns a different reference each time, and
  // zustand compares by reference — that is a re-render on every store read.
  //
  // ⛔⛔ **AND THE BACKEND DECIDES WHICH ONES, NOT THIS FILE.**
  //
  // ▶ Owner, 2026-09-04: *"if a lane cannot use certain VST's because it's a
  // MIDI plugin, then that should not be in the list"*, and *"it just depends on
  // which lane is selected"*.
  //
  // ⛔⛔ **`browser_place` WAS ALREADY BEING FETCHED FOR THIS PLACE AND THROWN
  // AWAY.** `load()` calls it for every place view and puts the answer in
  // `devices`; this branch rendered its own list off the plugins store instead,
  // re-spelling `format !== 'stock'` in a second language. So the round trip
  // happened, the rows arrived, and nothing looked at them — which is why a
  // filter added to `plugin_rows` would have changed nothing on screen.
  //
  // ⚠ **`devices` chooses, `scanned` draws.** The row needs the format badge and
  // the vendor column, which `DeviceRow` does not carry; rather than widen the
  // binding, the backend's list is used for *which* and the store's for *what to
  // show*. One rule, in Rust, where `chain::fits_track_kind` already lives.
  const scanned = useMemo(() => {
    // ⛔⛔ **THE BACKEND'S ROWS DRIVE THE LIST; THE STORE ONLY DRESSES IT.**
    //
    // ⚠ **It used to be the other way round**, and two things the backend had
    // already computed were thrown away: `plugin_rows` sorts by lowercased name
    // and sets `name` to `PluginIdentity::display_name()` — the **collapsed**
    // name — while the list iterated the store in directory-walk order and
    // printed the raw one. So `Soundlab 8BIT/1 - Soundlab 8BIT` was drawn in
    // full in the browser and collapsed on the window that opened from it, which
    // is the *"cannot match the window to the row"* symptom the collapse exists
    // to remove.
    //
    // ⚠ The descriptor is still needed for the format badge and the vendor,
    // which `DeviceRow` does not carry.
    const byUid = new Map(
      (allPlugins ?? []).map((plugin) => [plugin.descriptor.identity.uid, plugin]),
    );
    return devices.flatMap((row) => {
      const found = byUid.get(row.typeId);
      return found === undefined ? [] : [{ row, descriptor: found.descriptor }];
    });
  }, [allPlugins, devices]);
  const track = useMixer((store) => store.selected);
  /**
   * ⛔⛔ **WHAT KIND OF LANE IS SELECTED** — `'audio'`, `'midi'`, or `null`.
   *
   * ⚠ **A primitive out of the selector, not the strip.** zustand compares by
   * reference, so returning the strip object would re-render this panel on every
   * meter tick; a string cannot.
   */
  //
  // ⚠ **`laneOf`, the same function `laneOfSelection` uses for the fetch.** It
  // was written out here as well, so the lane this page draws a notice for and
  // the lane it asks the backend to filter by were two implementations that
  // could drift — and drifting means silently sending the wrong `lane`.
  const lane = useMixer(laneOf);

  /**
   * ⛔⛔ **CHANGING LANE RE-READS THE LIST.**
   *
   * ▶ Owner, 2026-09-04: *"it just depends on which lane is selected"*. The
   * backend filters by the lane, so a producer clicking from an audio track to a
   * MIDI one has to see the instruments come back.
   *
   * ⚠ **A ref, not a `view` dependency.** Navigating already loads; adding the
   * view here would fetch the same place twice on every click. And the first run
   * is skipped, because the list has just been loaded by whatever got us here.
   */
  //
  // ⛔⛔ **`undefined` TO START, SO THE FIRST RUN ALWAYS FIRES.**
  //
  // ⚠ It was `useRef(lane)`, which skipped the first run on the reasoning that
  // *"the list has just been loaded by whatever got us here"*. That holds for a
  // navigation and **not for a remount**: `useBrowser.devices` is module-level
  // zustand state that survives unmounting, the ref is not. Switching the region
  // panel to the Mixer and back genuinely unmounts this component, so a producer
  // who changed track in between came back to the previous lane's list — an
  // audio lane showing instrument plugins, which is the thing this exists to
  // prevent. One extra fetch on mount is the price.
  const laneWas = useRef<string | null | undefined>(undefined);
  useEffect(() => {
    if (laneWas.current === lane) return;
    laneWas.current = lane;
    // ⚠ **Only a place is filtered by the lane.** `reloadWhereWeAre` re-runs
    // whatever the current view is, and for a folder that is `preview_browse` —
    // a **synchronous** command doing `read_dir` on the UI thread. Clicking
    // between tracks while a sample folder is open would re-walk it off disk for
    // byte-identical results.
    if (view.kind !== 'place') return;
    void reloadWhereWeAre();
  }, [lane, view.kind]);

  /**
   * ⛔⛔ **A PLUGIN FOUND MID-SCAN HAS TO REACH THIS LIST.**
   *
   * ▶ Owner: *"the plugins should load into the list as they're found not all
   * after"*. The scanner streams into the plugins store, which is polled while a
   * scan runs — but **which** plugins this list draws is decided by `devices`,
   * fetched by `browser_place` on navigation only.
   *
   * ⛔⛔ **So without this the streaming had no path to the one list a producer
   * is looking at.** The plugin entered the store, was absent from `allowed`,
   * and was not drawn until the next navigation. ⚠ Found by review, not by a
   * gate: every test seeded the store *before* rendering, so the two were never
   * out of step.
   *
   * ⚠ Keyed on the COUNT, so a poll that finds nothing new costs nothing.
   */
  const foundCount = allPlugins?.length ?? 0;
  const countWas = useRef(foundCount);
  useEffect(() => {
    if (countWas.current === foundCount) return;
    countWas.current = foundCount;
    if (view.kind !== 'place' || view.place !== 'plugins') return;
    void reloadWhereWeAre();
  }, [foundCount, view]);
  /**
   * ⛔⛔ **WHY THE ADD DID NOTHING, WHERE THE ADD WAS CLICKED.**
   *
   * ▶ **Found by measurement, 2026-09-10**, not reported — the owner could not
   * have reported it, which is the point. Adding an instrument to an **audio**
   * track is refused by Rust with a real sentence: *"an instrument or a note
   * device needs a MIDI track, not an audio one"*. `addDeviceOnce` stores it
   * with `useRack.setState({ refusal })`.
   *
   * ⛔ **And the only thing that draws it is `DeviceRack`** — which is mounted
   * only when the editor is on the *rack* face. Add from the browser while the
   * editor is on **Clip**, which is where it starts, and the producer gets no
   * device, no sound, no message and no change of any kind. ⚠ The sentence was
   * written somewhere nobody was standing.
   *
   * ⚠ **Shown here rather than by revealing the rack.** `addDeviceOnce` reveals
   * the rack only on success, deliberately: *"a producer whose drop was refused
   * must not be moved to a rack that did not change."* That reasoning is right,
   * and it is exactly why the refusal has to come to the browser instead.
   */
  const addRefusal = useRack((store) => store.refusal);
  /* ⛔ **The refusal Rust gave, verbatim**, drawn in every place a device is added from —
     the Plugins list included (M11's review: a refused Add or *Insert the pair* there said
     its sentence only on the rack, out of sight while the editor showed the clip). ⚠ Rust's
     own sentence rather than a string chosen here: § 2.4a's rule produces the words, and a
     second copy in the front end is the one that would be wrong. */
  const refusalLine =
    addRefusal !== undefined && addRefusal !== '' ? (
      <p className="wavelyne-browser-wrong-lane" role="status" data-testid="browser-add-refusal">
        {addRefusal}
      </p>
    ) : null;

  useEffect(() => {
    void refreshHome();
  }, []);

  /**
   * ⛔⛔ **ALPHABETICAL, AND SORTED ON THE NAME A PRODUCER ACTUALLY READS.**
   *
   * ▶ Owner instruction, 2026-08-29: the categories go *"in alphabetical
   * order"*. ⚠ `Place::ALL` in `preview.rs` is **not** that order — its own
   * comment says it is *"the order Ableton draws them"*, instruments first. The
   * roster owns which places exist; the screen owns how they are arranged.
   *
   * ⛔ **Sorted by the LOCALISED label, not by the key.** This ships in eighteen
   * languages, and `audioEffects` sorting before `instruments` is meaningless in
   * a catalogue where they are called *Effets audio* and *Instruments*. § 9
   * gate 11 wants a category to land *in its alphabetical place* — and whose
   * alphabet is only answerable after translation.
   *
   * ⚠ **`localeCompare` with the active language**, so Swedish puts *Ö* where
   * Swedish puts it. A raw `<` comparison is ASCII order wearing a disguise.
   */
  const places = useMemo(
    () =>
      [...home.places].sort((a, b) =>
        t(a.labelKey).localeCompare(t(b.labelKey), i18n.language, { sensitivity: 'base' }),
      ),
    [home.places, t, i18n.language],
  );

  const where =
    view.kind === 'categories'
      ? t('browser.categories')
      : view.kind === 'place'
        ? // ⚠ Inside a folder the bar names the folder — *Keys*, or the
          // producer's own *Strings* — exactly as it names a folder on disk.
          (view.folder ??
          t(home.places.find((row) => row.place === view.place)?.labelKey ?? 'browser.categories'))
        : (listing.path.split(/[\\/]/).filter(Boolean).at(-1) ?? '');

  const needle = filter.trim().toLowerCase();
  /**
   * ⛔ **Matched against every column a producer might type.**
   *
   * ▶ § 1: *"the search index over that column is not optional — it is the only
   * thing making an evocative name usable, and shipping the names without it
   * makes the whole set worse than generic ones."* `Wavelyne Compressor` is a compressor and
   * nothing about the word says so, so the line of plain English is searched
   * too — and so is a plugin's maker, because *"the Valhalla one"* is how a
   * producer remembers a reverb.
   */
  const keep = (...fields: readonly (string | undefined)[]) =>
    needle === '' || fields.some((field) => (field ?? '').toLowerCase().includes(needle));

  /**
   * ⛔ **The pitch-mod pill, as a predicate.**
   *
   * ⚠ **`null` keeps everything**, which is the unfiltered roster rather than
   * a third pill somebody has to press. See `state/preview.ts`.
   */
  const keepPitchMod = (has: boolean) => pitchMod === null || has === pitchMod;

  /**
   * ⛔⛔ **THE ROWS ACTUALLY ON SCREEN, AND BOTH THE WALK AND THE DRAWING READ
   * THIS ONE LIST.**
   *
   * ⚠ A `↓` that stepped through `listing.entries` while the screen drew a
   * filtered subset would skip rows the producer cannot see and stop on ones
   * that are not there — the arrows and the eyes disagreeing about what "next"
   * means. It is the same rule § 2 states for the navigation: one source of
   * truth, never a second field beside it.
   */
  const shownFiles = useMemo(
    () => listing.entries.filter((entry) => keep(entry.name)),
    // ⚠ **`keep` is deliberately NOT in here.** It is a closure rebuilt on
    // every render, so listing it would make this memo recompute every time and
    // memoise nothing. What it actually depends on is `filter`, which IS here —
    // the lint rule cannot see through the closure to know that.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [listing.entries, filter],
  );

  /**
   * ⚠ **The row elements, so focus can follow the selection.** A `querySelector`
   * over a path would need CSS escaping for the backslashes and spaces every
   * Windows sample path is full of; a map keyed by the path needs none.
   */
  const fileRows = useRef(new Map<string, HTMLElement>());

  /** ⚠ *Add* is only possible with a track selected, and says so when not. */
  const add = (uid: string) => {
    if (track === null) return;
    // ⚠ The rack is READ here, at the press, not subscribed to: nothing this
    // list draws depends on it, and a subscription re-rendered the whole browser
    // every time any rack changed.
    void addDevice(track, uid, useRack.getState().view.cards.length);
  };

  /**
   * ⛔⛔ **DRAGGING A DEVICE OUT OF THE BROWSER AND INTO THE RACK** — TASK-103D.
   *
   * ▶ **Found by `/code-review` at the Phase 8 closeout**: `pickUpPlugin` had
   * **zero callers** anywhere in `src/`, `ChainDropTarget` computed a refusal on
   * every rack refresh and threw it away because `picked` was never set, and the
   * *Add* button was the only path into `add_device`. The whole drop apparatus
   * was unreachable — this project's signature defect, and that time the FIX was
   * the thing with no caller.
   *
   * ⛔ **Pointer events, never `draggable`.** WebView2 hands every in-page HTML5
   * drag to Tauri's file-drop handler before the page sees it, so a `dragstart`
   * source is wired, green in Chromium, and dead in the shipped application —
   * `lib/pointerDrag.ts` carries the whole argument, and drag-to-reorder shipped
   * that way once already.
   *
   * ⚠ **The gap's id carries its index** (`gap:3`), which is what turns a drop
   * into a position in the chain.
   */
  const dragIntoRack = (uid: string, domain: string): PointerDrag => ({
    group: PLUGIN_DRAG_GROUP,
    // ⛔ **This is what lights the gaps.** The rack reads `picked` to decide
    // which of them can take this device and what to say about the ones that
    // cannot — the answer Rust already computed and carried on `drops`.
    onStart: () => pickUpPlugin({ uid, domain }),
    onEnd: (_id, to) => {
      pickUpPlugin(null);
      if (track === null || to === null || !to.startsWith('gap:')) return;
      const at = Number.parseInt(to.slice('gap:'.length), 10);
      if (!Number.isFinite(at)) return;
      // ⚠ **The refusal is asked again here**, not trusted from the drawing: a
      // producer can release over a gap that lit red, and the rule that decides
      // what the rack accepts is one rule — in Rust — asked twice rather than
      // two rules that can disagree.
      // ⛔ The whole rack view, read at the release — TASK-103D; see `gapRefusal`.
      if (gapRefusal(useRack.getState().view, domain, at) !== undefined) return;
      void addDevice(track, uid, at);
    },
  });

  /**
   * ⛔⛔ **THE KEYBOARD WALK OVER A FOLDER — TASK-091A.**
   *
   * ▶ Owner's bindings, 2026-08-25: *"→ plays the selection forwards and ←
   * plays it backwards"*, and *"selecting anything plays it at once"* — with
   * `↑`/`↓`, or by clicking.
   *
   * ⛔⛔ **ONE PLACE DECIDES WHAT A KEY DOES, AND THAT IS THE WHOLE POINT.**
   * ▶ TASK-091 records *"every `.wav` playing twice per arrow press"* from the
   * other product, and § 4A diagnoses it as **two things deciding what is
   * playing** — a preview fired from both the key handler and a
   * selection-change effect. So there is no effect: the handler moves the
   * selection and starts the preview itself, and nothing watches the selection.
   *
   * ⚠ **The direction is set BEFORE the play**, or the first press of `←`
   * plays forwards and only the second one reverses — the same ordering the
   * device rows already get right.
   */
  const walkFiles = (event: React.KeyboardEvent<HTMLElement>, entry: BrowseEntry) => {
    const { key } = event;
    if (key !== 'ArrowUp' && key !== 'ArrowDown' && key !== 'ArrowLeft' && key !== 'ArrowRight') {
      return;
    }
    event.preventDefault();

    if (key === 'ArrowLeft' || key === 'ArrowRight') {
      // ⚠ A folder has no direction and nothing to play.
      if (entry.kind === 'folder') return;
      setSelectedFile(entry.path);
      void previewSetReverse(key === 'ArrowLeft').then(() => previewEntry(entry));
      return;
    }

    // ⛔ **↑/↓ move AND play.** *"Selecting anything plays it at once."*
    const rows = shownFiles;
    const at = rows.findIndex((row) => row.path === entry.path);
    if (at === -1) return;
    const next = rows[at + (key === 'ArrowDown' ? 1 : -1)];
    // ⚠ **It stops at the ends rather than wrapping.** A producer holding ↓
    // through a folder of four hundred samples should arrive at the last one
    // and stay there, not start again at the top without noticing.
    if (next === undefined) return;

    setSelectedFile(next.path);
    // ⚠ Focus follows the selection, or the next arrow press goes to the row
    // the producer has already left.
    fileRows.current.get(next.path)?.focus();
    void previewEntry(next);
  };

  /**
   * ⛔⛔ **THE PITCH-MOD PILL — A FILTER, NEVER A FOLDER.**
   *
   * ▶ Owner, 2026-09-02: *"i also want to ensure that this app actually
   * 'filters' the 'pitch modulateable' instruments by a pill just like 'Freally
   * MIDI Master' does"*.
   *
   * ⛔ **Why it cannot be a level of the tree.** The 91/157 split cuts straight
   * through the families — Percussion alone is 11 with and 82 without — so
   * foldering it would duplicate most of the tree, and a producer looking for a
   * Marimba would have to know which of two copies of *Percussion* to open.
   *
   * ⚠ **Only where there are instruments to narrow.** The Plugins place lists
   * somebody else's plugins, which have no engine to ask, and the effect places
   * have no pitch to modulate — a pill that could only ever say "none of these"
   * is noise. ⛔ And that same sentence now governs the predicate: see
   * [`narrowing`] for the report this coupling comes from.
   */
  const pitchModFilter = narrowing(
    devices.some((device) => device.pitchMod),
    () => (
      // ⛔ THE LAYOUT PASS (TASK-437I): one of three short choices, so the
      // kit's segmented switch — a radio group, the arrows moving and choosing —
      // where it was three pills. ⚠ The segments keep the pills' test ids.
      <div className="wavelyne-browser-pills" data-testid="browser-pitchmod-pills">
        <Segmented
          label={t('browser.pitchModLabel')}
          testId="browser-pitchmod"
          value={pitchMod === null ? 'any' : pitchMod ? 'with' : 'without'}
          options={[
            { value: 'any', label: t('browser.pitchModAny') },
            { value: 'with', label: t('browser.withPitchMod') },
            { value: 'without', label: t('browser.withoutPitchMod') },
          ]}
          onChange={(chosen) => {
            setPitchModFilter(chosen === 'any' ? null : chosen === 'with');
          }}
          /* ⚠ Pressing the half that is already chosen clears it. That is the
             other product's gesture, and a producer who has used it already has
             it in their hands. */
          onReselect={() => {
            setPitchModFilter(null);
          }}
        />
      </div>
    ),
    (device) => keepPitchMod(device.pitchMod),
  );

  /**
   * ⛔⛔ **THE TWO-AXIS FILTER — TASK-091B, AND IT HAS A CALLER.**
   *
   * ⛔⛔ **DRAWN WHEREVER THE ROWS CARRY TAGS — WHICH IS FIVE PLACES, NOT ONE.**
   * `Instruments` and the four **Factory Expansion** shelves are all
   * `secretarium::catalogue` narrowed by `Place::shelf`, so `devices_in` stamps
   * a real `family` and `roles` on every one of their rows and the question
   * below answers *yes* on all five. The effects, the note devices and somebody
   * else's plugins carry `family: ''` and no roles, so it answers *no* there:
   * two rows of pills that could only ever say *"none of these"* is a control
   * that can only do nothing, which is the shape § 3 rules against.
   *
   * ⛔⛔ **AND SO IT NARROWS IN EXACTLY THOSE FIVE.** `keepTagged` used to run
   * in every place off this same state while the pills were drawn in one of
   * them, and a row with `family: ''` matches no family a producer can press —
   * which is the whole of the owner's *"the MIDI effects list is completely
   * empty"*. It is one expression now, so the two halves cannot come apart.
   *
   * ⛔⛔ **ASKED OF THE ROSTER, NOT OF THE PLACE'S NAME — DO NOT PUT THE NAME
   * TEST BACK.** It read `view.place === 'instruments'`, which is a *list of
   * places that happen to hold tagged rows*, and a list like that is a thing
   * somebody has to remember to extend. Nobody would have: the four expansion
   * shelves landed the same day and would have arrived pill-less, which is the
   * reported defect wearing a different hat. ⚠ The pitch-mod pills beside it
   * already ask the honest question (*"is there anything here to narrow?"*), so
   * this asks the same one — the rows carry `family` and `roles`, so they can
   * answer for themselves, and a sixth shelf needs no edit in this file.
   *
   * ⚠ **`placefilters.test.tsx` walks a shelf for exactly this reason.**
   * Restoring the name test turns that walk red, rather than leaving four
   * shelves quietly un-narrowed under a green suite.
   */
  //
  // ⛔⛔ **INSIDE A FAMILY'S FOLDER THE FAMILY PILLS ARE NOT DRAWN, SO THEY DO
  // NOT ACT** — TASK-382. The folder already IS a family; a row of family pills
  // there could only narrow *Keys* to nothing. ⚠ The same invariant as the
  // whole of `narrowing`, applied to one axis: the pills that are drawn are the
  // only ones the predicate reads. The role pills stay — a role is not a family.
  const inFolder = view.kind === 'place' && view.folder !== undefined;
  const familiesHere = inFolder ? NO_FAMILIES : tagFamilies;
  const axesHere = useMemo(() => (inFolder ? { ...axes, families: [] } : axes), [axes, inFolder]);
  const tagFilter = narrowing(
    devices.some((device) => device.family !== '' || device.roles.length > 0),
    () => (
      <TagFilter
        axes={axesHere}
        families={familiesHere}
        roles={tagRoles}
        onToggleFamily={toggleTagFamily}
        onToggleRole={toggleTagRole}
        onClear={clearTagFilter}
      />
    ),
    (device) => keepTagged(device, familiesHere, tagRoles),
  );

  /**
   * ⛔⛔ **THE FOLDERS OF A SHELF — ONE PER FAMILY** — TASK-382, § 8.13's
   * *"categories, folders and chips"*.
   *
   * ▶ MIDI Master's browser is shelf → family → instrument (*"ensure you have
   * mine separated into folders like Ableton's is for its packs"*), and so is
   * this: at a shelf's root its families are drawn as folders with their
   * counts, above the whole shelf's list; opening one is a destination the
   * arrows retrace. ⚠ **Read off the rows**, which carry their family — never a
   * list of families written here, so a shelf with no Mallets draws no Mallets.
   *
   * ⚠ Counted on the shelf's whole roster, not on what the chips leave: a
   * folder's number says what is in it (the rule `PlaceRow.count` keeps).
   */
  const folders = useMemo(
    () =>
      foldersOf(
        devices.map((device) => device.family),
        i18n.language,
      ),
    [devices, i18n.language],
  );

  /**
   * ⛔⛔ **THE ROWS ON SCREEN, AND EVERY GESTURE READS THIS ONE LIST** — the
   * search, the two narrowings and the folder, in that order. ⚠ ↑/↓ walk it,
   * the virtual window slices it, and the count a screen reader is told is its
   * length: the eyes, the arrows and the reader agree about what "next" is.
   */
  const shownDevices = devices
    // ⛔ **The search box, and it IS drawn everywhere** — the location bar's
    // filter is above every one of these lists, so this one narrows in every
    // place. That is why it is not a `Narrowing`.
    .filter((device) => keep(device.name, device.whatItIs))
    // ⛔⛔ **AND THESE TWO NARROW ONLY WHERE THEIR PILLS ARE ON SCREEN.** Each
    // `keep` came from the same expression that decided whether to draw its
    // control, so neither can act invisibly again — see [`narrowing`] and the
    // owner's report of 2026-09-05.
    //
    // ⚠ **TASK-091B's intersection is still a predicate over an array already
    // in memory** — never a round trip, and never a re-scan of the taxonomy,
    // because the tags travel on the row.
    .filter(pitchModFilter.keep)
    .filter(tagFilter.keep)
    .filter(
      (device) =>
        view.kind !== 'place' || view.folder === undefined || device.family === view.folder,
    );

  /** ⛔ The device list, and the window of it worth drawing. */
  const deviceList = useRef<HTMLUListElement | null>(null);
  // ⚠ Which list is drawn, so the window finds its scroller again when the
  // place or the folder changes — see `useVirtualRows`.
  const listKey = view.kind === 'place' ? `${view.place}/${view.folder ?? ''}` : view.kind;
  /**
   * ⛔ **The cell the walk holds** — the row by its type id, and the column —
   * the rest of R5-3 (round two of M3's closeout review), and since TASK-437I
   * the grid's one tab stop. ⚠ A star, PACK or Add takes focus without
   * selecting its row, so the selected row alone was not enough.
   *
   * ⛔ F3P-7, round three: **never let go of on a blur.** ▶ It was a row
   * holding focus, cleared when focus left it — and the window losing focus
   * blurs its element with nothing to go to: scrolled from another app, the row
   * left the document, and back in the window ↑/↓ reached its shortcuts (CRA8
   * again). ⚠ Held until another cell takes focus, it is also where Tab comes
   * back to.
   */
  const [held, setHeld] = useState<HeldCell | null>(null);
  // ⛔ R5-3: the selected row and the row the walk holds are drawn wherever the
  // panel is scrolled, so focus — and the walk's keys, and the grid's tab stop —
  // never leaves the document.
  const keptRows = [selected, held?.key ?? null].flatMap((typeId) =>
    typeId === null ? [] : [shownDevices.findIndex((device) => device.typeId === typeId)],
  );
  const win = useVirtualRows(deviceList, shownDevices.length, listKey, keptRows);

  /**
   * ⛔⛔ **THE GRID'S ONE TAB STOP** (TASK-437I) — the cell the walk holds, else
   * the selected name, else the first drawn row's; every other cell `-1`.
   */
  const stop = tabStop(
    held,
    selected,
    win.rows.flatMap(({ index }) => {
      const device = shownDevices[index];
      return device === undefined ? [] : [{ key: device.typeId, cols: columnsOf(device) }];
    }),
  );
  const tabOf = (typeId: string, col: number) => tabIndexAt(stop, typeId, col);

  /**
   * ⛔ **The cell a keyboard walk wants focused** once its row is drawn. ⚠ With
   * the list virtualised the next row may not be in the document yet: the walk
   * scrolls it into the window and the row's cell takes focus as it arrives.
   */
  const focusWanted = useRef<HeldCell | null>(null);

  /** ⛔ The MIDI track whose notes an audition plays, or `null` — see `hearInstrument`. */
  const midiTrack = lane === 'midi' ? track : null;

  /**
   * ⛔⛔ **THE POINTER RESTING ON AN INSTRUMENT PLAYS IT, AND LEAVING STOPS
   * IT** — TASK-382. ⚠ Only what the rest started: a row the producer CLICKED
   * keeps playing when the pointer moves on to the rack, because a click is a
   * decision and leaving the row is not a change of mind.
   */
  const hoverTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** ⚠ The row whose rest is what is sounding, or `null`. */
  const hovered = useRef<string | null>(null);
  const settleHover = () => {
    if (hoverTimer.current !== null) clearTimeout(hoverTimer.current);
    hoverTimer.current = null;
  };
  useEffect(() => {
    const timers = hoverTimer;
    return () => {
      if (timers.current !== null) clearTimeout(timers.current);
    };
  }, []);

  /** ⛔ The one audition every gesture on an instrument row asks for. */
  const hear = (device: DeviceRow) => {
    settleHover();
    hovered.current = null;
    void hearInstrument(device, midiTrack);
  };

  /**
   * ⛔⛔ **WHERE FOCUS IS, THE GRID HOLDS** (TASK-437I) — one handler on the
   * list, not one per row. ⚠ A name taking focus selects it and plays nothing:
   * focus arrives from Tab and the arrows as well as the mouse, and the key or
   * the click that brought it already decides what plays — a preview fired from
   * here too is the *"every `.wav` playing twice per arrow press"* defect
   * TASK-091 records. ⚠ An action taking focus selects nothing (R5-3).
   */
  const holdDevice = (event: React.FocusEvent<HTMLElement>) => {
    const at = cellAt(event.target);
    const device = at === null ? undefined : shownDevices[at.row];
    if (at === null || device === undefined) return;
    setHeld(holding(device.typeId, at.col));
    if (at.col === COL.name) setSelected(device.typeId);
  };

  /**
   * ⛔⛔ **THE GRID'S KEYS** — TASK-437I, the APG *grid* pattern over CRA8's walk.
   *
   * - **↑/↓ walk the list** (CRA8): the row above or below is selected AND
   *   played, focus follows it in the column it was in, it stops at the ends
   *   rather than wrapping, and `stopPropagation` keeps the arrangement from
   *   hearing a key this list took. ⛔ **Over the list, not the drawn rows**
   *   (TASK-382): virtualised, the next row may not be in the document yet, so
   *   the walk brings it into the window and it takes focus as it arrives.
   * - ⛔⛔ **← and → on a NAME are the owner's**: *"left arrow plays the
   *   instrument backwards and right arrow plays it forward"*. The direction is
   *   set *before* the play, or the first ← plays forwards and only the second
   *   reverses. On an action they step between the row's cells (mirrored right
   *   to left), and ← from the first action is the name again.
   * - **Home/End** the row's first and last cells — End from a name is its Add
   *   — and with Ctrl the list's first and last rows, walked as ↑/↓ walk.
   * - **Enter** plays a name, as a click does, and presses an action.
   * - ⚠ **Space stays the transport's** (§ 7): the pane's own handler, above.
   *
   * ⚠ Enter, the steps along a row and the stops at the ends are the grid's
   * own (`gridKeyDown`, shared with My Sounds); the name's ←/→ and what
   * arriving on a row means are this list's.
   */
  const walkDevices = (event: React.KeyboardEvent<HTMLElement>) => {
    const at = cellAt(event.target);
    const device = at === null ? undefined : shownDevices[at.row];
    if (at === null || device === undefined) return;

    if (at.col === COL.name && (event.key === 'ArrowRight' || event.key === 'ArrowLeft')) {
      event.preventDefault();
      event.stopPropagation();
      const reverse = event.key === 'ArrowLeft';
      void previewSetReverse(reverse).then(() => hear(device));
      return;
    }

    gridKeyDown(
      event,
      at,
      shownDevices.length,
      (row) => {
        const each = shownDevices[row];
        return each === undefined ? [COL.name] : columnsOf(each);
      },
      () => {
        setSelected(device.typeId);
        hear(device);
      },
      (to, grid) => {
        const next = shownDevices[to.row];
        if (next === undefined) return;
        setSelected(next.typeId);
        setHeld({ key: next.typeId, col: to.col });
        win.reveal(to.row);
        // ⚠ Focus follows the selection now if the row is drawn, or as it arrives.
        if (!focusCell(grid, to)) focusWanted.current = { key: next.typeId, col: to.col };
        hear(next);
      },
    );
  };

  return (
    <section
      className="wavelyne-browser"
      data-testid="browser"
      aria-label={t('browser.title')}
      // ⛔⛔ **`Space` BELONGS TO THE TRANSPORT, NOT TO A ROW** — § 7.
      //
      // ▶ Every row in this pane is a `<button>`, and a button activates on
      // `Space`. That silently takes play/pause from a producer whose focus is
      // in the browser — **the place they are most likely to be when they want
      // to hear something.** Suppressing the row's default is what lets the key
      // reach the window listener in `useShortcuts`.
      //
      // ⚠ **One handler on the pane, not six on the lists.** The rows are drawn
      // in six places and a rule copied six times is a rule that will be right
      // in five of them. This sits where the event passes through on its way up.
      //
      // ⛔ **Scoped to `[data-composite-rows]` on purpose.** The pane also holds
      // real buttons — `+ Add Folder`, the pitch-mod pills, the preview's play
      // — and those DO own the space bar by every platform's convention.
      // `ownsSpace` in `useShortcuts` draws the same line from the other side.
      onKeyDown={(event) => {
        if (event.key !== ' ' && event.code !== 'Space') return;
        if (!(event.target instanceof Element)) return;
        if (event.target.closest('[data-composite-rows]') === null) return;
        // ⚠ `preventDefault` only — NOT `stopPropagation`. The key has to keep
        // going: the whole point is that the transport hears it.
        event.preventDefault();
      }}
    >
      {/*
        ⛔⛔ **EXP-02's LOCATION BAR, FINALLY RENDERED.**

        ▶ This was three hand-rolled controls — two arrows and a `<span>` — sitting
        exactly where `LocationBar` belonged. That component shipped green with no
        importer but its own test, so the product drew a second, older copy of the
        same idea: except this copy put **both arrows first and the name last**,
        against § 2 rule 6, and its readout was **not a live region** — so every
        navigation was silent to a screen reader.

        ⚠ **Deleting the copy is the fix.** Keeping both and syncing them by hand
        is how the two came to disagree in the first place.
      */}
      <LocationBar
        history={history}
        name={where}
        onBack={() => void goBack()}
        onForward={() => void goForward()}
      />
      {libraryUnread !== undefined ? (
        <p
          className="wavelyne-browser-wrong-lane"
          role="alert"
          data-testid="browser-library-unread"
        >
          {t(LIBRARY_UNREAD[libraryUnread])}
        </p>
      ) : null}

      {view.kind === 'categories' ? (
        /*
          ⛔⛔ **ONE SCROLLER, CATEGORIES FIRST — § 3, and it is deliberate.**
          Two panes with their own scrollbars would each take half the rail, which
          caps the category list at a height that cannot show its own names — the
          exact thing the owner asked to be sure of. One scroller lets the
          categories take the room they need and puts the folders below them.
        */
        <div className="wavelyne-browser-scroll" data-testid="browser-categories">
          {/*
            ⚠ **Sticky headings, because two lists share one scroller.** Without
            them an unlabelled row of folder names halfway down reads as more
            categories.
          */}
          <h3 className="wavelyne-browser-heading">{t('explorer.categories')}</h3>
          <ul className="wavelyne-browser-list" data-composite-rows data-testid="browser-places">
            {places.map((row) => (
              <li key={row.place}>
                <button
                  type="button"
                  className="wavelyne-browser-row"
                  data-testid={`browser-place-${row.place}`}
                  onClick={() => void go({ kind: 'place', place: row.place })}
                >
                  {/*
                    ⛔ **`-full` does not clip.** *"I want to ensure that you can
                    always read the Instrument categories."* The name takes the
                    width it needs and the decoration gives way — the plain
                    `wavelyne-browser-name` ellipses, which is right for a file and
                    wrong for one of five permanent destinations.
                  */}
                  <span className="wavelyne-browser-name wavelyne-browser-name-full">
                    {t(row.labelKey)}
                  </span>
                  {/*
                    ⚠ **Counted, never a constant.** `PlaceRow.count` is
                    `devices_in(place).len()` in `preview.rs` — a browser count
                    that drifts from the roster is the 132,192-preset claim again.
                  */}
                  <span className="wavelyne-browser-count" data-testid="browser-place-count">
                    {row.count}
                  </span>
                  <span className="wavelyne-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>

          <h3 className="wavelyne-browser-heading">{t('folders.title')}</h3>

          {/* ⛔ **Add folder, then the folders by NAME below it.** ⚠ THE LAYOUT
              PASS (TASK-437I): the home screen's one main key. */}
          <HardButton
            primary
            data-testid="browser-add-folder"
            data-hint={t('hints.foldersPick')}
            onClick={() => void addFolder()}
          >
            {t('folders.pick')}
          </HardButton>

          <ul className="wavelyne-browser-list" data-composite-rows data-testid="browser-roots">
            {home.roots.map((root) => (
              <li key={root.path}>
                <button
                  type="button"
                  className="wavelyne-browser-row"
                  data-testid="browser-root"
                  // ⛔⛔ **MARKED WHEN THE DRIVE IS GONE, NEVER REMOVED.**
                  //
                  // ▶ § 3: *"A folder whose drive is unplugged keeps its place
                  // and is marked, never removed."* ⚠ A producer who unplugged
                  // their sample disk has not left the library, and a row that
                  // silently vanished would look exactly like one that was lost.
                  //
                  // ⚠ **`data-available`, not a disabled button.** The row still
                  // takes Delete and right-click, because *forgetting* an
                  // unplugged folder is a thing a producer legitimately wants to
                  // do — and a disabled control cannot be right-clicked.
                  data-available={root.available}
                  // ⚠ The path on the tooltip, for two folders sharing a name.
                  // The row itself shows the name only. (The kit's tooltip —
                  // TASK-437I — on hover and on keyboard focus.)
                  data-tip={root.path}
                  onClick={() => void go({ kind: 'folder', path: root.path })}
                  // ⛔ *"Right-click a folder, or press Delete, to stop browsing
                  //    it."* Both, because a producer reaches for whichever is
                  //    nearer.
                  onContextMenu={(event) => {
                    event.preventDefault();
                    void forgetFolder(root.path);
                  }}
                  onKeyDown={(event) => {
                    // ⛔ **BOTH keys, and `Backspace` is not a nicety.** A
                    // MacBook has no `Delete` key — the one labelled *delete*
                    // sends `Backspace` — so binding `Delete` alone leaves every
                    // Apple laptop unable to remove a folder at all, and it
                    // cannot be fixed by rebinding because the key does not
                    // exist to bind. ⚠ Same pair, same reason, as
                    // `Shortcut.also` on `editor.delete`.
                    if (event.key === 'Delete' || event.key === 'Backspace') {
                      event.preventDefault();
                      void forgetFolder(root.path);
                    }
                  }}
                >
                  <span className="wavelyne-browser-name">{root.name}</span>
                  {/*
                    ⚠ **A word, not only a colour.** Greying the row would say
                    "unavailable" to everyone who can see the grey and to nobody
                    else — and the folder's own name is the thing next to it.
                  */}
                  {root.available ? null : (
                    <span className="wavelyne-browser-unavailable" data-testid="browser-root-gone">
                      {t('folders.unavailable')}
                    </span>
                  )}
                  {/*
                    ⛔⛔ **THE SYMBOL FOR A PACK THE ROOM ALSO HAS** — TASK-106C.

                    ▶ Owner, 2026-09-07: *"put a symbol next to the sample packs
                    that both of them own that are the same"*. ⚠ It appears only
                    while a room is open and only for folders somebody was
                    actually compared against — outside a room it means nothing
                    and is not drawn.

                    ⛔ **It marks and never moves.** A match says the bytes are
                    the same; it says nothing about how either person came by
                    them, and nothing here sends a file.
                  */}
                  {packMark(root.path)}
                  <span className="wavelyne-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>
          <p className="wavelyne-browser-note">
            {home.roots.length > 0 ? t('folders.removeHow') : t('folders.none')}
          </p>

          {/* ⛔⛔ **IMPORT AS PARTS…** — TASK-362, Handscore's intake. The OS's
              own picker, for any of the six audio formats or a `.mid`: the
              folders list WAV and MIDI only (what the preview decodes), so this
              is the door an MP3, a FLAC, an AIFF, an M4A or an OGG comes in by.
              A row's own right-click is the other. ⚠ THE LAYOUT PASS
              (TASK-437I): a text button — a lesser action that has words —
              under the home screen's one key. */}
          <button
            type="button"
            className="wavelyne-textbutton wavelyne-browser-intake"
            data-testid="browser-import-parts"
            data-hint={t('intake.pickHint')}
            onClick={() => void importPicked()}
          >
            {t('intake.pick')}
          </button>
        </div>
      ) : view.kind === 'place' && view.place === 'drumPacks' ? (
        /* ⛔⛔ **THE DRUM PACKS** — owner instruction, 2026-09-02: *"don't forget
           the 'Drum Packs' and 'Drum One Shots' libraries that 'Freally MIDI
           Master' has, so that way i can have an actual good 'Drum' library for
           my app"*.

           ⚠ **One place, and the one-shots are what you get by opening a pack.**
           A pack IS a folder of one-shots; a second flat list of all 407 would be
           the same audio under another name, and a producer would have to know
           which copy of `kick.wav` to reach for.

           ⚠ **A folder row, so everything else is already built.** Clicking one
           navigates with the same listing, preview, waveform and drag every other
           folder uses — no second mechanism, and every sample is auditionable the
           moment the pack opens. */
        <ul className="wavelyne-browser-list" data-composite-rows data-testid="browser-kits">
          {home.kits
            .filter((kit) => keep(kit.name, kit.id))
            .map((kit) => (
              <li key={kit.id}>
                <button
                  type="button"
                  className="wavelyne-browser-row"
                  data-kind="folder"
                  data-testid={`browser-kit-${kit.id}`}
                  data-tip={kit.path}
                  onClick={() => void go({ kind: 'folder', path: kit.path })}
                >
                  <span className="wavelyne-browser-name">{kit.name}</span>
                  <span className="wavelyne-browser-count">
                    {t('kits.pads', { count: kit.pads })}
                  </span>
                  <span className="wavelyne-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
        </ul>
      ) : view.kind === 'place' && view.place === 'plugins' ? (
        <>
          {refusalLine}
          {/* ⛔ **The scanner owns this list**, not the registry — a second opinion
              about what is installed is how a browser disagrees with itself. */}
          {scanned.length === 0 ? (
            /* ⚠ **"Nothing found yet" belongs where the list is**, which is
             now inside this place rather than at the top of the panel.

             ⛔⛔ **AND IT MUST NOT SAY "RESCAN" WHEN A RESCAN CANNOT HELP.** A
             producer whose library is all instruments, with an audio lane
             selected, was told *"No plugins found yet — check the folders in
             Settings, then rescan"* while the category row beside it still read
             *Plugins 12*. The plugins are there; the lane cannot take them. */
            <p className="wavelyne-region-empty" data-testid="plugins-none">
              {(allPlugins ?? []).some((plugin) => plugin.descriptor.format !== 'stock')
                ? t('plugins.noneForLane')
                : t('plugins.none')}
            </p>
          ) : (
            <ul
              className="wavelyne-browser-list"
              data-composite-rows
              data-testid="browser-plugins"
            >
              {scanned
                .filter(({ row, descriptor }) =>
                  // ⚠ Searched on the name as SHOWN plus the raw one, so typing
                  // what is on screen finds it and so does typing what the plugin
                  // calls itself.
                  keep(
                    `${row.name} ${descriptor.identity.name}`,
                    descriptor.identity.vendor,
                    descriptor.whatItIs,
                  ),
                )
                .map(({ row, descriptor }) => {
                  // ⛔⛔ **MIDI MASTER, FLIPCOPY AND TAKELIGHT SHIP WITH WAVELYNE**
                  // (TASK-361A), so their CLAPs carry the stock badge: on every
                  // machine a project opens on. ⚠ The badge only — the row keeps
                  // its one key, Add, and no Generate or Copy key (owner, 2026-10-28).
                  const shown = isBundledPlugin(descriptor) ? 'stock' : descriptor.format;
                  return (
                    <li key={`${descriptor.format}:${descriptor.identity.uid}`}>
                      <span
                        className="wavelyne-browser-row"
                        data-testid={`plugin-${descriptor.identity.uid}`}
                        data-bundled={shown === 'stock' ? 'true' : undefined}
                      >
                        {/* ⛔ **The format's own name, from a record rather than a
                        ternary.** A two-branch expression over a three-variant
                        type labelled all seventy-five of Wavelyne's own "CLAP" the
                        moment they reached a list. */}
                        <span className="wavelyne-device-badge" data-format={shown}>
                          {BADGE[shown]}
                        </span>
                        {/* ⚠ `row.name`, which Rust has already collapsed — see the
                        memo above. */}
                        <span className="wavelyne-browser-name">{row.name}</span>
                        <span className="wavelyne-browser-count">
                          {descriptor.identity.vendor}
                        </span>
                      </span>
                      <span
                        className="wavelyne-browser-actions"
                        role="group"
                        aria-label={row.name}
                      >
                        {/* ⛔ THE LAYOUT PASS (TASK-437I): a row's Add is an icon, its
                          name its tooltip, and with no track the tooltip says why. */}
                        <IconButton
                          glyph="add"
                          size="sm"
                          label={t('plugins.add')}
                          testId={`plugin-add-${descriptor.identity.uid}`}
                          // ⚠ Marked as its row is, so the walkthrough rings only
                          // the Add of Wavelyne's own copy (`TutorialTarget.bundled`).
                          data-bundled={shown === 'stock' ? 'true' : undefined}
                          disabled={track === null}
                          disabledReason={t('plugins.noTrack')}
                          onClick={() => add(descriptor.identity.uid)}
                        />
                      </span>
                    </li>
                  );
                })}
            </ul>
          )}
        </>
      ) : view.kind === 'place' ? (
        <>
          {/* ⛔⛔ **A LANE THAT CANNOT USE THESE SAYS SO, RATHER THAN EMPTYING.**

              ▶ Owner, 2026-09-04: *"if you click on MIDI Effects when you have an
              Audio track selected, then it should say so somewhere"*, and
              explicitly **not** by hiding — *"you do not have to have the audio
              effects not show up if you have a MIDI track selected, i just wanted
              that for 'VST's/CLAP plugins"*.

              ⚠ **`needsNotes` comes off the place row**, which Rust fills from
              `Place::needs_notes`. The browser does not decide what a category
              holds; it reports it. */}
          {lane === 'audio' &&
          (home.places.find((row) => row.place === view.place)?.needsNotes ?? false) ? (
            <p className="wavelyne-browser-wrong-lane" data-testid="browser-wrong-lane">
              {t('browser.needsMidiLane')}
            </p>
          ) : null}
          {/* ⛔ See `refusalLine` above. */}
          {refusalLine}
          {/*
            ⛔⛔ **MY SOUNDS IS THE BOOK'S, NOT A LIST OF DEVICES** — TASK-382.
            A saved sound is an instrument and its settings, not yet a device,
            so its place draws the producer's sounds and folders rather than
            rows `browser_place` answered.
          */}
          {view.place === 'sounds' ? (
            <SoundsPlace
              key={view.folder ?? ''}
              folder={view.folder}
              track={track}
              midiTrack={midiTrack}
              needle={needle}
            />
          ) : view.place === 'chains' ? (
            /* ⛔ **The factory chains are whole racks, not devices** (TASK-374A):
               the place draws its own rows, as My Sounds does. */
            <ChainsPlace track={track} needle={needle} />
          ) : (
            <>
              {/*
                ⛔⛔ **THE TWO NARROWINGS, EACH CARRYING ITS OWN CONTROL.**

                ⚠ **There is deliberately no condition here.** Whether these draw is
                decided where the predicate that goes with them is decided — one
                `narrowing(...)` call each, above. A `{cond ? <pills/> : null}` in
                this spot is precisely what came apart from the `.filter()` chain
                below and emptied all sixteen MIDI effects.
              */}
              {pitchModFilter.control}
              {tagFilter.control}
              {/*
                ⛔⛔ **THE SHELF'S FOLDERS, ABOVE ITS LIST** — TASK-382. One per
                family, with its count; opening one is a destination the arrows
                retrace. ⚠ Only at the shelf's root: inside a folder the bar
                names it and Back is the way out.
              */}
              {view.folder === undefined && folders.length > 0 ? (
                <PlaceFolders
                  place={view.place}
                  folders={folders}
                  testId="browser-families"
                  rowTestId="browser-family-"
                />
              ) : null}
              {starProblem !== null ? (
                <p
                  className="wavelyne-browser-wrong-lane"
                  role="alert"
                  data-testid="browser-star-problem"
                >
                  {starProblem}
                </p>
              ) : null}
              <ul
                ref={deviceList}
                className="wavelyne-browser-list"
                data-composite-rows
                data-testid="browser-devices"
                // ⛔⛔ **A GRID** (TASK-437I): a row's actions are its own cells,
                // where a listbox could hold only options — see `grid.ts`. ⚠ The
                // count is the WHOLE list's, every row numbered in it, so a reader
                // hears *row 212 of 350* with a screenful drawn.
                role="grid"
                aria-label={where}
                aria-rowcount={shownDevices.length}
                aria-colcount={COLUMN_COUNT}
                onFocus={holdDevice}
                onKeyDown={walkDevices}
              >
                {/* ⛔ **Virtualised** (TASK-382): the rows in view and a few
                    either side, and two spacers standing for the rest so the
                    scrollbar is the whole list's — see `virtualRows.ts`. ⛔ And
                    the selected row and the row the walk holds wherever they
                    are (R5-3), each with a spacer between it and the window. */}
                {win.before > 0 ? (
                  <li
                    className="wavelyne-browser-gap"
                    role="presentation"
                    aria-hidden="true"
                    data-testid="browser-gap-before"
                    style={{ height: win.before }}
                  />
                ) : null}
                {win.rows.flatMap(({ index, space }) => {
                  const device = shownDevices[index];
                  if (device === undefined) return [];
                  const cols = columnsOf(device);
                  const starred = stars.has(device.typeId);
                  const starLabel = t(starred ? 'browser.unstar' : 'browser.star', {
                    name: device.name,
                  });
                  const gap =
                    space > 0 ? (
                      <li
                        key={`gap-above-${device.typeId}`}
                        className="wavelyne-browser-gap"
                        role="presentation"
                        aria-hidden="true"
                        style={{ height: space }}
                      />
                    ) : null;
                  const row = (
                    <li
                      key={device.typeId}
                      // ⛔ A row of the grid (TASK-437I): selected, named for its
                      // device, and numbered in the WHOLE list — not in the
                      // handful drawn — so a reader is told where it is.
                      role="row"
                      aria-rowindex={index + 1}
                      aria-selected={selected === device.typeId}
                      aria-label={device.name}
                      data-virtual-row={index}
                      ref={(node) => {
                        // ⛔ A walk's row takes focus, in the walk's column, as it
                        // arrives in the window.
                        const wanted = focusWanted.current;
                        if (node === null || wanted === null || wanted.key !== device.typeId)
                          return;
                        focusWanted.current = null;
                        focusColumn(node, wanted.col);
                      }}
                    >
                      <span
                        className="wavelyne-browser-row"
                        data-testid={`browser-device-${device.typeId}`}
                        data-tip={device.whatItIs}
                        // ⛔ The name's cell — where the walk's keys and a click
                        // select and play the row.
                        role="gridcell"
                        aria-colindex={COL.name}
                        data-selected={selected === device.typeId ? 'true' : undefined}
                        tabIndex={tabOf(device.typeId, COL.name)}
                        // ⛔ The fleet cursor's ring grows over it (a press selects
                        // and plays the row): a cell is not one of the kit's press
                        // targets by its role, as an option was.
                        data-cursor="hover"
                        {...dragMember(PLUGIN_DRAG_GROUP, device.typeId)}
                        onPointerDown={(event) => {
                          settleHover();
                          startPointerDrag(
                            event,
                            device.typeId,
                            dragIntoRack(device.typeId, device.domain),
                          );
                        }}
                        // ⛔⛔ **THE POINTER RESTING ON AN INSTRUMENT PLAYS IT** —
                        // TASK-382. ⚠ Instruments only (an effect has nothing to
                        // play), a mouse only (a finger has no "resting"), after
                        // the dwell, and only the rest's own sound stops on leaving.
                        onPointerEnter={(event) => {
                          if (event.pointerType === 'touch' || event.pointerType === 'pen') return;
                          if (device.domain !== 'instrument' || !device.canHear) return;
                          settleHover();
                          hoverTimer.current = setTimeout(() => {
                            hoverTimer.current = null;
                            hovered.current = device.typeId;
                            void hearInstrument(device, midiTrack);
                          }, HOVER_AUDITION_MS);
                        }}
                        onPointerLeave={() => {
                          settleHover();
                          if (hovered.current !== device.typeId) return;
                          hovered.current = null;
                          // ⚠ A stop claims the ticket (R5-2): a render still
                          // going for this row is neither drawn nor heard.
                          void previewStop();
                        }}
                        // ⛔⛔ **CLICKING THE ROW PLAYS IT — THE OWNER'S FIRST CLICK.**
                        //
                        // ▶ **Owner, 2026-09-10:** *"ensure that all Factory packs
                        // including the Instruments play on first click, and it does
                        // not just not play anything when you click a file in the
                        // File Explorer."*
                        //
                        // ⚠ **The file list next door already worked this way**, and
                        // the owner's own binding of 2026-08-25 is the rule for
                        // both: *"selecting anything plays it at once."*
                        //
                        // ⛔ **And with a MIDI track selected it plays the track's
                        // own notes through the row** (TASK-382) — see `hear`.
                        //
                        // ⚠ **Focus only selects** — the grid's `holdDevice`. Focus
                        // arrives from tab and from arrow keys as well as from the
                        // mouse, and the grid's keys already decide what those play.
                        onClick={() => {
                          setSelected(device.typeId);
                          hear(device);
                        }}
                        data-type-id={device.typeId}
                      >
                        <span className="wavelyne-browser-name">{device.name}</span>
                        {device.pitchMod ? (
                          <PitchModMark label={t('browser.withPitchMod')} />
                        ) : null}
                      </span>
                      {/* ⛔ **Only where there is something to hear** — an effect has
                        no voice, and a button that always refuses is noise. ⚠ A
                        sampler keeps its ▶ because the refusal it gives is a real
                        answer (*load a sample*) rather than a dead end, but it says
                        so in `data-can-hear`, so a walkthrough looking for a
                        waveform picks one that has one. ⛔ THE LAYOUT PASS (TASK-437I):
                        the row's four actions are the kit's small icons, each named,
                        each its name as its tooltip — and (its axe pass) each its own
                        cell of the grid, the row's name saying whose Add it is. ⚠ This
                        holder is layout only — no role, no name — so the cells are
                        the row's own. */}
                      <span className="wavelyne-browser-actions">
                        {cols.includes(COL.hear) ? (
                          <GridCell col={COL.hear} tab={tabOf(device.typeId, COL.hear)}>
                            <IconButton
                              glyph="play"
                              size="sm"
                              label={t('preview.hear')}
                              testId={`plugin-preview-${device.typeId}`}
                              data-can-hear={device.canHear ? 'true' : 'false'}
                              data-hint={t('hints.previewHear')}
                              tabIndex={tabOf(device.typeId, COL.hear)}
                              onClick={() => hear(device)}
                            />
                          </GridCell>
                        ) : null}
                        {/* ⛔⛔ **THE STAR** — TASK-382. A toggle, so the fleet's look:
                            gray off, white off under the pointer, Freally green on —
                            the kit's icon toggle, its LED pip lit while starred. */}
                        {cols.includes(COL.star) ? (
                          <GridCell col={COL.star} tab={tabOf(device.typeId, COL.star)}>
                            <IconToggle
                              glyph="useTake"
                              size="sm"
                              label={starLabel}
                              testId={`browser-star-${device.typeId}`}
                              on={starred}
                              tabIndex={tabOf(device.typeId, COL.star)}
                              onChange={() => void toggleStar(device.typeId)}
                            />
                          </GridCell>
                        ) : null}
                        {/* ⛔⛔ **PACK: A ONE-SHOT OF THIS INSTRUMENT INTO THE RACK** —
                            FR-102A. ⚠ Refused on the button, with the reason on its
                            tooltip, once the rack holds its twenty-five. */}
                        {cols.includes(COL.pack) ? (
                          <GridCell
                            col={COL.pack}
                            tab={tabOf(device.typeId, COL.pack)}
                            disabled={packFull || packBusy}
                            tip={tipOf(
                              t('pack.add', { name: device.name }),
                              true,
                              packFull ? t('pack.full', { max: packMax }) : t('pack.rendering'),
                            )}
                          >
                            <IconButton
                              glyph="place"
                              size="sm"
                              label={t('pack.add', { name: device.name })}
                              testId={`browser-pack-${device.typeId}`}
                              disabled={packFull || packBusy}
                              disabledReason={
                                packFull ? t('pack.full', { max: packMax }) : t('pack.rendering')
                              }
                              // ⚠ Disabled, it is the cell that takes the stop.
                              tabIndex={packFull || packBusy ? -1 : tabOf(device.typeId, COL.pack)}
                              onClick={() => void addToPack(device.typeId)}
                            />
                          </GridCell>
                        ) : null}
                        <GridCell
                          col={COL.add}
                          tab={tabOf(device.typeId, COL.add)}
                          disabled={track === null}
                          tip={tipOf(t('plugins.add'), true, t('plugins.noTrack'))}
                        >
                          <IconButton
                            glyph="add"
                            size="sm"
                            label={t('plugins.add')}
                            testId={`plugin-add-${device.typeId}`}
                            disabled={track === null}
                            disabledReason={t('plugins.noTrack')}
                            tabIndex={track === null ? -1 : tabOf(device.typeId, COL.add)}
                            onClick={() => add(device.typeId)}
                          />
                        </GridCell>
                        {/* ⛔ TASK-610: Wavelyne Sub and Width come in as a pair too, linked —
                            a cell of their rows (`PAIRED`), never a Plugins row: no stock
                            device is listed there (`insertpair.test.tsx`, red first). */}
                        {cols.includes(COL.pair) ? (
                          <GridCell
                            col={COL.pair}
                            tab={tabOf(device.typeId, COL.pair)}
                            disabled={track === null}
                            tip={tipOf(t('lowEnd.insertPair'), true, t('plugins.noTrack'))}
                          >
                            <InsertPairButton
                              track={track}
                              at={() => useRack.getState().view.cards.length}
                              tabIndex={track === null ? -1 : tabOf(device.typeId, COL.pair)}
                            />
                          </GridCell>
                        ) : null}
                      </span>
                    </li>
                  );
                  return gap === null ? [row] : [gap, row];
                })}
                {win.after > 0 ? (
                  <li
                    className="wavelyne-browser-gap"
                    role="presentation"
                    aria-hidden="true"
                    data-testid="browser-gap-after"
                    style={{ height: win.after }}
                  />
                ) : null}
              </ul>
            </>
          )}
        </>
      ) : (
        <>
          {/* ⚠ Before the list, never in it: a listbox holds its options and nothing else
              (axe aria-required-children). */}
          {listing.parent !== null ? (
            <button
              type="button"
              className="wavelyne-browser-row"
              data-testid="browser-up"
              onClick={() => void go({ kind: 'folder', path: listing.parent ?? '' })}
            >
              <span className="wavelyne-browser-name">{t('folders.up')}</span>
            </button>
          ) : null}
          <ul
            className="wavelyne-browser-list"
            data-composite-rows
            data-testid="browser-files"
            // ⛔⛔ **A LISTBOX, BECAUSE TASK-091A DRIVES IT FROM THE KEYBOARD.**
            //
            // ▶ *"Keyboard walk with ↑/↓ and ←/→ audition"*, and the owner's
            // bindings of 2026-08-25 said what the horizontal pair does: **↑/↓
            // move the selection AND play it, → plays forwards, ← plays
            // backwards.** ⚠ The device list next door was a listbox from the
            // day the roster landed (a grid since TASK-437I, its rows' actions
            // its cells); the file list was a set of plain buttons with no
            // selection at all, so a producer could click a sample but never walk
            // a folder of them. ⚠ It stays a listbox: its rows carry no actions.
            role="listbox"
            aria-label={t('browser.files')}
          >
            {shownFiles.map((entry) => (
              <li key={entry.path} role="presentation">
                <button
                  type="button"
                  className="wavelyne-browser-row"
                  role="option"
                  aria-selected={selectedFile === entry.path}
                  data-selected={selectedFile === entry.path ? 'true' : undefined}
                  // ⚠ **The row says what it is**, and a `.mid` is its own kind
                  // rather than "not a folder" — see `BrowseEntry.kind`.
                  data-kind={entry.kind}
                  ref={(node) => {
                    if (node === null) fileRows.current.delete(entry.path);
                    else fileRows.current.set(entry.path, node);
                  }}
                  onFocus={() => {
                    setSelectedFile(entry.path);
                  }}
                  onKeyDown={(event) => walkFiles(event, entry)}
                  data-testid={
                    entry.kind === 'folder'
                      ? 'browser-folder'
                      : entry.kind === 'midi'
                        ? 'browser-midi'
                        : 'browser-file'
                  }
                  data-tip={entry.path}
                  onClick={() => {
                    // ⛔ **The KIND decides, and it came with the row.** Sniffing
                    // the path here would be the second place that knows what a
                    // `.mid` is, and the first one to be wrong about it.
                    void (entry.kind === 'folder'
                      ? go({ kind: 'folder', path: entry.path })
                      : previewEntry(entry));
                  }}
                  // ⛔⛔ **IMPORT AS PARTS** — TASK-362: a file's own menu, by the
                  // pointer or by the menu key (which fires this too, at no
                  // pointer — so the menu opens at the row). ⚠ Always swallowed
                  // over a row, so WebView2's own menu never opens here.
                  onContextMenu={(event) => {
                    event.preventDefault();
                    if (entry.kind === 'folder') return;
                    const row = event.currentTarget.getBoundingClientRect();
                    const keyed = event.clientX === 0 && event.clientY === 0;
                    setIntakeAt({
                      entry,
                      x: keyed ? row.left : event.clientX,
                      y: keyed ? row.bottom : event.clientY,
                    });
                  }}
                >
                  <span className="wavelyne-browser-name">{entry.name}</span>
                  {entry.kind === 'folder' ? (
                    <span className="wavelyne-browser-chevron" aria-hidden="true">
                      ›
                    </span>
                  ) : null}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <IntakeMenu target={intakeAt} onClose={closeIntake} />
    </section>
  );
}
