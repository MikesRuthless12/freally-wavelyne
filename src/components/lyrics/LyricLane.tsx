/**
 * ⛔⛔ **THE LYRIC LANE** — TASK-118, FR-025, § F-14.
 *
 * ```
 * ┌────────────┬──────────────────────────────────────────────┐
 * │  (corner)  │  Ruler                                        │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  (corner)  │  ▓▓ line ▓▓   ▓▓ line ▓▓      ← blocks, by tick│
 * │            │  Ver·ses here                 ← the prompter   │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  headers   │  Timeline canvas                              │
 * └────────────┴──────────────────────────────────────────────┘
 * ```
 *
 * # ⛔⛔ THE TICK SOURCE IS THE PLAYHEAD'S OWN
 *
 * § F-14: *"Never let the prompter lag the transport. It is driven by the same
 * tick source as the playhead, never by a timer."* So this subscribes to
 * `onSnapshot` in `state/meters.ts` — the **binary meter snapshot**, read on the
 * frame loop over a custom URI scheme, which is where `Timeline`, `Ruler` and
 * `Readout` all get the playhead from. ⛔ **There is no `setInterval`, no
 * `setTimeout`, no `Date.now()` and no interpolation anywhere in this file**, and
 * `lyricsync.test.tsx` installs fake timers and never advances them so a version
 * that grew one cannot pass.
 *
 * # ⛔ It must not re-render React sixty times a second
 *
 * `meters.ts:271` records what that cost the arrangement: two hundred `Row`
 * objects rebuilt twelve thousand times a second and both canvases
 * re-registering their frame loops. So the subscriber computes two **numbers** —
 * which line, which syllable — and writes them through `setState` only when they
 * actually change. A stopped transport costs nothing; a rolling one costs one
 * render per syllable, which is exactly what a moving highlight is worth.
 *
 * # ⛔ The highlight is computed, never stored
 *
 * `LyricView` carries no `activeSyllable` and never will — Build Philosophy § 5.
 * The rule here is the same one `ronin_project::lyrics::line_at` and
 * `syllable_at` hold: a line covers `[startTick, endTick)`, and a syllable is lit
 * from its own tick until the next one's. Two rules would disagree at exactly the
 * boundaries a vocalist is watching.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { LyricLine } from '../../bindings/LyricLine';
import { SUBTICKS_PER_TICK, locateTick } from '../../state/arrangement';
import {
  dismissLyricProblem,
  editLyrics,
  importLyrics,
  refreshLyrics,
  useLyrics,
} from '../../state/lyrics';
import { onSnapshot } from '../../state/meters';
import { useArrangement, useMixer } from '../../state/seam';
import { tickToX } from '../arrangement/layout';

/**
 * How long a line added by hand is, in ticks.
 *
 * ⚠ One bar of 4/4 at 960 PPQ. It only decides where the drag starts — the
 * producer moves the block — and a line that appeared with no length would be one
 * that `line_at` can never find, because a line's span is half-open.
 */
const NEW_LINE_TICKS = 3840;

/**
 * ⛔ **Which line and which syllable are lit at a tick.**
 *
 * ⛔ **The same arithmetic `ronin_project::lyrics` holds**, and it is written
 * out here rather than round-tripped because the answer is needed on the frame
 * the playhead moved — an `invoke` per frame is exactly the shape `prd.md` § 2.4
 * names as the mistake the meter path exists to avoid. ⚠ `lyrics_sync.rs` gates
 * the Rust side against a swept range of ticks, and `lyricsync.test.tsx` gates
 * this one against the rendered highlight; neither re-implements the other's
 * check, they both assert the bracketing property.
 */
