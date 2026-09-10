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

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { displayName, peerColour } from '../../lib/room/cursor';
import { barBeatAt } from '../../lib/bars';
import { useArrangement } from '../../state/arrangement';
import { refreshSchedule, startBattle, stopBattle, useKumite } from '../../state/kumite';

import type { Member } from '../../state/room';

/** ⚠ A new project's metre, for a view that has not loaded yet. */
const DEFAULT_METRE = [{ tick: 0, numerator: 4, denominator: 4 }];

/** ⚠ § F-01's battle: four rounds of eight bars. */
const BARS_PER_TURN = 8;
const ROUNDS = 4;

export function Kumite({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();
  const schedule = useKumite((state) => state.schedule);
  const problem = useKumite((state) => state.problem);
  // ⚠ The project's own metre, so a turn's bar numbers agree with the ruler
  // drawn over the same timeline. Defaults are what a new project opens in.
  const ppq = useArrangement((state) => state.view?.ppq ?? 960);
  const metre = useArrangement((state) => state.view?.timeSigMap ?? DEFAULT_METRE);

  // ⚠ Read once when the panel appears: Rust owns the schedule and every
  // command answers with the whole of it, so there is nothing to poll.
  useEffect(() => {
    void refreshSchedule();
  }, []);

  // ⛔ **A battle needs somebody to battle.** ▶ A Start button in a room of one
  // is a control that cannot succeed.
  if (members.length < 2) return null;

  const running = schedule.length > 0;

  return (
    <div className="wavelyne-kumite" data-testid="room-kumite">
      <h3 className="wavelyne-kumite-title">{t('room.kumite')}</h3>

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
            {schedule.map((turn) => {
              const holder = members.find((member) => member.id === turn.holder);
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
          <button
            type="button"
            className="wavelyne-button"
            data-testid="room-kumite-stop"
            onClick={() => {
              void stopBattle();
            }}
          >
            {t('room.kumiteStop')}
          </button>
        </>
      ) : (
        <>
          <p className="wavelyne-kumite-hint" data-testid="room-kumite-hint">
            {t('room.kumiteHint', { bars: BARS_PER_TURN, rounds: ROUNDS })}
          </p>
          <button
            type="button"
            className="wavelyne-button"
            data-testid="room-kumite-start"
            onClick={() => {
              // ⛔ **The roster order IS the turn order**, and it is fixed for
              // the whole battle — see `state/kumite.ts`. ⚠ Everybody in the
              // room, this machine included: the host battles too.
              void startBattle(
                members.map((member) => member.id),
                0,
                BARS_PER_TURN,
                ROUNDS,
              );
            }}
          >
            {t('room.kumiteStart')}
          </button>
        </>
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
