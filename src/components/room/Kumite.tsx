/**
 * ⛔⛔ **KUMITE — THE BATTLE PANEL** — TASK-114, § F-01.
 *
 * # ⛔⛔ THE COUNTDOWN IS A NUMBER, NOT A RULE
 *
 * ⚠ The clock below gates nothing. Every turn owns a **disjoint stretch of the
 * timeline**, fixed when the battle starts, and that is what `Sync::admit`
 * enforces — see `state/kumite.ts`'s header for why a wall clock cannot be the
 * boundary without diverging two projects silently.
 *
 * ⛔ **So the panel says so, on screen.** ▶ A producer who believed the
 * countdown was the rule would read a refused write as a bug and a permitted
 * one as a cheat; the sentence beside the clock is what makes the model legible.
 *
 * # ⚠ WHAT A BATTLE DOES NOT GATE, ALSO SAID ON SCREEN
 *
 * ⛔ Bar windows cover **clip placement**. Patterns, tracks, automation, CC and
 * drum lanes are parameter-grained and span the whole timeline by construction —
 * they stay under last-writer-wins and Takeover. ▶ That is a real limit and a
 * producer will notice it, so it is written down rather than discovered.
 */

import { useTranslation } from 'react-i18next';

import { displayName, peerColour } from '../../lib/room/cursor';
import { barBeatAt } from '../../lib/bars';
import { projectChanged, useArrangement } from '../../state/arrangement';
import { startBattle, stopBattle, useKumite, whenBattleAnswers } from '../../state/kumite';
import { useRoom } from '../../state/room';

import type { Member } from '../../state/room';
import { IconButton } from '../kit/IconButton';

// ⚠ A battle command answers with the whole seam, like every other edit —
// `state/kumite.ts` cannot import the seam, so the landing is handed to it here.
// ⛔ **Through `projectChanged`, like every other edit** (`/code-review`,
// 2026-10-28): a battle command is an operation on the project, and a bare
// `absorb` fetched no clip window and told no open editor that it had moved.
whenBattleAnswers((state) => {
  void projectChanged(state);
});

/** ⚠ A new project's metre, for a view that has not loaded yet. */
const DEFAULT_METRE = [{ tick: 0, numerator: 4, denominator: 4 }];

/** ⚠ § F-01's battle: four rounds of eight bars. */
const BARS_PER_TURN = 8;
const ROUNDS = 4;

