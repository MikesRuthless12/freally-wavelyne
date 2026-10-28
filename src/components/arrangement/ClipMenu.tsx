/**
 * ⛔⛔ **THE RIGHT-CLICK MENU ON A CLIP** — TASK-099A.
 *
 * ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
 * that contains an instrument within the arrangement view when the audio/midi
 * clip is right clicked."*
 *
 * ⛔ **The convert entry depends on what the clip holds.** An audio clip offers
 * *Convert to MIDI*; a pattern offers *Render to audio*; a blank clip offers
 * neither, because there is nothing in it to convert. Showing both with one
 * greyed out would put a permanently dead control in front of every producer who
 * ever right-clicks a clip.
 *
 * ## ⛔⛔ AND IT WAS A ONE-ITEM MENU OVER A BACKEND THAT COULD DO SEVEN THINGS
 *
 * ▶ Wiring review, 2026-09-17. `ArrangementEdit` has carried `SetClipMuted`,
 * `MakeClipUnique` and `CompClear` since Phase 5 — declared, validated, handled,
 * bound into TypeScript, and **reachable by nothing**.
 *
 * ⛔ `SetClipMuted` is the sharper one: `playback.rs` honours `Clip::muted` in
 * three places and there is a gate called `a_muted_clip_plays_silence`, so the
 * engine could silence one take without silencing its track and the product had
 * no way to ask. The only mute a producer could reach was the whole track's,
 * which silences every take on it.
 *
 * ⚠ **Three entries added, not seven.** `RenameClip` and `SetClipColor` want a
 * text field and a colour picker, which a `role="menu"` is the wrong container
 * for; `SetClipGain` belongs beside the other clip-level numbers in the audio
 * editor. They are named here so the next reader knows the difference between
 * *not done* and *not thought about*.
 *
 * ⚠ **It closes on Escape, on a click elsewhere, and on choosing** — a popup
 * that can only be dismissed by choosing something is a trap, and this one sits
 * over the surface a producer is trying to work on.
 */

import { useEffect, useRef } from 'react';

import { useTranslation } from 'react-i18next';
import { edit } from '../../state/arrangement';
import { clipToAudio, clipToMidi } from '../../state/convert';

/** Which clip was clicked, and where the pointer was. */
export interface ClipMenuTarget {
  /** The clip's id. */
  readonly clip: string;
  /**
   * ⛔ What it holds — the menu offers the other kind.
   *
   * ⚠ `null` for a BLANK clip, which holds neither notes nor samples. It used
   * to close the menu outright; it now opens one without a convert entry,
   * because muting a blank clip and making it unique are both things a producer
   * can reasonably want.
   */
  readonly kind: 'audio' | 'midi' | null;
  /** ⛔ The track it sits on — a comp belongs to a track, not to a clip. */
  readonly track: string;
  /**
   * ⛔ **The span this clip occupies**, which is what *Clear the comp* clears.
   *
   * ⚠ `CompClear` takes a span rather than a track — *"takes ONE SPAN back
   * out of the comp, leaving it unchosen"*. So the entry is honest about what
   * it does: the comp under this clip, not the whole track's.
   */
  readonly fromTick: number;
  readonly toTick: number;
  /** Whether it is muted right now, so the entry names the other state. */
  readonly muted: boolean;
  /**
   * ⛔ How many clips point at this source — `ArrangementClip::placements`.
   *
   * ⚠ *Make unique* is offered only above one. A clip that is already the only
   * placement of its pattern has nothing to be made unique FROM, and an entry
   * that always did nothing is the decorative control § F-34 forbids.
   */
  readonly placements: number;
  /** Where to draw it, in client pixels. */
  readonly x: number;
  readonly y: number;
}

interface Props {
  /** What was right-clicked, or `null` when the menu is closed. */
  readonly target: ClipMenuTarget | null;
  /** ⚠ Called on Escape, on choosing, and on a click outside. */
  readonly onClose: () => void;
}

