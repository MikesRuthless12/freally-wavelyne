/**
 * ⛔⛔ **DISCORD SESSION CARDS** — TASK-121, FR-061, § F-31.
 *
 * ▶ *"It is the thing people post that makes other people ask what they're
 * using."* A preview of the 1200×630 card, a toggle for the room code, and two
 * ways out: **Save**, and **Copy** where the platform allows it.
 *
 * # ⛔ Save is the primary action, and that is a finding rather than a preference
 *
 * `navigator.clipboard.write` with an image is **unverified in this product's
 * webviews** — no capability is granted anywhere in the tree and nothing else in
 * Wavelyne writes an image to a clipboard. ▶ So Save is the button that always
 * works, and Copy **reports its own refusal in words** rather than failing
 * silently. ⛔ A Copy button that looks fine and does nothing is this project's
 * signature defect wearing a different hat.
 *
 * # ⛔ The room code
 *
 * § F-31: off by default, and *"its toggle carries the 'treat this like a
 * password' warning inline"* — inline, not in a tooltip somebody has to find.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { SessionCardFacts } from '../../bindings/SessionCardFacts';
import { SCALE_KEYS } from '../../lib/notes';
import { useProject } from '../../state/project';
import { useRoom } from '../../state/room';
import {
  closeSessionCard,
  saveSessionCard,
  setIncludeRoomCode,
  useSessionCard,
} from '../../state/sessionCard';
import { useModalKeys, useModalSound } from '../motion/useModal';

import { CARD_HEIGHT, CARD_WIDTH, drawSessionCard, fitsOnCard } from './drawCard';

import type { Card, Labels, Palette } from './drawCard';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { Toggle } from '../controls/Toggle';

/**
 * Reads the card's colours from the running theme, so it matches the app.
 *
 * ⛔ **No hard-coded fallbacks, deliberately.** The repository forbids a literal
 * colour anywhere in `src/`, and these four tokens are guaranteed to exist by
 * `tokens.defined.test.ts` — a missing one is a build failure there rather than
 * a silently wrong card here.
 */
function palette(): Palette {
  const style = getComputedStyle(document.documentElement);
  const pick = (name: string) => style.getPropertyValue(name).trim();
  return {
    background: pick('--color-bg'),
    ink: pick('--color-text'),
    dim: pick('--color-text-2'),
    // ⛔ **The green INK, not the lime.** The card draws its wordmark — words —
    // in the accent, and the Freally UI kit's lime is 1.6:1 on the light
    // ground; `--color-primary-ink` is the lime itself in the dark theme.
    accent: pick('--color-primary-ink'),
  };
}