export function Kumite({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();
  // ⛔⛔ **THE ROOM'S ONE BATTLE, FROM THE PROJECT** — CRB5, RC review of
  // 2026-09-24. ▶ This drew the schedule `kumite_start` answered on the machine
  // that pressed Start, which was the only machine with a battle at all. ⚠ The
  // battle is an operation now, and every window reads it off the arrangement
  // view the seam already delivers — the same seats on every machine.
  const battle = useArrangement((state) => state.view?.battle);
  const problem = useKumite((state) => state.problem);
  const me = useRoom((state) => state.me);
  const myAuthor = useRoom((state) => state.myAuthor);
  const authors = useRoom((state) => state.authors);
  // ⚠ The project's own metre, so a turn's bar numbers agree with the ruler
  // drawn over the same timeline. Defaults are what a new project opens in.
  const ppq = useArrangement((state) => state.view?.ppq ?? 960);
  const metre = useArrangement((state) => state.view?.timeSigMap ?? DEFAULT_METRE);

  // ⛔ **A battle needs somebody to battle.** ▶ A Start button in a room of one
  // is a control that cannot succeed.
  if (members.length < 2) return null;

  const seats = battle?.seats ?? [];
  const running = seats.length > 0;
  // ⛔⛔ **Anybody may end a battle** (RC review, 2026-09-25). It used to be the
  // host only, and a host who closed the window left a battle nobody could end —
  // every other producer's bars fenced for good. Ending one only LIFTS
  // restrictions, so the model accepts it from anyone and every producer is
  // offered the button.

  /**
   * ⚠ **A seat names an AUTHOR; the roster knows CHANNELS.** This producer's
   * own seat is theirs by `myAuthor`; everybody else's by the introduction Rust
   * accepted. ⛔ Never a guess: an author with no channel here is "someone".
   */
  const holderOf = (author: string): Member | undefined => {
    const channel = author === myAuthor ? me : authors.get(author);
    return channel === null || channel === undefined
      ? undefined
      : members.find((member) => member.id === channel);
  };

  return (
    <div className="wavelyne-kumite" data-testid="room-kumite">
      {/* ⛔ TASK-437I: the title, and the battle's one act beside it as a named
          icon — start one, or end the one running. */}
      <div className="wavelyne-room-sectionhead">
        <h3 className="wavelyne-kit-eng">{t('room.kumite')}</h3>
        {running ? (
          <IconButton
            glyph="cancel"
            size="sm"
            label={t('room.kumiteStop')}
            testId="room-kumite-stop"
            onClick={() => {
              void stopBattle();
            }}
          />
        ) : (
          <IconButton
            glyph="battle"
            size="sm"
            label={t('room.kumiteStart')}
            testId="room-kumite-start"
            onClick={() => {
              // ⛔ **The roster order IS the turn order**, and it is fixed for
              // the whole battle — see `state/kumite.ts`. ⚠ Everybody in the
              // room, this machine included: the host battles too. `me` is how
              // Rust knows which channel is this producer.
              if (me === null) return;
              void startBattle(
                members.map((member) => member.id),
                me,
                0,
                BARS_PER_TURN,
                ROUNDS,
              );
            }}
          />
        )}
      </div>

      {running ? (
        <>
          {/*
            ⛔⛔ **THE SENTENCE THAT KEEPS THE MODEL HONEST.** ▶ Without it a
            producer reads a refused write as a bug. ⚠ It says what is enforced
            (the bars) and what is not (the clock), which is the whole design in
            one line.
          */}
          <p className="wavelyne-kumite-rule" data-testid="room-kumite-rule">
            {t('room.kumiteRule')}
          </p>
          <ol className="wavelyne-kumite-list">
            {seats.map((turn) => {
              const holder = holderOf(turn.holder);
              return (
                <li
                  key={String(turn.index)}
                  className="wavelyne-kumite-turn"
                  data-testid={`room-kumite-turn-${turn.index}`}
                >
                  <span
                    className="wavelyne-kumite-dot"
                    style={{ background: peerColour(holder?.colour ?? 1) }}
                    aria-hidden="true"
                  />
                  <span className="wavelyne-kumite-who">
                    {holder === undefined ? t('room.someone') : displayName(holder)}
                  </span>
                  {/*
                    ⚠ **Bars, not ticks, and computed here rather than sent.**
                    Rust holds ticks because a bar is not a fixed number of them
                    — the metre can change anywhere — and the windows were fixed
                    at Start. ▶ This is a label; `barOf` is not a permission.
                  */}
                  <span className="wavelyne-kumite-bars">
                    {t('room.kumiteBars', {
                      from: barBeatAt(Number(turn.fromTick), ppq, metre).bar,
                      // ⚠ One tick back: `toTick` is exclusive, so the window
                      // `[0, 3840)` ends in bar 1, not at the start of bar 2.
                      to: barBeatAt(Math.max(0, Number(turn.toTick) - 1), ppq, metre).bar,
                    })}
                  </span>
                </li>
              );
            })}
          </ol>
        </>
      ) : (
        <p className="wavelyne-kumite-hint" data-testid="room-kumite-hint">
          {t('room.kumiteHint', { bars: BARS_PER_TURN, rounds: ROUNDS })}
        </p>
      )}

      {problem === null ? null : (
        <p className="wavelyne-kumite-problem" data-testid="room-kumite-problem" role="status">
          {problem}
        </p>
      )}
    </div>
  );
}

/*
 * ⚠ **THE BAR NUMBERS COME FROM `lib/bars.ts`, NOT FROM 4 × 960.**
 *
 * ▶ A first pass wrote `Math.floor(tick / (4 * 960)) + 1` with a comment
 * admitting it assumed 4/4 at the default PPQ. ⛔ `bars.ts` already owns this
 * arithmetic — `barBeatAt` walks the project's own metre map, and `Ruler.tsx`
 * draws the ruler from it. ⚠ A label that disagreed with the ruler **drawn
 * directly above the same timeline** is worse than no label, and both inputs are
 * on the arrangement view this panel already reads.
 *
 * ⚠ The windows Rust enforces are in ticks and were fixed when the battle
 * started — see `crates/wavelyne-project/src/kumite.rs` on why they must never be
 * recomputed from a metre that can change. This is display, and only display.
 */
