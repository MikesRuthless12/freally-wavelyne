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

import { useEffect, useMemo, useRef, useState } from 'react';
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
  type StripFxField,
} from '../../state/mixer';
import { useMixer } from '../../state/seam';
import { setArmed } from '../../state/transport';
import { Fader } from '../controls/Fader';
import { Knob } from '../controls/Knob';

import { MeterBar } from './MeterBar';
// ⛔ CRB6: the pan's typed editor reads `50` as R50 — see `pan.ts`.
import { formatPan, PAN_TYPED } from './pan';
import { HardToggle } from '../hardware/HardButton';

/** A strip effect's readout: a level in decibels, or an amount in percent. */
const decibels = (value: number, fine: boolean): string =>
  `${value > 0 ? '+' : ''}${value.toFixed(fine ? 2 : 1)} dB`;
const percent = (value: number): string => `${Math.round(value * 100)}%`;

/**
 * ⛔⛔ **Freally Flipcopy's knob grid, in its order** (owner, 2026-10-06): Low,
 * Mid and High (±18 dB, centred), then Room, Echo, Heat and Pitch Mod (0 to
 * 100%). The ranges are the engine's (`StripFxField::range`), which refuses
 * anything past them; every default is zero, and zero is that stage switched
 * out.
 */
const STRIP_FX: ReadonlyArray<{
  readonly field: StripFxField;
  readonly label: 'low' | 'mid' | 'high' | 'room' | 'echo' | 'heat' | 'pitchMod';
  readonly min: number;
  readonly max: number;
  readonly step: number;
  readonly format: (value: number, fine: boolean) => string;
}> = [
  { field: 'eqLowDb', label: 'low', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'eqMidDb', label: 'mid', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'eqHighDb', label: 'high', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'room', label: 'room', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'echo', label: 'echo', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'heat', label: 'heat', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'pitchMod', label: 'pitchMod', min: 0, max: 1, step: 0.01, format: percent },
];

/** How a fader position reads. ⚠ `−∞` at the bottom, never `-96.0`. */
function formatGain(db: number): string {
  if (db <= MIN_FADER_DB) return '−∞ dB';
  return `${db >= 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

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
  const isMaster = strip.kind === 'master';
  const track = strip.trackId;
  const selected = useMixer((state) => state.selected) === track && track !== null;
  const [renaming, setRenaming] = useState(false);
  const nameField = useRef<HTMLInputElement>(null);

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
  // ⛔⛔ **THE SELECTOR RETURNS `strips`, AND THE FILTER HAPPENS AFTER IT.**
  // Written the obvious way — `useMixer((state) => state.strips.filter(...))` —
  // this made every strip in the rack re-render for ever: the selector builds a
  // NEW array on every call, the store compares by reference, sees a change, and
  // renders again. React stops it with "Maximum update depth exceeded", which
  // names the symptom and not the cause.
  const strips = useMixer((state) => state.strips);
  // ⛔⛔ **MEMOISED, AND IT IS AN O(N²) FIX RATHER THAN A TIDY-UP.** The filter
  // was in the render body, so every strip filtered the whole roster on every
  // render: one meter tick over a 200-track session is 40 000 element visits and
  // 200 new arrays. ⚠ `strips` is reference-stable between store updates, so
  // this re-runs only when the roster actually changes. Found by `/simplify`.
  const sources = useMemo(
    () => strips.filter((other) => other.trackId !== null && other.trackId !== strip.trackId),
    [strips, strip.trackId],
  );

  useEffect(() => {
    if (renaming) nameField.current?.select();
  }, [renaming]);

  return (
    <section
      className="wavelyne-strip"
      data-kind={strip.kind}
      // ⛔ Dimmed by the engine's answer, not by `mute`. See the module comment.
      data-audible={strip.audible}
      // ⛔ **Selected** — owner's requirement, TASK-045C. The same selection the
      // arrangement's track headers use; two would be two answers to "which
      // track am I working on".
      data-selected={selected}
      aria-label={strip.name}
      data-testid={`strip-${strip.id}`}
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
        <header
          className="wavelyne-strip-name"
          title={strip.name}
          onDoubleClick={() => {
            if (track !== null) setRenaming(true);
          }}
        >
          {strip.name}
        </header>
      )}

      {/* ⛔⛔ Freally Flipcopy's channel strip, in Wavelyne's mixer (owner,
          2026-10-06: *"the same led meters and thin tall fader caps with knob
          grids and s/m toggles"*): the name, the knob grid, the pan, the long
          fader beside its LED meter, then the solo and mute keys. */}
      {/* ⛔ The knob grid: seven real effects on the strip (the engine's
          `strip.rs`), each saved, undone in one step and heard by every peer.
          The master has none — its fader is its only control, as Flipcopy's
          is — so it draws no grid. */}
      {strip.fx !== undefined && track !== null && (
        <div className="wavelyne-strip-fx" data-testid={`strip-fx-${strip.id}`}>
          {STRIP_FX.map((knob) => (
            <Knob
              key={knob.field}
              label={t('mixer.knobFor', {
                knob: t(`mixer.knob.${knob.label}`),
                channel: strip.name,
              })}
              caption={t(`mixer.knob.${knob.label}`)}
              value={strip.fx?.[knob.field] ?? 0}
              min={knob.min}
              max={knob.max}
              defaultValue={0}
              step={knob.step}
              detent={knob.min < 0 ? 0 : undefined}
              format={knob.format}
              onChange={(value) => {
                void setStripFx(track, knob.field, value);
              }}
              testId={`strip-${knob.field}-${strip.id}`}
            />
          ))}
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
        <MeterBar label={strip.name} slot={strip.meter} testId={`strip-meter-${strip.id}`} />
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
        </div>
      )}

      {/* ⛔ **Where this track's notes come from** — TASK-088C, and what Live
          draws as "MIDI From". ⚠ Additive: the track still plays its own
          clips, so a producer layering an arpeggio over a written part gets
          both. */}
      {!isMaster && track !== null && sources.length > 0 && (
        <label className="wavelyne-strip-input">
          <span className="wavelyne-strip-input-label">{t('mixer.notesFrom')}</span>
          <select
            value={strip.notesFrom ?? ''}
            aria-label={t('mixer.notesFromFor', { channel: strip.name })}
            data-testid={`strip-notes-from-${strip.id}`}
            onChange={(event) => {
              const raw = event.target.value;
              void setNotesFrom(track, raw === '' ? null : raw);
            }}
          >
            {/* ⚠ Always offered, so a route can be undone. A picker you cannot
                back out of is a trap. */}
            <option value="">{t('mixer.notesFromNone')}</option>
            {sources.map((other) => (
              <option key={other.id} value={other.trackId ?? ''}>
                {other.name}
              </option>
            ))}
          </select>
        </label>
      )}

      {/* ⚠ **The master has no input.** Everything reaches it through the
          rack; patching a device input straight to it would bypass every strip
          and every fader above it. */}
      {!isMaster && track !== null && (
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
