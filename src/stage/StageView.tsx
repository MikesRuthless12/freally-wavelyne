/**
 * ⛔⛔ **THE STAGE IN THE PAGE** — Phase M3, TASK-371: Freally Handscore's 3D stage as a view
 * of Wavelyne's (TASK-370: *"the stage is a view"*).
 *
 * ▶ Handscore's `src/components/StageView.tsx`, **its frame only**: a canvas that fills the
 * view, the stage on it — or, where this window has no WebGL2, its plain words saying why
 * (Handscore's FR-045, PRD § 8 *WebGL fallback*), never a blank canvas.
 *
 * ⛔ **three is not in this module.** `Stage` is a type here, erased by the build; the stage's
 * code — three.js with it — arrives through `open.ts`'s dynamic `import()` the first time a
 * `StageView` mounts, and a window with no WebGL2 never fetches it at all (`lazy.test.ts`).
 *
 * ⛔ **It plays the MIDI track the stage panel follows** (TASK-372, `StagePanel.tsx`): the panel
 * hands it an `input`, and `follow.ts` feeds the clock it reads. ⛔ **Loading** (PRD § 8.10): the
 * first opening fetches the stage's code, the instrument's model and the hands', and a
 * determinate bar counts the three as they land ([`LOAD_STEPS`]). ⛔ And once its stage stands it
 * is the window's live stage (`live.ts`), which the arrangement ruler's hover preview draws.
 *
 * ⛔ **The pianos' settings** (TASK-373): the key labels and finger numbers this machine keeps
 * (`settings.ts`, set in `StagePanel`'s header), drawn as they change. ⛔ **The guitars'**
 * (TASK-374, TASK-375): a left-handed player — the guitar and the hands mirrored (`input.ts`' `handed`) —
 * and each neck's fret wire, kept on this machine too. ⛔ **Live** (TASK-381's stage half,
 * `live`): the keys — or a guitar's strings — answer the mouse through the one door, every
 * keyboard's held keys go down on them, and the wheels are read out (`liveKeys.ts`).
 *
 * ⛔ **The pads** (TASK-376): coloured by the layout their fingers were planned on (`input.ts`'
 * `notes`), in the theme's colours, read again as the theme changes — and, live, a pad struck by
 * the mouse and every pad a held note plays, lit (`liveKeys.ts`).
 *
 * ⛔ **A lesson's guides** (Phase M5, TASK-401): the keys its run waits for lit, the keys' names
 * fading as the learner comes on, a guitar lesson's dots on the neck, a finger-drumming lesson's
 * pads — read from `state/lessonGuides.ts`, which the lessons' store publishes (the store itself
 * loads with its panel, never with the window), and taken off as the lesson leaves.
 *
 * ⛔ **The cameras, the quality and the skin** (TASK-377): the view the header or `V` / `Shift+V`
 * asked for (`views.ts`), framed on what stands — a 1.4 s glide (700 ms at Quick), a cut under
 * reduced motion, the hands playing on either way — and cut to at once as the stage opens; the
 * quality preset and the skin tone this machine keeps; and Auto's word when it lowered the quality
 * to keep the stage smooth (Handscore's PRD § 12). ⛔ The section takes the focus (a click on the
 * stage gives it), so its own keys answer there (`lib/shortcuts.ts`' scope, in `StagePanel`).
 *
 * # ⛔⛔ Under WebKit's rules — TASK-385 (PRD FR-104, § 8.10; the fleet's *THE WEBKIT LEG*)
 *
 * macOS and Linux draw this page in WebKit, which may be drawing 3D on the processor and will not
 * say so (`lib/paints3d.ts`). There — `paints3d()` false, asked once:
 *
 * - **The stage stands still, and says why** (`Stage.setStill`): a frame for each change, never
 *   one for the music's every moment; the camera cut, as reduced motion cuts it; and a word on the
 *   stage (`stage-still`), which is the stage's description too.
 * - **Its focus ring is drawn by its own canvas** (`Stage.setFocusRing`): the page's inset ring
 *   over the WebGL canvas is painted UNDER it there — 0 of 2,784 pixels, measured — so the section
 *   wears `data-ring="canvas"`, `stage.css` takes the page's off, and the canvas draws it.
 * - **Keyboard focus is told by the press** ([`useKeyboardFocus`]), never by asking
 *   `:focus-visible` in the focus handler: WebKit has not set it yet when the focus event runs.
 *
 * Elsewhere (WebView2) the stage plays on, and the page's own ring rings it.
 *
 * ⛔ **macOS plays on too** — TASK-398F (owner, 2026-11-02: *"play on macOS, still on Linux"*):
 * WKWebView always has a real GPU, so only the first rule is lifted there ([`stagePlays`],
 * `plays.ts`). Its ring is still drawn by the canvas: how WebKit composites is unchanged.
 *
 * # ⛔⛔ For everyone — TASK-386 (charter rule 6; PRD FR-104)
 *
 * - **Named for what it shows, kept current**: *"Stage: Grand Piano, following Keys"* — what
 *   stands and the track it follows (`track`) — and described by how to work it: its own view keys
 *   as this machine maps them, and while live that a keyboard's keys go down on it. ⚠ The live keys
 *   come through the one door (a MIDI keyboard, the piano roll's typing bed), never a second bed
 *   here (`liveKeys.ts`), and the description says so rather than inventing one.
 * - **The picture is the stage's** (`aria-hidden` on the canvas): it is not read a second time.
 * - **A live region only for a real change**: Auto's lowering and the loading are statuses; the
 *   wheels' readout is not — a moved wheel changes it dozens of times a second.
 * - Reduced motion cuts the camera and the hands play on (above, TASK-377).
 *
 * # ⛔⛔ The music desk's sheet — Phase M4, TASK-391 (`LEFT-FOR-M4.md` step 2)
 *
 * The stage hands its desk the followed track's sheet (`Stage.setSheetBuilder`) and the page-turn
 * pace (`Stage.setPageTurn`, `sheets/pace.ts`: half a page in 400 ms, half that at Quick, a cut at
 * Reduce), as Handscore's `StageView` did. ⛔ **Engraved from the song the stage plays**
 * (`sheets/desk.ts`): its notes and ids, so the lit head is always the note the hands play; a
 * guitar's TAB from the hands' own plan; set in the song's maps, with the Lyric Lane's words — the
 * desk's own slot of the sheets' data, its track alone, followed for as long as the stage shows
 * (`sheets/data.ts`' `watchDeskSheet`). ⛔ **The engraver comes through its own door**
 * (`sheets/open.ts`): neither this module nor three's chunk brings VexFlow; it loads the first time
 * a song stands. Engraved again for a new song, words, maps, theme, language or the finger numbers
 * — by their revisions (`deskKey`); a fader engraves nothing — and, a sheet already standing, at
 * an idle moment with the song still (`lib/idle.ts`), the old one standing till then.
 */

