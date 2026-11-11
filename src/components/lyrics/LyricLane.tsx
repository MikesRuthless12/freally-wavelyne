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

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { toggleCraftView, useLyricCraft, watchCraft, type CraftView } from '../../lyrics/craft';
import { loadLyricWords, setSpelling, useSpelling } from '../../lyrics/words';

import { locateTick } from '../../state/arrangement';
import {
  dismissLyricProblem,
  editLyrics,
  importLyrics,
  refreshLyrics,
  useLyrics,
} from '../../state/lyrics';
import { useArrangement, useMixer } from '../../state/seam';
import type { LyricLine } from '../../bindings/LyricLine';
import { tickToX } from '../arrangement/layout';

import { FlowGrid } from './FlowGrid';
import { LineChecks } from './LineChecks';
import { checksTitle, fitSentence } from './checks';
import { LineEditor } from './LineEditor';
import { PrompterView } from './PrompterView';
import { useLit } from './highlight';
import { syllablesFor, syllablesOn } from './syllables';
import { HardButton } from '../hardware/HardButton';
import type { GlyphName } from '../glyphs/geometry';
import { IconButton, IconToggle } from '../kit/IconButton';
import { VRule } from '../kit/Panel';
import { openLeadSheet } from '../sheets/reader';
import './lyrics.css';

/**
 * How long a line added by hand is, in ticks.
 *
 * ⚠ One bar of 4/4 at 960 PPQ. It only decides where the drag starts — the
 * producer moves the block — and a line that appeared with no length would be one
 * that `line_at` can never find, because a line's span is half-open.
 */
const NEW_LINE_TICKS = 3840;

/**
 * ⛔ **The line being typed, and how it is known** (398.2 T1): where it sits in
 * the sheet (`index`, what every gesture names), where it starts (`start`, how
 * it is followed when the sheet changes under it) and which opening of the
 * editor this is (`opened`, the editor's key).
 */
interface Edited {
  readonly index: number;
  readonly start: number;
  readonly opened: number;
}

/** Each opening of a line's editor, counted: the editor's identity. */
let openings = 0;

/** The most unsent drafts the lane keeps for lines removed elsewhere. */
const KEPT_DRAFTS = 16;

/** ⛔ TASK-408B: a line by its start and its words — what `movedTo` and `draftKey` know it by. */
function lineKey(line: { startTick: number; text: string }): string {
  return `${String(line.startTick)}\u0000${line.text}`;
}

/** ⛔ TASK-408B: a removed line, known again when it comes back: its track, start and words. */
function draftKey(track: string, line: { startTick: number; text: string }): string {
  return `${track}\u0000${lineKey(line)}`;
}

/**
 * ⛔⛔ TASK-408B: **where a line moved elsewhere went** — the one line of `now` that is
 * new (no line of `before` starts there with its words) and carries the words of the
 * line `before` held at `start`. ⚠ Exactly one, or none: two new lines with those words
 * is a guess, and a guess would put the field over somebody else's line.
 */
function movedTo(
  before: readonly { startTick: number; text: string }[],
  now: readonly { startTick: number; text: string }[],
  start: number,
): number {
  const was = before.find((line) => line.startTick === start);
  if (was === undefined) return -1;
  const known = new Set(before.map(lineKey));
  const candidates = now.flatMap((line, index) =>
    line.text === was.text && !known.has(lineKey(line)) ? [index] : [],
  );
  return candidates.length === 1 ? (candidates[0] ?? -1) : -1;
}

