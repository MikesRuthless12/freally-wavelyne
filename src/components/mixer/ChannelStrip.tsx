/**
 * One mixer strip.
 *
 * ⛔ **Every control here commits a project `Operation`** — TASK-045B. A track
 * is a project entity and the rack is a projection of it, so a fader move is
 * undoable, saved and journalled like every other change. Before this, nothing
 * in the interface committed an operation at all and Phase 3's whole demoable
 * outcome was unreachable from the application.
 *
 * ⛔ **The buttons ARE the state**, the same rule the panel row follows: `mute`
 * and `solo` read the project's answer and write it, and there is no copy kept
 * beside them. `aria-pressed` carries the same fact a sighted user sees.
 *
 * ⛔ **`audible` is not `!mute`, and the strip does not try to work it out.**
 * A track inside a muted group, a track that is not soloed while something else
 * is, a group whose child is soloed — all of them are silent or audible for
 * reasons that are not on this strip. The engine computes it and the strip dims
 * accordingly, because a second implementation of the solo rule is how "solo
 * makes everything silent" ships.
 *
 * ⚠ **Dimmed, not hidden.** A strip that is inaudible because something else is
 * soloed still has to be visible and still has to be operable — that is how a
 * producer un-solos it.
 *
 * ⛔ **Arm, monitor and input are three separate controls and that is the
 * point.** Patching an input does not make it audible, and arming it does not
 * either. Collapsing any two of them is how a producer tracking a vocal in a
 * small room gets a feedback howl the instant they arm the track — which is
 * why `Channel::monitor` defaults to false in the engine as well.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { dragMember, startPointerDrag, type PointerDrag } from '../../lib/pointerDrag';
import { useAudioStatus } from '../../state/audio';
import {
  MAX_FADER_DB,
  MAX_TRACK_NAME_LEN,
  MIN_FADER_DB,
  pressSolo,
  renameTrack,
  selectStrip,
  setGain,
  setInput,
  setMonitor,
  setMute,
  setNotesFrom,
  setPan,
  setStripFx,
} from '../../state/mixer';
import { useMasterEffectsOff } from '../../state/masterEffects';
import { useMeterReduction } from '../../state/meters';
import { useMixerView } from '../../state/mixerView';
import { usePreferences } from '../../state/preferences';
import { useArrangement, useMixer } from '../../state/seam';
import { setArmed } from '../../state/transport';
import { Fader } from '../controls/Fader';
import { Knob } from '../controls/Knob';
import { VuMeter } from '../controls/VuMeter';
import { REDUCTION_REACH_DB } from '../devices/liveReadings';

import { HeadphonesKey } from './HeadphonesKey';
import { MasterEffectsKey } from './MasterEffectsKey';
import { MeterBar } from './MeterBar';
// ⛔ CRB6: the pan's typed editor reads `50` as R50 — see `pan.ts`.
import { formatGain, formatPan, PAN_TYPED } from './pan';
import {
  COMPRESSOR_FX,
  COMPRESSOR_SOURCES,
  HEAT_CHARACTERS,
  MASTER_FX,
  STRIP_FX,
  compressorIsOn,
  TAME_FX,
  compressorSourceAt,
  heatCharacterAt,
  reductionLit,
  type StripFxKnob,
} from './stripFx';
import { TrackSourcePicker } from './TrackSourcePicker';
import { useOtherTracks } from './trackSources';
import { HardToggle } from '../hardware/HardButton';
import { LockToggle } from '../arrangement/LockToggle';

export function ChannelStripView({
  strip,
  reorder,
  dragging = false,
  dropTarget = false,
}: {
  strip: Strip;
  /**
   * ⚠ Reordering is the rack's gesture, not the strip's — see `MixerRack`. The
   * strip supplies the pointer and the identity; the rack owns what an order is.
   */
  reorder?: PointerDrag;
  /** Is this the strip being dragged? */
  dragging?: boolean;
  /** Is this the strip it would land on? */
  dropTarget?: boolean;
}) {
  const { t } = useTranslation();
  // ⛔ Folded away unless the rack's Knobs key asked for the grid (owner,
  // 2026-10-10). See `Preferences.mixerKnobs`.
  const knobsShown = usePreferences((state) => state.mixerKnobs);
  // ⛔ TASK-865: what the rack's Meters switch asks every strip to show.
  const meterStyle = usePreferences((state) => state.mixerMeters);
  const vuReferenceDb = usePreferences((state) => state.vuReferenceDb);
  // ⛔⛔ TASK-866: **the simple view** (the owner, 2026-11-14: *"just faders and
  // regular meters"*). The strip is its name, pan, fader, plain level meter and
  // its solo, mute and arm keys; everything else below is the full view's. ⚠ One
  // boolean off the project, so a strip re-renders when the view changes and
  // not when anything else in the project does.
  const simple = useMixerView() === 'simple';
  const isMaster = strip.kind === 'master';
  // ⛔ TASK-869: whether the project holds the master's effects off.
  const effectsOff = useMasterEffectsOff();
  const track = strip.trackId;
  const selected = useMixer((state) => state.selected) === track && track !== null;
  const [renaming, setRenaming] = useState(false);
  const nameField = useRef<HTMLInputElement>(null);
  // ⛔⛔ TASK-393A: **the track's lock, the one the header and the tray's chip
  // draw** — the track row's `locked`, read from the arrangement's half of the
  // same seam answer. ⚠ One boolean, so a strip re-renders for its own lock
  // only. A bus and the master hold no notes or clips, so they have none.
  const lockable = strip.kind === 'audio' || strip.kind === 'midi';
  const locked = useArrangement(
    (state) => state.view?.tracks.find((each) => each.id === track)?.locked === true,
  );

  // ⛔ **The device's real input count, not a guess.** An input picker that
  // offers channels the hardware does not have is a picker that patches a strip
  // to silence and gives no reason. `0` when nothing is open, which correctly
  // leaves the picker with nothing but "none".
  const inputChannels = useAudioStatus((state) => state.status?.inputChannels ?? 0);
  /**
   * ⛔ The input this strip is patched to when the open device does not have
   * it — counted from 1, as the picker names inputs — or `null`. See the picker.
   */
  const missingInput =
    strip.input !== null && strip.input >= inputChannels ? strip.input + 1 : null;

  // ⛔ **Every OTHER track, as a note source** — TASK-088C, Live's "MIDI From".
  //
  // ⚠ **This track is excluded**, because a track taking its own notes is a
  // cycle: the engine refuses it and the refusal a producer would see is "the
  // plan did not build", which says nothing about what they just did. ⛔ The
  // master is excluded too — it has no `trackId` and nothing to emit.
  //
  // ⚠ **Not filtered to MIDI tracks.** An audio track can carry a hosted
  // plugin that emits notes, and deciding here which tracks are allowed to be
  // sources would be a second opinion about what a plugin can do.
  // ⛔⛔ **Ids and names through `useShallow`, never the strips** — M2's
  // `/simplify`, 2026-10-30, the rack card's *Sidechain from* sharing it
  // (`trackSources.ts`). ▶ A selector that filtered the strips built a NEW array
  // on every call (TASK-088C's *Maximum update depth exceeded*); one that took
  // the strips re-rendered every strip on every fader frame anywhere.
  const sources = useOtherTracks(strip.trackId);

  useEffect(() => {
    if (renaming) nameField.current?.select();
  }, [renaming]);

  /**
   * ⛔ **One of the strip's knobs** — the grid's and the compressor's row's
   * alike: its own value (its rest when the strip has none), its range, a
   * double-click back to rest, a turn through `setStripFx`. `name` is its
   * caption, from its own group (`mixer.knob.*` or `mixer.comp.*`); `detent` is
   * where a centred knob catches.
   */
  const fxKnob = (knob: StripFxKnob, name: string, detent?: number) => (
    <Knob
      key={knob.field}
      label={t('mixer.knobFor', { knob: name, channel: strip.name })}
      caption={name}
      value={strip.fx?.[knob.field] ?? knob.rest}
      min={knob.min}
      max={knob.max}
      defaultValue={knob.rest}
      step={knob.step}
      detent={detent}
      format={knob.format}
      onChange={(value) => {
        void setStripFx(track, knob.field, value);
      }}
      testId={`strip-${knob.field}-${strip.id}`}
    />
  );

  return (
    <section
      className="wavelyne-strip"
      data-kind={strip.kind}
      // ⛔ TASK-869: the master while its effects are held off, so its Granular
      // knob can be drawn at rest. The knob keeps its value and still turns.
      data-effects={isMaster && effectsOff ? 'off' : undefined}
      // ⛔ Dimmed by the engine's answer, not by `mute`. See the module comment.
      data-audible={strip.audible}
      // ⛔ **Selected** — owner's requirement, TASK-045C. The same selection the
      // arrangement's track headers use; two would be two answers to "which
      // track am I working on".
      data-selected={selected}
      aria-label={strip.name}
      data-testid={`strip-${strip.id}`}
      // ⚠ TASK-866: which strip this is, for the rack to hold its place by
      // when the views' two widths change under a scrolled row.
      data-strip={strip.id}
      // ⛔ **Reordering is a POINTER drag, not an HTML5 one** — TASK-045D,
      // reopened at Phase Gate 4. `draggable` + `onDragStart` was wired, tested
      // and completely dead in the shipped app, because WebView2 hands the
      // gesture to Tauri's file-drop handler first. See `lib/pointerDrag.ts`.
      //
      // ⚠ **The master carries no drag attributes at all**, so it is neither a
      // source nor a target: it is fixed at the end, and there is no argument
      // the reorder could be given for it.
      {...(track !== null && reorder !== undefined ? dragMember(reorder.group, track) : {})}
      data-dragging={dragging ? 'true' : undefined}
      data-drop-target={dropTarget ? 'true' : undefined}
      // ⚠ Master included: clicking it clears the selection, so there is always
      // a way to make Delete do nothing without reaching for the keyboard.
      //
      // ⚠ **Selecting and dragging share the press.** `startPointerDrag` does
      // nothing at all until the pointer has actually travelled, so a click
      // still selects and a double-click still renames.
      onPointerDown={(event) => {
        selectStrip(track);
        if (track !== null && reorder !== undefined) startPointerDrag(event, track, reorder);
      }}
    >
      {/* ⚠ Double-click to rename, which is where every DAW puts it. The field
          replaces the header rather than opening beside it, so the strip does
          not change width mid-gesture. */}
      {renaming && track !== null ? (
        <input
          ref={nameField}
          className="wavelyne-strip-rename"
          defaultValue={strip.name}
          // ⛔ **A track name has a length** — owner's requirement. See
          // `MAX_TRACK_NAME_LEN`: past it a name is an ellipsis in every header
          // that draws it, which is a name nobody can pick out of a session.
          maxLength={MAX_TRACK_NAME_LEN}
          aria-label={t('mixer.renameTrack', { channel: strip.name })}
          data-testid={`strip-rename-${strip.id}`}
          onBlur={(event) => {
            setRenaming(false);
            const wanted = event.target.value.trim();
            if (wanted !== '' && wanted !== strip.name) void renameTrack(track, wanted);
          }}
          onKeyDown={(event) => {
            // ⚠ Stopped here so the rack's Delete handler does not delete the
            // track while somebody is editing its name — the same reason
            // `actionFor` refuses a shortcut while focus is in a text field.
            event.stopPropagation();
            if (event.key === 'Enter') event.currentTarget.blur();
            if (event.key === 'Escape') {
              event.currentTarget.value = strip.name;
              event.currentTarget.blur();
            }
          }}
        />
      ) : (
        <div className="wavelyne-strip-head">
          <header
            className="wavelyne-strip-name"
            title={strip.name}
            onDoubleClick={() => {
              if (track !== null) setRenaming(true);
            }}
          >
            {strip.name}
          </header>
          {/* ⛔ TASK-393A: the lock, beside the name it locks. */}
          {lockable && track !== null && !simple && (
            <LockToggle
              track={track}
              name={strip.name}
              locked={locked}
              testId={`strip-lock-${strip.id}`}
            />
          )}
        </div>
      )}

      {/* ⛔⛔ TASK-868: **the master's Headphones key** — the owner's *"on master
          - headphones toggle for picking your headphones that you own"*. What
          is HEARD is corrected for the chosen model; the mix is not, so no
          export carries it. In both views: a correction that is on must never
          be out of sight. */}
      {isMaster && <HeadphonesKey />}

      {/* ⛔⛔ TASK-869: **the master's effects key** — the owner's *"all effects
          on off for master"*. Lit, the master's chain and its Granular play;
          pressed, every one is held off at once, and no device's own switch is
          written. In both views: held off is the mix, so it is never out of
          sight. */}
      {isMaster && <MasterEffectsKey />}

      {/* ⛔⛔ TASK-865: **the VU meter, over the strip** — a console's meter
          bridge (the owner, 2026-11-15: *"they need to look "Ultra-realistic""*).
          A real needle on the standard's ballistics, on every strip and the
          master, while the rack's Meters switch asks for it. */}
      {meterStyle !== 'peak' && !simple && (
        <VuMeter
          label={strip.name}
          slot={strip.meter}
          referenceDb={vuReferenceDb}
          testId={`strip-vu-${strip.id}`}
        />
      )}

      {/* ⛔⛔ Freally Flipcopy's channel strip, in Wavelyne's mixer (owner,
          2026-10-06: *"the same led meters and thin tall fader caps with knob
          grids and s/m toggles"*): the name, the knob grid, the pan, the long
          fader beside its LED meter, then the solo and mute keys. */}
      {/* ⛔ The knob grid: real effects on the strip (the engine's
          `strip.rs`), each saved, undone in one step and heard by every peer —
          Flipcopy's seven and, since TASK-423, Handscore's Granular. The
          master's grid is Granular alone, as Handscore's master had it. ⚠ And
          no strip draws it while the rack's Knobs key is off: folded, the
          effects still sound and still follow their automation; only the
          knobs are put away. */}
      {knobsShown && !simple && strip.fx !== undefined && (isMaster || track !== null) && (
        <div className="wavelyne-strip-fx" data-testid={`strip-fx-${strip.id}`}>
          {(isMaster ? MASTER_FX : STRIP_FX).map((knob) =>
            fxKnob(knob, t(`mixer.knob.${knob.label}`), knob.min < 0 ? 0 : undefined),
          )}
        </div>
      )}

      {/* ⛔⛔ TASK-864: **what the strip's Heat is made of** — the owner's
          *"tape, tube, soft, clip for built-in"*. The Heat knob above drives
          the engine picked here: the strip's own drive, or a device's. Folded
          with the grid by the Knobs key; the master has no Heat, so none. */}
      {knobsShown && !simple && strip.fx !== undefined && !isMaster && track !== null && (
        <label className="wavelyne-strip-input">
          <span className="wavelyne-strip-input-label">{t('mixer.heatCharacter')}</span>
          <select
            value={String(heatCharacterAt(strip.fx.heatCharacter))}
            aria-label={t('mixer.heatCharacterFor', { channel: strip.name })}
            data-testid={`strip-heatCharacter-${strip.id}`}
            onChange={(event) => {
              void setStripFx(track, 'heatCharacter', Number(event.target.value));
            }}
          >
            {HEAT_CHARACTERS.map((name, index) => (
              <option key={name} value={String(index)}>
                {t(`mixer.character.${name}`)}
              </option>
            ))}
          </select>
        </label>
      )}

      {/* ⛔⛔ TASK-423: **Handscore's strip compressor** — its switch, its
          gain-reduction light, then threshold, ratio, attack, release and
          makeup. Off by default; folded with the grid by the Knobs key. The
          master has none, as Handscore's had none. */}
      {knobsShown && !simple && strip.fx !== undefined && !isMaster && track !== null && (
        <div className="wavelyne-strip-comp" data-testid={`strip-comp-${strip.id}`}>
          <div className="wavelyne-strip-comp-head">
            <HardToggle
              data-role="compressor"
              on={compressorIsOn(strip.fx.compressorOn)}
              label={t('mixer.comp.on', { channel: strip.name })}
              title={t('mixer.comp.on', { channel: strip.name })}
              data-testid={`strip-compressorOn-${strip.id}`}
              onClick={() => {
                void setStripFx(
                  track,
                  'compressorOn',
                  compressorIsOn(strip.fx?.compressorOn) ? 0 : 1,
                );
              }}
            >
              C
            </HardToggle>
            <ReductionLight
              slot={strip.meter}
              on={compressorIsOn(strip.fx.compressorOn)}
              label={t('mixer.comp.reduction', { channel: strip.name })}
              testId={`strip-gr-${strip.id}`}
            />
          </div>
          {/* ⛔⛔ TASK-867: **what it is compressing** — the owner's *"comp has
              general, vocal, guitar, bass, synthesizer, drums"*. The one
              compressor, listening and moving the way that source needs:
              General is the compressor it always was. */}
          <label className="wavelyne-strip-input">
            <span className="wavelyne-strip-input-label">{t('mixer.comp.source')}</span>
            <select
              value={String(compressorSourceAt(strip.fx.compressorSource))}
              aria-label={t('mixer.comp.sourceFor', { channel: strip.name })}
              data-testid={`strip-compressorSource-${strip.id}`}
              onChange={(event) => {
                void setStripFx(track, 'compressorSource', Number(event.target.value));
              }}
            >
              {COMPRESSOR_SOURCES.map((name, index) => (
                <option key={name} value={String(index)}>
                  {t(`mixer.compSource.${name}`)}
                </option>
              ))}
            </select>
          </label>
          <div className="wavelyne-strip-fx">
            {COMPRESSOR_FX.map((knob) => fxKnob(knob, t(`mixer.comp.${knob.label}`)))}
          </div>
        </div>
      )}

      {/* ⛔⛔ TASK-867: **Tame** — the owner's *"tame - resonator for harsh
          frequencies"*: `Wavelyne Resonance`'s own engine, last on the strip.
          A row of its own, because the compressor's switch does not govern it.
          Folded with the grid by the Knobs key; the master has none. */}
      {knobsShown && !simple && strip.fx !== undefined && !isMaster && track !== null && (
        <div
          className="wavelyne-strip-fx wavelyne-strip-tame"
          data-testid={`strip-tame-row-${strip.id}`}
        >
          {fxKnob(TAME_FX, t('mixer.knob.tame'))}
        </div>
      )}

      <Knob
        label={t('mixer.pan', { channel: strip.name })}
        caption={t('mixer.knob.pan')}
        value={strip.pan}
        min={-1}
        max={1}
        defaultValue={0}
        step={0.01}
        format={formatPan}
        typed={PAN_TYPED}
        onChange={(value) => {
          void setPan(track, value);
        }}
        testId={`strip-pan-${strip.id}`}
      />

      <div className="wavelyne-strip-body">
        <Fader
          label={t('mixer.gain', { channel: strip.name })}
          value={strip.gainDb}
          min={MIN_FADER_DB}
          max={MAX_FADER_DB}
          // ⚠ Unity, so double-click returns to 0 dB rather than to the bottom.
          defaultValue={0}
          step={0.1}
          format={formatGain}
          onChange={(value) => {
            void setGain(track, value);
          }}
          testId={`strip-fader-${strip.id}`}
        />
        {/* ⚠ The peak ladder, unless the rack shows the VU needles alone. ⛔ And
            always in the simple view, whose plain meter it is (TASK-866). */}
        {(simple || meterStyle !== 'vu') && (
          <MeterBar label={strip.name} slot={strip.meter} testId={`strip-meter-${strip.id}`} />
        )}
      </div>

      {/* ⚠ The master has no mute and no solo. Muting the master is what the
          fader is for, and soloing the thing everything already passes through
          means nothing — a lit button that does nothing is § F-34's decorative
          control. */}
      {!isMaster && track !== null && (
        <div className="wavelyne-strip-buttons">
          <HardToggle
            data-role="solo"
            on={strip.solo}
            label={t('mixer.solo', { channel: strip.name })}
            title={t('mixer.solo', { channel: strip.name })}
            data-hint={t('hints.solo')}
            data-testid={`strip-solo-${strip.id}`}
            onClick={(event) => {
              // ⚠ The modifier is read here, off the event, rather than by the
              // store. A store that sniffed the keyboard would be a second
              // place that knows what `Ctrl`/`Cmd` means.
              void pressSolo(track, event.ctrlKey || event.metaKey);
            }}
          >
            S
          </HardToggle>
          <HardToggle
            data-role="mute"
            on={strip.mute}
            label={t('mixer.mute', { channel: strip.name })}
            title={t('mixer.mute', { channel: strip.name })}
            data-hint={t('hints.mute')}
            data-testid={`strip-mute-${strip.id}`}
            onClick={() => {
              void setMute(track, !strip.mute);
            }}
          >
            M
          </HardToggle>
          {/* ⛔ **Arm and monitor are two buttons, deliberately.** Arming says
              "record this"; monitoring says "let me hear it". Collapsing them
              into one control is how a producer tracking a loud source in a
              small room gets feedback the moment they arm. */}
          <HardToggle
            data-role="arm"
            on={strip.armed}
            label={t('mixer.arm', { channel: strip.name })}
            title={t('mixer.arm', { channel: strip.name })}
            data-hint={t('hints.arm')}
            data-testid={`strip-arm-${strip.id}`}
            onClick={() => {
              void setArmed(track, !strip.armed);
            }}
          >
            R
          </HardToggle>
          {/* ⚠ TASK-866: the simple view keeps solo, mute and arm; hearing the
              input is patched and switched in the full view, beside its input. */}
          {!simple && (
            <HardToggle
              data-role="monitor"
              on={strip.monitor}
              label={t('mixer.monitor', { channel: strip.name })}
              title={t('mixer.monitor', { channel: strip.name })}
              data-hint={t('hints.monitor')}
              data-testid={`strip-monitor-${strip.id}`}
              onClick={() => {
                void setMonitor(track, !strip.monitor);
              }}
            >
              I
            </HardToggle>
          )}
        </div>
      )}

      {/* ⛔ **Where this track's notes come from** — TASK-088C, and what Live
          draws as "MIDI From". ⚠ Additive: the track still plays its own
          clips, so a producer layering an arpeggio over a written part gets
          both. */}
      {!isMaster && track !== null && !simple && sources.length > 0 && (
        <TrackSourcePicker
          className="wavelyne-strip-input"
          label={t('mixer.notesFrom')}
          ariaLabel={t('mixer.notesFromFor', { channel: strip.name })}
          none={t('mixer.notesFromNone')}
          value={strip.notesFrom}
          sources={sources}
          onChange={(source) => void setNotesFrom(track, source)}
          testId={`strip-notes-from-${strip.id}`}
        />
      )}

      {/* ⚠ **The master has no input.** Everything reaches it through the
          rack; patching a device input straight to it would bypass every strip
          and every fader above it. */}
      {!isMaster && track !== null && !simple && (
        <label className="wavelyne-strip-input">
          <span className="wavelyne-strip-input-label">{t('mixer.input')}</span>
          <select
            value={strip.input === null ? '' : String(strip.input)}
            aria-label={t('mixer.inputFor', { channel: strip.name })}
            // ⛔ Invalid, and says why, when the patched input is not there.
            aria-invalid={missingInput !== null ? true : undefined}
            title={
              missingInput !== null
                ? t('mixer.inputMissingHint', { number: missingInput })
                : undefined
            }
            data-hint={
              missingInput !== null
                ? t('mixer.inputMissingHint', { number: missingInput })
                : t('hints.input')
            }
            data-missing={missingInput !== null ? 'true' : undefined}
            data-testid={`strip-input-${strip.id}`}
            onChange={(event) => {
              const raw = event.target.value;
              void setInput(track, raw === '' ? null : Number(raw));
            }}
          >
            {/* ⚠ Always offered, so a strip can be unpatched again. A picker
                you cannot back out of is a trap. */}
            <option value="">{t('mixer.inputNone')}</option>
            {Array.from({ length: inputChannels }, (_, channel) => (
              <option key={channel} value={String(channel)}>
                {t('mixer.inputChannel', { number: channel + 1 })}
              </option>
            ))}
            {/* ⛔⛔ **THE PATCHED INPUT, EVEN WHEN THE DEVICE HAS NO SUCH
                INPUT.** The select had no option for it, so it drew "None" —
                and the track recorded silence while the picker said it was not
                patched at all. ⚠ Shown as what it IS, with the reason, and
                never offered for a new patch: it is the one option here the
                hardware cannot honour. */}
            {missingInput !== null && (
              <option value={String(missingInput - 1)} disabled>
                {t('mixer.inputMissing', { number: missingInput })}
              </option>
            )}
          </select>
        </label>
      )}
    </section>
  );
}

