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
 * tick source as the playhead, never by a timer."* ⚠ **The subscription moved to
 * `highlight.ts` in TASK-119** and nothing else about it changed: `useLit` reads
 * `onSnapshot` in `state/meters.ts` — the **binary meter snapshot**, read on the
 * frame loop over a custom URI scheme, which is where `Timeline`, `Ruler` and
 * `Readout` all get the playhead from. ⛔ **There is no `setInterval`, no
 * `setTimeout`, no `Date.now()` and no interpolation in this file or in that
 * one**, and `lyricsync.test.tsx` installs fake timers and never advances them so
 * a version that grew one cannot pass.
 *
 * ⛔ **One answer for three surfaces.** The lane, § F-14's floating prompter and
 * its detached window all ask which line is being sung, and TASK-119 made that
 * one function rather than three — a lane lighting one line while the prompter
 * over it lit another is a bug the producer with both open is certain to find.
 *
 * # ⛔ The highlight is computed, never stored
 *
 * `LyricView` carries no `activeSyllable` and never will — Build Philosophy § 5.
 * The rule here is the same one `wavelyne_project::lyrics::line_at` and
 * `syllable_at` hold: a line covers `[startTick, endTick)`, and a syllable is lit
 * from its own tick until the next one's. Two rules would disagree at exactly the
 * boundaries a vocalist is watching.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { locateTick } from '../../state/arrangement';
import {
  dismissLyricProblem,
  editLyrics,
  importLyrics,
  refreshLyrics,
  useLyrics,
} from '../../state/lyrics';
import { useArrangement, useMixer } from '../../state/seam';
import { tickToX } from '../arrangement/layout';

import { PrompterView } from './PrompterView';
import { useLit } from './highlight';
import { syllablesFor } from './syllables';

/**
 * How long a line added by hand is, in ticks.
 *
 * ⚠ One bar of 4/4 at 960 PPQ. It only decides where the drag starts — the
 * producer moves the block — and a line that appeared with no length would be one
 * that `line_at` can never find, because a line's span is half-open.
 */
const NEW_LINE_TICKS = 3840;

