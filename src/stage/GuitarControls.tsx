/**
 * ⛔⛔ **A GUITAR'S AND A BASS'S CONTROLS IN THE STAGE'S HEADER** — Phase M3, TASK-374 and
 * TASK-375 (Freally Handscore's FR-063 *Plays* and *Backing*, FR-066's left-handed player, FR-068's
 * fret wire, owner instruction 124's strings).
 *
 * ▶ Handscore kept these on its instrument picker's card (*Plays*, *Backing*) and in Settings ▸
 * Instrument (the strings, the fret wire). Wavelyne's stage has no picker of cards — the track's
 * instrument stands — so they sit in the stage's header beside the instrument they change, as
 * TASK-373 put the pianos' key labels there:
 *
 * - ⛔ **Plays** (a guitar): the Chords, the Melody or the Counter — what the guitarist plays the
 *   followed track as, which is how the picking hand plays it (strummed or fingerpicked chords, a
 *   picked line). The bridge's own reading shows until the producer chooses (`follow.ts`'
 *   `choosePlays`). ⚠ A bass plays the Bass and is offered nothing.
 * - ⛔ **Strings** (a bass guitar): four or five (`chooseStrings`) — the 5-string's low B plays a
 *   low line at its own pitch, where the 4-string moves it up an octave.
 * - ⛔⛔ **Backing — the project's own solo** (`backing.ts`): off is the followed track soloed
 *   alone, on is the other tracks heard with it — never a hidden mute of the stage's.
 * - ⛔ **Left-handed** — the player's, kept on this machine (`settings.ts`): the guitar and the
 *   hands mirrored (`input.ts`' `handed`), the plan the same.
 * - ⛔ **Fret wire** (the necks that offer it): its profile and its metal, each neck its own, kept
 *   on this machine — a look, never a sound (Handscore's *"and the panel says so"*: the hint).
 *
 * ⚠ Native selects and the kit's switch, as the header's other controls (TASK-373): no three, and
 * nothing of the stage's loaded to draw them.
 */

import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { Toggle } from '../components/controls/Toggle';
import type { StageStand } from '../score/lib/bridge-types';
import { useArrangement } from '../state/seam';
import { backingOn, setBacking } from './backing';
import { choosePlays, chooseStrings } from './follow';
import {
  BASS_STRINGS,
  BUILT_WIRE,
  FIVE_STRINGERS,
  GUITAR_PARTS,
  WIRE_METALS,
  WIRE_PROFILES,
  choosesWireOn,
  isBassId,
  isGuitarPart,
  type GuitarPart,
  type WireMetal,
  type WireProfile,
} from './guitars/ids';
import { setFretWire, setLeftHanded, useStageSettings, wireOf } from './settings';

/** A guitar or a bass, as `stage_get` stood it. */
type Neck = Extract<StageStand, { kind: 'guitar' }>;

/** Every soloed track's id, in the arrangement's order: what Backing reads. */
function useSoloed(): readonly string[] {
  return useArrangement(
    useShallow((state) =>
      (state.view?.tracks ?? []).filter((track) => track.soloed).map((track) => track.id),
    ),
  );
}

export function GuitarControls({ trackId, neck }: { trackId: string; neck: Neck }) {
  const { t, i18n } = useTranslation();
  const settings = useStageSettings();
  const soloed = useSoloed();
  const { asset, model } = neck.card;
  const bass = isBassId(asset);
  const fiveStrings = (FIVE_STRINGERS as readonly string[]).includes(asset);
  const wireNeck = choosesWireOn(model) ? model : null;
  const wire =
    wireNeck === null
      ? null
      : (wireOf(settings, wireNeck) ?? {
          profile: BUILT_WIRE[wireNeck],
          material: WIRE_METALS[0],
        });
  const count = new Intl.NumberFormat(i18n.language);
  // ⚠ Each key written out (TASK-373's `labelNames`' way): the locale gate reads every key `src/`
  // names, and a templated one would be a group it has to be told about.
  const partNames: Readonly<Record<GuitarPart, string>> = {
    chords: t('score:tabs.chords'),
    melody: t('score:tabs.melody'),
    counter: t('score:tabs.counter'),
  };
  const profileNames: Readonly<Record<WireProfile, string>> = {
    vintage: t('score:settings.fretWire.vintage'),
    narrowTall: t('score:settings.fretWire.narrowTall'),
    mediumJumbo: t('score:settings.fretWire.mediumJumbo'),
    jumbo: t('score:settings.fretWire.jumbo'),
  };
  const metalNames: Readonly<Record<WireMetal, string>> = {
    nickelSilver: t('score:settings.fretWire.nickelSilver'),
    stainlessSteel: t('score:settings.fretWire.stainlessSteel'),
  };
  return (
    <>
      {!bass && (
        <label className="wavelyne-strip-input">
          <span className="wavelyne-strip-input-label">{t('score:picker.plays')}</span>
          <select
            value={neck.plays}
            data-testid="stage-plays"
            onChange={(event) => {
              const part = event.target.value;
              if (isGuitarPart(part)) void choosePlays(trackId, part);
            }}
          >
            {GUITAR_PARTS.map((part) => (
              <option key={part} value={part}>
                {partNames[part]}
              </option>
            ))}
          </select>
        </label>
      )}
      {fiveStrings && (
        <label className="wavelyne-strip-input" title={t('score:settings.strings.note')}>
          <span className="wavelyne-strip-input-label">{t('score:settings.strings.title')}</span>
          <select
            value={neck.strings}
            data-testid="stage-strings"
            onChange={(event) => {
              const strings = BASS_STRINGS.find((n) => String(n) === event.target.value);
              if (strings !== undefined) void chooseStrings(trackId, strings);
            }}
          >
            {BASS_STRINGS.map((strings) => (
              <option key={strings} value={strings}>
                {count.format(strings)}
              </option>
            ))}
          </select>
        </label>
      )}
      <Toggle
        label={t('score:picker.backing')}
        hint={t('panels.stageView.backingHint')}
        checked={backingOn(soloed, trackId)}
        onChange={(on) => void setBacking(soloed, trackId, on)}
        testId="stage-backing"
      />
      <Toggle
        label={t('panels.stageView.leftHanded')}
        hint={t('panels.stageView.leftHandedHint')}
        checked={settings.leftHanded}
        onChange={setLeftHanded}
        testId="stage-left-handed"
      />
      {wireNeck !== null && wire !== null && (
        <>
          <label className="wavelyne-strip-input" title={t('score:settings.fretWire.note')}>
            <span className="wavelyne-strip-input-label">
              {t('score:settings.fretWire.title')}
            </span>
            <select
              value={wire.profile}
              data-testid="stage-fret-wire"
              onChange={(event) => {
                const profile = WIRE_PROFILES.find((known) => known === event.target.value);
                if (profile !== undefined) setFretWire(wireNeck, { ...wire, profile });
              }}
            >
              {WIRE_PROFILES.map((profile) => (
                <option key={profile} value={profile}>
                  {profileNames[profile]}
                </option>
              ))}
            </select>
          </label>
          <label className="wavelyne-strip-input" title={t('score:settings.fretWire.note')}>
            <span className="wavelyne-strip-input-label">
              {t('score:settings.fretWire.material')}
            </span>
            <select
              value={wire.material}
              data-testid="stage-fret-metal"
              onChange={(event) => {
                const material = WIRE_METALS.find((known) => known === event.target.value);
                if (material !== undefined) setFretWire(wireNeck, { ...wire, material });
              }}
            >
              {WIRE_METALS.map((material) => (
                <option key={material} value={material}>
                  {metalNames[material]}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
    </>
  );
}