export function SessionCard() {
  const { t, i18n } = useTranslation();
  const open = useSessionCard((state) => state.open);
  const held = useSessionCard((state) => state.facts);
  // ⚠ The project's own name, for the header — see the note beside it.
  const summary = useProject((state) => state.summary);
  const includeRoomCode = useSessionCard((state) => state.includeRoomCode);
  const problem = useSessionCard((state) => state.problem);
  const saved = useSessionCard((state) => state.saved);
  // ⚠ The code the room actually holds. `null` when there is no room, which is
  // why the toggle is disabled rather than hidden — a producer who expected it
  // should be told why it is not there.
  const roomCode = useRoom((state) => state.code);
  // ⛔⛔ **A ROOM CODE IS THE WHOLE SDP OFFER, AND IT CARRIES THE PRODUCER'S
  // PUBLIC IP.** `wavelyne_link::code` says so in its own header. A few kilobytes
  // cannot go on a 1200-pixel picture, and making it fit would publish that
  // address permanently on the one artefact meant to be posted in public — so
  // the toggle is offered only for a code short enough to read off the card.
  // See `MAX_CODE_CHARS_ON_CARD`.
  const codeFits = fitsOnCard(roomCode);
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [copyRefused, setCopyRefused] = useState<string | null>(null);

  // ⛔⛔ **A REOPENED CARD WAS THE LAST SESSION'S CARD.** `openSessionCard`
  // re-reads, but the store keeps the previous `facts` until the reply lands —
  // so reopening drew the last session's tempo and key onto the canvas, and one
  // press of Save wrote that stale PNG to disk. ▶ The facts held at the moment
  // the card opens belong to the LAST opening and are treated as not arrived
  // yet; so is the last opening's Copy refusal. ⚠ Adjusted during render, so
  // neither is painted even for one frame.
  const [wasOpen, setWasOpen] = useState(open);
  const [stale, setStale] = useState<SessionCardFacts | null>(null);
  if (open !== wasOpen) {
    setWasOpen(open);
    setStale(open ? held : null);
    if (open) setCopyRefused(null);
  }
  const facts = held !== null && held === stale ? null : held;

  // ⛔⛔ **THE RETURN VALUE IS THE WHOLE MECHANISM.** This called the hook and
  // threw the result away, so neither the `ref` nor the `onKeyDown` was ever
  // attached: Escape did not close the card, focus never entered it, and Tab
  // walked the chrome BEHIND the scrim — five presses reached `window-close`,
  // one Enter from closing the application with a modal up. Every other modal
  // binds it; see `ReportDialog` and `Settings`.
  const keys = useModalKeys<HTMLDivElement>(open, closeSessionCard);
  // ⛔ Its interface sounds: `modal.open` and `modal.close`.
  useModalSound(open);

  useEffect(() => {
    if (!open || facts === null) return;
    const context = canvas.current?.getContext('2d');
    if (!context) return;
    const card: Card = {
      bpm: facts.bpm,
      scaleRoot: facts.scaleRoot,
      seconds: facts.seconds,
      shape: facts.shape,
      // ⛔ The one place a room code can enter a card, and it is gated twice:
      // the producer asked for it, AND it is short enough to be readable.
      roomCode: includeRoomCode && codeFits ? (roomCode ?? null) : null,
    };
    // ⛔ **The card's words come from the same keys the app's own surfaces
    // draw.** `editor.kinds.<kind>` is what the scale picker renders, so a
    // German producer's card says *Harmonisch Moll* exactly as their picker
    // does. ⚠ It used to hold its own English switch and disagree with every
    // other surface — on the one artefact designed to be posted publicly.
    const labels: Labels = {
      // ⛔ `SCALE_KEYS` rather than a template literal: a fourteenth scale kind
      // must be a compile error here, not a raw key painted onto a public PNG.
      scale: t(SCALE_KEYS[facts.scaleKind]),
      tracks: t('sessionCard.tracks', { count: facts.tracks }),
      clips: t('sessionCard.clips', { count: facts.clips }),
      // ⛔ CRB9: the words' own direction, stated to the canvas rather than
      // inherited from `<html dir>` — see `drawSessionCard`.
      direction: i18n.dir() === 'rtl' ? 'rtl' : 'ltr',
    };
    drawSessionCard(context, card, palette(), labels);
  }, [open, facts, includeRoomCode, roomCode, codeFits, t, i18n]);

  if (!open) return null;

  const save = () => {
    const element = canvas.current;
    if (!element) return;
    // ⚠ `toBlob`, not `toDataURL` — the bytes come straight off the canvas,
    // with no URL to fetch back. (`connect-src` allows `blob:` since M3, for
    // the stage's textures alone, TASK-371; nothing here needs it.)
    element.toBlob((blob) => {
      if (!blob) return;
      void blob.arrayBuffer().then((buffer) => {
        void saveSessionCard(new Uint8Array(buffer));
      });
    }, 'image/png');
  };

  const copy = () => {
    setCopyRefused(null);
    const element = canvas.current;
    if (!element) return;
    element.toBlob((blob) => {
      if (!blob) return;
      // ⛔ Reported, never swallowed. If this platform cannot put an image on
      // the clipboard the producer is told to use Save, rather than pressing a
      // button that does nothing.
      // ⚠ Tested without binding the method — reading it into a local would be
      // an unbound `this` and the lint says so.
      const clipboard = globalThis.navigator?.clipboard;
      if (clipboard === undefined || typeof ClipboardItem === 'undefined') {
        setCopyRefused(t('sessionCard.copyUnavailable'));
        return;
      }
      void clipboard
        .write([new ClipboardItem({ 'image/png': blob })])
        .then(() => {
          setCopyRefused(null);
        })
        .catch(() => {
          setCopyRefused(t('sessionCard.copyUnavailable'));
        });
    }, 'image/png');
  };

  return (
    <div className="wavelyne-modal-scrim" data-testid="session-card">
      <div
        ref={keys.ref}
        className="wavelyne-modal wavelyne-modal-card"
        role="dialog"
        aria-modal="true"
        aria-label={t('sessionCard.title')}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('sessionCard.title')}</h2>
          {/*
            ⚠ **Which session, beside the heading.** ▶ *"Session card"* names the
            kind of thing this dialog makes and says nothing about what is in it
            — and a producer with three projects open reads the same four words
            every time. ⛔ The name is not drawn ON the card (§ F-31's layout is
            tempo, key, size and the mark), so this is the only place it appears.
          */}
          {summary?.name ? (
            <span className="wavelyne-card-which" data-testid="session-card-which">
              {summary.name}
            </span>
          ) : null}
          <span className="wavelyne-region-fill" aria-hidden="true" />
          {/* ⛔ TASK-437I: Close an icon in the dialog's bar. */}
          <IconButton
            label={t('sessionCard.close')}
            glyph="cancel"
            size="sm"
            testId="session-card-close"
            onClick={closeSessionCard}
          />
        </header>

        <div className="wavelyne-card-body">
          <canvas
            ref={canvas}
            width={CARD_WIDTH}
            height={CARD_HEIGHT}
            className="wavelyne-card-preview"
            data-testid="session-card-canvas"
            aria-label={t('sessionCard.preview')}
          />

          {/* ⛔ § F-31: off by default, and the warning is INLINE. */}
          {/* ⚠ The rendered switch, as every other on/off setting is (owner,
              2026-10-06), with its warning directly under its label.
              ⛔⛔ **The warning is the switch's DESCRIPTION**, so it is said
              with the switch: as a sibling span nothing pointed at, a
              screen-reader user turned the code on without hearing it is a
              password, and heard "dimmed" with no reason when no room was open
              (`sessioncard.warning.test.tsx`). */}
          <div className="wavelyne-card-toggle">
            <Toggle
              label={t('sessionCard.includeRoomCode')}
              description={
                roomCode === null
                  ? t('sessionCard.noRoom')
                  : codeFits
                    ? t('sessionCard.roomCodeWarning')
                    : t('sessionCard.codeTooLong')
              }
              checked={includeRoomCode && codeFits}
              disabled={!codeFits}
              testId="session-card-room-code"
              onChange={(on) => {
                setIncludeRoomCode(on);
              }}
            />
          </div>

          {copyRefused !== null && (
            <p
              role="status"
              className="wavelyne-card-warning"
              data-testid="session-card-copy-refused"
            >
              {copyRefused}
            </p>
          )}
          {saved && (
            <p role="status" className="wavelyne-card-warning" data-testid="session-card-saved">
              {t('sessionCard.saved')}
            </p>
          )}
          {problem !== undefined && (
            <p role="alert" className="wavelyne-card-warning" data-testid="session-card-problem">
              {problem}
            </p>
          )}
        </div>

        {/* ⛔ A footer, so the actions sit on a rule at the bottom of the dialog
            instead of floating against its edge. ⚠ These carried NO class at
            all and rendered as bare text — they were `<button>` elements that
            did not look like buttons. */}
        <footer className="wavelyne-card-actions" data-fluid-row>
          {/* ⛔ Disabled until this opening's facts are drawn. Before them the
              canvas is blank or the last session's, and either is a PNG the
              producer did not mean to post. */}
          <HardButton
            primary
            data-testid="session-card-save"
            disabled={facts === null}
            onClick={save}
          >
            {t('sessionCard.save')}
          </HardButton>
          {/* ⛔ TASK-437I: Save is the card's one key; Copy an icon beside it. */}
          <IconButton
            label={t('sessionCard.copy')}
            glyph="copy"
            testId="session-card-copy"
            disabled={facts === null}
            onClick={copy}
          />
        </footer>
      </div>
    </div>
  );
}
