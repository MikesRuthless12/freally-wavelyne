/**
 * ⛔⛔ **THE ROOM PANEL — TASK-101 through TASK-107.**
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
 * | *"Never present a code without **Treat this like a password**"* | rendered **beside every copy button**, host side and joiner side |
 * | *"Never require the broker"* | nothing here knows what a broker is |
 * | *"Never spin forever on a failed connection"* | `phase: 'failed'` draws a named cause, and TASK-104's diagnosis beside it |
 *
 * ## ⛔⛔ WHY THE WARNING IS BESIDE THE BUTTON, AND BESIDE BOTH OF THEM
 *
 * **A room code contains the host's public IP address.** That is not an
 * implementation detail that leaked — it is what a server-reflexive ICE
 * candidate *is*, and it is the price of having no server. A producer pasting
 * one into a public Discord is publishing their home address, and the moment
 * they need to know that is the moment their hand is on the copy button.
 *
 * ⛔ **And an ANSWER code carries the joiner's address just as an offer carries
 * the host's.** ⚠ A warning shown only on the host's half would tell the person
 * who chose to open a room and not the person who merely joined one — which is
 * the wrong way round, because the joiner never decided to publish anything.
 *
 * ## ⚠ Handles are user-typed and unverified — TASK-105
 *
 * ⛔ **The roster never implies otherwise.** There is no account and no
 * signalling server, so there is nothing that could verify a name; a roster that
 * looked authoritative would be lying about the one thing this feature cannot
 * do. ▶ `room.unverified` says so, once, under the list.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { effectiveStun } from '../../lib/room/peer';
import { useCopyText } from '../controls/useCopyText';
import { ReportButton } from '../report/ReportButton';
import { usePreferences } from '../../state/preferences';
import {
  joinWithCode,
  leaveRoom,
  makeRoomCode,
  resetRoom,
  sendChat,
  takeAnswer,
  useRoom,
  wakeSidecar,
} from '../../state/room';
import { Needed } from './Needed';
import { Roster } from './Roster';
import { Chat } from './Chat';
import { SplitSheet } from './SplitSheet';
import { Kumite } from './Kumite';
import { Takeover } from './Takeover';
import { Tiles } from './Tiles';
import { Voice } from './Voice';

/**
 * ⛔ **A code and its warning, and they are one component so they cannot be
 * separated.** ⚠ Two call sites that each remembered to add the sentence would
 * be two chances to forget it; this way § F-07's second prohibition is
 * structural rather than remembered.
 */
function Copyable({ code, testId }: { readonly code: string; readonly testId: string }) {
  const { t } = useTranslation();
  const { copied, copy } = useCopyText();

  return (
    <>
      {/*
        ⛔⛔ **THE WARNING COMES FIRST, IN THE READING ORDER AND IN THE DOM.**
        A screen reader reaches it before the copy button, which is the same
        order a sighted producer's eye takes.
      */}
      <p className="wavelyne-room-warning" data-testid={`${testId}-password`}>
        {t('room.password')}
      </p>
      <output className="wavelyne-room-code" data-testid={testId}>
        {code}
      </output>
      <button
        type="button"
        className="wavelyne-button"
        data-testid={`${testId}-copy`}
        onClick={() => {
          copy(code);
        }}
      >
        {copied ? t('room.copied') : t('room.copy')}
      </button>
    </>
  );
}

