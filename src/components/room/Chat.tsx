/**
 * ⛔⛔ **TEXT CHAT — TASK-107.**
 *
 * ▶ **Roadmap TASK-107:** *"History for the session, survives a reconnect within
 * it, and is stored nowhere afterwards unless the user exports it."*
 *
 * ## ⛔ Three claims, and where each one is actually kept
 *
 * | *"History for the session"* | `useRoom`'s `chat`, which is module state and outlives every re-render |
 * | *"Survives a reconnect within it"* | ⛔ the log is **not** owned by a connection. `Room.forget` drops a peer and touches nothing here, so a channel that closes and reopens leaves the history where it was |
 * | *"Stored nowhere afterwards"* | ⛔⛔ **nothing writes it to disk.** Not `localStorage`, not the preferences document, not the project file — and `leaveRoom` sets the store back to `EMPTY` |
 *
 * ⚠ **That last one is a property of what this file does NOT do**, which is the
 * hardest kind to keep: every other panel in Wavelyne persists something, so the
 * natural thing to reach for here is the thing the task forbids. ▶ It is written
 * down so that adding persistence has to be a decision rather than a reflex.
 *
 * ## ⛔ Colours come from the member, never from this list
 *
 * ⚠ A line's colour is looked up by peer id against the roster and drawn through
 * `peerColour` — TASK-105's *"identical in every surface"*. ▶ Colouring by
 * position in the chat log would give the same person a different colour after
 * somebody left.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useRoom } from '../../state/room';
import type { Member } from '../../state/room';
import { displayName, peerColour } from '../../lib/room/cursor';
import { IconButton } from '../kit/IconButton';

/**
 * ⛔ **The longest message this will send.**
 *
 * ⚠ Bounded here as well as in the relay, and for a different reason: the
 * sidecar's `MAX_BODY_BYTES` protects this machine from *somebody else's*
 * message, and this protects the room from a paste of a whole file.
 */
export const MAX_CHAT_CHARS = 2_000;

export function Chat({
  members,
  onSend,
}: {
  readonly members: readonly Member[];
  readonly onSend: (text: string) => void;
}) {
  const { t } = useTranslation();
  const lines = useRoom((state) => state.chat);
  const [draft, setDraft] = useState('');
  const foot = useRef<HTMLLIElement>(null);

  // ⚠ **Scrolled on new lines only.** A log that scrolled on every render would
  // fight a producer who had scrolled up to read something.
  useEffect(() => {
    foot.current?.scrollIntoView({ block: 'end' });
  }, [lines.length]);

  const send = () => {
    const text = draft.trim();
    if (text === '') return;
    setDraft('');
    onSend(text);
  };

  return (
    <div className="wavelyne-chat" data-testid="room-chat">
      <ul className="wavelyne-chat-log">
        {lines.map((line, index) => {
          const who = members.find((member) => member.id === line.from);
          return (
            <li
              // ⚠ **Index in the key, and it is correct here**: this log is
              // append-only and nothing is ever removed or reordered, so an
              // index is stable for the life of a line. Two identical messages
              // a second apart would otherwise collide on any content key.
              key={`${line.at}-${index}`}
              className="wavelyne-chat-line"
              data-testid="room-chat-line"
            >
              <span
                className="wavelyne-chat-who"
                style={who === undefined ? undefined : { color: peerColour(who.colour) }}
              >
                {/*
                  ⛔ **`displayName`, the same function the roster and the cursor
                  use.** ⚠ This was its own expression with its own fallback, so
                  a peer who typed no name read as `0000` in the roster and
                  *Unnamed* in chat — two labels for one person, which is the
                  exact thing `lib/room/cursor.ts` exists to prevent. `unnamed`
                  is kept for the one case that is genuinely different: a line
                  from somebody who has since left the room.
                */}
                {who === undefined ? t('room.unnamed') : displayName(who)}
              </span>
              {/*
                ⚠ **Rendered as text, never as markup.** React escapes it, and
                that is the whole defence: a chat line is a stranger's string and
                the one thing it must never become is part of this document.
              */}
              <span className="wavelyne-chat-text">{line.text}</span>
            </li>
          );
        })}
        {/*
          ⛔ **An `<li>`, because a `<ul>` holds only items.** It was a bare
          `<div>` — invalid DOM, and a screen reader counted an extra, empty
          line. ⚠ Still INSIDE the list: the list is the scroll container, and a
          sentinel outside it could not bring its last line into view.
          `aria-hidden` keeps it out of the count.
        */}
        <li ref={foot} aria-hidden="true" className="wavelyne-chat-foot" />
      </ul>

      <div className="wavelyne-chat-entry">
        <label className="wavelyne-visually-hidden" htmlFor="room-chat-input">
          {t('room.chatPlaceholder')}
        </label>
        <input
          id="room-chat-input"
          type="text"
          maxLength={MAX_CHAT_CHARS}
          value={draft}
          placeholder={t('room.chatPlaceholder')}
          data-testid="room-chat-input"
          onChange={(event) => {
            setDraft(event.target.value);
          }}
          onKeyDown={(event) => {
            // ⚠ **Enter sends, and the event is stopped.** Wavelyne binds bare keys
            // to the transport — space is play — and a chat box that let its
            // keys through would start playback while somebody typed.
            if (event.key === 'Enter') {
              event.preventDefault();
              send();
            }
            event.stopPropagation();
          }}
        />
        {/* ⚠ TASK-437I: a named icon, not a long key — Enter sends as well. */}
        <IconButton
          glyph="send"
          size="sm"
          label={t('room.chatSend')}
          disabled={draft.trim() === ''}
          testId="room-chat-send"
          onClick={send}
        />
      </div>

      {/* ⛔ TASK-107's third claim, said where somebody typing can read it. */}
      <p className="wavelyne-chat-note" data-testid="room-chat-note">
        {t('room.chatNotStored')}
      </p>
    </div>
  );
}