/**
 * ⛔ **The strip compressor's gain-reduction light** — TASK-423, Handscore's
 * LED: lit while the compressor takes at least half a decibel off, on the
 * engine's own reading (the strip's meter slot, `useMeterReduction`), never a
 * picture drawn from the settings. ⚠ Never colour alone: it is a meter, its
 * value is in its title and its `aria-valuetext`.
 *
 * ⛔ **Its range is the device faces' reach** (`REDUCTION_REACH_DB`, the
 * needle's and the trace's), so a reduction reads alike on a strip and on a
 * card. ⚠ `aria-valuenow` is held to it (425.2): layout 11 carries up to
 * 655.35 dB, and a meter past its own `aria-valuemax` is invalid ARIA. The text
 * and the title still say what the engine read.
 */
function ReductionLight({
  slot,
  on,
  label,
  testId,
}: {
  slot: number | null;
  on: boolean;
  label: string;
  testId: string;
}) {
  const reduction = useMeterReduction(slot);
  const text = `−${reduction.toFixed(1)} dB`;
  return (
    <span
      className="wavelyne-strip-gr"
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={REDUCTION_REACH_DB}
      aria-valuenow={Math.min(REDUCTION_REACH_DB, Math.round(reduction * 10) / 10)}
      aria-valuetext={text}
      title={`${label}: ${text}`}
      data-lit={reductionLit(on, reduction)}
      data-testid={testId}
    />
  );
}