export function LyricLane() {
  const { t, i18n } = useTranslation();
  const view = useLyrics((state) => state.view);
  // ⛔ TASK-395: the checks on these words (`lyrics_craft`) and what the
  // toggles show of them; the Spelling switch is this machine's.
  const craft = useLyricCraft((state) => state.craft);
  const checksView = useLyricCraft(
    useShallow(({ stress, rhymes, flow }): CraftView => ({ stress, rhymes, flow })),
  );
  const spelling = useSpelling(i18n.language);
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

  const [edited, setEdited] = useState<Edited | null>(null);
  const editing = edited?.index ?? null;
  /** ⛔ TASK-408B: the open editor's unsent words, as it last said them. */
  const draft = useRef<string | null>(null);
  const onDraft = useCallback((words: string | null) => {
    draft.current = words;
  }, []);
  /** ⛔ TASK-408B: drafts of lines removed elsewhere, by `draftKey`, for an Undo to bring back. */
  const [kept, setKept] = useState<ReadonlyMap<string, string>>(new Map());
  /** ⛔ TASK-408B: a kept draft the editor reopens with, for the opening it was handed to. */
  const [restored, setRestored] = useState<{ opened: number; words: string } | null>(null);
  /** Whether *Remove these lyrics* has been asked once. See the button. */
  const [confirming, setConfirming] = useState(false);
  /** ⚠ The question in words, focused when it replaces the bin, so the keyboard answers it there. */
  const asking = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (confirming) asking.current?.focus();
  }, [confirming]);

  // ⛔⛔ **A DIFFERENT TRACK IS A DIFFERENT SHEET, AND BOTH STATES ARE ABOUT ONE.**
  // ▶ `confirming` and `editing` outlived a track change: arm *Remove* on vocal
  // A, select vocal B, press once — and B's sheet, with takes cut against it,
  // was gone. ⚠ Reset during render, keyed on the track the SHOWN sheet belongs
  // to, so no frame ever draws B's controls with A's arming.
  const shownTrack = view?.track ?? null;
  const [armedFor, setArmedFor] = useState(shownTrack);
  const switched = armedFor !== shownTrack;
  if (switched) {
    setArmedFor(shownTrack);
    setEdited(null);
    setConfirming(false);
  }

  // ⛔ **The highlight comes from `highlight.ts`, which the prompter also
  // reads** — TASK-119. It was a subscription of this lane's own until the
  // floating and detached modes arrived; two copies of the tick arithmetic would
  // be a lane lighting one line while the prompter over it lit another.
  const { line } = useLit(view?.lyrics?.lines ?? []);

  // ⛔ TASK-408B: the lines as the last render drew them, to tell a line moved
  // elsewhere from one removed.
  const before = useRef<readonly LyricLine[]>([]);
  const shownLines = view?.lyrics?.lines;
  useEffect(() => {
    before.current = shownLines ?? [];
  }, [shownLines]);

  useEffect(() => {
    void refreshLyrics(selected);
  }, [selected, clips]);

  // ⛔ **The checks follow the words**: every re-read of the sheet — a track
  // picked, a clip or a note moved, a line typed — asks for them again, so a
  // fit is never one edit behind the notes it counts. One subscription for the
  // lane and the prompter (`watchCraft`).
  useEffect(() => watchCraft(), []);

  // This machine's kept words, once.
  useEffect(() => {
    void loadLyricWords();
  }, []);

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

  // ⛔⛔ 398.2 T1: **the line being typed is followed by where it starts**, not
  // where it sits in the list. A line a peer added above it, an Undo or an
  // import moves its index, and an editor left on the index would keep the
  // producer's draft over somebody else's words — and send it there. ⚠ Not on
  // a track change, which has just closed it above.
  //
  // ⛔⛔ TASK-408B (owner, 2026-11-04): **a moved line keeps its draft, and a
  // removed line's Undo brings it back with its draft.** A line moved elsewhere
  // (a peer, an Undo, an import) is followed to where it went when exactly one
  // new line carries its words (`movedTo`; two would be a guess). A line removed
  // elsewhere closes the editor and sends nothing — there is no line to send to —
  // but its unsent words are kept, and the line coming back reopens its editor
  // with them.
  if (!switched && edited !== null && drawn[edited.index]?.startTick !== edited.start) {
    let index = drawn.findIndex((entry) => entry.startTick === edited.start);
    if (index < 0) index = movedTo(before.current, drawn, edited.start);
    const followed = drawn[index];
    if (followed !== undefined) {
      setEdited({ ...edited, index, start: followed.startTick });
    } else {
      const was = before.current.find((entry) => entry.startTick === edited.start);
      if (draft.current !== null && was !== undefined) {
        const next = new Map(kept);
        next.set(draftKey(view.track, was), draft.current);
        for (const key of next.keys()) {
          if (next.size <= KEPT_DRAFTS) break;
          next.delete(key);
        }
        setKept(next);
      }
      setEdited(null);
    }
  }
  if (!switched && edited === null && kept.size > 0) {
    const index = drawn.findIndex((entry) => kept.has(draftKey(view.track, entry)));
    const back = drawn[index];
    if (back !== undefined) {
      const key = draftKey(view.track, back);
      const next = new Map(kept);
      next.delete(key);
      setKept(next);
      openings += 1;
      setEdited({ index, start: back.startTick, opened: openings });
      setRestored({ opened: openings, words: kept.get(key) ?? back.text });
    }
  }
  // ⚠ Checks for another track's words (an answer still on its way) are none.
  const checks = craft !== null && craft.track === view.track ? craft : null;
  /**
   * ⛔ **The lane's three view toggles** — what it shows of the checks: each
   * one's switch, glyph and strings. ⚠ Spelling is not one of them: it is this
   * machine's choice, not a view (`lyrics/words.ts`).
   */
  const viewToggles: readonly {
    view: keyof CraftView;
    glyph: GlyphName;
    label: string;
    title: string;
  }[] = [
    { view: 'stress', glyph: 'stress', label: t('lyrics.stress'), title: t('lyrics.stressTitle') },
    { view: 'rhymes', glyph: 'rhyme', label: t('lyrics.rhymes'), title: t('lyrics.rhymesTitle') },
    { view: 'flow', glyph: 'flowGrid', label: t('lyrics.flow'), title: t('lyrics.flowTitle') },
  ];
  const sectionOf = (index: number) =>
    checks?.sections.find((section) => section.first <= index && index <= section.last);
  /** *Remove these lyrics*, answered: the sheet off the track (one undo). */
  const unlink = (): void => {
    setConfirming(false);
    setEdited(null);
    void editLyrics(view.track, { kind: 'unlink', confirmed: true });
  };

  /**
   * ⛔⛔ **Whether a line's syllables go on its notes** — TASK-395. Where the
   * track plays notes, the split puts each syllable on its note's onset, the
   * ticks `lyrics_craft` placed (`-` splits, `_` holds over the next note);
   * where it plays none (an audio vocal), they spread evenly as before.
   */
  const onNotes = (index: number): boolean =>
    checks?.notes === true && checks.lines[index] !== undefined;

  /**
   * ⛔ **The syllables the split writes** — on the notes, or spread evenly. ⚠
   * A line longer than its notes splits to nothing: what does not fit is said
   * (its title), never forced onto notes it does not have.
   */
  const split = (index: number) => {
    const entry = drawn[index];
    if (entry === undefined) return [];
    if (onNotes(index)) return syllablesOn(entry.text, checks?.lines[index]?.place ?? []);
    return syllablesFor(entry.text, entry.startTick, entry.endTick);
  };

  /** What the split says it does — and, on notes that do not fit, why it cannot. */
  const splitTitle = (index: number): string => {
    const checked = checks?.lines[index];
    if (!onNotes(index) || checked === undefined) return t('lyrics.split');
    if (checked.fit?.kind === 'long') return fitSentence(t, checked) ?? t('lyrics.splitNotes');
    return t('lyrics.splitNotes');
  };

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
    setEdited(null);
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
              title={checksTitle(t, entry, checks?.lines[index], sectionOf(index), index)}
              aria-label={entry.text}
              data-testid={index === line ? 'lyric-block-current' : `lyric-block-${index}`}
              onClick={() => {
                openings += 1;
                setEdited({ index, start: entry.startTick, opened: openings });
                void locateTick(entry.startTick);
              }}
            >
              <LineChecks
                line={entry}
                craft={checks?.lines[index]}
                section={sectionOf(index)}
                index={index}
                view={checksView}
              />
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

      {/* ⛔⛔ **THE LAYOUT PASS — THE LANE'S CONTROLS ARE SMALL ICONS** (TASK-437I; the owner,
          2026-11-04: *"modern and sleek, not just a bunch of buttons"*). Each is the kit's icon,
          its name its accessible name and its tooltip, its sentence the status bar's hint; the
          groups split by rules: the words, the sheet, the file and the lead sheet, the checks.
          ⛔ The lane's one rendered key is *Add lyrics*, while the vocal has no words. */}
      <div className="wavelyne-lyric-controls">
        {sheet === null ? (
          <HardButton
            primary
            data-testid="lyric-link"
            aria-label={t('lyrics.start')}
            onClick={() => {
              void editLyrics(view.track, { kind: 'link', name: view.trackName });
            }}
          >
            {t('lyrics.start')}
          </HardButton>
        ) : (
          <>
            <IconButton
              glyph="add"
              size="sm"
              label={t('lyrics.addLine')}
              testId="lyric-add-line"
              onClick={() => {
                const at = drawn.length === 0 ? 0 : (drawn[drawn.length - 1]?.endTick ?? 0);
                void editLyrics(view.track, {
                  kind: 'addLine',
                  startTick: at,
                  endTick: at + NEW_LINE_TICKS,
                  text: t('lyrics.newLine'),
                });
              }}
            />
            {editing !== null && drawn[editing] !== undefined && (
              <>
                {/* ⛔⛔ TASK-395: **the dictionary's editor** — Tab completes,
                    a word is corrected as it ends (the Spelling switch on),
                    Shift+Tab or ✓ keeps one. ⛔⛔ CRB4 still holds inside it:
                    **nothing changed, nothing sent.** Rust's `SetLine` clears
                    the line's syllables, so committing an untouched line wiped
                    its timing — and added an undo step and a room message for
                    an edit nobody made. ⛔⛔ 398.2 T1: **keyed by its opening,
                    never the line's words** — keyed by them, a peer's edit, an
                    Undo from the menu or an import remounted it mid-typing and
                    the draft was lost unsent. The editor keeps a draft over a
                    change from elsewhere and says so (`LineEditor`). */}
                <LineEditor
                  key={edited?.opened}
                  initial={drawn[editing]?.text ?? ''}
                  draft={restored?.opened === edited?.opened ? restored?.words : undefined}
                  onDraft={onDraft}
                  label={t('lyrics.lineText')}
                  onCommit={(text) => {
                    void editLyrics(view.track, { kind: 'setLine', line: editing, text });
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
                <IconButton
                  glyph="nudgeEarlier"
                  size="sm"
                  label={t('lyrics.nudgeBack')}
                  testId="lyric-nudge-back"
                  disabled={(drawn[editing]?.startTick ?? 0) < NEW_LINE_TICKS}
                  onClick={() => {
                    void nudge(editing, -NEW_LINE_TICKS);
                  }}
                />
                <IconButton
                  glyph="nudgeLater"
                  size="sm"
                  label={t('lyrics.nudgeOn')}
                  testId="lyric-nudge-on"
                  onClick={() => {
                    void nudge(editing, NEW_LINE_TICKS);
                  }}
                />
                {/* ⛔⛔ **The caller `SplitSyllables` did not have.** § F-14 wants
                    the syllable under the playhead lit, and until this button
                    existed only an enhanced `.lrc` could ever produce one — a
                    line the producer typed, or any plain `.txt`, highlighted
                    whole for ever. ⚠ **The producer marks the boundaries with
                    hyphens** (`Hel-lo dark-ness`) because syllabification is
                    language-dependent, there is no library for it here, and this
                    ships in eighteen locales; a guess would be wrong in most of
                    them. ⚠ With no hyphens at all it still splits per word, so
                    it is never a no-op on an imported sheet. ⚠ Its name says
                    what it does, or — on notes that do not fit — why it cannot. */}
                <IconButton
                  glyph="chop"
                  size="sm"
                  label={splitTitle(editing)}
                  testId="lyric-split"
                  data-on-notes={onNotes(editing) ? true : undefined}
                  disabled={split(editing).length === 0}
                  onClick={() => {
                    const syllables = split(editing);
                    // ⚠ Guarded rather than trusted: `disabled` is a property of
                    // the render, and the line can change under a click.
                    if (syllables.length === 0) return;
                    void editLyrics(view.track, {
                      kind: 'splitSyllables',
                      line: editing,
                      syllables,
                    });
                  }}
                />
                <IconButton
                  glyph="cancel"
                  size="sm"
                  label={t('lyrics.removeLine')}
                  testId="lyric-remove-line"
                  onClick={() => {
                    setEdited(null);
                    void editLyrics(view.track, { kind: 'removeLine', line: editing });
                  }}
                />
              </>
            )}

            <VRule />

            {/* ⛔⛔ **DELETING THE WHOLE SHEET ASKS TWICE WHEN TAKES POINT AT
                IT** — § F-14: *"Never lose the lyric a take was cut against."*
                ⚠ The model refuses an unconfirmed delete with a sentence naming
                the count, so this cannot be got wrong by forgetting to ask; the
                two presses are what turn that refusal into an answer a producer
                can give. Same shape as `ShadowTakes`' *Delete take*. ⚠ The bin,
                then the question in words (a text button) — focused, so the
                keyboard answers it where the bin was. */}
            {confirming ? (
              <button
                ref={asking}
                type="button"
                className="wavelyne-textbutton"
                data-testid="lyric-unlink"
                onClick={unlink}
              >
                {t('lyrics.confirmRemove')}
              </button>
            ) : (
              <IconButton
                glyph="trash"
                size="sm"
                label={t('lyrics.remove')}
                testId="lyric-unlink"
                onClick={() => {
                  if (view.snapshots > 0) setConfirming(true);
                  else unlink();
                }}
              />
            )}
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
                <IconButton
                  glyph="link"
                  size="sm"
                  label={t('lyrics.snapshotSet')}
                  testId="lyric-snapshot-set"
                  onClick={() => {
                    void editLyrics(view.track, {
                      kind: 'setSnapshot',
                      clip: picked,
                      lyrics: sheet.id,
                    });
                  }}
                />
                <IconButton
                  glyph="unlink"
                  size="sm"
                  label={t('lyrics.snapshotClear')}
                  testId="lyric-snapshot-clear"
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
                />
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

        <VRule />

        <IconButton
          glyph="importAudio"
          size="sm"
          label={t('lyrics.import')}
          testId="lyric-import"
          data-hint={t('hints.lyricsImport')}
          onClick={() => {
            // ⚠ The section untimed text spreads across: from where the words
            // end today to a bar past it, which is the span a producer just
            // pressed *Add lyrics* about. A `.lrc` carries its own timings and
            // ignores both numbers.
            const from = drawn.length === 0 ? 0 : (drawn[drawn.length - 1]?.endTick ?? 0);
            void importLyrics(view.track, from, from + NEW_LINE_TICKS * 8);
          }}
        />

        {/* ⛔⛔ **THE LEAD SHEET** — TASK-395 (owner, 2026-11-02: the Lyric Lane is the
            lyrics' home; the sheets show the same words under the notes). The track's
            melody, its words under it and the chord symbols over it, in the Sheets
            panel's reader (`sheets/reader.ts`) — a track with no notes says why there. */}
        <IconButton
          glyph="sheets"
          size="sm"
          label={t('score:sheets.lead')}
          description={t('reader.leadTitle')}
          data-hint={t('reader.leadTitle')}
          testId="lyric-lead-sheet"
          onClick={() => {
            openLeadSheet(view.track);
          }}
        />

        {/* ⛔⛔ **THE LANE'S TOGGLES** — TASK-395. Spelling is this
            machine's (owner, 2026-11-02: on in English, off otherwise);
            Stress, Rhymes and Flow are what the lane shows of the checks.
            ⛔ The kit's icon toggles (THE LAYOUT PASS): gray off, white under
            the pointer, green on, an LED pip each — held by `toggles.test.ts`. */}
        {sheet !== null && (
          <>
            <VRule />
            <span className="wavelyne-lyric-toggles" role="group" aria-label={t('lyrics.checks')}>
              <IconToggle
                glyph="spelling"
                size="sm"
                label={t('lyrics.spelling')}
                description={t('lyrics.spellingTitle')}
                data-hint={t('lyrics.spellingTitle')}
                testId="lyric-spelling"
                on={spelling}
                onChange={setSpelling}
              />
              {viewToggles.map(({ view: which, glyph, label, title }) => (
                <IconToggle
                  key={which}
                  glyph={glyph}
                  size="sm"
                  label={label}
                  description={title}
                  data-hint={title}
                  testId={`lyric-${which}`}
                  on={checksView[which]}
                  onChange={() => {
                    toggleCraftView(which);
                  }}
                />
              ))}
            </span>
          </>
        )}
        <FlowGrid track={view.track} take={picked} />

        {problem !== undefined && (
          <span className="wavelyne-lyric-problem" role="status" data-testid="lyric-problem">
            {problem}
            <IconButton
              glyph="cancel"
              size="sm"
              label={t('project.dismiss')}
              onClick={dismissLyricProblem}
            />
          </span>
        )}
      </div>
    </div>
  );
}
