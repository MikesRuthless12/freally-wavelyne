/**
 * ⛔⛔ **HAND A TRACK OVER, AND TAKE IT BACK** — TASK-112, FR-C10, § F-02.
 *
 * ▶ § F-02: *"While held, they are the **only** writer for that scope, including
 * the owner, who sees their own edits refused."* ⚠ **This panel enforces
 * nothing.** Every refusal happens in `wavelyne_project::takeover`; see
 * `state/takeover.ts`'s header for why a check here would be a liability.
 *
 * # ⛔⛔ "UNDO ONE THING" IS A BUTTON, NOT `Ctrl+Z`, AND THAT IS NOT A SHORTCUT
 *
 * ⚠ The roadmap and § F-02 disagreed about this and **§ F-02 wins**: *"Never
 * merge the holder's work into the owner's undo as a single opaque block. Each
 * of their operations is one undo step attributed to them."*
 *
 * ⛔ `History::undo` walks only `standing[author]`, and a gate pins that promise
 * — so this producer's `Ctrl+Z` **cannot** reach a peer's work and must not.
 * ▶ Taking a track back is therefore the affordance: revoke, and the holder's
 * later writes stop. Undoing what they already did is the *owner* editing their
 * own project again, which they can do the moment the track is theirs.
 *
 * # ⛔⛔ ESC REVOKES EVERYTHING — INSIDE THIS PANEL, AND *ONLY* INSIDE IT
 *
 * § F-02 asks for *"revoke is one key and instant"*. ⚠ **It is one key, and it
 * is deliberately not a global one.** Two facts decided that:
 *
 * 1. ⛔ `Escape` is already `editor.clearSelection` in `lib/shortcuts.ts`, and
 *    that table is the single dispatcher — `lib/useShortcuts.ts` is the only
 *    listener that reads it, because *"two listeners that both think they own
 *    a chord is how a key starts doing two things"*. A second global
 *    claim on `Escape` would be exactly that.
 * 2. ⛔⛔ **A global revoke-everything key is a footgun.** A producer presses
 *    `Escape` to dismiss a menu perhaps fifty times an hour; every one of those
 *    would silently take a collaborator's track away mid-edit. ▶ Bound to the
 *    panel, the key fires only where the grants are **on screen**, so the
 *    producer can see what they just took back.
 *
 * ⚠ **`tabIndex` is therefore load-bearing, not decoration.** A `keydown` on a
 * plain `div` fires only when focus is already inside it — the handler would be
 * dead code without something focusable to carry it, which is the shape of this
 * project's signature defect.
 *
 * ▶ It revokes **everything this machine has handed out**, because a panic key
 * that needed a selection first is not a panic key.
 */

