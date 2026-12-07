/**
 * ⛔⛔ **THE STAGE PANEL: PICK A TRACK, AND THE STAGE PLAYS IT** — Phase M3, TASK-372 (PRD FR-092,
 * § 8.10).
 *
 * The region `stage` (`components/layout/regionContent.tsx`): a header with the track the stage
 * follows, and the stage under it, playing that track's notes on Wavelyne's transport.
 *
 * - ⛔⛔ **_Follow_ ticks the project's MIDI tracks, by name, in the arrangement's order** —
 *   TASK-437J: the kit's multi-select, *All* on top and ticked by default (`follow.ts`'
 *   `chooseParts`). The selected track leads while it is ticked, else the first ticked
 *   (`followedTrack`): what stands is its, and on a piano every ticked track plays with it.
 * - ⛔ **Empty** (§ 8.10): with no MIDI track to follow — none, or none ticked —
 *   it asks for one, and ⚠ no stage is mounted before a track is ever followed, so three is not
 *   fetched for nothing. ⛔ One that has stood is kept, hidden, under the words (R1-2): the next
 *   track followed is drawn on the same stage, never a second WebGL2 context.
 * - ⛔ **Its feeds run while it is on screen** (`watchStage`): the clock the stage reads, and the
 *   followed track's song, asked again as the project changes.
 *
 * # ⛔⛔ The instrument, and the pianos' controls — TASK-373 to TASK-375
 *
 * While an instrument stands, the header carries what Handscore's instrument picker and its
 * Settings ▸ Stage did, beside the stage they change:
 *
 * - **The instrument** (`stage-instrument`): *the track's instrument* (the bridge's `stand_of` —
 *   the factory library's four pianos, six guitars and three basses each as itself, the grand for
 *   any other) or any of the stage's own instruments, for this track alone (`follow.ts`' `chooseInstrument`).
 *   ⚠ The look and the hands only: the sound is the track's instrument.
 * - A piano's **key labels** (all keys, white keys, off), and **finger numbers** on any of them —
 *   kept on this machine (`settings.ts`), and drawn by `StageView`.
 * - A guitar's or a bass's own — *Plays*, its strings, *Backing*, the player's hand and the fret
 *   wire — are `GuitarControls.tsx`'s (TASK-374, TASK-375).
 *
 * # ⛔⛔ The drums — TASK-376
 *
 * For a drum track the instrument picker offers what plays drums, never the stage's own instruments (a kit's
 * voices are not notes): *the track's instrument* (the bridge's `drums_stand` — the pad controller
 * for the drum machine, the studio kit for any other kit), the **pad controller** or the **drum
 * kit** (Handscore's *What plays the drums*, its FR-153). While the kit stands, the drummer's
 * **left-handed** switch — this machine's, apart from the guitarist's (`settings.ts`), and the
 * bridge's to plan: the kit's plan is mirrored limb for limb.
 *
 * # ⛔⛔ The cameras, the quality and the skin — TASK-377
 *
 * While a stage stands, the header carries Handscore's View knob — what stands' Front, Top and
 * Side and then its hand shots (`camera/order.ts`, `views.ts`) — and its Settings ▸ Stage's
 * **Quality** (Auto's probe, or a preset held) and **Skin tone** (1–6), both kept on this machine
 * (`settings.ts`). ⛔ **The panel is the scope of the stage's own keys** (`data-shortcut-scope`,
 * `lib/shortcuts.ts`): `V` and `Shift+V` step the view while the focus is anywhere in it, and are
 * the pointer and the velocity lane everywhere else.
 *
 * # ⛔⛔ Live keys — TASK-381's stage half, and TASK-374's strings
 *
 * ⛔ **The stage plays live only while it follows the ARMED track, a piano or a guitar or a bass
 * standing.** The keys a producer plays — the mouse on the stage's keys or a neck's strings, the
 * roll's board and its typing bed, a MIDI keyboard — all go through the one door to the armed track
 * (`midiin.rs`' `Keys`, Chords and all), and that door is the only one that knows what they sound.
 * The stage draws the followed track's instrument and hands. ⚠ When the two are one track — the
 * producer arms the track they watch, and by default the stage watches the selection — what is
 * drawn is what is heard; when they are two, a key lit here would show this instrument playing
 * notes another track's is sounding, and a press would sound an instrument the stage is not
 * showing. So then the keys are the song's alone, and the header says how to play them: arm this
 * track (`stage-arm-hint`).
 */