export function LyricLane() {
  const { t } = useTranslation();
  const view = useLyrics((state) => state.view);
  const problem = useLyrics((state) => state.problem);
  const selected = useMixer((state) => state.selected);
  // ⚠ Re-read when the clips change, so a landed take — which stamps its own
  // `lyricSnapshot` — updates the count without a second gesture. The same
  // pattern `ShadowTakes` uses.
  const clips = useArrangement((state) => state.clips);
  // ⚠ Read for the snapshot buttons: which take the producer has actually
  // pointed at. Same store the clips come from, so the two can never disagree.
  const selection = useArrangement((state) => state.selection);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);

  const [editing, setEditing] = useState<number | null>(null);
  /** Whether *Remove these lyrics* has been asked once. See the button. */
  const [confirming, setConfirming] = useState(false);

  // ⛔⛔ **A DIFFERENT TRACK IS A DIFFERENT SHEET, AND BOTH STATES ARE ABOUT ONE.**
  // ▶ `confirming` and `editing` outlived a track change: arm *Remove* on vocal
  // A, select vocal B, press once — and B's sheet, with takes cut against it,
  // was gone. ⚠ Reset during render, keyed on the track the SHOWN sheet belongs
  // to, so no frame ever draws B's controls with A's arming.
  const shownTrack = view?.track ?? null;
  const [armedFor, setArmedFor] = useState(shownTrack);
  if (armedFor !== shownTrack) {
    setArmedFor(shownTrack);
    setEditing(null);
    setConfirming(false);
  }

  // ⛔ **The highlight comes from `highlight.ts`, which the prompter also
  // reads** — TASK-119. It was a subscription of this lane's own until the
  // floating and detached modes arrived; two copies of the tick arithmetic would
  // be a lane lighting one line while the prompter over it lit another.
  const { line } = useLit(view?.lyrics?.lines ?? []);

  useEffect(() => {
    void refreshLyrics(selected);
  }, [selected, clips]);

  if (view === null) {
    return (
      <div className="wavelyne-lyric-lane" data-testid="lyric-lane">
        <p className="wavelyne-lyric-empty" data-testid="lyric-empty">
          {t('lyrics.noTrack')}
        </p>
      </div>
    );
  }

  const sheet = view.lyrics;
  const drawn = sheet?.lines ?? [];

  /**
   * ⛔ **The one take the snapshot buttons act on, or `null`.**
   *
   * ⚠ **Exactly one, and on this vocal.** A producer with three clips selected
   * has not told anybody which take these words belong to, and a gesture that
   * silently picked the first would be wrong two times in three. ⛔ And a clip on
   * another track is not this sheet's business — `linkedTrackId` is what makes a
   * sheet a vocal's rather than the session's.
   */
  const picked = (() => {
    if (sheet === null) return null;
    const mine = selection.filter((id) =>
      clips.some((clip) => clip.id === id && clip.trackId === view.track),
    );
    return mine.length === 1 ? (mine[0] ?? null) : null;
  })();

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

  return (
    <div className="wavelyne-lyric-lane" data-testid="lyric-lane">
      <div className="wavelyne-lyric-blocks">
        {drawn.map((entry, index) => {
          const left = tickToX(entry.startTick, scrollTicks, pixelsPerTick);
          const width = Math.max(2, (entry.endTick - entry.startTick) * pixelsPerTick);
          if (left + width < 0 || left > 4096) return null;
          return (
            <button
              key={`${entry.startTick}-${index}`}
              type="button"
              className="wavelyne-lyric-block"
              aria-current={index === line}
              // ⛔ CRB9: **physical `left`, never `inset-inline-start`.** `tickToX`
              // measures from the left edge — time runs left to right in every
              // language — and the logical property is the RIGHT edge in Arabic,
              // which mirrored every block away from its tick.
              style={{ left: `${left}px`, width: `${width}px` }}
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

      {/* ⛔⛔ **THE INLINE MODE, AND IT IS THE SAME COMPONENT THE FLOATING AND
          DETACHED ONES ARE** — TASK-119, § F-14's three display modes.

          ⚠ **The words used to be written out here.** They are not any more,
          because there are three surfaces now and Build Philosophy § 5 allows
          one answer to *"what is being sung"*. `PrompterView` keeps this
          element's class and its testids exactly as TASK-118 left them —
          `lyricsync.test.tsx` reads them by name — and adds nothing to the lane:
          the size, mirror and contrast controls belong to the two modes where
          the words are the only thing on screen. */}
      <PrompterView mode="inline" />

      <div className="wavelyne-lyric-controls">
        {sheet === null ? (
          <button
            type="button"
            className="wavelyne-strip-button"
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
              className="wavelyne-strip-button"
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
                  className="wavelyne-lyric-input"
                  defaultValue={drawn[editing]?.text ?? ''}
                  aria-label={t('lyrics.lineText')}
                  data-testid="lyric-line-text"
                  onBlur={(event) => {
                    // ⛔⛔ CRB4: **nothing changed, nothing sent.** Rust's
                    // `SetLine` clears the line's syllables, so tabbing past an
                    // untouched line wiped its timing — and added an undo step
                    // and a room message for an edit nobody made.
                    if (event.target.value === drawn[editing]?.text) return;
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
                  className="wavelyne-strip-button"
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
                  className="wavelyne-strip-button"
                  data-testid="lyric-nudge-on"
                  aria-label={t('lyrics.nudgeOn')}
                  title={t('lyrics.nudgeOn')}
                  onClick={() => {
                    void nudge(editing, NEW_LINE_TICKS);
                  }}
                >
                  ▶
                </button>
                {/* ⛔⛔ **The caller `SplitSyllables` did not have.** § F-14 wants
                    the syllable under the playhead lit, and until this button
                    existed only an enhanced `.lrc` could ever produce one — a
                    line the producer typed, or any plain `.txt`, highlighted
                    whole for ever. ⚠ **The producer marks the boundaries with
                    hyphens** (`Hel-lo dark-ness`) because syllabification is
                    language-dependent, there is no library for it here, and this
                    ships in eighteen locales; a guess would be wrong in most of
                    them. ⚠ With no hyphens at all it still splits per word, so
                    it is never a no-op on an imported sheet. */}
                <button
                  type="button"
                  className="wavelyne-strip-button"
                  data-testid="lyric-split"
                  aria-label={t('lyrics.split')}
                  title={t('lyrics.split')}
                  disabled={
                    syllablesFor(
                      drawn[editing]?.text ?? '',
                      drawn[editing]?.startTick ?? 0,
                      drawn[editing]?.endTick ?? 0,
                    ).length === 0
                  }
                  onClick={() => {
                    const syllables = syllablesFor(
                      drawn[editing]?.text ?? '',
                      drawn[editing]?.startTick ?? 0,
                      drawn[editing]?.endTick ?? 0,
                    );
                    // ⚠ Guarded rather than trusted: `disabled` is a property of
                    // the render, and the line can change under a click.
                    if (syllables.length === 0) return;
                    void editLyrics(view.track, {
                      kind: 'splitSyllables',
                      line: editing,
                      syllables,
                    });
                  }}
                >
                  ⁄
                </button>
                <button
                  type="button"
                  className="wavelyne-strip-button"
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
              className="wavelyne-strip-button"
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
            {/* ⛔⛔ **The caller `SetSnapshot` did not have.** `ops::record_take`
                stamps the sheet automatically when a recording lands, which is
                the common case and the one § F-14 actually asks for — but a take
                cut against the wrong verse, or comped from a session where the
                words moved, could not be re-pointed by any gesture. The arm
                existed, was gated, and no producer could reach it.

                ⚠ **Set and clear are two buttons rather than one toggle**, and
                that is deliberate: `ArrangementClip` does not carry
                `lyric_snapshot` — the drawn clip is *"what is drawn"* and the
                model's clip is not — so the lane cannot know which way a toggle
                should point without a new field on a type fourteen fixtures
                build. ⛔ Two honest verbs beat a toggle that has to guess, and
                the count below is the feedback that says which one took. */}
            {picked !== null && (
              <>
                <button
                  type="button"
                  className="wavelyne-strip-button"
                  data-testid="lyric-snapshot-set"
                  aria-label={t('lyrics.snapshotSet')}
                  title={t('lyrics.snapshotSet')}
                  onClick={() => {
                    void editLyrics(view.track, {
                      kind: 'setSnapshot',
                      clip: picked,
                      lyrics: sheet.id,
                    });
                  }}
                >
                  ⇥
                </button>
                <button
                  type="button"
                  className="wavelyne-strip-button"
                  data-testid="lyric-snapshot-clear"
                  aria-label={t('lyrics.snapshotClear')}
                  title={t('lyrics.snapshotClear')}
                  onClick={() => {
                    // ⛔ `null` is the arm's own "clear it" — see `SetSnapshot`'s
                    // `lyrics: Option<String>`. Without this the clearing half of
                    // that variant is unreachable, which is the same defect one
                    // level down.
                    void editLyrics(view.track, {
                      kind: 'setSnapshot',
                      clip: picked,
                      lyrics: null,
                    });
                  }}
                >
                  ⇤
                </button>
              </>
            )}
            {/* ⛔ **How many takes were cut against these words** — the delete
                guard § F-14 asks for, said out loud rather than discovered at a
                refusal. ⚠ It is also the feedback for the two buttons above:
                pointing a take at this sheet moves this number. */}
            <span className="wavelyne-lyric-count" data-testid="lyric-snapshots">
              {t('lyrics.snapshots', { count: view.snapshots })}
            </span>
          </>
        )}

        <button
          type="button"
          className="wavelyne-strip-button"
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
          <span className="wavelyne-lyric-problem" role="status" data-testid="lyric-problem">
            {problem}
            <button
              type="button"
              className="wavelyne-strip-button"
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
