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

import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
  addFolder,
  forgetFolder,
  go,
  goBack,
  goForward,
  refreshHome,
  useBrowser,
} from '../../state/browser';
import type { PluginFormat } from '../../bindings/PluginFormat';
import { addDevice, usePlugins, useRack } from '../../state/plugins';
import {
  previewDevice,
  previewEntry,
  previewSetReverse,
  setPitchModFilter,
  usePreview,
} from '../../state/preview';
import { useMixer } from '../../state/seam';
import { LocationBar } from './LocationBar';
import { current } from './navigation';

/**
 * ⛔ **What each format is called**, never translated — `VST3` and `CLAP` are
 * the formats' own names.
 *
 * ⚠ **A record rather than a ternary**, so a fourth format is a TypeScript
 * error here instead of silently rendering as whichever branch loses.
 */
const BADGE: Record<PluginFormat, string> = {
  stock: 'Ronin',
  vst3: 'VST3',
  clap: 'CLAP',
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
      className="ronin-browser-pitchmod"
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

export function Browser() {
  const { t, i18n } = useTranslation();
  const home = useBrowser((store) => store.home);
  const history = useBrowser((store) => store.history);
  const devices = useBrowser((store) => store.devices);
  const listing = useBrowser((store) => store.listing);
  // ⚠ **Derived, never a second field.** § 2's closing rule — a `view` stored
  // beside the cursor is the value that can disagree with it.
  const view = current(history);
  const filter = usePreview((store) => store.filter);
  const pitchMod = usePreview((store) => store.pitchMod);

  // ⛔⛔ **THE SELECTED ROW, AND WHY IT EXISTS.**
  //
  // ▶ Owner instruction: *"left arrow plays the instrument backwards and right
  // arrow plays it forward when you click on it, and you should be able to
  // select the instrument to be able to do that as well"*.
  //
  // ⚠ **The list is a listbox, not a set of buttons.** Clicking a name selects
  // it; ↑ and ↓ move that selection; → plays it forwards and ← backwards. That
  // is what makes a browser of a hundred and ninety-seven instruments something
  // you can work through with one hand.
  const [selected, setSelected] = useState<string | null>(null);
  const allPlugins = usePlugins((store) => store.state?.index.plugins);
  // ⛔⛔ **`Plugins` MEANS SOMEBODY ELSE'S PLUGINS.**
  //
  // ▶ The scan index carries Ronin's own seventy-five too — that is the fix
  // that made the roster reachable at all. Now that they have their own places,
  // leaving them here would list every one of them twice and make *Plugins* the
  // only place a producer ever needed. ⚠ Ableton draws the same line.
  //
  // ⚠ **Filtered in a memo, not inside the selector.** A selector that builds a
  // new array on every call returns a different reference each time, and
  // zustand compares by reference — that is a re-render on every store read.
  const scanned = useMemo(
    () => (allPlugins ?? []).filter((plugin) => plugin.descriptor.format !== 'stock'),
    [allPlugins],
  );
  const track = useMixer((store) => store.selected);
  const cards = useRack((store) => store.view.cards);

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
        ? t(home.places.find((row) => row.place === view.place)?.labelKey ?? 'browser.categories')
        : (listing.path.split(/[\\/]/).filter(Boolean).at(-1) ?? '');

  const needle = filter.trim().toLowerCase();
  /**
   * ⛔ **Matched against every column a producer might type.**
   *
   * ▶ § 1: *"the search index over that column is not optional — it is the only
   * thing making an evocative name usable, and shipping the names without it
   * makes the whole set worse than generic ones."* `Vise` is a compressor and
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

  /** ⚠ *Add* is only possible with a track selected, and says so when not. */
  const add = (uid: string) => {
    if (track === null) return;
    void addDevice(track, uid, cards.length);
  };

  return (
    <section
      className="ronin-browser"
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

      {view.kind === 'categories' ? (
        /*
          ⛔⛔ **ONE SCROLLER, CATEGORIES FIRST — § 3, and it is deliberate.**
          Two panes with their own scrollbars would each take half the rail, which
          caps the category list at a height that cannot show its own names — the
          exact thing the owner asked to be sure of. One scroller lets the
          categories take the room they need and puts the folders below them.
        */
        <div className="ronin-browser-scroll" data-testid="browser-categories">
          {/*
            ⚠ **Sticky headings, because two lists share one scroller.** Without
            them an unlabelled row of folder names halfway down reads as more
            categories.
          */}
          <h3 className="ronin-browser-heading">{t('explorer.categories')}</h3>
          <ul className="ronin-browser-list" data-composite-rows data-testid="browser-places">
            {places.map((row) => (
              <li key={row.place}>
                <button
                  type="button"
                  className="ronin-browser-row"
                  data-testid={`browser-place-${row.place}`}
                  onClick={() => void go({ kind: 'place', place: row.place })}
                >
                  {/*
                    ⛔ **`-full` does not clip.** *"I want to ensure that you can
                    always read the Instrument categories."* The name takes the
                    width it needs and the decoration gives way — the plain
                    `ronin-browser-name` ellipses, which is right for a file and
                    wrong for one of five permanent destinations.
                  */}
                  <span className="ronin-browser-name ronin-browser-name-full">
                    {t(row.labelKey)}
                  </span>
                  {/*
                    ⚠ **Counted, never a constant.** `PlaceRow.count` is
                    `devices_in(place).len()` in `preview.rs` — a browser count
                    that drifts from the roster is the 132,192-preset claim again.
                  */}
                  <span className="ronin-browser-count" data-testid="browser-place-count">
                    {row.count}
                  </span>
                  <span className="ronin-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>

          <h3 className="ronin-browser-heading">{t('folders.title')}</h3>

          {/* ⛔ **Add folder, then the folders by NAME below it.** */}
          <button
            type="button"
            className="ronin-browser-add"
            data-testid="browser-add-folder"
            data-hint={t('hints.foldersPick')}
            onClick={() => void addFolder()}
          >
            {t('folders.pick')}
          </button>

          <ul className="ronin-browser-list" data-composite-rows data-testid="browser-roots">
            {home.roots.map((root) => (
              <li key={root.path}>
                <button
                  type="button"
                  className="ronin-browser-row"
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
                  // The row itself shows the name only.
                  title={root.path}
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
                  <span className="ronin-browser-name">{root.name}</span>
                  {/*
                    ⚠ **A word, not only a colour.** Greying the row would say
                    "unavailable" to everyone who can see the grey and to nobody
                    else — and the folder's own name is the thing next to it.
                  */}
                  {root.available ? null : (
                    <span className="ronin-browser-unavailable" data-testid="browser-root-gone">
                      {t('folders.unavailable')}
                    </span>
                  )}
                  <span className="ronin-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
          </ul>
          <p className="ronin-browser-note">
            {home.roots.length > 0 ? t('folders.removeHow') : t('folders.none')}
          </p>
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
        <ul className="ronin-browser-list" data-composite-rows data-testid="browser-kits">
          {home.kits
            .filter((kit) => keep(kit.name, kit.id))
            .map((kit) => (
              <li key={kit.id}>
                <button
                  type="button"
                  className="ronin-browser-row"
                  data-kind="folder"
                  data-testid={`browser-kit-${kit.id}`}
                  title={kit.path}
                  onClick={() => void go({ kind: 'folder', path: kit.path })}
                >
                  <span className="ronin-browser-name">{kit.name}</span>
                  <span className="ronin-browser-count">{t('kits.pads', { count: kit.pads })}</span>
                  <span className="ronin-browser-chevron" aria-hidden="true">
                    ›
                  </span>
                </button>
              </li>
            ))}
        </ul>
      ) : view.kind === 'place' && view.place === 'plugins' ? (
        /* ⛔ **The scanner owns this list**, not the registry — a second opinion
           about what is installed is how a browser disagrees with itself. */
        scanned.length === 0 ? (
          /* ⚠ **"Nothing found yet" belongs where the list is**, which is
             now inside this place rather than at the top of the panel. */
          <p className="ronin-region-empty" data-testid="plugins-none">
            {t('plugins.none')}
          </p>
        ) : (
          <ul className="ronin-browser-list" data-composite-rows data-testid="browser-plugins">
            {scanned
              .filter((plugin) =>
                keep(
                  plugin.descriptor.identity.name,
                  plugin.descriptor.identity.vendor,
                  plugin.descriptor.whatItIs,
                ),
              )
              .map((plugin) => (
                <li key={`${plugin.descriptor.format}:${plugin.descriptor.identity.uid}`}>
                  <span
                    className="ronin-browser-row"
                    data-testid={`plugin-${plugin.descriptor.identity.uid}`}
                  >
                    {/* ⛔ **The format's own name, from a record rather than a
                        ternary.** A two-branch expression over a three-variant
                        type labelled all seventy-five of Ronin's own "CLAP" the
                        moment they reached a list. */}
                    <span className="ronin-device-badge" data-format={plugin.descriptor.format}>
                      {BADGE[plugin.descriptor.format]}
                    </span>
                    <span className="ronin-browser-name">{plugin.descriptor.identity.name}</span>
                    <span className="ronin-browser-count">{plugin.descriptor.identity.vendor}</span>
                  </span>
                  <button
                    type="button"
                    className="ronin-browser-add-device"
                    data-testid={`plugin-add-${plugin.descriptor.identity.uid}`}
                    disabled={track === null}
                    title={track === null ? t('plugins.noTrack') : t('plugins.add')}
                    onClick={() => add(plugin.descriptor.identity.uid)}
                  >
                    {t('plugins.add')}
                  </button>
                </li>
              ))}
          </ul>
        )
      ) : view.kind === 'place' ? (
        <>
          {/* ⛔⛔ **THE PITCH-MOD PILL — A FILTER, NEVER A FOLDER.**

              ▶ Owner, 2026-09-02: *"i also want to ensure that this app actually
              'filters' the 'pitch modulateable' instruments by a pill just like
              'Freally MIDI Master' does"*.

              ⛔ **Why it cannot be a level of the tree.** The 91/157 split cuts
              straight through the families — Percussion alone is 11 with and 82
              without — so foldering it would duplicate most of the tree, and a
              producer looking for a Marimba would have to know which of two
              copies of *Percussion* to open.

              ⚠ **Only where there are instruments to narrow.** The Plugins place
              lists somebody else's plugins, which have no engine to ask, and the
              effect places have no pitch to modulate — a pill that could only
              ever say "none of these" is noise. */}
          {devices.some((device) => device.pitchMod) ? (
            <div
              className="ronin-browser-pills"
              role="group"
              aria-label={t('browser.pitchModLabel')}
              data-testid="browser-pitchmod-pills"
            >
              <button
                type="button"
                className="ronin-browser-pill"
                data-testid="browser-pitchmod-any"
                aria-pressed={pitchMod === null}
                onClick={() => setPitchModFilter(null)}
              >
                {t('browser.pitchModAny')}
              </button>
              <button
                type="button"
                className="ronin-browser-pill"
                data-testid="browser-pitchmod-with"
                aria-pressed={pitchMod === true}
                /* ⚠ Pressing the pill that is already down clears it. That is
                   the other product's gesture, and a producer who has used it
                   already has it in their hands. */
                onClick={() => setPitchModFilter(pitchMod === true ? null : true)}
              >
                {t('browser.withPitchMod')}
              </button>
              <button
                type="button"
                className="ronin-browser-pill"
                data-testid="browser-pitchmod-without"
                aria-pressed={pitchMod === false}
                onClick={() => setPitchModFilter(pitchMod === false ? null : false)}
              >
                {t('browser.withoutPitchMod')}
              </button>
            </div>
          ) : null}
          <ul
            className="ronin-browser-list"
            data-composite-rows
            data-testid="browser-devices"
            role="listbox"
          >
            {devices
              .filter((device) => keep(device.name, device.whatItIs))
              .filter((device) => keepPitchMod(device.pitchMod))
              .map((device) => (
                <li key={device.typeId}>
                  <span
                    className="ronin-browser-row"
                    data-testid={`browser-device-${device.typeId}`}
                    title={device.whatItIs}
                    role="option"
                    aria-selected={selected === device.typeId}
                    data-selected={selected === device.typeId ? 'true' : undefined}
                    tabIndex={0}
                    onClick={() => setSelected(device.typeId)}
                    onFocus={() => setSelected(device.typeId)}
                    onKeyDown={(event) => {
                      // ⚠ **→ forwards, ← backwards**, on whichever row is
                      // selected. The direction is set *before* the play, or the
                      // first press of ← plays the clip forwards and only the
                      // second one reverses it.
                      if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
                        event.preventDefault();
                        const reverse = event.key === 'ArrowLeft';
                        void previewSetReverse(reverse).then(() =>
                          previewDevice(device.typeId, device.name, device.needsSample),
                        );
                      }
                    }}
                  >
                    <span className="ronin-browser-name">{device.name}</span>
                    {device.pitchMod ? <PitchModMark label={t('browser.withPitchMod')} /> : null}
                  </span>
                  {/* ⛔ **Only where there is something to hear** — an effect has
                    no voice, and a button that always refuses is noise. ⚠ A
                    sampler keeps its ▶ because the refusal it gives is a real
                    answer (*load a sample*) rather than a dead end, but it says
                    so in `data-can-hear`, so a walkthrough looking for a
                    waveform picks one that has one. Six of the seventy-five
                    sound unaided; the rest of the instruments want a file. */}
                  {device.canHear || device.needsSample ? (
                    <button
                      type="button"
                      className="ronin-browser-hear"
                      data-can-hear={device.canHear ? 'true' : 'false'}
                      data-testid={`plugin-preview-${device.typeId}`}
                      aria-label={t('preview.hear')}
                      title={t('preview.hear')}
                      data-hint={t('hints.previewHear')}
                      onClick={() =>
                        void previewDevice(device.typeId, device.name, device.needsSample)
                      }
                    >
                      ▶
                    </button>
                  ) : null}
                  <button
                    type="button"
                    className="ronin-browser-add-device"
                    data-testid={`plugin-add-${device.typeId}`}
                    disabled={track === null}
                    title={track === null ? t('plugins.noTrack') : t('plugins.add')}
                    onClick={() => add(device.typeId)}
                  >
                    {t('plugins.add')}
                  </button>
                </li>
              ))}
          </ul>
        </>
      ) : (
        <ul className="ronin-browser-list" data-composite-rows data-testid="browser-files">
          {listing.parent !== null ? (
            <li>
              <button
                type="button"
                className="ronin-browser-row"
                data-testid="browser-up"
                onClick={() => void go({ kind: 'folder', path: listing.parent ?? '' })}
              >
                <span className="ronin-browser-name">{t('folders.up')}</span>
              </button>
            </li>
          ) : null}
          {listing.entries
            .filter((entry) => keep(entry.name))
            .map((entry) => (
              <li key={entry.path}>
                <button
                  type="button"
                  className="ronin-browser-row"
                  // ⚠ **The row says what it is**, and a `.mid` is its own kind
                  // rather than "not a folder" — see `BrowseEntry.kind`.
                  data-kind={entry.kind}
                  data-testid={
                    entry.kind === 'folder'
                      ? 'browser-folder'
                      : entry.kind === 'midi'
                        ? 'browser-midi'
                        : 'browser-file'
                  }
                  title={entry.path}
                  onClick={() => {
                    // ⛔ **The KIND decides, and it came with the row.** Sniffing
                    // the path here would be the second place that knows what a
                    // `.mid` is, and the first one to be wrong about it.
                    void (entry.kind === 'folder'
                      ? go({ kind: 'folder', path: entry.path })
                      : previewEntry(entry));
                  }}
                >
                  <span className="ronin-browser-name">{entry.name}</span>
                  {entry.kind === 'folder' ? (
                    <span className="ronin-browser-chevron" aria-hidden="true">
                      ›
                    </span>
                  ) : null}
                </button>
              </li>
            ))}
        </ul>
      )}
    </section>
  );
}