import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { Toggle } from '../components/controls/Toggle';
import { Dropdown, MultiDropdown } from '../components/kit/Dropdown';
import { Segmented } from '../components/kit/Segmented';
import { KEY_LABELS, QUALITY_PREFS, type KeyLabels, type QualityPref } from '../score/state/prefs';
import { useArrangement, useMixer } from '../state/seam';
import {
  DRUM_STANDS,
  chooseInstrument,
  chooseParts,
  followTrack,
  followedTrack,
  isDrumStand,
  tickedTracks,
  useMidiTracks,
  useStageFollow,
  watchStage,
  type DrumStandId,
  type StageChoice,
  type StageModelId,
} from './follow';
import { shotsOf, type Shot } from './camera/order';
import { GuitarControls } from './GuitarControls';
import { TONES } from './hands/tones';
import { BASSES, FRETTED_NAMES, GUITARS, isFretted } from './guitars/ids';
import { ACOUSTIC_PIANOS, KEYS, ORGANS, PIANO_NAMES, SYNTHS, isPiano } from './pianos/ids';
import {
  BRASS_MODELS,
  HAND_MODELS,
  MALLET_MODELS,
  REED_MODELS,
  SMALL_NAMES,
  SMALL_PERCUSSION,
  STRUNG_MODELS,
  TOUCH_NAMES,
  WIND_MODELS,
  isSmallPercussion,
  isTouchModel,
} from './touch/ids';
import {
  setFingerNumbers,
  setKeyLabels,
  setKitLeftHanded,
  setQuality,
  setSkinTone,
  useStageSettings,
} from './settings';
import { StageView } from './StageView';
import { setView, standOf, useShownView } from './views';

/** ⛔ What the stage stands for a melodic track, by family, in the picker's order. */
const FAMILIES = [
  { family: 'pianos', models: ACOUSTIC_PIANOS, names: PIANO_NAMES },
  // ⛔ TASK-952: the keys family; TASK-951: the synth every synth sound stands on.
  { family: 'keys', models: KEYS, names: PIANO_NAMES },
  { family: 'organs', models: ORGANS, names: PIANO_NAMES },
  { family: 'synths', models: SYNTHS, names: PIANO_NAMES },
  // ⛔ TASK-956: the mallets.
  { family: 'mallets', models: MALLET_MODELS, names: TOUCH_NAMES },
  // ⛔ TASK-959: the brass.
  { family: 'brass', models: BRASS_MODELS, names: TOUCH_NAMES },
  // ⛔ TASK-958: the woodwinds.
  { family: 'woodwinds', models: WIND_MODELS, names: TOUCH_NAMES },
  // ⛔ TASK-953: the free reeds.
  { family: 'reeds', models: REED_MODELS, names: TOUCH_NAMES },
  // ⛔ TASK-960: the hand drums, then the table's instruments (each asked for by its own id).
  {
    family: 'handdrums',
    models: [...HAND_MODELS.filter((m) => m !== 'perctable'), ...SMALL_PERCUSSION],
    names: { ...TOUCH_NAMES, ...SMALL_NAMES },
  },
  { family: 'guitars', models: GUITARS, names: FRETTED_NAMES },
  { family: 'basses', models: BASSES, names: FRETTED_NAMES },
  // ⛔ TASK-954, TASK-955, TASK-961: the other strings, plucked and bowed.
  { family: 'strings', models: STRUNG_MODELS, names: TOUCH_NAMES },
] as const;

/** Whether `asset` is one of the stage's own instruments. */
const isStageModel = (asset: string): asset is StageModelId =>
  isPiano(asset) || isFretted(asset) || isTouchModel(asset) || isSmallPercussion(asset);

/** The armed MIDI track, if one is: what every keyboard plays (`midiin.rs`' `Keys`). */
function useArmedTrack(): string | null {
  return useArrangement(
    (state) => state.view?.tracks.find((track) => track.kind === 'midi' && track.armed)?.id ?? null,
  );
}