import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { MidiWheels } from '../bindings/MidiWheels';
import { ProgressBar } from '../components/arrangement/ProgressBar';
import { whenStill } from '../lib/idle';
import { paints3d } from '../lib/paints3d';
import { stagePlays } from './plays';
import { formatChord, useChords } from '../lib/shortcuts';
import { padsGuide, useLessonGuides } from '../state/lessonGuides';
import { useReducedMotion } from '../state/motion';
import { usePreferences } from '../state/preferences';
import { useWornTheme } from '../state/theme';
import { scoreClock } from '../score/state/transport';
import { useDeskSheets, watchDeskSheet } from '../sheets/data';
import type { DeskStand } from '../sheets/desk';
import { loadSheets } from '../sheets/open';
import { turnMs } from '../sheets/pace';
import { AT_REST, handed, play, type StageInput, type StageInstrument } from './input';
import { shotOn, type Shot } from './camera/order';
import { FRETTED_NAMES, isFretted } from './guitars/ids';
import { setLiveStage } from './live';
import { DEFAULT_PAD_NOTES } from './pads/layout';
import { AT_REST_WHEELS, playKeys, watchLive, wheelReadings, type WheelReading } from './liveKeys';
import { loadStage } from './open';
import { PIANO_NAMES } from './pianos/ids';
import { useStageSettings, wireOf } from './settings';
import type { Stage } from './Stage';
import { setStand, standOf, useStageShot } from './views';
import { webgl2Available } from './webgl';
import './stage.css';

