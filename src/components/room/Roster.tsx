/**
 * ⛔⛔ **WHO IS IN THE ROOM — TASK-105.**
 *
 * ▶ **Roadmap TASK-105:** *"Handles are user-typed and unverified, and the UI
 * never implies otherwise. ⛔ A peer's colour (`--peer-1..4`) is **identical in
 * every surface** — cursor, camera ring, chat, Split Sheet row, Kumite
 * indicator."*
 *
 * ## ⛔⛔ ONE PLACE DECIDES A PEER'S COLOUR, AND IT IS NOT THIS FILE
 *
 * ⚠ **The number comes with the member**, assigned once in `state/room.ts` by
 * arrival order. ▶ That is the whole of *"identical in every surface"*: every
 * surface reads `member.colour` and writes `var(--peer-N)`, so there is no
 * second mapping that could disagree. A component that worked its own colour
 * out from an index into its own list would be right until two lists were
 * filtered differently — and a peer whose cursor and chat row are different
 * colours is worse than no colour at all.
 *
 * ⛔ `peerColour` in `lib/room/cursor.ts` is the only function that turns a
 * number into a custom property, and every surface in Phase 9 and 9.5 calls it.
 *
 * ## ⚠ "Unverified" is said, not implied
 *
 * There is no account and no signalling server, so there is nothing that could
 * check a name. ⛔ A roster drawn like a contact list would be claiming
 * otherwise, so the list carries one sentence saying what it is.
 */

import { useTranslation } from 'react-i18next';

import { displayName, peerColour } from '../../lib/room/cursor';
import type { Member } from '../../state/room';

export function Roster({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();

  return (
    <div className="ronin-roster" data-testid="room-roster">
      {/*
        ⚠ **The count is a number beside a label, not a plural key.** Every
        catalogue in this project carries only `_one` and `_other`, and Russian,
        Polish, Ukrainian and Arabic all need a *few* form that i18next would
        then fail to find — rendering the raw key in the middle of the roster.
        ▶ A label and a digit is correct in all eighteen and needs no rule.
      */}
      <h3 className="ronin-roster-title">
        {t('room.members')} <span className="ronin-roster-count">{members.length}</span>
      </h3>
      <ul className="ronin-roster-list">
        {members.map((member, index) => (
          <li key={member.id} className="ronin-roster-row" data-testid={`room-member-${member.id}`}>
            <span
              className="ronin-roster-dot"
              data-peer={member.colour}
              style={{ background: peerColour(member.colour) }}
              // ⚠ The dot is decoration; the name beside it is the information.
              // Marking it `aria-hidden` stops a screen reader announcing an
              // empty element between every two names.
              aria-hidden="true"
            />
            <span className="ronin-roster-name">{displayName(member)}</span>
            {/* ⚠ Index 0 is always this machine — see `withColours`. */}
            {index === 0 ? <span className="ronin-roster-you">{t('room.you')}</span> : null}
          </li>
        ))}
      </ul>
      {/*
        ⛔⛔ **THE SENTENCE THAT KEEPS THIS HONEST.** ▶ TASK-105: *"the UI never
        implies otherwise."*
      */}
      <p className="ronin-roster-unverified" data-testid="room-unverified">
        {t('room.unverified')}
      </p>
    </div>
  );
}

/**
 * ⛔ **Somebody else's cursor, in their colour** — TASK-105.
 *
 * ⚠ **`--peer-N` again, through [`peerColour`]**, so a cursor and its owner's
 * chat row cannot drift apart. ▶ The position is in the caller's own
 * coordinates; this component knows only how to draw one.
 *
 * ⚠ **`pointer-events: none` is not optional.** A cursor drawn over the
 * arrangement that could be clicked would make a collaborator's pointer steal
 * this producer's own — the surface it decorates has to stay usable.
 */
export function PeerCursor({
  member,
  x,
  y,
}: {
  readonly member: Member;
  readonly x: number;
  readonly y: number;
}) {
  const name = displayName(member);

  return (
    <div
      className="ronin-peer-cursor"
      data-testid={`peer-cursor-${member.id}`}
      style={{
        // ⛔⛔ **`left`/`top`, NOT `insetInlineStart`.** ⚠ `x` came from
        // `clientX - box.left`, which is a **physical** coordinate. Under
        // `dir="rtl"` a logical property resolves to `right`, so in Arabic every
        // peer's pointer drew mirrored — left edge for right edge — across the
        // whole timeline. ▶ Exactly the defect `ClipMenu.tsx` already carries a
        // note about, made a second time.
        left: `${x}px`,
        top: `${y}px`,
        color: peerColour(member.colour),
        pointerEvents: 'none',
      }}
      aria-hidden="true"
    >
      <svg width="12" height="18" viewBox="0 0 12 18" focusable="false">
        <path d="M0 0 L0 14 L3.5 10.5 L6 17 L8.5 16 L6 9.5 L11 9.5 Z" fill="currentColor" />
      </svg>
      <span className="ronin-peer-cursor-name">{name}</span>
    </div>
  );
}