export function StagePanel() {
  const { t, i18n } = useTranslation();
  const tracks = useMidiTracks();
  const selected = useMixer((state) => state.selected);
  const parts = useStageFollow((state) => state.parts);
  const input = useStageFollow((state) => state.input);
  const stand = useStageFollow((state) => state.stand);
  const chosen = useStageFollow((state) => state.instruments);
  const tooMany = useStageFollow((state) => state.tooMany);
  const armed = useArmedTrack();
  const { keyLabels, fingerNumbers, kitLeftHanded, quality, skinTone } = useStageSettings();
  // ⛔ TASK-437J: the ticked tracks, and the one that leads them. ⚠ Held while neither moves, so a
  // render is not a new band.
  const ticked = useMemo(() => tickedTracks(parts, tracks), [parts, tracks]);
  const trackId = followedTrack(ticked, selected);
  // ⛔ A stage stands for the followed track — unless the bridge refused it (R1-5: past the
  // stage's bound), and then nothing of the stage's is offered, only the word why.
  const standing = trackId !== null && tooMany === null;
  // ⛔⛔ R1-2 (the M3 review): **the stage, once it has stood, stays while the panel is open** —
  // shown while a track stands, kept (`hidden`) while none is followed or the bridge refused the
  // one that is (R1-5). Unmounted, every audio track
  // selected and every MIDI track after it made a new stage: a new WebGL2 context, the models
  // uploaded again, the loading bar and Auto's probe replayed — up to Chromium's 16 contexts.
  // ⚠ Never before a track is followed: an empty panel fetches no three (§ 8.10's *Empty*).
  const [staged, setStaged] = useState(false);
  if (trackId !== null && !staged) setStaged(true);
  // ⛔ A piano's controls only while the bridge has answered a piano for this track — and a
  // guitar's or a bass's while it has answered one (TASK-374, TASK-375).
  const piano = standing && input?.instrument.kind === 'piano';
  const neck = standing && stand?.kind === 'guitar' ? stand : null;
  const fretted = neck !== null && input?.instrument.kind === 'guitar';
  // ⛔ TASK-376: drums, played on the pads or the kit — each while the bridge has answered one.
  const drums = standing && (stand?.kind === 'pads' || stand?.kind === 'kit');
  const pads = drums && input?.instrument.kind === 'pads';
  const kit = drums && input?.instrument.kind === 'kit';
  // ⚠ The pads play live (a press is a hit); the kit's pieces do not answer the mouse.
  const playable = piano || fretted || pads;
  const live = playable && trackId === armed;
  const labelNames: Readonly<Record<KeyLabels, string>> = {
    all: t('score:settings.keyLabels.all'),
    white: t('score:settings.keyLabels.white'),
    off: t('score:settings.keyLabels.off'),
  };
  const familyNames: Readonly<Record<(typeof FAMILIES)[number]['family'], string>> = {
    pianos: t('score:picker.family.pianos'),
    keys: t('score:picker.family.keys'),
    organs: t('score:picker.family.organs'),
    synths: t('score:picker.family.synths'),
    mallets: t('score:picker.family.mallets'),
    brass: t('score:picker.family.brass'),
    woodwinds: t('score:picker.family.woodwinds'),
    reeds: t('score:picker.family.reeds'),
    handdrums: t('score:picker.family.handdrums'),
    guitars: t('score:picker.family.guitars'),
    basses: t('score:picker.family.basses'),
    strings: t('score:picker.family.strings'),
  };
  // ⛔ TASK-377: the shots of what stands, in V's order, and the one the stage frames now.
  const shots = shotsOf(standOf(input?.instrument));
  const view = useShownView(input?.instrument);
  // ⚠ Each written out, as `labelNames`: the locale gate reads every key `src/` names.
  const shotNames: Readonly<Record<Shot, string>> = {
    front: t('score:view.front'),
    top: t('score:view.top'),
    side: t('score:view.side'),
    leftHand: t('score:view.leftHand'),
    rightHand: t('score:view.rightHand'),
    frettingHand: t('score:view.frettingHand'),
    pickingHand: t('score:view.pickingHand'),
    hands: t('score:view.hands'),
    feet: t('score:view.feet'),
  };
  const qualityNames: Readonly<Record<QualityPref, string>> = {
    auto: t('score:settings.quality.auto'),
    high: t('score:settings.quality.high'),
    medium: t('score:settings.quality.medium'),
    low: t('score:settings.quality.low'),
  };
  const count = new Intl.NumberFormat(i18n.language);
  // ⚠ Handscore's own words for the two: its picker's card and its *What plays the drums*.
  const drumNames: Readonly<Record<DrumStandId, string>> = {
    pads: t('score:picker.padController'),
    kit: t('score:drums.by.kit'),
  };

  useEffect(() => watchStage(), []);
  useEffect(() => {
    void followTrack(trackId, ticked);
  }, [trackId, ticked]);

  return (
    // ⛔ TASK-377: the scope the stage's own keys answer in (`lib/shortcuts.ts`).
    <div className="wavelyne-stage-panel" data-testid="stage-panel" data-shortcut-scope="stage">
      <div className="wavelyne-stage-header" data-fluid-row>
        {/* ⛔ TASK-437J: the tracks the stage plays — every one ticked, kept as *All* so a track
            added joins. */}
        <MultiDropdown
          label={t('panels.stageView.follow')}
          description={t('panels.stageView.followTracks')}
          value={ticked}
          options={tracks.map((track) => ({ value: track.trackId, label: track.name }))}
          onChange={(next) => {
            chooseParts(next.length === tracks.length ? 'all' : next);
          }}
          testId="stage-follow"
        />
        {trackId !== null && (piano || fretted || drums) && (
          // ⛔ TASK-437I: the kit's dropdown — each of the stage's own instruments with its family beside it.
          <Dropdown<string>
            label={t('score:settings.sections.instrument')}
            description={t('panels.stageView.instrumentLabel')}
            value={chosen[trackId] ?? ''}
            testId="stage-instrument"
            options={[
              { value: '', label: t('panels.stageView.pianoOwn') },
              ...(drums
                ? DRUM_STANDS.map((id) => ({ value: id, label: drumNames[id] }))
                : FAMILIES.flatMap(({ family, models, names }) =>
                    models.map((id) => ({
                      value: id,
                      label: (names as Readonly<Record<string, string>>)[id] ?? id,
                      detail: familyNames[family],
                    })),
                  )),
            ]}
            onChange={(raw) => {
              // ⚠ Only what this track's family offers: anything else is its own again.
              const drumStand = isDrumStand(raw) ? raw : null;
              const model = isStageModel(raw) ? raw : null;
              const choice: StageChoice | null = drums ? drumStand : model;
              void chooseInstrument(trackId, choice);
            }}
          />
        )}
        {kit && (
          <Toggle
            label={t('panels.stageView.leftHanded')}
            hint={t('panels.stageView.kitLeftHandedHint')}
            checked={kitLeftHanded}
            onChange={setKitLeftHanded}
            testId="stage-kit-left-handed"
          />
        )}
        {trackId !== null && fretted && neck !== null && (
          <GuitarControls trackId={trackId} neck={neck} />
        )}
        {piano && (
          // ⛔ TASK-437I: three short choices, each worth seeing — a segmented switch.
          <Segmented<KeyLabels>
            label={t('score:settings.keyLabels.label')}
            showLabel
            value={keyLabels}
            testId="stage-labels"
            options={KEY_LABELS.map((mode) => ({ value: mode, label: labelNames[mode] }))}
            onChange={setKeyLabels}
          />
        )}
        {(piano || fretted) && (
          // ⚠ The fretting fingers' numbers too, on a neck (Handscore's FR-019).
          <Toggle
            label={t('score:settings.fingerNumbers')}
            checked={fingerNumbers}
            onChange={setFingerNumbers}
            testId="stage-finger-numbers"
          />
        )}
        {standing && (
          <>
            <Dropdown<Shot>
              label={t('score:view.label')}
              value={view}
              testId="stage-view-shot"
              options={shots.map((shot) => ({ value: shot, label: shotNames[shot] }))}
              onChange={setView}
            />
            <Segmented<QualityPref>
              label={t('score:settings.quality.label')}
              showLabel
              value={quality}
              testId="stage-quality"
              options={QUALITY_PREFS.map((preset) => ({
                value: preset,
                label: qualityNames[preset],
              }))}
              onChange={setQuality}
            />
            <Segmented<string>
              label={t('score:settings.skinTone')}
              showLabel
              value={String(skinTone)}
              testId="stage-skin-tone"
              options={TONES.map((tone) => ({ value: String(tone), label: count.format(tone) }))}
              onChange={(raw) => {
                const tone = TONES.find((known) => String(known) === raw);
                if (tone !== undefined) setSkinTone(tone);
              }}
            />
          </>
        )}
        <span className="wavelyne-region-fill" aria-hidden="true" />
        {playable && !live && (
          <span className="wavelyne-stage-hint" data-testid="stage-arm-hint">
            {t('panels.stageView.armToPlay')}
          </span>
        )}
      </div>
      {trackId === null && (
        <div className="wavelyne-stage-empty" role="status" data-testid="stage-empty">
          <h2>{t('panels.stageView.emptyTitle')}</h2>
          <p>{t('panels.stageView.emptyBody')}</p>
        </div>
      )}
      {trackId !== null && tooMany !== null && (
        // ⛔ R1-5: the bridge refused the track — more notes than the stage plays — and planned
        // nothing; said where the stage would stand, with how many and how many it plays.
        <div className="wavelyne-stage-empty" role="status" data-testid="stage-too-many">
          <h2>{t('panels.stageView.tooManyTitle')}</h2>
          <p>
            {t('panels.stageView.tooManyBody', {
              notes: count.format(tooMany.notes),
              most: count.format(tooMany.most),
            })}
          </p>
        </div>
      )}
      {staged && (
        // ⚠ Until the bridge answers, what stood stands on at rest (`follow.ts`' `followTrack`,
        // R1-3) — the grand, the first time — while the models load. ⛔ TASK-386: the stage's
        // name says the track it follows.
        <StageView
          input={input ?? undefined}
          live={live}
          track={tracks.find((followed) => followed.trackId === trackId)?.name}
          trackId={trackId ?? undefined}
          hidden={!standing}
        />
      )}
    </div>
  );
}
