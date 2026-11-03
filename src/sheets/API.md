# The sheets' API — Phase M4 (TASK-391, TASK-392, TASK-397)

What the Sheets panel (its tray and reader, TASK-393/394), the PDF (TASK-396) and the stage's desk
build on. **Build only on what this file documents**; everything else in `src/sheets/` is the
engraver's own business. Owner's decisions (2026-11-02, TASK-390): VexFlow 4.2.5 with Bravura
(SIL OFL 1.1) only; a Sheets panel of its own; **a sheet is read only**, a view of its track; the
Lyric Lane is the one home of the words, shown under the notes; **every MIDI track that holds a
note gets a sheet, in the arrangement's order, no cap** (the full score holds them all); the
reader's keys 1–9 open the first nine sheets, the full score first.

## 1. Two doors: the data (light) and the engraver (lazy)

| Module | Loads | Use it for |
|---|---|---|
| `src/sheets/data.ts` | zustand + the bridge, **no VexFlow** | the tray's list, before anything engraves |
| `src/sheets/open.ts` → `loadSheets()` | VexFlow (`vexflow/bravura`) + the engraver, **once, lazily** | engraving, lighting, SVG pages |
| `src/sheets/pace.ts` | nothing | `TURN_MS`, `turnMs(motion)` |
| `src/sheets/page.ts` | nothing | `PAGE_W` (600), `PAGE_H` (848): a page in engraver units, A4 |
| `src/sheets/measures.ts` | nothing (`engrave.ts`' types, erased) | where a tick is on an engraved sheet (§ 5) |
| `src/sheets/keysig.ts` | nothing | `rootName`, `scaleName`, `keyName`: a key in words, the sheets' one spelling |

⛔ **Never import `engraver.ts`, `engrave.ts`, `highlight.ts`, `track.ts`, `desk.ts` or `vexflow`
statically from app code** — only `import type` from them. `src/sheets/lazy.test.ts`
fails on the first static import from `main.tsx` that reaches VexFlow, and on any bare
`'vexflow'` anywhere in `src/` (always `'vexflow/bravura'`).

```ts
import { loadSheets, type SheetsModule } from '../sheets/open';
const sheets = await loadSheets(); // the engraver module; a failed load is retried next ask
```

## 2. The data: `src/sheets/data.ts`

```ts
SheetsData = {
  song: { revision: string; maps: SongMaps } | null;   // null before the first answer
  tracks: SheetTrack[];   // ⛔ every MIDI track that holds a note (of those asked), in order
  stamp?: string;         // the last answer's stamp, sent back as `stampKnown`
}
SheetTrack = { trackId, revision, sheet: TrackSheet | null, tooMany: { notes, most } | null }

useSheetsData: zustand store of SheetsData   // the Sheets panel's slot: every MIDI track
watchSheets(): () => void   // start following the project; call the returned stop. Counted.
                            // Asks at once, then on every `transport_get` arrangementId change.
refreshSheets(): Promise<void>   // one `sheets_get` out, at most one owed

useDeskSheets: zustand store of SheetsData   // ⛔ the stage's desk's slot: its own track alone
watchDeskSheet(trackId): () => void          //   (`trackIds: [trackId]`) and the song's maps
```

- ⛔ **Two slots, one clock feed**: the panel's and the stage desk's ask apart (the desk never has
  the bridge plan every track to read its maps and its words), and every watcher — these and the
  stage's (`stage/follow.ts`) — takes a share of the one feed into `scoreClock`
  (`score/state/clockFeed.ts`' `shareScoreClock`), never a feed each.
- ⛔ **Nothing read twice**: each slot sends back the last answer's `stamp` (`stampKnown`); a
  project unchanged since answers every track the page holds by name alone, no note read, and the
  slot keeps what it holds.

- A track **past the bound** (more than 4,096 notes, or 200,000 drum hits) has `sheet: null` and
  `tooMany` — the panel says so (PRD § 8.11 *Error: a track that cannot be engraved names why*).
- **No tracks** is the panel's *Empty: no MIDI track to engrave*.
- A browser render (no Rust) leaves the store as it was.
- Types (`SongMaps`, `TrackSheet`, `KeyMark`, `SheetsAnswer`) are in
  `src/score/lib/bridge-types.ts`, held to the Rust answer field for field by
  `crates/wavelyne-app/tests/the_sheets_read_any_track.rs`.

### `sheets_get` (the bridge, `crates/wavelyne-app/src/score/sheets.rs`)

`{ trackIds?, known?: {trackId: revision}, songKnown?, stampKnown? }` → `{ song: { revision,
maps | null }, tracks: [{ trackId, revision, sheet | null, tooMany? }], stamp }`. A read; plans
only what changed (the `revision` scheme, as `stage_get`'s) — and, given the project's own stamp
back, reads nothing of a project unchanged since; runs on the score command's own thread
(`#[tauri::command(async)]`), never the UI's, never the audio engine's.

- `SongMaps`: `ppq` 960, `title` (the project's name), `tempos`, `metres` (the whole time-signature
  map), `keys` (the key map — ⚠ one mark today: the project has one scale), `markers` (the
  arrangement's sections, `grade.rs`' rule 2).
- `TrackSheet`: `name`, `family` (`keys` | `guitar` | `bass` | `drums`, by the stage's `stand_of`),
  `plays` (the part kind it is set as), `strings`, `notes` (where its clips play them; ids from 0,
  the same as `stage_get`'s for the same stand), `fretted` (the neck), `frets` + `strokes` (the
  stage's own fretting plan: the TAB is the stage's), `kit` (the kit's plan: R / L / RF / LF),
  `symbols` (`[tick, name][]`, the chords it strikes, for lead sheets), `lyrics` (the Lyric Lane's
  newest sheet linked to it, or `null`).

## 3. Making a sheet's input (`SheetsModule`, from `loadSheets()`)

```ts
const words = sheets.sheetWords(t);                 // i18n: page n/N, detail line, names
const look  = sheets.paperLook(getComputedStyle(document.documentElement)); // paper + highlight
const tracks = sheets.withNotes(held.tracks.flatMap((t) => t.sheet ? [{ trackId: t.trackId, sheet: t.sheet }] : []));

sheets.trackInput(track, maps, words, look, { fingering? })   // one track's sheet
sheets.scoreInput(tracks, maps, words, look, { fingering? })  // the full score: every track
sheets.leadInput(melody, chords | null, maps, words, look)    // melody + its words + chord symbols
```

Each returns a `SheetInput`. What it sets (TASK-391/392):
- the bars of the **metre map** — ⛔ the ruler's own bar lines (`metre.ts` on `lib/bars.ts`: a mark
  off a bar line starts at the next one; before the first mark, its metre) — each bar its metre and
  the key the **key map** gives it; the time signature where the metre changes, the new key (old
  one cancelled) where the key changes;
- treble, bass or grand staff **from the track's range** (`staffByRange`); a guitar/bass over its
  TAB (6 lines; a bass 4, a 5-string 5) with chord diagrams, strum arrows, slides, H/P, slap T/P;
  the drum staff with **R / L / RF / LF** under each hit and the kit's marks;
- a **rehearsal mark** at each marker's section; **multi-measure rests** for every run of 2+
  silent bars (never across a metre or key change); ties, triplets, rests;
- the **Lyric Lane's words** under the notes (`lyrics/fit.ts`' `fitLines`), below the staff's
  lowest ink;
- pages like paper: the project's name in the dot print, the sheet's name, *page n of N*;
- ⛔ **staves spaced by what they hold**: each staff stands clear of the ink of the staff above
  (notes, stems, beams, ledger lines, ties, marks, a guitar's diagrams, a TAB's strums, the
  drums' sticking, the words), each system of the one before, the first of the page's header —
  measured in a first pass that draws the music where nothing is kept (`ink.ts`);
- ⛔ **a last line never narrower than its bars need**: as full as the line above (or four bars),
  it is justified like the others; shorter, each bar takes the width the line above gives it (a
  one-line sheet: the width a full line would).

### ⛔ The full score's note ids: `noteOffsets`

`sheets_get` numbers every track's notes from 0, and the engraver keys its heads by id alone. So
`scoreInput` moves each track's ids past those of the tracks before it (in the order given) —
every place its sheet names a note with them (frets, strokes, the kit's events, the words) — and
says by how much:

```ts
const input = sheets.scoreInput(tracks, maps, words, look);
input.noteOffsets; // ReadonlyMap<trackId, number>: the first track 0, each after past the last
// Track `t`'s note `id` is the score's `id + input.noteOffsets.get(t)`: its heads in
// `engraved.heads`, and the id `view.draw(tick, sounding, now)` lights.
```

`trackInput` and `leadInput` leave `noteOffsets` unset: a track's own sheet keeps its ids. The
reader lights the score through `components/sheets/sounding.ts`' `soundingLines(tracks,
input.noteOffsets)`, which reads each track's notes under those ids.

## 4. Engraving

```ts
const view = sheets.sheetView(input, widthPx, look);  // → SheetView: pages recorded once,
                                                       //   painted on demand at any width
const steps = sheets.sheetViewSteps(input, widthPx, look); // the same, a step at a time: a
                                                       //   Generator<void, SheetView> — setting out,
                                                       //   measuring, then a page a step
const { pages, engraved } = sheets.engraveSvg(input);  // → each page's <svg>, serialised once as
                                                       //   XML (the PDF)
```

- `input.musicKey` (optional): what the music was made from (the caller's revisions). The
  measuring pass's reach is kept by it, so the same music in another theme or language is not
  measured again (the Sheets panel sets its entry's revision).
- ⛔ **The door exports only what the app calls** (`engraver.ts`): `trackInput`, `scoreInput`,
  `leadInput`, `sheetWords`, `withNotes`, `paperLook`, `deskSheet`, `deskInput`, `deskKey`,
  `sheetView`, `sheetViewSteps`, `engraveSvg` — and `RecordedPage`, for the tests. The tests reach
  the modules behind it directly.

`Engraved` (also `view.engraved`): `pages`, `heads: Map<noteId, HeadBox[]>` (a fretted note has
its head and its TAB number), `measures: MeasureBox[]` (`page`, `start`/`end` ticks, `points` for
the playhead), `syllables`, `split` (the half-page line), `tabs`, and **`columns: ColumnBox[]`** —
each bar or multi-measure rest as set: `bar`, `bars`, `start` tick, `sig`, `key`, `page`, `mark`
(its rehearsal mark) — **the section navigator's data** (TASK-394).

## 5. Lighting and turning: `SheetView` (Handscore's highlighter)

```ts
view.live                       // the canvas to show (put it in the DOM, or upload as a texture)
view.draw(tick, sounding, nowMs)  // light the notes sounding at `tick`; returns whether it changed
view.setTurnMs(turnMs(motion))  // `pace.ts`: half a page turns over this; 0 cuts
view.pinned(page, widthPx)      // one page of the same engraving at another width (the reader)
view.paintsPlayhead(on)         // the reader paints its playhead; the stage draws its own
view.highlighted(), view.litWords(), view.shown(), view.turning, view.takeChanged()
```

Where a tick is — `src/sheets/measures.ts`, **no VexFlow: import it statically**:

```ts
measureAt(engraved, tick)    // the measure it falls in (none before the first, nor past the last)
measureNear(engraved, tick)  // the same, and past the last measure its last (the reader's line)
pageAt(engraved, tick)       // the page a tick is on: page turning by time
playheadX(measure, tick)     // the playhead's x within its measure
```

⛔ **The highlight is always the sounding note**: pass the ids sounding at the playhead's tick —
the one rule is `src/stage/sounding.ts`' `soundingOf` / `litTicks`, which the stage's
`soundingAt` (its arrangement) and the reader's `components/sheets/sounding.ts` (its tracks) both
adapt into. Feed `tick` and `now` from `scoreClock` (Wavelyne's one clock).

## 6. The stage's desk (done; for reference)

`StageView` (`trackId` prop from `StagePanel`) watches the desk's slot (`watchDeskSheet`), and
hands `Stage.setSheetBuilder` the followed track's sheet built from **the stage's own song**
(`desk.ts`: `deskSheet`, `deskInput`), so the lit head is the note the hands play;
`Stage.setPageTurn(turnMs())`. `deskKey({ song, sheet, maps, name, stand, look, language,
fingering })` names what it was made from, by revision; a new one, with a sheet already standing,
is engraved at an idle moment with the song still (`lib/idle.ts`' `whenStill`), the old one
standing till then.

## 7. Budgets (TASK-397, `budget.test.ts`)

Measured 2026-11-02 (jsdom, the owner's machine): 200 bars engraved in 209–312 ms; four 16-bar
sheets in 73–99 ms (PRD § 7: ≤ 150 ms); a page turn at ~0.03 ms a frame, the slowest under
2.3 ms. Gates (with the suite running beside them): 200 bars < 2 s, four sheets < 400 ms, a turn
< 4 ms a frame and no frame over 16 ms.

## 8. What did not come from Handscore, and why

- `title.ts` (a style's or a classic's name): the title is the project's name (`SongMaps.title`).
- `build.ts`' `sheetName`/`sheetWords` (keyed to Handscore's one song): `track.ts`' `sheetWords`.
- ⛔ **Handscore's input path** (deleted in M4's `/simplify`, ALT#2): `engrave()` reading its
  arrangement part by part (`SheetInput.arrangement`, `notes`, `staffName`, `sticking`,
  `kitMarks`, `lyrics`, `fretted`), its fixed staff gaps as the layout and its ragged last line, an
  import's page turn at bar 17 and its staff by the middle note; `build.ts` (`buildSheets`,
  `sheetKinds`, `paperKey`, `placedWords`); `lyrics/fit.ts`' line-to-a-bar `fitLyrics`;
  `lyrics/sung.ts` and `lyrics/sheet.ts`. Its 34 snapshots hold the same music on Wavelyne's input
  now (`test/tracks.ts`' `tracksOf`).
- `src/pdf/**` and the rest of `src/lyrics/**`: the PDF's and the lyrics' agents.
