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
 * Ronin writes an image to a clipboard. ▶ So Save is the button that always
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

import { useRoom } from '../../state/room';
import {
  closeSessionCard,
  saveSessionCard,
  setIncludeRoomCode,
  useSessionCard,
} from '../../state/sessionCard';
import { useModalKeys } from '../motion/useModal';

import { CARD_HEIGHT, CARD_WIDTH, drawSessionCard } from './drawCard';

import type { Card, Palette } from './drawCard';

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
    accent: pick('--color-primary'),
  };
}

export function SessionCard() {
  const { t } = useTranslation();
  const open = useSessionCard((state) => state.open);
  const facts = useSessionCard((state) => state.facts);
  const includeRoomCode = useSessionCard((state) => state.includeRoomCode);
  const problem = useSessionCard((state) => state.problem);
  const savedTo = useSessionCard((state) => state.savedTo);
  // ⚠ The code the room actually holds. `null` when there is no room, which is
  // why the toggle is disabled rather than hidden — a producer who expected it
  // should be told why it is not there.
  const roomCode = useRoom((state) => state.code);
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [copyRefused, setCopyRefused] = useState<string | null>(null);

  useModalKeys(open, closeSessionCard);

  useEffect(() => {
    if (!open || facts === null) return;
    const context = canvas.current?.getContext('2d');
    if (!context) return;
    const card: Card = {
      ...facts,
      // ⛔ The one place a room code can enter a card. Off by default.
      roomCode: includeRoomCode ? (roomCode ?? null) : null,
    };
    drawSessionCard(context, card, palette());
  }, [open, facts, includeRoomCode, roomCode]);

  if (!open) return null;

  const save = () => {
    const element = canvas.current;
    if (!element) return;
    // ⚠ `toBlob`, not `toDataURL` — the CSP does not allow `blob:` in
    // `connect-src`, so anything that had to fetch the URL back would be
    // blocked with no visible error.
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
    <div className="ronin-modal-scrim" data-testid="session-card">
      <div
        className="ronin-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t('sessionCard.title')}
      >
        <h2 className="ronin-modal-title">{t('sessionCard.title')}</h2>

        <canvas
          ref={canvas}
          width={CARD_WIDTH}
          height={CARD_HEIGHT}
          className="ronin-card-preview"
          data-testid="session-card-canvas"
          aria-label={t('sessionCard.preview')}
        />

        {/* ⛔ § F-31: off by default, and the warning is INLINE. */}
        <label className="ronin-card-toggle">
          <input
            type="checkbox"
            checked={includeRoomCode}
            disabled={roomCode === null}
            data-testid="session-card-room-code"
            onChange={(event) => {
              setIncludeRoomCode(event.target.checked);
            }}
          />
          <span>{t('sessionCard.includeRoomCode')}</span>
          <span className="ronin-card-warning" data-testid="session-card-warning">
            {roomCode === null ? t('sessionCard.noRoom') : t('sessionCard.roomCodeWarning')}
          </span>
        </label>

        <div className="ronin-card-actions">
          <button type="button" data-testid="session-card-save" onClick={save}>
            {t('sessionCard.save')}
          </button>
          <button type="button" data-testid="session-card-copy" onClick={copy}>
            {t('sessionCard.copy')}
          </button>
          <button type="button" data-testid="session-card-close" onClick={closeSessionCard}>
            {t('sessionCard.close')}
          </button>
        </div>

        {copyRefused !== null && (
          <p role="status" className="ronin-card-warning" data-testid="session-card-copy-refused">
            {copyRefused}
          </p>
        )}
        {savedTo !== undefined && (
          <p role="status" className="ronin-card-warning" data-testid="session-card-saved">
            {t('sessionCard.saved')}
          </p>
        )}
        {problem !== undefined && (
          <p role="alert" className="ronin-card-warning" data-testid="session-card-problem">
            {problem}
          </p>
        )}
      </div>
    </div>
  );
}
