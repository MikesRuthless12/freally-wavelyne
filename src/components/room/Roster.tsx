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
import { useRoom } from '../../state/room';
import { mutePeer, useCapture } from '../../state/capture';
import { useTalking } from '../../lib/room/talking';
import { IconToggle } from '../kit/IconButton';

import type { LinkState } from '../../lib/room/peer';
import type { Member } from '../../state/room';

/**
 * ⛔ **A record, not a template literal.** A fourth link state must be a
 * compile error here, not a raw key drawn into somebody's roster — the rule
 * `SCALE_KEYS` and `CHAPTER_KEYS` both follow, for the same reason.
 */
const LINK_KEYS: Record<LinkState, string> = {
  open: 'room.link.open',
  wobbling: 'room.link.wobbling',
  down: 'room.link.down',
};

export function Roster({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();
  // ⚠ What each peer is actually sending, so the mute dot is drawn only beside
  // somebody who can be silenced. A control over a peer with no voice would be
  // a button that does nothing, which is worse than no button.
  const media = useRoom((state) => state.media);
  const muted = useCapture((state) => state.muted);
  // ⛔ TASK-1343 (4): who is talking, measured here from what this machine receives.
  const talking = useTalking((state) => state.talking);

  return (
    <div className="wavelyne-roster" data-testid="room-roster">
      {/*
        ⚠ **The count is a number beside a label, not a plural key.** Every
        catalogue in this project carries only `_one` and `_other`, and Russian,
        Polish, Ukrainian and Arabic all need a *few* form that i18next would
        then fail to find — rendering the raw key in the middle of the roster.
        ▶ A label and a digit is correct in all eighteen and needs no rule.
      */}
      <h3 className="wavelyne-kit-eng">
        {t('room.members')} <span className="wavelyne-roster-count">{members.length}</span>
      </h3>
      <ul className="wavelyne-roster-list">
        {members.map((member, index) => (
          <li
            key={member.id}
            className="wavelyne-roster-row"
            data-testid={`room-member-${member.id}`}
          >
            <span
              className="wavelyne-roster-dot"
              data-peer={member.colour}
              style={{ background: peerColour(member.colour) }}
              // ⚠ The dot is decoration; the name beside it is the information.
              // Marking it `aria-hidden` stops a screen reader announcing an
              // empty element between every two names.
              aria-hidden="true"
            />
            <span className="wavelyne-roster-name">{displayName(member)}</span>
            {/* ⚠ Index 0 is always this machine — see `withColours`. */}
            {index === 0 ? <span className="wavelyne-roster-you">{t('room.you')}</span> : null}
            {/*
              ⛔⛔ **WHAT THEIR LINK IS DOING** — Open / Wobbling / Down.

              ▶ Owner's instruction: *build the REPORTING, not a re-dial.* Before
              this, nothing in the product listened to any ICE state at all, so a
              producer whose collaborator's network died went on seeing them here
              — with a frozen cursor — for the rest of the session.

              ⛔ **A WORD, not only a colour.** Part D: never colour or shape
              alone. ⚠ And only for a link that is not open: a row that announced
              *"Open"* beside every healthy peer would make the one word that
              matters harder to see, not easier.

              ⚠ Index 0 is this machine, which has no connection to itself.
            */}
            {/* ⛔ TASK-1343 (4): a voice seen as well as heard — a WORD beside the name, never
                colour alone; never against this machine (index 0), whose own voice is its meter. */}
            {index > 0 && talking.has(member.id) ? (
              <span className="wavelyne-roster-talking" data-testid={`room-talking-${member.id}`}>
                {t('room.isTalking')}
              </span>
            ) : null}
            {index > 0 && member.link !== 'open' ? (
              <span
                className="wavelyne-roster-link"
                data-link={member.link}
                data-testid={`room-link-${member.id}`}
              >
                {t(LINK_KEYS[member.link])}
              </span>
            ) : null}
            {/*
              ⛔⛔ **SILENCE ONE PERSON — TASK-109, and it is a LOCAL act.**

              ⚠ **Nothing is sent.** It sets `enabled = false` on the track this
              machine received, which stops their audio here and tells them
              nothing. ▶ A "you have been muted" message would be a different
              feature with different consent, and § F-07 does not ask for one.

              ⚠ Drawn only when there is a voice to silence: index 0 is this
              machine, and a peer sending nothing has no track to disable.

              ⛔ TASK-437I: on or off, so an icon toggle — *Silence*, pressed while
              they are silenced (the LED pip lit), a flat wave its face.
            */}
            {index > 0 && media.get(member.id)?.voice != null ? (
              <IconToggle
                glyph="silence"
                size="sm"
                label={t('room.mutePeer')}
                on={muted.has(member.id)}
                testId={`room-mute-${member.id}`}
                onChange={(silence) => {
                  mutePeer(media.get(member.id)?.voice ?? null, member.id, silence);
                }}
              />
            ) : null}
          </li>
        ))}
      </ul>
      {/*
        ⛔⛔ **THE SENTENCE THAT KEEPS THIS HONEST.** ▶ TASK-105: *"the UI never
        implies otherwise."*
      */}
      <p className="wavelyne-roster-unverified" data-testid="room-unverified">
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
      className="wavelyne-peer-cursor"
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
      <span className="wavelyne-peer-cursor-name">{name}</span>
    </div>
  );
}
