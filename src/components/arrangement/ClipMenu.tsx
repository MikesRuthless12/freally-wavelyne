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
 * ⛔ **And an audio clip offers *Import as parts* beside it** — TASK-362,
 * Freally Handscore's intake folded into the drop: the file behind the clip
 * comes in as its melody, chords and bass, MIDI tracks from the clip's start,
 * through the explorer's own job and bar (`state/intake.ts`). ⚠ Not on a
 * pattern, which is notes already, nor on a blank clip, which has no file.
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
 * ⚠ **Three entries added, not seven.** `SetClipGain` belongs beside the other
 * clip-level numbers in the audio editor. ⛔ `RenameClip` and `SetClipColor`
 * arrived with TASK-437S (FL Studio's playlist names and colours a clip): they
 * want a text field and swatches, which a `role="menu"` is the wrong container
 * for, so *Name and colour…* swaps the menu for a small dialog of its own
 * ([[ClipLabel]]) at the same place.
 *
 * ⚠ **It closes on Escape, on a click elsewhere, and on choosing** — a popup
 * that can only be dismissed by choosing something is a trap, and this one sits
 * over the surface a producer is trying to work on. The shell that does it —
 * focus, Escape, the press outside, the swallowed right-click, the physical
 * position — is `menus/ContextMenu.tsx`, which the explorer's file menu shares.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { edit } from '../../state/arrangement';
import { clipToAudio, clipToMidi } from '../../state/convert';
import { importClip } from '../../state/intake';
import { ContextMenu, type MenuPoint } from '../menus/ContextMenu';
import { useLayerEscape } from '../motion/useLayerEscape';

import { CLIP_COLOURS, hexOf } from './layout';

/** Which clip was clicked, and where the pointer was. */
export interface ClipMenuTarget extends MenuPoint {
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
  /** ⛔ What it is called and its own colour (`null`: its track's) — TASK-437S's label. */
  readonly name: string;
  readonly color: number | null;
}

interface Props {
  /** What was right-clicked, or `null` when the menu is closed. */
  readonly target: ClipMenuTarget | null;
  /** ⚠ Called on Escape, on choosing, and on a click outside. */
  readonly onClose: () => void;
}

export function ClipMenu({ target, onClose }: Props) {
  const { t } = useTranslation();
  // ⚠ Which clip's label is open, if any: a new right-click starts at the menu again.
  const [labelling, setLabelling] = useState<ClipMenuTarget | null>(null);

  if (target === null) return null;
  if (labelling === target) {
    return (
      <ClipLabel
        target={target}
        onClose={() => {
          setLabelling(null);
          onClose();
        }}
      />
    );
  }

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

  // ⚠ **Positioned in the layer's own pixels**: the layer is fixed to the
  // viewport, so the client coordinates the pointer event carried are the right
  // ones with no scroll arithmetic to get wrong. ⚠ Not portalled: the menu is
  // drawn beside the canvas's element, whose own `preventDefault` no longer
  // covers it — the shell swallows its right-click.
  return (
    <ContextMenu target={target} label={t('convert.menu')} testId="clip-menu" onClose={onClose}>
      {/* ⚠ Absent for a blank clip, which holds nothing to convert. */}
      {target.kind !== null && (
        <button type="button" role="menuitem" data-testid="clip-menu-convert" onClick={convert}>
          {target.kind === 'audio' ? t('convert.toMidi') : t('convert.toAudio')}
        </button>
      )}

      {/* ⛔⛔ **IMPORT AS PARTS — THE FILE BEHIND AN AUDIO CLIP** (TASK-362).
          ⚠ The clip's id crosses, never a path: Rust reads the file from the
          project and lands the parts at the clip's start. The entry is named as
          the explorer's is, one feature under one name. */}
      {target.kind === 'audio' && (
        <button
          type="button"
          role="menuitem"
          data-testid="clip-menu-parts"
          onClick={() => {
            void importClip(target.clip);
            onClose();
          }}
        >
          {t('intake.action')}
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

      {/* ⛔ **Its name and colour** (TASK-437S): the dialog takes the menu's place. */}
      <button
        type="button"
        role="menuitem"
        data-testid="clip-menu-label"
        onClick={() => {
          setLabelling(target);
        }}
      >
        {t('arrangement.clipLabel.open')}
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
    </ContextMenu>
  );
}

/**
 * ⛔⛔ **A CLIP'S NAME AND COLOUR** — TASK-437S. A field (Enter or leaving it names the clip) and
 * the track header's swatches (a press colours it; *The track's colour* gives it back), each ONE
 * edit. ⚠ Closes as the menu does — on Escape (which keeps the old name), on a press outside
 * (which keeps the typed one), and on a colour chosen.
 */
function ClipLabel({ target, onClose }: { target: ClipMenuTarget; onClose: () => void }) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  useLayerEscape(onClose);

  /** ⚠ The name last sent, so Enter and the blur that may follow it send it once. */
  const sent = useRef(target.name);
  /** ⛔ R2-6: Escape drops what was typed — and a blur that follows it must not send it. */
  const dropped = useRef(false);
  /** ⚠ Only a real change: an empty name, or the same one, sends nothing. */
  const name = (): void => {
    const next = field.current?.value.trim() ?? '';
    if (dropped.current || next === '' || next === sent.current) return;
    sent.current = next;
    void edit({ do: 'renameClip', clip: target.clip, name: next });
  };

  // ⛔⛔ R2-5 (488.2): the newest `name` and `onClose`, so the effect below runs ONCE. Keyed
  // on `onClose` — a new function every time the menu redraws — it focused and SELECTED the
  // field again on each redraw, and the next key typed replaced the name being typed.
  const latest = useRef({ name, onClose });
  useEffect(() => {
    latest.current = { name, onClose };
  });

  useEffect(() => {
    field.current?.focus();
    field.current?.select();
    const onOutside = (event: PointerEvent): void => {
      if (box.current?.contains(event.target as Node) === true) return;
      // ⛔ R2-5: leaving it names the clip — said here, before the close, because an engine
      // may fire no blur on a field it removes.
      latest.current.name();
      latest.current.onClose();
    };
    window.addEventListener('pointerdown', onOutside);
    return () => {
      window.removeEventListener('pointerdown', onOutside);
    };
  }, []);
  const colour = (color: number | null): void => {
    void edit({ do: 'setClipColor', clip: target.clip, color });
    onClose();
  };

  return (
    <div
      ref={box}
      className="wavelyne-clip-menu wavelyne-clip-label"
      role="dialog"
      aria-label={t('arrangement.clipLabel.title', { clip: target.name })}
      data-testid="clip-label"
      style={{ left: `${target.x}px`, top: `${target.y}px` }}
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      <label className="wavelyne-clip-label-field">
        <span className="wavelyne-kit-eng">{t('arrangement.clipLabel.name')}</span>
        <input
          ref={field}
          type="text"
          defaultValue={target.name}
          maxLength={120}
          data-testid="clip-label-name"
          onBlur={name}
          onKeyDown={(event) => {
            // ⛔ R2-6 (488.2): the layer's Escape stands aside for a key typed in a field, and
            // this field has the focus from the moment the dialog opens — so it is heard here.
            if (event.key === 'Escape') {
              event.preventDefault();
              dropped.current = true;
              onClose();
              return;
            }
            if (event.key !== 'Enter') return;
            event.preventDefault();
            name();
            onClose();
          }}
        />
      </label>
      <div
        className="wavelyne-track-colours wavelyne-clip-label-colours"
        role="group"
        aria-label={t('arrangement.clipLabel.colours')}
      >
        <button
          type="button"
          className="wavelyne-track-swatch wavelyne-clip-label-inherit"
          aria-label={t('arrangement.clipLabel.trackColour')}
          data-tip={t('arrangement.clipLabel.trackColour')}
          data-testid="clip-label-colour-track"
          onClick={() => {
            colour(null);
          }}
        />
        {CLIP_COLOURS.map((each, at) => (
          <button
            key={each}
            type="button"
            className="wavelyne-track-swatch"
            style={{ background: hexOf(each) }}
            aria-label={t('arrangement.colourNumber', { number: at + 1 })}
            data-testid={`clip-label-colour-${String(at + 1)}`}
            onClick={() => {
              colour(each);
            }}
          />
        ))}
      </div>
    </div>
  );
}