import { useEffect, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { displayName, peerColour } from '../../lib/room/cursor';
import { useArrangement } from '../../state/arrangement';
import { give, holderOf, refreshGrants, takeBack, useTakeover } from '../../state/takeover';

import type { Member } from '../../state/room';
import { IconButton } from '../kit/IconButton';
import { IconMenu } from '../kit/IconMenu';

export function Takeover({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();
  const grants = useTakeover((state) => state.grants);
  // ⚠ **Flat strings, not the view object.** ▶ `seam.ts` replaces `view` on every
  // `absorb`, and a gain or pan move goes through `absorb` — so subscribing to
  // the object re-rendered 200 rows, each with an i18n interpolation and a
  // `<select>` of every peer, on every knob the producer touched. `useShallow`
  // compares the ids and names one by one, so only a real change re-renders.
  //
  // ⚠ It was one string joined on NUL and SOH bytes, which made git treat this
  // file as binary — no diff, no grep, no line-ending normalisation.
  const flat = useArrangement(
    useShallow((state) => (state.view?.tracks ?? []).flatMap((track) => [track.id, track.name])),
  );
  const tracks = useMemo(() => {
    const rows: { id: string; name: string }[] = [];
    for (let at = 0; at < flat.length; at += 2) {
      rows.push({ id: flat[at] ?? '', name: flat[at + 1] ?? '' });
    }
    return rows;
  }, [flat]);

  // ⚠ **Read once when the panel appears.** Rust owns the table and every
  // command answers with the whole of it, so there is nothing to poll — but a
  // panel opened after a grant was made from somewhere else would start blank.
  useEffect(() => {
    void refreshGrants();
  }, []);

  // ⚠ Index 0 is always this machine — see `withColours`. You cannot hand a
  // track to yourself, so this producer is not in the list.
  const others = members.slice(1);

  // ⛔ **Nothing to draw with nobody to hand a track to.** ▶ A panel offering a
  // handover in a room of one is a control that cannot succeed.
  if (others.length === 0) return null;

  return (
    <div
      className="wavelyne-takeover"
      data-testid="room-takeover"
      // ⚠ See the header: without this the handler below is unreachable.
      tabIndex={-1}
      onKeyDown={(event) => {
        // ⛔⛔ **ONE KEY, AND IT TAKES BACK EVERYTHING.**
        //
        // ⚠ `stopPropagation` so the same keystroke does not also reach
        // `editor.clearSelection` on the window — one gesture, one effect.
        // ▶ And nothing happens when nothing is handed out, so a producer who
        // presses `Escape` in this panel for any other reason loses nothing.
        if (event.key !== 'Escape' || grants.length === 0) return;
        event.preventDefault();
        event.stopPropagation();
        for (const grant of grants) void takeBack(grant.track);
      }}
    >
      <h3 className="wavelyne-kit-eng">{t('room.takeover')}</h3>
      {/*
        ⛔ **What the key does, said before it is needed.** ⚠ A panic key nobody
        knows about is not a panic key.
      */}
      <p className="wavelyne-takeover-hint" data-testid="room-takeover-hint">
        {t('room.takeoverHint')}
      </p>
      <ul className="wavelyne-takeover-list">
        {tracks.map((track) => {
          const holder = holderOf(grants, track.id);
          const held = others.find((member) => member.id === holder);
          return (
            <li
              key={track.id}
              className="wavelyne-takeover-row"
              data-testid={`room-takeover-${track.id}`}
              data-held={holder === null ? undefined : 'yes'}
            >
              <span className="wavelyne-takeover-track">{track.name}</span>
              {holder === null ? (
                /*
                  ⚠ **One control per track, never a button per peer.** A
                  four-person room over two hundred tracks is eight hundred
                  buttons, and FR-013's project is exactly that size.
                  ⛔ TASK-437I: an action with options, so an icon that opens the
                  room's people as a menu (`role="menu"`), where a native select
                  sat — named for the track, its name its tooltip.
                */
                <IconMenu
                  glyph="handOver"
                  size="sm"
                  label={t('room.handTo', { track: track.name })}
                  testId={`room-takeover-pick-${track.id}`}
                  items={others.map((member) => ({
                    id: member.id,
                    label: displayName(member),
                    onSelect: () => {
                      void give(track.id, member.id);
                    },
                  }))}
                />
              ) : (
                <>
                  <span
                    className="wavelyne-takeover-dot"
                    style={{ background: peerColour(held?.colour ?? 1) }}
                    aria-hidden="true"
                  />
                  {/*
                    ⚠ **The holder may have gone between the roster and this
                    render**, in which case there is no member to name. ▶ The
                    grant is released by `onRoster` a tick later; until then the
                    row says *someone* rather than throwing.
                  */}
                  <span className="wavelyne-takeover-holder">
                    {held === undefined ? t('room.someone') : displayName(held)}
                  </span>
                  {/* ⚠ TASK-437I: a named icon, an arrow turning back. */}
                  <IconButton
                    glyph="undo"
                    size="sm"
                    label={t('room.takeBack')}
                    testId={`room-takeover-revoke-${track.id}`}
                    onClick={() => {
                      void takeBack(track.id);
                    }}
                  />
                </>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