export function RoomPanel() {
  const { t } = useTranslation();
  const phase = useRoom((state) => state.phase);
  const code = useRoom((state) => state.code);
  const answerCode = useRoom((state) => state.answerCode);
  const hosting = useRoom((state) => state.hosting);
  const problem = useRoom((state) => state.problem);
  const refusal = useRoom((state) => state.refusal);
  const contacted = useRoom((state) => state.contacted);
  const diagnosis = useRoom((state) => state.diagnosis);
  const members = useRoom((state) => state.members);

  // ⛔ **The same function `ice()` uses for the real connection.** ⚠ This used to
  // be its own copy of the rule, justified by *"a hook cannot be called from
  // here"* — but the rule is a pure function of the settings and never needed
  // one. Drift on this line is the product lying about what it will contact.
  const stun = effectiveStun(usePreferences((state) => state.collaboration));

  const [pasted, setPasted] = useState('');
  const [theirAnswer, setTheirAnswer] = useState('');
  const answerTaken = useRoom((state) => state.answerTaken);
  const waitingForProject = useRoom((state) => state.waitingForProject);
  const wanted = useRoom((state) => state.wanted);
  const takesExpected = useRoom((state) => state.takesExpected);
  const takesTaken = useRoom((state) => state.takesTaken);

  // ⚠ Emptied only when the answer was actually taken — see `answerTaken`.
  //
  // ⛔⛔ **AND FOR EVERY JOINER, NOT ONLY THE FIRST.** ▶ `answerTaken` goes true
  // on the first success and stays true for the rest of the room, so an effect
  // watching it alone fired once: joiner two's answer sat in the box under the
  // next code. ⚠ So it watches `code` too — a fresh code is made after every
  // success (and a refusal never makes one), and an answer is a reply to ONE
  // offer: once the code has changed, what is in the box can only be refused.
  useEffect(() => {
    setTheirAnswer('');
  }, [answerTaken, code]);

  // ⛔⛔ **WAKE THE SIDECAR AS THE PANEL OPENS.**
  //
  // ▶ `room_running` starts the room sidecar if it is not up. ⛔ It was
  // registered and called by nothing, so the process started at the moment a
  // producer pressed *Create a room* — putting the slowest step in the whole
  // room path inside the gesture rather than in the seconds they spend reading
  // the panel.
  //
  // ⚠ **The answer is not rendered.** A *sidecar down* light is alarming and
  // actionable by nobody; a real failure arrives as a refusal that says what
  // could not be done. See `wakeSidecar`.
  useEffect(() => {
    void wakeSidecar();
  }, []);

  const inRoom = members.length > 1;

  return (
    <div className="wavelyne-room" data-testid="room-panel">
      {/* ── Nothing has been asked for yet ─────────────────────────────── */}
      {phase === 'idle' ? (
        <>
          <button
            type="button"
            className="wavelyne-button"
            data-testid="room-make"
            onClick={() => {
              void makeRoomCode();
            }}
          >
            {t('room.make')}
          </button>

          {/*
            ⛔⛔ **AND THE OTHER HALF, WHICH TASK-101 DID NOT HAVE.** A panel
            that could only *create* a room is a feature exactly one person in
            any pair can use.
          */}
          <label className="wavelyne-field-label" htmlFor="room-join">
            {t('room.join')}
          </label>
          <textarea
            id="room-join"
            rows={2}
            spellCheck={false}
            className="wavelyne-room-paste"
            placeholder={t('room.joinPlaceholder')}
            value={pasted}
            data-testid="room-join"
            onChange={(event) => {
              setPasted(event.target.value);
            }}
          />
          <button
            type="button"
            className="wavelyne-button"
            disabled={pasted.trim() === ''}
            data-testid="room-join-go"
            onClick={() => {
              void joinWithCode(pasted);
            }}
          >
            {t('room.joinAction')}
          </button>

          {/*
            ⚠ **What would be tried, before anything is asked**, and it is the
            *effective* list rather than the shipped one — a producer who
            substituted their own STUN server in Settings must see theirs here,
            or this line is reassurance about something that is not happening.
          */}
          <p className="wavelyne-room-servers" data-testid="room-servers">
            {stun.length === 0
              ? t('room.contactedNone')
              : t('room.servers', { servers: stun.join(', ') })}
          </p>
        </>
      ) : null}

      {/*
        ⛔ **"Preparing your code…" AND WHY** — § F-07 asks for both. Gathering
        takes one to three seconds, and a producer who is told only "preparing"
        assumes something is stuck; one who is told the code cannot be made
        until the network has finished answering waits happily.
      */}
      {phase === 'preparing' ? (
        <p className="wavelyne-room-status" data-testid="room-preparing" role="status">
          <strong>{t('room.preparing')}</strong> {t('room.preparingWhy')}
        </p>
      ) : null}

      {/* ── The host's half: a code out, an answer back ──────────────────── */}
      {phase === 'ready' && hosting && code !== null ? (
        <>
          <Copyable code={code} testId="room-code" />
          <p className="wavelyne-room-status">{t('room.sendItOn')}</p>

          <label className="wavelyne-field-label" htmlFor="room-answer">
            {t('room.awaitAnswer')}
          </label>
          <textarea
            id="room-answer"
            rows={2}
            spellCheck={false}
            className="wavelyne-room-paste"
            placeholder={t('room.awaitAnswerPlaceholder')}
            value={theirAnswer}
            data-testid="room-answer"
            onChange={(event) => {
              setTheirAnswer(event.target.value);
            }}
          />
          <button
            type="button"
            className="wavelyne-button"
            disabled={theirAnswer.trim() === ''}
            data-testid="room-answer-go"
            onClick={() => {
              // ⛔ **The box is NOT cleared here.** ⚠ It used to be, and a
              // refusal then destroyed the producer's paste as well as saying
              // nothing — `takeAnswer` clears it itself, on success only.
              void takeAnswer(theirAnswer);
            }}
          >
            {t('room.awaitAnswerAction')}
          </button>

          {/*
            ⛔⛔ **A REFUSED ANSWER IS SAID HERE, WHERE THE PASTE WAS MADE.**
            ⚠ `takeAnswer`'s two refusals leave the phase at `ready`, and the
            only place `refusal` was drawn was inside the `failed` block below —
            so a host who pasted an answer with one character missing saw
            nothing change at all.
          */}
          {refusal !== null ? (
            <p className="wavelyne-room-problem" data-testid="room-answer-problem" role="alert">
              {refusal}
              {/* ⛔ "Report this" — only beside Wavelyne's own failure. */}
              <ReportButton message={refusal} />
            </p>
          ) : null}
        </>
      ) : null}

      {/* ── The joiner's half: their answer, to send back ────────────────── */}
      {phase === 'ready' && !hosting && answerCode !== null ? (
        <>
          <p className="wavelyne-room-status" data-testid="room-answer-ready">
            {t('room.answerReady')}
          </p>
          <Copyable code={answerCode} testId="room-answer-code" />
        </>
      ) : null}

      {/*
        ⛔ **A DIAGNOSIS, AND THE BUTTON COMES BACK.** § F-07: *"Never spin
        forever on a failed connection."* ⚠ A failure that left no way to try
        again would be a spinner with extra steps.
      */}
      {phase === 'failed' ? (
        <>
          <p className="wavelyne-room-problem" data-testid="room-problem" role="alert">
            {/*
              ⛔ **Two fields, two meanings** — see `RoomProblem`. One of our own
              failures is a translated key built by template; a sentence from the
              sidecar is another process's prose and is drawn as it arrived. ⚠ The
              version of this that told them apart by checking for a
              `room.problem.` prefix put the literal key on screen the first time
              somebody added a failure and forgot to translate it.
            */}
            {problem !== null ? t(`room.problem.${problem}`) : refusal}
            {/* ⛔ "Report this" — only the sidecar's words can be Wavelyne's
                own failure (a sidecar broken twice); a translated key is the
                page's own sentence, and gets nothing. */}
            <ReportButton message={problem !== null ? null : refusal} />
          </p>
          {/*
            ⛔⛔ **TRY AGAIN GOES BACK TO WHERE YOU WERE, NOT TO HOSTING.**
            ⚠ It always called `makeRoomCode`, so a **joiner** who mistyped a
            code pressed it and became a host: a code on screen, no join field
            anywhere — that only exists at `idle` — and no *Leave* button, which
            only appears once somebody is in the room. The panel could not be
            returned to a state where a room could be joined without restarting
            the application.
          */}
          <button
            type="button"
            className="wavelyne-button"
            data-testid="room-retry"
            onClick={() => {
              if (hosting) {
                void makeRoomCode();
              } else {
                resetRoom();
              }
            }}
          >
            {t('room.retry')}
          </button>
        </>
      ) : null}

      {/*
        ⛔⛔ **FR-C09: THE NAMED CAUSE — TASK-104.** ⚠ Drawn wherever it is
        known, not only on `failed`: a connection that gathered fine and then
        never opened is the symmetric-NAT case, and that happens while the panel
        still says *ready*. A producer staring at a code nobody could use is
        exactly the spinner this forbids.
      */}
      {diagnosis !== null ? (
        <p className="wavelyne-room-diagnosis" data-testid="room-diagnosis" role="status">
          {t(`room.cause.${diagnosis.cause}`)}
          {diagnosis.turnWouldHelp ? ` ${t('room.turnWouldHelp')}` : ''}
        </p>
      ) : null}

      {/*
        ⛔⛔ **THE WAY BACK, AND WITHOUT IT THE ONLY WAY OUT IS RESTARTING THE
        APPLICATION** — TASK-116.

        ⚠ **`resetRoom` had exactly ONE caller in the whole tree**: the `failed`
        block above. ▶ But the join textarea renders only at `idle`, and *Leave*
        renders only once somebody is actually in the room — so a producer who
        pressed *Create*, got a code, and then decided to join a friend's room
        instead was **stranded**: no join field, no Leave, and nothing that
        returns the panel to `idle`. The same is true of a joiner still waiting
        at `preparing`.

        ⛔ **Drawn only while nobody else is here.** Once a room has two members
        this would be a second, quieter *Leave* that skipped the teardown — and
        two buttons that half do the same thing is how a producer loses a
        session.
      */}
      {phase !== 'idle' && phase !== 'failed' && members.length <= 1 ? (
        <button
          type="button"
          className="wavelyne-button"
          data-testid="room-start-over"
          onClick={() => {
            // ⛔⛔ **`leaveRoom`, NOT `resetRoom`, AND THE DIFFERENCE IS A TRAP.**
            //
            // ⚠ `resetRoom` tidies the STORE. ▶ It does not clear the armed
            // 15-second connect timers, does not close the half-open
            // `RTCPeerConnection`s, and does not tell Rust the room is over. So
            // pressing this at `ready` left the attempt alive: thirteen seconds
            // later `awaitOpen` fired, found the channel still shut, and forced
            // the panel to `failed` with a diagnosis for the attempt the
            // producer had already cancelled — taking the join box away
            // mid-paste.
            //
            // ⛔ `leaveRoom` does all of it, and ends by calling `resetRoom`'s
            // work anyway.
            void leaveRoom();
          }}
        >
          {t('room.startOver')}
        </button>
      ) : null}

      {/* ⛔⛔ WHICH SERVER WAS CONTACTED, ON SCREEN — § F-07. */}
      {phase === 'ready' ? (
        <p className="wavelyne-room-contacted" data-testid="room-contacted">
          {contacted.length === 0
            ? t('room.contactedNone')
            : t('room.contacted', { servers: contacted.join(', ') })}
        </p>
      ) : null}

      {/*
        ⛔⛔ **A JOINER IS TOLD THEIR ARRANGEMENT IS ABOUT TO BE REPLACED** —
        TASK-106A. ⚠ Watching your own window change with no explanation is
        worse than waiting for it, and the transfer is a second or two.
      */}
      {waitingForProject ? (
        <p className="wavelyne-room-status" data-testid="room-waiting-project" role="status">
          {t('room.receivingProject')}
        </p>
      ) : null}

      {/* ── Who is here, and what they are saying ────────────────────────── */}
      {/*
        ⛔⛔ **WHAT THIS PROJECT NEEDS AND THIS MACHINE HAS NOT GOT** — TASK-106B.
        ⚠ A room sends the reference to a sample and never the sample, so this
        list is what stands between the rule and a producer staring at silent
        clips wondering what broke.
      */}
      <Needed wanted={wanted} />

      {/*
        ⛔⛔ **AND THE HALF THAT DOES TRAVEL** — TASK-106D. ⚠ Without this line
        the feature is invisible and reads as a bug: a clip that was silent
        starts playing a few seconds after joining, and the only thing on screen
        talking about missing audio is the list above, which says samples never
        cross. ▶ A take is not something to go and buy, and this is where it is
        accounted for instead.
        ⚠ **The number is rendered beside the sentence, not inside it** — the
        same reason `Needed` gives: a `{{count}}` puts all eighteen catalogues on
        i18next's plural rules for a number that reads fine on its own.
      */}
      {takesExpected > 0 ? (
        <section
          className="wavelyne-room-needed"
          data-testid="room-takes"
          data-state={takesTaken < takesExpected ? 'arriving' : 'here'}
          role="status"
        >
          <h3 className="wavelyne-room-needed-title">
            {takesTaken < takesExpected ? t('room.takesArriving') : t('room.takesArrived')}{' '}
            <span className="wavelyne-room-needed-count">{takesTaken}</span>
          </h3>
          <p className="wavelyne-room-needed-why">{t('room.takesWhy')}</p>
        </section>
      ) : null}

      {members.length > 0 ? <Roster members={members} /> : null}
      {inRoom ? (
        <>
          {/*
            ⛔⛔ **TASK-109 — the microphone.** ⚠ Inside `inRoom` on purpose:
            talking to nobody is not a feature, and a mic button over an empty
            roster is an open microphone with no listener.

            ⚠ `members.length - 1` is the number of OTHER people, which is what
            the budget is arithmetic over.
          */}
          <Voice peers={Math.max(0, members.length - 1)} />
          {/* ⛔ TASK-110 / TASK-111 — the faces and whoever is presenting.
              ⚠ Draws nothing at all until somebody turns something on. */}
          <Tiles members={members} />
          <Chat
            members={members}
            onSend={(text) => {
              void sendChat(text);
            }}
          />
          {/*
            ⛔ **TASK-115A — the caller `crates/wavelyne-ledger` never had.** It
            renders "not derived yet" until TASK-115 fills the derivation in;
            what is proven here is the path from the crate to the screen, red
            then green, before one line of arithmetic exists.
          */}
          {/*
            ⛔⛔ **TASK-112 — hand a track over, and take it back.** ⚠ Above the
            Split Sheet because it is the control a producer reaches for during
            a session; the sheet is what they read at the end of one.
          */}
          <Takeover members={members} />
          {/*
            ⛔⛔ **TASK-114 — the battle.** ⚠ Below Takeover because a handover is
            an everyday act and a battle is an occasion.
          */}
          <Kumite members={members} />
          <SplitSheet />
          <button
            type="button"
            className="wavelyne-button"
            data-testid="room-leave"
            onClick={() => {
              void leaveRoom();
            }}
          >
            {t('room.leave')}
          </button>
        </>
      ) : null}
    </div>
  );
}
