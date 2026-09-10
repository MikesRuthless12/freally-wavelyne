/**
 * ⛔⛔ **THE RIGHT-CLICK MENU ON A CLIP** — TASK-099A.
 *
 * ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
 * that contains an instrument within the arrangement view when the audio/midi
 * clip is right clicked."*
 *
 * ⛔ **One entry, and which one depends on what the clip holds.** An audio clip
 * offers *Convert to MIDI*; a pattern offers *Render to audio*. Showing both
 * with one greyed out would put a permanently dead control in front of every
 * producer who ever right-clicks a clip.
 *
 * ⚠ **It closes on Escape, on a click elsewhere, and on choosing** — a popup
 * that can only be dismissed by choosing something is a trap, and this one sits
 * over the surface a producer is trying to work on.
 */

import { useEffect, useRef } from 'react';

import { useTranslation } from 'react-i18next';
import { clipToAudio, clipToMidi } from '../../state/convert';

/** Which clip was clicked, and where the pointer was. */
export interface ClipMenuTarget {
  /** The clip's id. */
  readonly clip: string;
  /** ⛔ What it holds — the menu offers the other kind. */
  readonly kind: 'audio' | 'midi';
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
    >
      <button type="button" role="menuitem" onClick={convert}>
        {target.kind === 'audio' ? t('convert.toMidi') : t('convert.toAudio')}
      </button>
    </div>
  );
}
