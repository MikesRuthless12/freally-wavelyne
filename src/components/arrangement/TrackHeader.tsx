/**
 * One track's header — TASK-046.
 *
 * ⛔ **Audio and MIDI are distinct by colour AND by shape.** The roadmap is
 * explicit about both, and the reason is the one every accessibility rule gives:
 * colour alone is not a signal. The kind badge is a different silhouette for
 * each — a bar for audio, a stack of note stems for MIDI, a bracket for a
 * group — so the distinction survives a monochrome display and every kind of
 * colour blindness.
 *
 * ⛔ **DOM, not canvas, and that is not an inconsistency.** Two hundred headers
 * is a few hundred elements and they are virtualised to what is on screen;
 * two thousand *clips* is what the canvas exists for. Headers hold real
 * controls — a name field, a colour picker, a select — and re-implementing
 * focus, editing and a picker on a canvas is how a DAW ends up with a track
 * name you cannot select text in.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { dragMember, startPointerDrag, type PointerDrag } from '../../lib/pointerDrag';
import { edit } from '../../state/arrangement';
import {
  MAX_TRACK_NAME_LEN,
  pressSolo,
  removeTrack,
  renameTrack,
  selectStrip,
  setMonitor,
  setMute,
} from '../../state/mixer';
import { useArrangement, useMixer } from '../../state/seam';
import { holderOf, useTakeover } from '../../state/takeover';
import { setArmed } from '../../state/transport';
import { Glyph } from '../glyphs/Glyph';

import { TrackDragHandle } from './DragOut';
import { clampTrackHeight, hexOf } from './layout';
import { LockToggle } from './LockToggle';
import { HardToggle } from '../hardware/HardButton';

/**
 * ⚠ **The catalogue key for a kind**, as a lookup rather than an interpolated
 * key: `ArrangementTrack.kind` is a plain `string` over the wire, so a template
 * would build `mixer.kind.<anything>` and render the key itself when the roster
 * grows a fourth kind. The fallback is what an unknown kind shows instead.
 */
const KIND_LABEL: Record<string, 'mixer.kind.audio' | 'mixer.kind.midi' | 'mixer.kind.group'> = {
  audio: 'mixer.kind.audio',
  midi: 'mixer.kind.midi',
  group: 'mixer.kind.group',
};

/**
 * The colours a track may be recoloured to.
 *
 * ⚠ **A fixed palette rather than a free picker**, and `tokens.css` says why:
 * every one of these is checked for contrast in both themes, so a recoloured
 * project is still readable on somebody else's display. A free picker is how a
 * producer chooses a colour that is invisible in the light theme.
 */
const COLOURS = [
  0x00c8_5a5a, 0x00c8_9b5a, 0x00c8_c85a, 0x005a_c86e, 0x005a_9bc8, 0x008b_5ac8, 0x00c8_5a9b,
  0x0078_8296,
];