/**
 * ⛔ What the first opening waits for, counted by the loading bar: the stage's code (three with
 * it), the instrument standing, and the hands. ⚠ Steps, not bytes — a dynamic `import()` tells
 * nobody how far it is — so the bar moves a third at a time, and never backwards.
 */
export const LOAD_STEPS = 3;

/** How long Auto's word that it lowered the quality stays up (ms). */
export const LOWERED_MS = 5000;

/** How the camera moves to a view: `Stage.setView`'s `Motion`, named without three. */
type ViewMotion = NonNullable<Parameters<Stage['setView']>[1]>;

export interface StageViewProps {
  /**
   * ⛔ What plays, on what (`input.ts`): TASK-372 builds it from the MIDI track the producer
   * picks. Absent, the grand stands with its hands at rest.
   */
  input?: StageInput | undefined;
  /**
   * ⛔ **Whether the stage plays live** (TASK-381's stage half): its keys answer the mouse, and
   * what every keyboard holds on the armed track goes down on them, the wheels read out
   * (`liveKeys.ts`). ⚠ `StagePanel` decides — the stage follows the armed track, a piano standing —
   * and says why there.
   */
  live?: boolean;
  /**
   * ⛔ **The name of the track it follows** (TASK-386): the stage's own name says it, beside what
   * stands. Absent, the stage is plain *Stage*.
   */
  track?: string | undefined;
  /**
   * ⛔ **The followed track's id** (Phase M4, TASK-391): its words, the Lyric Lane's, under the
   * desk's notes (`sheets/data.ts`). Absent, the desk stands bare.
   */
  trackId?: string | undefined;
  /**
   * ⛔ **Kept, not shown** (R1-2, the M3 review): `StagePanel` follows nothing — or a track the
   * bridge refused — and keeps its stage for the next one rather than letting a WebGL2 context go
   * and making another. ⚠ Not the window's live stage meanwhile: the ruler's preview draws none.
   */
  hidden?: boolean;
}

/**
 * ⛔ What stands, by name (TASK-386): an instrument's own — the picker's (`StagePanel`), never
 * translated, as the library names it — or, for the drums, Handscore's words for the two.
 */
function instrumentName(instrument: StageInstrument, t: TFunction): string {
  switch (instrument.kind) {
    case 'piano':
      return PIANO_NAMES[instrument.piano];
    case 'guitar': {
      const { asset } = instrument.card;
      return isFretted(asset) ? FRETTED_NAMES[asset] : asset;
    }
    case 'pads':
      return t('score:picker.padController');
    case 'kit':
      return t('score:drums.by.kit');
  }
}

/**
 * ⛔⛔ **Whether the focus the stage holds is the keyboard's — told by the press** (TASK-385; the
 * fleet's WebKit rule, Freally Flipcopy's soft keys). A focus that a pointer's press on the stage
 * brought is the press's; any other is the keyboard's. ⛔ **Never `:focus-visible` asked in the
 * focus handler**: WebKit has not set it yet when the focus event runs, so a handler asking it is
 * told no and a Tab never rings.
 *
 * ⚠ The press is forgotten as its gesture ends (its click, or a cancel) and as the focus reads it,
 * so a press that brought no focus — on the stage already focused, or prevented — never takes the
 * next Tab's ring away. ⚠ Captured, so a canvas handler that stops the press (`liveKeys.ts`) still
 * tells it.
 */