export function ClipMenu({ target, onClose }: Props) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);

  // ⛔ **Focus moves into the menu**, so a keyboard reaches it at all. Without
  // this the producer can see the menu and cannot use it, which is worse than
  // not having one.
  useEffect(() => {
    if (target === null) return;
    box.current?.querySelector('button')?.focus();
  }, [target]);

  useEffect(() => {
    if (target === null) return undefined;
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') onClose();
    };
    // ⚠ **`pointerdown`, not `click`.** A click outside lands after the button
    // it hit has already acted, so the menu would still be open over whatever
    // the producer did next.
    const onOutside = (event: PointerEvent): void => {
      if (box.current?.contains(event.target as Node) === true) return;
      onClose();
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('pointerdown', onOutside);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointerdown', onOutside);
    };
  }, [target, onClose]);

  if (target === null) return null;

  const convert = (): void => {
    // ⚠ **No destination, so the result gets a track of its own** — inside the
    // same gesture, so the whole conversion is one press of undo. Choosing an
    // existing track is `Beside::Track`, which nothing in the arrangement asks
    // for yet.
    const going = target.kind === 'audio' ? clipToMidi(target.clip) : clipToAudio(target.clip);
    void going;
    onClose();
  };

  /**
   * ⚠ **Every entry closes the menu**, whatever it did. A popup that stayed open
   * over the surface the producer had just changed would hide the result of
   * their own press.
   */
  const choose = (change: Parameters<typeof edit>[0]): void => {
    void edit(change);
    onClose();
  };

  return (
    <div
      ref={box}
      className="wavelyne-clip-menu"
      role="menu"
      aria-label={t('convert.menu')}
      data-testid="clip-menu"
      // ⚠ **Positioned in the layer's own pixels.** The layer is fixed to the
      // viewport, so the client coordinates the pointer event carried are the
      // right ones with no scroll arithmetic to get wrong.
      //
      // ⛔⛔ **`left`/`top`, NOT `insetInlineStart`/`insetBlockStart`.** The
      // logical properties flip with the writing direction, and Wavelyne sets
      // `dir="rtl"` for Arabic — so `insetInlineStart: 640px` resolved to
      // `right: 640px` and drew the menu on the far side of the window from the
      // pointer, off-screen entirely for a click on the right half. ⚠ A client
      // coordinate is **physical**, and a physical number belongs in a physical
      // property. ▶ Found by `/code-review`.
      style={{ left: `${target.x}px`, top: `${target.y}px` }}
      // ⛔⛔ **A RIGHT-CLICK ON THE MENU IS SWALLOWED HERE** — `/code-review`,
      // 2026-10-28. ▶ The menu is drawn beside the canvas's element now, not in
      // it, so the canvas's own `preventDefault` no longer covers it, and a
      // right-click on an entry opened WebView2's menu — *Reload*, *Inspect* —
      // over the session. `convertwiring.test.tsx` holds it.
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      {/* ⚠ Absent for a blank clip, which holds nothing to convert. */}
      {target.kind !== null && (
        <button type="button" role="menuitem" data-testid="clip-menu-convert" onClick={convert}>
          {target.kind === 'audio' ? t('convert.toMidi') : t('convert.toAudio')}
        </button>
      )}

      {/* ⛔⛔ **MUTE ONE TAKE WITHOUT MUTING ITS TRACK.**
          ▶ `playback.rs` has honoured `Clip::muted` in three places since Phase 5
          and `a_muted_clip_plays_silence` gates it — and no control in the
          product could set it. */}
      <button
        type="button"
        role="menuitem"
        data-testid="clip-menu-mute"
        onClick={() => {
          choose({ do: 'setClipMuted', clip: target.clip, muted: !target.muted });
        }}
      >
        {target.muted ? t('convert.clipUnmute') : t('convert.clipMute')}
      </button>

      {/* ⛔ **Only above one placement** — see `ClipMenuTarget.placements`. */}
      {target.placements > 1 && (
        <button
          type="button"
          role="menuitem"
          data-testid="clip-menu-unique"
          onClick={() => {
            choose({ do: 'makeClipUnique', clip: target.clip });
          }}
        >
          {t('convert.makeUnique', { count: target.placements })}
        </button>
      )}

      {/* ⛔ **The comp under THIS CLIP, not the whole track's.** `CompClear`
          takes a span — *"takes one span back out of the comp, leaving it
          unchosen"* — and the clip's own bounds are the span a producer means
          when they right-click it. ⚠ The label says so, because *"clear this
          track's comp"* would promise something far larger than it does. */}
      <button
        type="button"
        role="menuitem"
        data-testid="clip-menu-clear-comp"
        onClick={() => {
          choose({
            do: 'compClear',
            track: target.track,
            fromTick: target.fromTick,
            toTick: target.toTick,
          });
        }}
      >
        {t('convert.clearComp')}
      </button>
    </div>
  );
}