function litAt(lines: LyricLine[], tick: number): { line: number; syllable: number } {
  let line = -1;
  for (let index = 0; index < lines.length; index += 1) {
    const found = lines[index];
    if (found !== undefined && tick >= found.startTick && tick < found.endTick) {
      line = index;
      break;
    }
  }
  if (line < 0) return { line: -1, syllable: -1 };
  const syllables = lines[line]?.syllables ?? [];
  let syllable = -1;
  for (let index = 0; index < syllables.length; index += 1) {
    // ⛔ `<=`, not `<`. A syllable is lit from the tick it is sung on, and every
    // boundary a `.lrc` produces is an exact one.
    if ((syllables[index]?.tick ?? 0) <= tick) syllable = index;
    else break;
  }
  return { line, syllable };
}

export function LyricLane() {
  const { t } = useTranslation();
  const view = useLyrics((state) => state.view);
  const problem = useLyrics((state) => state.problem);
  const selected = useMixer((state) => state.selected);
  // ⚠ Re-read when the clips change, so a landed take — which stamps its own
  // `lyricSnapshot` — updates the count without a second gesture. The same
  // pattern `ShadowTakes` uses.
  const clips = useArrangement((state) => state.clips);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);

  const [line, setLine] = useState(-1);
  const [syllable, setSyllable] = useState(-1);
  const [editing, setEditing] = useState<number | null>(null);
  /** Whether *Remove these lyrics* has been asked once. See the button. */
  const [confirming, setConfirming] = useState(false);
  /** ⚠ The lines the frame callback reads, without re-subscribing per render. */
  const lines = useRef<LyricLine[]>([]);
  lines.current = view?.lyrics?.lines ?? [];

  useEffect(() => {
    void refreshLyrics(selected);
  }, [selected, clips]);

  useEffect(() => {
    // ⛔⛔ **THE ONE SUBSCRIPTION, AND IT IS THE PLAYHEAD'S.** `onSnapshot` also
    // holds the poller open for as long as this lane is mounted — it is
    // reference-counted, so the arrangement and this asking for it is one loop.
    return onSnapshot((snapshot) => {
      const tick = snapshot.transport.position / SUBTICKS_PER_TICK;
      const lit = litAt(lines.current, tick);
      // ⚠ **Primitives, and React bails out when they are equal.** Selecting the
      // reading object instead would re-render sixty times a second with the
      // transport stopped, because `decodeSnapshot` builds a fresh `transport`
      // on every read and `Object.is` never matches.
      setLine(lit.line);
      setSyllable(lit.syllable);
    });
  }, []);

  if (view === null) {
    return (
      <div className="ronin-lyric-lane" data-testid="lyric-lane">
        <p className="ronin-lyric-empty" data-testid="lyric-empty">
          {t('lyrics.noTrack')}
        </p>
      </div>
    );
  }

  const sheet = view.lyrics;
  const drawn = sheet?.lines ?? [];
  const current = line >= 0 ? drawn[line] : undefined;

  /**
   * Moves one line along the timeline by a whole bar.
   *
   * ⛔ **One `MoveLine`, so it is one operation and one press of undo** — and the
   * seam moves the syllables with it, or `Project::check` would refuse a
   * highlight that had fallen outside its own line.
   */
  const nudge = async (index: number, by: number): Promise<void> => {
    const line = drawn[index];
    if (line === undefined) return;
    const start = Math.max(0, line.startTick + by);
    await editLyrics(view.track, {
      kind: 'moveLine',
      line: index,
      startTick: start,
      endTick: start + (line.endTick - line.startTick),
    });
    // ⚠ The sheet is re-sorted by the seam, so the index a moved line now sits
    // at is not the one that was pressed. Clearing the selection is honest;
    // guessing would put the text field over somebody else's words.
    setEditing(null);
  };

  /**
   * ⛔ **Where the prompter is pointed** — § F-14's punch auto-advance.
   *
   * *"Arming a punch range scrolls the prompter to that range's first line and
   * holds it until the punch begins."* ⚠ It moves the **focus**, never the
   * highlight: the words a producer is about to sing are shown early, and
   * nothing is lit until the playhead is actually on them. A highlight that ran
   * ahead would be the prompter lying about where the song is.
   */
  const punch = view.punch;
  const waiting = punch !== null && (current === undefined || current.startTick < punch.fromTick);
  const focused = waiting ? drawn.findIndex((entry) => entry.endTick > punch.fromTick) : line;
  const shown = focused >= 0 ? drawn[focused] : undefined;

  return (
    <div className="ronin-lyric-lane" data-testid="lyric-lane">
      <div className="ronin-lyric-blocks">
        {drawn.map((entry, index) => {
          const left = tickToX(entry.startTick, scrollTicks, pixelsPerTick);
          const width = Math.max(2, (entry.endTick - entry.startTick) * pixelsPerTick);
          if (left + width < 0 || left > 4096) return null;
          return (
            <button
              key={`${entry.startTick}-${index}`}
              type="button"
              className="ronin-lyric-block"
              aria-current={index === line}
              style={{ insetInlineStart: `${left}px`, width: `${width}px` }}
              title={entry.text}
              aria-label={entry.text}
              data-testid={index === line ? 'lyric-block-current' : `lyric-block-${index}`}
              onClick={() => {
                setEditing(index);
                void locateTick(entry.startTick);
              }}
            >
              {entry.text}
            </button>
          );
        })}
      </div>

      {/* ⛔ **What a vocalist actually reads**, at `--text-prompter` — § F-14:
          *"a vocalist reads this from two metres away"*, so the type size is its
          own token rather than the app's body size. */}
      <p className="ronin-lyric-prompter" data-testid="lyric-prompter">
        {shown === undefined ? (
          <span className="ronin-lyric-rest">
            {sheet === null ? t('lyrics.none') : t('lyrics.rest')}
          </span>
        ) : shown.syllables.length === 0 ? (
          // ⚠ A line with no syllables highlights whole. An imported `.txt` has
          // no timings in it, and inventing them would be a guess.
          <span
            className="ronin-lyric-word"
            data-testid={focused === line ? 'lyric-syllable-active' : 'lyric-syllable'}
          >
            {shown.text}
          </span>
        ) : (
          shown.syllables.map((word, index) => (
            <span
              key={`${word.tick}-${index}`}
              className="ronin-lyric-word"
              data-testid={
                focused === line && index === syllable ? 'lyric-syllable-active' : 'lyric-syllable'
              }
            >
              {word.text}
            </span>
          ))
        )}
      </p>

      <div className="ronin-lyric-controls">
        {sheet === null ? (
          <button
            type="button"
            className="ronin-strip-button"
            data-testid="lyric-link"
            aria-label={t('lyrics.start')}
            title={t('lyrics.start')}
            onClick={() => {
              void editLyrics(view.track, { kind: 'link', name: view.trackName });
            }}
          >
            {t('lyrics.start')}
          </button>
        ) : (
          <>
            <button
              type="button"
              className="ronin-strip-button"
              data-testid="lyric-add-line"
              aria-label={t('lyrics.addLine')}
              title={t('lyrics.addLine')}
              onClick={() => {
                const at = drawn.length === 0 ? 0 : (drawn[drawn.length - 1]?.endTick ?? 0);
                void editLyrics(view.track, {
                  kind: 'addLine',
                  startTick: at,
                  endTick: at + NEW_LINE_TICKS,
                  text: t('lyrics.newLine'),
                });
              }}
            >
              ＋
            </button>
            {editing !== null && drawn[editing] !== undefined && (
              <>
                <input
                  key={`${editing}-${drawn[editing]?.text ?? ''}`}
                  type="text"
                  className="ronin-lyric-input"
                  defaultValue={drawn[editing]?.text ?? ''}
                  aria-label={t('lyrics.lineText')}
                  data-testid="lyric-line-text"
                  onBlur={(event) => {
                    void editLyrics(view.track, {
                      kind: 'setLine',
                      line: editing,
                      text: event.target.value,
                    });
                  }}
                />
                {/* ⛔ **§ F-14: untimed text "distributes across the section and
                    is then dragged into place."** ⚠ **Nudged, not dragged** —
                    and that is a scope decision said out loud rather than
                    hidden. A pointer drag on the blocks is not built; two
                    buttons that move the selected line a bar at a time make the
                    placing reachable today, are one operation and one press of
                    undo each, and are the only version of this that works from a
                    keyboard. */}
                <button
                  type="button"
                  className="ronin-strip-button"
                  data-testid="lyric-nudge-back"
                  aria-label={t('lyrics.nudgeBack')}
                  title={t('lyrics.nudgeBack')}
                  disabled={(drawn[editing]?.startTick ?? 0) < NEW_LINE_TICKS}
                  onClick={() => {
                    void nudge(editing, -NEW_LINE_TICKS);
                  }}
                >
                  ◀
                </button>
                <button
                  type="button"
                  className="ronin-strip-button"
                  data-testid="lyric-nudge-on"
                  aria-label={t('lyrics.nudgeOn')}
                  title={t('lyrics.nudgeOn')}
                  onClick={() => {
                    void nudge(editing, NEW_LINE_TICKS);
                  }}
                >
                  ▶
                </button>
                <button
                  type="button"
                  className="ronin-strip-button"
                  data-testid="lyric-remove-line"
                  aria-label={t('lyrics.removeLine')}
                  title={t('lyrics.removeLine')}
                  onClick={() => {
                    setEditing(null);
                    void editLyrics(view.track, { kind: 'removeLine', line: editing });
                  }}
                >
                  ✕
                </button>
              </>
            )}

            {/* ⛔⛔ **DELETING THE WHOLE SHEET ASKS TWICE WHEN TAKES POINT AT
                IT** — § F-14: *"Never lose the lyric a take was cut against."*
                ⚠ The model refuses an unconfirmed delete with a sentence naming
                the count, so this cannot be got wrong by forgetting to ask; the
                two presses are what turn that refusal into an answer a producer
                can give. Same shape as `ShadowTakes`' *Delete take*. */}
            <button
              type="button"
              className="ronin-strip-button"
              data-testid="lyric-unlink"
              aria-label={confirming ? t('lyrics.confirmRemove') : t('lyrics.remove')}
              title={confirming ? t('lyrics.confirmRemove') : t('lyrics.remove')}
              onClick={() => {
                if (view.snapshots > 0 && !confirming) {
                  setConfirming(true);
                  return;
                }
                setConfirming(false);
                setEditing(null);
                void editLyrics(view.track, { kind: 'unlink', confirmed: true });
              }}
            >
              {confirming ? t('lyrics.confirmRemove') : '🗑'}
            </button>
            {/* ⛔ **How many takes were cut against these words** — the delete
                guard § F-14 asks for, said out loud rather than discovered at a
                refusal. */}
            <span className="ronin-lyric-count" data-testid="lyric-snapshots">
              {t('lyrics.snapshots', { count: view.snapshots })}
            </span>
          </>
        )}

        <button
          type="button"
          className="ronin-strip-button"
          data-testid="lyric-import"
          aria-label={t('lyrics.import')}
          title={t('lyrics.import')}
          data-hint={t('hints.lyricsImport')}
          onClick={() => {
            // ⚠ The section untimed text spreads across: from where the words
            // end today to a bar past it, which is the span a producer just
            // pressed *Add lyrics* about. A `.lrc` carries its own timings and
            // ignores both numbers.
            const from = drawn.length === 0 ? 0 : (drawn[drawn.length - 1]?.endTick ?? 0);
            void importLyrics(view.track, from, from + NEW_LINE_TICKS * 8);
          }}
        >
          ⇱
        </button>

        {problem !== undefined && (
          <span className="ronin-lyric-problem" role="status" data-testid="lyric-problem">
            {problem}
            <button
              type="button"
              className="ronin-strip-button"
              aria-label={t('project.dismiss')}
              onClick={dismissLyricProblem}
            >
              ✕
            </button>
          </span>
        )}
      </div>
    </div>
  );
}
