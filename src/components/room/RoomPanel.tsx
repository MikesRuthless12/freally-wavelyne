/**
 * ⛔⛔ **THE ROOM PANEL — TASK-101, and the first thing that ever drew in this
 * region.**
 *
 * ▶ `build-prompts-guide.md` § F-07: *"One producer copies a room code into
 * Discord. Everyone else pastes it in."*
 *
 * ⚠ **The region has existed since Phase 4 and returned `null`** — `room` was
 * the one `DetachableId` whose `contentFor` arm drew the region's own empty
 * state, *"which is honest"*. It is not empty any more.
 *
 * ## ⛔ The four prohibitions, and where each one lives on this screen
 *
 * § F-07 lists what this must never do. They are not a checklist somewhere
 * else — each is a line of this file:
 *
 * | *"Never show a code before gathering completes"* | there is no `code` to draw until `phase === 'ready'`; `state/room.ts` sets it in one place |
 * | *"Never present a code without **Treat this like a password**"* | rendered **beside the copy button**, not in a help page — see below |
 * | *"Never require the broker"* | nothing here knows what a broker is |
 * | *"Never spin forever on a failed connection"* | `phase: 'failed'` draws a sentence and the button comes back |
 *
 * ## ⛔⛔ WHY THE WARNING IS BESIDE THE BUTTON
 *
 * **A room code contains the host's public IP address.** That is not an
 * implementation detail that leaked — it is what a server-reflexive ICE
 * candidate *is*, and it is the price of having no server. A producer pasting
 * one into a public Discord is publishing their home address, and the moment
 * they need to know that is the moment their hand is on the copy button. A
 * warning on a documentation page is a warning nobody reads.
 *
 * ⚠ It is `room.password` in all eighteen catalogues, and the locale gate is
 * what keeps it in all eighteen.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { makeRoomCode, useRoom, STUN_SERVERS } from '../../state/room';

export function RoomPanel() {
  const { t } = useTranslation();
  const phase = useRoom((state) => state.phase);
  const code = useRoom((state) => state.code);
  const problem = useRoom((state) => state.problem);
  const refusal = useRoom((state) => state.refusal);
  const contacted = useRoom((state) => state.contacted);
  const [copied, setCopied] = useState(false);

  async function copy(): Promise<void> {
    if (code === null) return;
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
    } catch {
      // ⚠ **Not an error a producer needs to read** — the same judgement
      // `DeviceRecipe` makes. The code is on screen and selectable; a clipboard
      // the webview was not granted is a reason to select it by hand.
      setCopied(false);
    }
  }

  return (
    <div className="ronin-room" data-testid="room-panel">
      {phase === 'idle' ? (
        <button
          type="button"
          className="ronin-button"
          data-testid="room-make"
          onClick={() => {
            void makeRoomCode();
          }}
        >
          {t('room.make')}
        </button>
      ) : null}

      {/*
        ⛔ **"Preparing your code…" AND WHY** — § F-07 asks for both. Gathering
        takes one to three seconds, and a producer who is told only "preparing"
        assumes something is stuck; one who is told the code cannot be made
        until the network has finished answering waits happily.
      */}
      {phase === 'preparing' ? (
        <p className="ronin-room-status" data-testid="room-preparing" role="status">
          <strong>{t('room.preparing')}</strong> {t('room.preparingWhy')}
        </p>
      ) : null}

      {phase === 'ready' && code !== null ? (
        <>
          {/*
            ⛔⛔ **THE WARNING COMES FIRST, IN THE READING ORDER AND IN THE DOM.**
            A screen reader reaches it before the copy button, which is the same
            order a sighted producer's eye takes.
          */}
          <p className="ronin-room-warning" data-testid="room-password">
            {t('room.password')}
          </p>
          <output className="ronin-room-code" data-testid="room-code">
            {code}
          </output>
          <button
            type="button"
            className="ronin-button"
            data-testid="room-copy"
            onClick={() => {
              void copy();
            }}
          >
            {copied ? t('room.copied') : t('room.copy')}
          </button>
        </>
      ) : null}

      {/*
        ⛔ **A DIAGNOSIS, AND THE BUTTON COMES BACK.** § F-07: *"Never spin
        forever on a failed connection."* ⚠ A failure that left no way to try
        again would be a spinner with extra steps.
      */}
      {phase === 'failed' ? (
        <>
          <p className="ronin-room-problem" data-testid="room-problem" role="alert">
            {/*
              ⛔ **Two fields, two meanings** — see `RoomProblem`. One of our own
              three failures is a translated key built by template; a sentence
              from the sidecar is another process's prose and is drawn as it
              arrived. ⚠ The version of this that told them apart by checking for
              a `room.problem.` prefix put the literal key on screen the first
              time somebody added a fourth failure and forgot to translate it.
            */}
            {problem !== null ? t(`room.problem.${problem}`) : refusal}
          </p>
          <button
            type="button"
            className="ronin-button"
            data-testid="room-retry"
            onClick={() => {
              void makeRoomCode();
            }}
          >
            {t('room.retry')}
          </button>
        </>
      ) : null}

      {/*
        ⛔⛔ **WHICH SERVER WAS CONTACTED, ON SCREEN.**

        ▶ § F-07: *"which server was contacted is displayed in Settings. For a
        product that advertises offline, a silent network request is a broken
        promise."*

        ⚠ **Drawn here as well as in Settings, and that is deliberate.** Settings
        is where a producer goes to *change* it; this is where they are at the
        moment the request happened. ⚠ **Empty means nothing was contacted** —
        a machine with only host candidates reached no server at all, and saying
        so is the honest half of the same promise.
      */}
      {phase === 'ready' ? (
        <p className="ronin-room-contacted" data-testid="room-contacted">
          {contacted.length === 0
            ? t('room.contactedNone')
            : t('room.contacted', { servers: contacted.join(', ') })}
        </p>
      ) : null}

      {/* ⚠ What would be tried, so the list is visible before anything is asked. */}
      {phase === 'idle' ? (
        <p className="ronin-room-servers" data-testid="room-servers">
          {t('room.servers', { servers: STUN_SERVERS.join(', ') })}
        </p>
      ) : null}
    </div>
  );
}
