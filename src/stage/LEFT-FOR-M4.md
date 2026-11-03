# The stage: what did not come in TASK-371, and why

> ✅ **The sheets' part below is done in Phase M4** (2026-11-02, TASK-391): the real engraver and
> highlighter replaced `sheets/seam.ts`, `StageView` hands the stage its desk sheet, and the
> page-turn case is back in `stage.equivalence.test.ts`. ⚠ This file is kept as the record of the
> port; the files it names under *For M4* (Handscore's `build.ts` among them) have since moved or
> gone — read `src/sheets/API.md` for what is there now. The lessons' and `StageView`'s other
> sections still stand.

Phase M3's TASK-371 carried Freally Handscore's `src/scene/` at `7949472` into `src/stage/`.
This lists exactly what was left out, the way `src/i18n/score/left-out.json` lists M2's
left-out keys. Everything not named here came across.

## ✅ The sheets' engraver: came in Phase M4 (TASK-391, 2026-11-02)

Steps 1–3 below are done: the paper and the stage import `PAGE_W`/`PAGE_H` from
`src/sheets/page.ts` (no VexFlow, so three's chunk never brings it) and the types from the real
engraver and highlighter; `sheets/seam.ts` is deleted; `StageView` hands the stage the followed
track's sheet and the page-turn pace through the engraver's own door (`src/sheets/open.ts`,
`desk.ts`); and the page-turn case is back in `stage.equivalence.test.ts`. What follows is the
record of what M3 left.

### What M3 left

In Handscore the music desk held engraved sheets: `src/sheets/engrave.ts` engraves a part on
**VexFlow 4.2.5**, `src/sheets/highlight.ts`' `SheetView` lights its notes as they play, and the
page (`StageView`, `src/sheets/build.ts`) hands them to the stage. ⛔ None of that came, and
VexFlow is not a dependency: sheets are Phase M4's.

**What did come**, because the stage's cameras and the guitars' music stand are built around
the paper, and it needs nothing of VexFlow's:

- `sheets/paper.ts` (the paper on the desk, `SheetsLayer`), `sheets/poses.ts` and
  `sheets/fold.ts`, whole.
- ⛔ **`sheets/seam.ts` stands in for the engraver**: the two numbers (`PAGE_W`, `PAGE_H`) and
  the types (`SheetKind`, `StaffPart`, `Rect`, `SheetView` as an interface) the paper and the
  stage imported from `src/sheets/engrave.ts` and `src/sheets/highlight.ts`.

**So the stage works without a stand of sheets.** A sheet only ever arrives through
`Stage.setSheetBuilder`, and nothing calls it (`StageView` does not), so `SheetsLayer` holds no
sheet: the desks, the lid and the stand stand bare, and the cameras frame them as Handscore
framed a song with no sheets. These `Stage` methods are carried and tested (the tests hand
them recording stand-ins, as Handscore's did) but nothing in the app calls them yet:
`setSheetBuilder`, `rebuildSheets`, `sheetBuildMs`, `setPageTurn`, `setReader`, `sheetView`,
`sheetAt`, `sheetPoint`, `sheetHighlighted`, `sheetPages`, `sheetLitWords`, `sheetKinds`,
`focusState`.

**Left out of the tests, for the same reason:**

| Handscore's test | Why |
|---|---|
| `stage.equivalence.test.ts` › *turn every page exactly as a still camera sees it turn (PRD FR-116)*, and its `turningPages` fixture | It engraves a song's score and melody with `engrave` and VexFlow's `Flow.Renderer`, lights them with the real `SheetView` and `TURN_MS`, and reads `src/lib/ipc-song.json` (Handscore's mock song) |

**For M4, at the seam:**

1. Import `PAGE_W`, `PAGE_H`, `SheetKind`, `StaffPart`, `Rect` and `SheetView` from M4's
   engraver and highlighter in `sheets/paper.ts`, `sheets/paper.test.ts`, `Stage.ts`,
   `frets/stage.test.ts` and `stage.equivalence.test.ts`, and delete `sheets/seam.ts`. `tsc`
   then holds the real `SheetView` to everything the paper calls.
2. Have `StageView` hand the stage its sheets (`setSheetBuilder`) and the page-turn pace
   (`setPageTurn`), as Handscore's did.
3. Bring the page-turn case above back into `stage.equivalence.test.ts`.

## ⚠ The lessons: Phase M5

| Handscore's test | Why |
|---|---|
| `frets/upright.test.ts` › *is a fretted lesson's instrument: the bass course shows its dots* | It tests Handscore's lessons store (`src/state/lessons.ts`' `inGuitarLesson`, the bridge's `CourseView`), not the stage. The dots on the neck it is about are the stage's, and their own cases stayed |

## ⚠ Handscore's `StageView`, beyond its frame: the stage's later tasks

`src/stage/StageView.tsx` carries the frame of Handscore's `src/components/StageView.tsx`: the
canvas, the stage on it, the room lit by the theme, the WebGL2 fallback, and the door
(`input.ts`) the song and the instrument come through. The rest of that component is each later
task's, and stays in Handscore until then:

- following a MIDI track on Wavelyne's transport, the clock's feed and the scrub preview
  (TASK-372);
- the instruments' own settings — key labels, finger numbers, tint, fret wire, skin tone, hands
  shown — and the pads' and the neck's colours (TASK-373 to TASK-377);
- the cameras' keys and the View knob, the quality presets and Auto's "lowered" notice
  (TASK-377);
- keys and strings under the mouse, and host MIDI on the stage (TASK-381);
- the GPU spike's chord and readout (Ctrl+Alt+Shift+P): `Stage.setSpike` and `Stage.stats`
  came, nothing calls them yet;
- the e2e test hooks on `window.__handscore`: the app leg's own come with Phase MR;
- the file import overlay, the sheet tray and reader, the part views, the drum tab, the song
  view and the mixer, which were Handscore's own views beside its stage.