export function TrackHeader({
  track,
  regroup,
  dragging = false,
  dropTarget = false,
}: {
  track: ArrangementTrack;
  /**
   * ⚠ Grouping is a drag between headers — see `Arrangement`, which owns what a
   * parent is. The header supplies the pointer and the identity.
   */
  regroup?: PointerDrag;
  /** Is this the header being dragged? */
  dragging?: boolean;
  /** Is this the header it would land on? */
  dropTarget?: boolean;
}) {
  const { t } = useTranslation();
  const selected = useMixer((state) => state.selected) === track.id;
  // ⚠ **Subscribed to the one boolean, not to the table.** Every header in a
  // 200-track project renders on any grant otherwise, for a change that
  // concerns one of them.
  const handedOut = useTakeover((state) => holderOf(state.grants, track.id) !== null);
  const [renaming, setRenaming] = useState(false);
  const [picking, setPicking] = useState(false);

  const height = clampTrackHeight(track.height);
  const short = height < 56;

  return (
    <div
      className="wavelyne-track-header"
      style={{
        height: `${height}px`,
        // ⚠ The indent is the group depth, computed in Rust where the walk is
        // bounded against a cyclic file — see `arrangement::depth_of`.
        paddingInlineStart: `calc(var(--space-2) + ${track.depth} * var(--space-3))`,
      }}
      data-kind={track.kind}
      data-selected={selected}
      data-short={short}
      data-testid={`track-header-${track.id}`}
      // ⛔ **TASK-050: dragging a header onto a GROUP folds the track into it,
      // and onto anything else takes it out.** ⚠ A group is a real bus with its
      // own chain and fader — the relationship is on the track, and the mixer
      // re-reads it, so muting the group silences everything in it.
      //
      // ⛔ **On POINTER events**, for the reason the mixer's reorder is: an
      // HTML5 drag never reaches the page inside WebView2, so this was wired,
      // tested and dead in the shipped app. See `lib/pointerDrag.ts`.
      {...(regroup !== undefined ? dragMember(regroup.group, track.id) : {})}
      data-dragging={dragging ? 'true' : undefined}
      data-drop-target={dropTarget ? 'true' : undefined}
      onPointerDown={(event) => {
        selectStrip(track.id);
        if (regroup !== undefined) startPointerDrag(event, track.id, regroup);
      }}
    >
      {/*
        ⛔⛔ **HANDED OUT — TASK-112, § F-02.**

        ⚠ **Here as well as in the room panel, because this is where the
        producer is when it matters.** A track whose edits are being refused
        with nothing on it to say why reads as the application being broken;
        the panel is on the other side of the window and may be closed.

        ⛔ **A glyph and a title, not a colour.** The peer's colour says WHO,
        and a state carried by hue alone is invisible to a producer with any of
        the three common colour deficiencies.
      */}
      {handedOut ? (
        <span
          className="wavelyne-track-handed"
          data-testid={`track-handed-${track.id}`}
          title={t('room.handedOut')}
        >
          <Glyph name="room" size={12} />
        </span>
      ) : null}

      {/* ⛔ The kind badge: a different SHAPE per kind, not only a colour. */}
      <span
        className="wavelyne-track-kind"
        style={{ color: hexOf(track.color) }}
        aria-hidden="true"
        data-kind={track.kind}
      >
        <Glyph name={track.kind === 'midi' ? 'pianoRoll' : 'arrangement'} size={12} />
      </span>

      {/* ⛔ **The name gets its own line, above the buttons.** Six 24 px hit
          targets in a 196 px header leave about ten pixels for a track name,
          so the arrangement shipped at Phase 4 with headers whose names were an
          ellipsis and nothing else — a track a producer cannot read is a track
          they cannot find. ⚠ A short row hides the buttons rather than the
          name, which is the same trade in the other direction. */}
      <div className="wavelyne-track-body">
        <div className="wavelyne-track-line">
          {renaming ? (
            <input
              className="wavelyne-track-name-field"
              autoFocus
              defaultValue={track.name}
              // ⛔ Owner's requirement — the same cap the mixer's field carries,
              // from the same constant. Two numbers would be two answers.
              maxLength={MAX_TRACK_NAME_LEN}
              aria-label={t('mixer.renameTrack', { channel: track.name })}
              data-testid={`track-rename-${track.id}`}
              onBlur={(event) => {
                setRenaming(false);
                const wanted = event.target.value.trim();
                if (wanted !== '' && wanted !== track.name) void renameTrack(track.id, wanted);
              }}
              onKeyDown={(event) => {
                event.stopPropagation();
                if (event.key === 'Enter') event.currentTarget.blur();
                if (event.key === 'Escape') {
                  event.currentTarget.value = track.name;
                  event.currentTarget.blur();
                }
              }}
            />
          ) : (
            <span
              className="wavelyne-track-name"
              title={track.name}
              onDoubleClick={() => {
                setRenaming(true);
              }}
            >
              {track.name}
            </span>
          )}

          {/* ⛔⛔ **THE KIND, IN A WORD, NOT ONLY A SILHOUETTE.**
          ▶ Owner, 2026-09-04: *"there needs to be a way to tell in the
          'Arrangement View' if a track is a MIDI or Audio track as well, you
          cannot just have 'Vocal', 'Drums', etc. it has to be labeled as either
          MIDI or audio so you know exactly what effects you can use"*.
          ⚠ **The shape was already there and was not enough.** The badge on the
          left edge is a 12 px glyph behind `aria-hidden`, so it said nothing to a
          screen reader and nothing to a producer who had not learnt it — and the
          question it has to answer is a concrete one: *which effects can I put
          here*. ⚠ The words are `mixer.kind.*`, which the mixer already shows and
          all eighteen catalogues already carry, so this adds no key and cannot
          drift from what the strip says about the same track. */}
          <span className="wavelyne-track-kindword" data-kind={track.kind}>
            {t(KIND_LABEL[track.kind] ?? 'mixer.kind.audio')}
          </span>

          {/* ⚠ The generator badge. A MIDI track with no instrument makes no sound,
          and this is the difference a producer needs to see before they wonder
          why. */}
          {track.hasGenerator && (
            // ⚠ **A glyph, not an abbreviation.** "INS" is English wearing a badge:
            // no other language abbreviates it that way, and every attempt to do so
            // would have needed a per-locale exemption from the translation gate.
            // Wavelyne ships twelve glyphs for exactly this, and a picture needs no
            // translation. The sentence is on the title, where a screen reader and
            // a hovering pointer both find it.
            <span className="wavelyne-track-badge" title={t('arrangement.hasGenerator')}>
              <Glyph name="generators" size={10} />
            </span>
          )}

          <span className="wavelyne-region-fill" aria-hidden="true" />

          {/* ⛔⛔ **THE TRACK'S LOCK** — TASK-393A. On the name's line, so a
              short row still shows it and still offers it: a locked track
              whose edits are refused with nothing on it to say why reads as
              the application being broken. ⚠ Not on a group or the master:
              they hold no notes and no clips to lock. */}
          {(track.kind === 'audio' || track.kind === 'midi') && (
            <LockToggle
              track={track.id}
              name={track.name}
              locked={track.locked === true}
              testId={`track-lock-${track.id}`}
            />
          )}

          {/* ⛔⛔ **THE TRACK'S WAY OUT OF THE WINDOW** — TASK-367. Drag it to
              the desktop or another program, as MIDI or audio; click it to
              pick the track to go with others. ⚠ On the name's line, so a
              short row keeps it as it keeps the name. */}
          <TrackDragHandle track={track} />
        </div>

        {!short && (
          <div className="wavelyne-track-buttons">
            <HardToggle
              data-role="mute"
              on={track.muted}
              label={t('mixer.mute', { channel: track.name })}
              data-hint={t('hints.mute')}
              data-testid={`track-mute-${track.id}`}
              onClick={() => {
                void setMute(track.id, !track.muted);
              }}
            >
              M
            </HardToggle>
            <HardToggle
              data-role="solo"
              on={track.soloed}
              label={t('mixer.solo', { channel: track.name })}
              data-hint={t('hints.solo')}
              data-testid={`track-solo-${track.id}`}
              onClick={(event) => {
                void pressSolo(track.id, event.ctrlKey || event.metaKey);
              }}
            >
              S
            </HardToggle>
            <HardToggle
              data-role="arm"
              on={track.armed}
              label={t('mixer.arm', { channel: track.name })}
              data-hint={t('hints.arm')}
              data-testid={`track-arm-${track.id}`}
              onClick={() => {
                void setArmed(track.id, !track.armed);
              }}
            >
              R
            </HardToggle>
            <HardToggle
              data-role="monitor"
              on={track.monitor}
              label={t('mixer.monitor', { channel: track.name })}
              data-hint={t('hints.monitor')}
              data-testid={`track-monitor-${track.id}`}
              onClick={() => {
                void setMonitor(track.id, !track.monitor);
              }}
            >
              I
            </HardToggle>
            <button
              type="button"
              className="wavelyne-strip-button"
              data-role="colour"
              aria-expanded={picking}
              aria-label={t('arrangement.recolour', { track: track.name })}
              data-hint={t('hints.trackColour')}
              data-testid={`track-colour-${track.id}`}
              onClick={() => {
                setPicking((open) => !open);
              }}
            >
              ●
            </button>
            <button
              type="button"
              className="wavelyne-strip-button"
              data-role="remove"
              aria-label={t('mixer.removeTrackNamed', { track: track.name })}
              data-hint={t('hints.removeTrack')}
              data-testid={`track-remove-${track.id}`}
              onClick={() => {
                void removeTrack(track.id);
              }}
            >
              ✕
            </button>
          </div>
        )}
      </div>

      {picking && (
        <div className="wavelyne-track-colours" role="group" aria-label={t('arrangement.colours')}>
          {COLOURS.map((colour) => (
            <button
              key={colour}
              type="button"
              className="wavelyne-track-swatch"
              style={{ background: hexOf(colour) }}
              aria-label={t('arrangement.colourNumber', { number: COLOURS.indexOf(colour) + 1 })}
              onClick={() => {
                setPicking(false);
                void edit({ do: 'setTrackColor', track: track.id, color: colour });
              }}
            />
          ))}
        </div>
      )}

      {/* ⛔ **The height drag.** A grab strip along the bottom edge, which is
          where every DAW puts it — and it commits one operation on release, not
          one per pixel. */}
      <button
        type="button"
        className="wavelyne-track-resize"
        aria-label={t('arrangement.resizeTrack', { track: track.name })}
        data-testid={`track-resize-${track.id}`}
        onPointerDown={(event) => {
          event.stopPropagation();
          const start = event.clientY;
          const was = height;
          const target = event.currentTarget;
          target.setPointerCapture(event.pointerId);

          // ⛔ **One controller for all three listeners.** They have to be
          // detached together, and a `done()` naming handlers declared below it
          // is a trio that reads in the wrong order — see the git history of
          // this block. `abort()` takes all three at once.
          const control = new AbortController();
          const { signal } = control;
          const heightAt = (at: PointerEvent): number =>
            clampTrackHeight(Math.round(was + (at.clientY - start)));
          // ⛔⛔ **THE HEIGHT THE PROJECT HAS, PUT BACK ON THE ELEMENT** — CRA16.
          //
          // ▶ The drag writes the height straight onto the header, over the
          // one React rendered. A landed edit re-renders it; a REFUSED one
          // re-rendered nothing, so the header stayed at the dragged height
          // while the project — and the canvas row beside it — kept the old
          // one. And the cancel path used `removeProperty`, which strips
          // React's own inline height and leaves a row sized by its content.
          // ⚠ So both end by writing what the STORE says now, which is exactly
          // what React renders: the new height when the edit landed, the old
          // one when it did not.
          const settle = (): void => {
            const now = useArrangement
              .getState()
              .view?.tracks.find((each) => each.id === track.id)?.height;
            target.parentElement?.style.setProperty(
              'height',
              `${now === undefined ? was : clampTrackHeight(now)}px`,
            );
          };

          target.addEventListener(
            'pointermove',
            (moved: PointerEvent) => {
              target.parentElement?.style.setProperty('height', `${heightAt(moved)}px`);
            },
            { signal },
          );
          target.addEventListener(
            'pointerup',
            (ended: PointerEvent) => {
              control.abort();
              const wanted = heightAt(ended);
              if (wanted === was) {
                settle();
                return;
              }
              void edit({ do: 'setTrackHeight', track: track.id, height: wanted }).then(settle);
            },
            { signal },
          );
          // ⛔ **A cancelled drag puts the header back.** The browser cancels a
          // pointer when the OS takes it — a touch turning into a scroll, a
          // window losing capture, the shell showing something over the top.
          // With no handler the listeners LEAK and the inline height stays where
          // the drag left it while the project keeps the old one, so the header
          // is the wrong size for the rest of the session and the next press
          // resumes a gesture the producer already abandoned.
          target.addEventListener(
            'pointercancel',
            () => {
              control.abort();
              settle();
            },
            { signal },
          );
        }}
      />
    </div>
  );
}