function useKeyboardFocus() {
  const pressed = useRef(false);
  const [keyboard, setKeyboard] = useState(false);
  const forget = () => {
    pressed.current = false;
  };
  const handlers = {
    onPointerDownCapture: (event: React.PointerEvent<HTMLElement>) => {
      pressed.current = document.activeElement !== event.currentTarget;
    },
    onClickCapture: forget,
    onPointerCancelCapture: forget,
    onFocus: (event: React.FocusEvent<HTMLElement>) => {
      if (event.target !== event.currentTarget) return;
      setKeyboard(!pressed.current);
      forget();
    },
    onBlur: (event: React.FocusEvent<HTMLElement>) => {
      if (event.target === event.currentTarget) setKeyboard(false);
    },
  };
  return [keyboard, handlers] as const;
}

/** ⛔ What stands, as the desk reads it (`sheets/desk.ts`): a guitar's or a bass's asset and strings. */
function deskStandOf(instrument: StageInstrument): DeskStand {
  switch (instrument.kind) {
    case 'piano':
      return { kind: 'piano' };
    case 'guitar':
      return {
        kind: 'guitar',
        asset: instrument.card.asset,
        strings: instrument.card.fretted?.tuning.length ?? 6,
      };
    case 'pads':
      return { kind: 'pads' };
    case 'kit':
      return { kind: 'kit' };
  }
}

/** The wheels' readout, a line each: the word for a wheel, around its value. */
function wheelWords({ wheel, value }: WheelReading, t: TFunction): string {
  switch (wheel) {
    case 'bend':
      return t('panels.stageView.bend', { value });
    case 'modulation':
      return t('panels.stageView.modulation', { value });
    case 'pressure':
      return t('panels.stageView.pressure', { value });
  }
}

/** One more of the [`LOAD_STEPS`] landed — never past the last. */
const oneMore = (count: number) => Math.min(LOAD_STEPS, count + 1);

export function StageView({
  input = AT_REST,
  live = false,
  track,
  trackId,
  hidden = false,
}: StageViewProps) {
  const { t, i18n } = useTranslation();
  const settings = useStageSettings();
  const { keyLabels, fingerNumbers, leftHanded, quality, skinTone } = settings;
  // ⛔ TASK-374: the guitar as the player holds it — one object while neither changes.
  const playing = useMemo(() => handed(input, leftHanded), [input, leftHanded]);
  // ⛔ TASK-374: the standing neck's fret wire as this machine keeps it (none: its own).
  const neck = playing.instrument.kind === 'guitar' ? playing.instrument.card.model : null;
  const wire = neck === null ? null : wireOf(settings, neck);
  const [profile, material] = [wire?.profile ?? null, wire?.material ?? null];
  // ⛔ TASK-376: the pads' layout, keyed by its notes, so an answer naming the same layout again
  // colours nothing again.
  const padKey =
    playing.instrument.kind === 'pads'
      ? (playing.instrument.notes ?? DEFAULT_PAD_NOTES).join(',')
      : null;
  const padNotes = useMemo(
    () => (padKey === null ? null : padKey.split(',').map(Number)),
    [padKey],
  );
  // ⚠ What the wheels last read, while live: at rest otherwise.
  const [wheels, setWheels] = useState<MidiWheels>(AT_REST_WHEELS);
  // ⚠ Asked once: a window's WebGL2 does not come and go while it is open.
  const [available] = useState(webgl2Available);
  // The probe said yes and the stage still could not make its context (a driver that fails
  // late) — or its code could not be fetched (R1-6): the fallback all the same, saying which.
  const [failed, setFailed] = useState<'context' | 'code' | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [stage, setStage] = useState<Stage | null>(null);
  // How many of the [`LOAD_STEPS`] have landed.
  const [loaded, setLoaded] = useState(0);
  // The instrument stood once: its step is counted once.
  const stood = useRef(false);
  const theme = useWornTheme();
  // ⛔ TASK-385: whether this engine is trusted to draw in 3D — asked once, as WebGL2 is: an engine
  // does not change under an open window. Where not, the stage stands still, as reduced motion
  // shows it.
  const [flat] = useState(() => !paints3d());
  // ⛔ TASK-398F: whether it stands still — every `flat` engine but macOS's WebKit, asked once.
  const [still] = useState(() => !stagePlays());
  const reduced = useReducedMotion() || still;
  const [keyboardFocus, focusHandlers] = useKeyboardFocus();
  // ⛔ TASK-386: the description's parts — its view keys as mapped here, live, standing still.
  const chords = useChords();
  const [keysId, liveId, stillId] = [useId(), useId(), useId()];
  // ⛔ TASK-377: the view, framed on what stands; the pace of the glide to it.
  const stand = standOf(playing.instrument);
  const shot = shotOn(
    stand,
    useStageShot((state) => state.view),
  );
  const speed = usePreferences((state) => state.motion.speed);
  const motion: ViewMotion = reduced ? 'reduce' : speed === 'quick' ? 'quick' : 'normal';
  // The view the stage was last sent: `null` before its first, which is cut to.
  const sent = useRef<Shot | null>(null);
  // ⛔ Auto lowered the quality (PRD § 12): its word, up for a while.
  const [lowered, setLowered] = useState(false);

  useEffect(() => {
    const element = canvas.current;
    if (!available || !element) return;
    let gone = false;
    let current: Stage | null = null;
    let observer: ResizeObserver | null = null;
    const landed = () => {
      if (!gone) setLoaded(oneMore);
    };
    void loadStage()
      // ⛔ R1-6 (the M3 review): a chunk that could not be read is asked for once more — `open.ts`
      // keeps no failed load — and then said (`code`), never the loading bar for ever.
      .catch(() => loadStage())
      .then(
        (module) => {
          if (gone) return;
          try {
            current = new module.Stage(element);
          } catch (error: unknown) {
            console.error('the stage could not start', error);
            setFailed('context');
            return;
          }
          landed();
          const made = current;
          // ⚠ A hand model that cannot load still ends its wait: the stage plays on without hands.
          made.handsReady.then(landed, landed);
          const fit = () => made.resize(element.clientWidth, element.clientHeight);
          fit();
          observer = new ResizeObserver(fit);
          observer.observe(element);
          // ⛔ Wavelyne's one clock (TASK-366): the stage reads it every frame.
          made.setClock(scoreClock);
          // ⛔ TASK-377: Auto lowered the quality to keep the stage smooth — said, once a time.
          made.onQualityLowered = () => {
            if (!gone) setLowered(true);
          };
          made.start();
          setStage(made);
        },
        (error: unknown) => {
          console.error('the stage could not load', error);
          if (!gone) setFailed('code');
        },
      )
      .catch((error: unknown) => console.error('the stage could not start', error));
    return () => {
      gone = true;
      observer?.disconnect();
      current?.dispose();
      sent.current = null;
      setStage(null);
    };
  }, [available]);

  // ⛔ The window's live stage, for the ruler's hover preview (TASK-372) — ⚠ not while kept hidden
  // (R1-2): following nothing, it has nothing to preview.
  useEffect(() => {
    if (!stage || hidden) return;
    setLiveStage(stage);
    return () => setLiveStage(null);
  }, [stage, hidden]);

  // The studio the stage is lit by: the theme's ground (the kit's `--color-bg`, which the
  // rendered studios were made in: `public/env/manifest.json`), and that room once loaded.
  useEffect(() => {
    const ground = getComputedStyle(document.documentElement).getPropertyValue('--color-bg');
    if (stage && ground.trim()) stage.setRoom(ground.trim(), theme);
  }, [stage, theme]);

  useEffect(() => {
    stage?.setReducedMotion(reduced);
  }, [stage, reduced]);
  // ⛔ TASK-391: a page's half turns at the motion setting's pace (PRD FR-116).
  useEffect(() => {
    stage?.setPageTurn(turnMs(motion));
  }, [stage, motion]);
  // ⛔ TASK-391: the desk's data — the song's maps, the followed track's words — while the stage
  // shows a followed track: the desk's own slot, its own track alone (M4's /simplify, ALT#6); ⚠ none
  // asked of the bridge otherwise.
  const following = !hidden && trackId !== undefined;
  useEffect(
    () => (following && trackId !== undefined ? watchDeskSheet(trackId) : undefined),
    [following, trackId],
  );
  const deskSong = useDeskSheets((state) => state.song);
  const deskTrack = useDeskSheets((state) => state.tracks.find((held) => held.trackId === trackId));
  // ⛔ What the stage's desk stands now, and on which stage: a new key is a new engraving.
  const onDesk = useRef<{ stage: Stage; key: string } | null>(null);
  // ⛔ TASK-391: the desk's sheet — the song the stage plays, engraved behind the engraver's door.
  useEffect(() => {
    if (!stage) return;
    const song = playing.song;
    if (!song || !deskSong || trackId === undefined) {
      onDesk.current = null;
      stage.setSheetBuilder(null);
      return;
    }
    let current = true;
    let cancel = () => {};
    loadSheets().then(
      (sheets) => {
        if (!current) return;
        const look = sheets.paperLook(getComputedStyle(document.documentElement));
        const stand = deskStandOf(playing.instrument);
        const key = sheets.deskKey({
          song: song.arrangement.id,
          sheet: deskTrack?.revision ?? null,
          maps: deskSong.revision,
          name: track ?? '',
          stand,
          look,
          language: i18n.language,
          fingering: fingerNumbers,
        });
        const standing = onDesk.current?.stage === stage ? onDesk.current.key : null;
        if (key === standing) return;
        const hand = () => {
          const words = deskTrack?.sheet?.lyrics ?? null;
          const sheet = sheets.deskSheet(song, stand, track ?? '', words);
          const { kind, input } = sheets.deskInput(
            trackId,
            sheet,
            song,
            stand,
            deskSong.maps,
            sheets.sheetWords(t),
            look,
            fingerNumbers,
          );
          onDesk.current = { stage, key };
          stage.setSheetBuilder(
            (height) =>
              new Map([[kind, sheets.sheetView(input, Math.round(height / 1.414), look)]]),
            key,
          );
        };
        // ⛔ A sheet on the desk already: the new one engraved at an idle moment with the song
        // still, the old one standing meanwhile — never a long task mid-song (EFF#4).
        if (standing === null) hand();
        else cancel = whenStill(hand, () => scoreClock.running);
      },
      (error: unknown) => console.error('the sheets could not load', error),
    );
    return () => {
      current = false;
      cancel();
    };
  }, [stage, playing, deskSong, deskTrack, trackId, track, theme, t, i18n.language, fingerNumbers]);
  // ⛔ TASK-385: standing still where the engine cannot be trusted to draw in 3D (TASK-398F: but
  // not macOS's WebKit).
  useEffect(() => {
    if (stage && still) stage.setStill(true);
  }, [stage, still]);
  // ⛔ TASK-385: there, the keyboard's focus ringed by the canvas, in the worn theme's colour —
  // and nothing asked of a stage whose page rings it.
  const ringed = flat && keyboardFocus;
  useEffect(() => {
    if (!stage || !flat) return;
    const colour = ringed
      ? getComputedStyle(document.documentElement).getPropertyValue('--color-focus').trim()
      : '';
    stage.setFocusRing(colour === '' ? null : colour);
  }, [stage, flat, ringed, theme]);

  // ⛔ TASK-377: what stands is whose shots `V` steps round.
  useEffect(() => setStand(stand), [stand]);
  // ⛔ TASK-377: the view — cut to as the stage opens (never seen moving there), then a glide at the
  // motion setting's pace to each one asked for, a cut under reduced motion. ⚠ Sent when it
  // changes, never again for a pace changed under it.
  useEffect(() => {
    if (!stage || sent.current === shot) return;
    const first = sent.current === null;
    sent.current = shot;
    stage.setView(shot, first ? 'reduce' : motion);
  }, [stage, shot, motion]);
  // ⛔ TASK-377: the quality preset (Auto's probe from High down) and the hands' skin tone.
  useEffect(() => {
    stage?.setQuality(quality);
  }, [stage, quality]);
  useEffect(() => {
    stage?.setTone(skinTone);
  }, [stage, skinTone]);
  useEffect(() => {
    if (!lowered) return;
    const down = window.setTimeout(() => setLowered(false), LOWERED_MS);
    return () => window.clearTimeout(down);
  }, [lowered]);

  // ⛔ TASK-376: each pad in its piece's colour by the layout's note — the theme's own, read again
  // as it changes.
  useEffect(() => {
    if (stage && padNotes !== null)
      stage.setPadNotes(padNotes, getComputedStyle(document.documentElement));
  }, [stage, padNotes, theme]);

  // ⛔⛔ Phase M5, TASK-401: a lesson's guides, as its run asks (`state/lessonGuides.ts`, which the
  // lessons' store publishes — never the store itself, which loads with its panel): Wait mode's
  // next keys lit and the names fading as the learner comes on (FR-096, FR-098), a guitar
  // lesson's dots on the neck (TASK-314), a finger-drumming lesson's pads by this stage's own
  // layout (FR-137). Outside a lesson: nothing lit, every name whole, no dots, no pads lit.
  const lit = useLessonGuides((state) => state.lit);
  const fade = useLessonGuides((state) => state.labelFade);
  const neckGuide = useLessonGuides((state) => state.neck);
  const padsTake = useLessonGuides((state) => state.pads);
  useEffect(() => {
    stage?.setLit(lit);
  }, [stage, lit]);
  useEffect(() => {
    stage?.setLabelFade(fade);
  }, [stage, fade]);
  useEffect(() => {
    stage?.setNeckGuide(neckGuide);
  }, [stage, neckGuide]);
  useEffect(() => {
    if (!stage) return;
    const { guiding, wrong } = padsGuide(padsTake, padNotes ?? DEFAULT_PAD_NOTES);
    stage.setPadsGuide(guiding, wrong);
  }, [stage, padsTake, padNotes]);

  // ⛔ TASK-373: the header's key labels and finger numbers (`settings.ts`), kept on this machine.
  useEffect(() => {
    stage?.setLabels(keyLabels);
  }, [stage, keyLabels]);
  useEffect(() => {
    stage?.setFingerNumbers(fingerNumbers);
  }, [stage, fingerNumbers]);
  // ⛔ TASK-374: the fret wire, at once and sending nothing (`Stage.setFretWire`: a look, never a
  // sound). ⚠ Keyed by its words, so a preferences write that changed no wire changes nothing.
  useEffect(() => {
    if (!stage || neck === null) return;
    stage.setFretWire(profile !== null && material !== null ? { profile, material } : null);
  }, [stage, neck, profile, material]);

  // ⛔ TASK-381's stage half: while live, the mouse plays the keys and every door's held keys and
  // the wheels are asked for; ⚠ stopped — taken off live, or gone — a held key is let go.
  useEffect(() => {
    const element = canvas.current;
    if (!stage || !live || !element) return;
    const stopKeys = playKeys(element, stage);
    const stopWatch = watchLive(stage, setWheels);
    return () => {
      stopKeys();
      stopWatch();
    };
  }, [stage, live]);

  useEffect(() => {
    if (!stage) return;
    const standing = play(stage, playing);
    standing.catch((error: unknown) =>
      console.error('the stage could not stand what it was asked to', error),
    );
    // ⚠ The first instrument's model is the loading bar's middle step, stood or failed.
    if (!stood.current) {
      stood.current = true;
      const counted = () => setLoaded(oneMore);
      standing.then(counted, counted);
    }
  }, [stage, playing]);

  if (!available || failed !== null) {
    return (
      <section
        className="wavelyne-stage wavelyne-stage--fallback"
        aria-label={t('score:stage.label')}
        data-testid="stage"
        hidden={hidden}
      >
        <div className="wavelyne-stage-fallback" role="status" data-testid="stage-fallback">
          <h2>{t('score:stage.fallbackTitle')}</h2>
          {/* ⚠ R1-6: WebGL 2 is there when the code is what did not come — said as it is. */}
          <p>
            {failed === 'code' ? t('panels.stageView.loadFailed') : t('score:stage.fallbackBody')}
          </p>
        </div>
      </section>
    );
  }

  const percent = Math.round((100 * loaded) / LOAD_STEPS);
  // ⛔ The wheels off their rest, read out (`wheelReadings`: why words, and no key moved).
  const readings = live ? wheelReadings(wheels, i18n.language) : [];
  // ⛔ TASK-386: what it shows and what it follows, kept current — or plain *Stage*.
  const name =
    track === undefined
      ? t('score:stage.label')
      : t('panels.stageView.named', { instrument: instrumentName(playing.instrument, t), track });
  const described = [keysId, live ? liveId : null, still ? stillId : null]
    .filter((id) => id !== null)
    .join(' ');
  return (
    // ⛔ TASK-377: focusable, so a click on the stage gives it the keys that are its own.
    <section
      className="wavelyne-stage"
      aria-label={name}
      aria-describedby={described}
      data-testid="stage"
      // ⛔ TASK-385: the canvas draws the ring here, and `stage.css` takes the page's off.
      data-ring={flat && stage !== null ? 'canvas' : undefined}
      tabIndex={0}
      hidden={hidden}
      {...focusHandlers}
    >
      {/* ⚠ The picture is the section's, named above: not read a second time (TASK-386). */}
      <canvas
        ref={canvas}
        className="wavelyne-stage-canvas"
        data-testid="stage-canvas"
        aria-hidden="true"
      />
      <span id={keysId} className="wavelyne-visually-hidden">
        {t('panels.stageView.viewKeys', {
          next: formatChord(chords['stage.viewNext']),
          back: formatChord(chords['stage.viewBack']),
        })}
      </span>
      {live && (
        <span id={liveId} className="wavelyne-visually-hidden">
          {t('panels.stageView.liveKeys')}
        </span>
      )}
      {still && (
        // ⛔ TASK-385: why it stands still — how the stage is, never a change, so no live region.
        <p id={stillId} className="wavelyne-stage-still" data-testid="stage-still">
          {t('panels.stageView.still')}
        </p>
      )}
      {readings.length > 0 && (
        // ⚠ An `<output>` is a polite live region by its role, and a moved wheel changes it
        // dozens of times a second: read on demand, never announced (TASK-386).
        <output
          className="wavelyne-stage-wheels"
          aria-label={t('panels.stageView.wheels')}
          aria-live="off"
          data-testid="stage-wheels"
        >
          {readings.map((reading) => (
            <span key={reading.wheel} className="wavelyne-stage-wheel" data-wheel={reading.wheel}>
              {wheelWords(reading, t)}
            </span>
          ))}
        </output>
      )}
      {lowered && (
        <div className="wavelyne-stage-notice" role="status" data-testid="stage-quality-lowered">
          {t('score:stage.qualityLowered')}
        </div>
      )}
      {loaded < LOAD_STEPS && (
        <div className="wavelyne-stage-loading" role="status" data-testid="stage-loading">
          <span className="wavelyne-stage-loading-words">{t('panels.stageView.loading')}</span>
          <ProgressBar
            percent={percent}
            label={t('panels.stageView.loading')}
            testId="stage-loading-bar"
          />
        </div>
      )}
    </section>
  );
}
