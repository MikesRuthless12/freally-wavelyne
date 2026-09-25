/**
 * ⛔⛔ **THE SPLIT SHEET — WHO WROTE WHAT** — TASK-115A's caller, TASK-115's rows.
 *
 * ▶ `build-prompts-guide.md` § F-03, FR-C13: a room ends with a document that
 * says who contributed what, derived from the one operation log rather than kept
 * as a second record that could disagree with the first.
 *
 * # ⛔ THIS PANEL EXISTED BEFORE THE DERIVATION DID, ON PURPOSE
 *
 * `crates/wavelyne-ledger` was a workspace member from the first commit with an
 * empty `[dependencies]` and **no crate declaring it** — nine phases of a
 * mechanism with no caller, which is the defect this project has recorded more
 * often than any other. ⚠ So the order was inverted: the path from the crate to
 * this screen was built and proven **red then green** first, and TASK-115's
 * derivation landed into a seam already known to reach a producer's eyes.
 *
 * # ⛔ AN EMPTY SHEET NOW MEANS EXACTLY ONE THING
 *
 * ⚠ While `split_sheet` answered a placeholder, an empty `contributions` meant
 * either *the derivation has not run* or *it ran and found nobody* — opposite
 * sentences in a document people sign — and a `derived` flag kept them apart.
 * ▶ The derivation always runs now, so there is no *not yet* case left; the flag
 * could never be false, and a field that cannot vary reads as a live safeguard
 * while protecting nothing. ✅ Empty means **nobody has written anything that
 * still stands**, which is true and is the only thing this panel can now say.
 *
 * # ⛔⛔ THIS COMPONENT IS THE EXPORTER, AND THAT IS WHY IT RESOLVES THE NAMES
 *
 * ⚠ `Contribution` carries **no strings at all** — only ids, integers and
 * timestamps. ▶ That is a type-system guard, not an oversight: a derived fact
 * with no string field cannot carry a file path or a plugin state blob out of
 * the process whatever the derivation is later taught to read, and it has no
 * `Deserialize`, so it can never arrive from a `.wavelyne`, a peer or the page.
 *
 * ⛔ **So names are resolved HERE, at the edge, from ids.** Track ids against the
 * arrangement this machine already holds; author ids against the channel binding
 * `TASK-112A` built, then against the roster's handles.
 *
 * ⚠ **A handle is unverified and the sheet says so.** There is no account and no
 * signalling server, so nothing could check a name — and an author this machine
 * has never had a channel for (somebody from a previous session) keeps their id
 * rather than borrowing somebody else's name.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { displayName } from '../../lib/room/cursor';
import { callBackend } from '../../lib/backend';
import { useArrangement } from '../../state/arrangement';
import { useProject } from '../../state/project';
import { useRoom } from '../../state/room';

import type { SplitSheet as Sheet } from '../../bindings/SplitSheet';

/**
 * ⚠ **The most often the sheet re-walks the log**, however fast the log moves.
 * ▶ A second is well inside "the sheet is current" for somebody reading it and
 * far outside a fader drag's sixty operations a second.
 */
const REREAD_MS = 1_000;

export function SplitSheet() {
  const { t } = useTranslation();
  const [sheet, setSheet] = useState<Sheet | null>(null);
  /** ⚠ `authorId → peerId`, from the binding. Empty until a peer has written. */
  const [channels, setChannels] = useState<ReadonlyMap<string, string>>(new Map());
  const members = useRoom((state) => state.members);
  /** ⛔ This machine's own author and channel — CRB13. */
  const myAuthor = useRoom((state) => state.myAuthor);
  const me = useRoom((state) => state.me);
  /** ⚠ `authorId → peerId` from the introductions Rust accepted — CRB5. */
  const introduced = useRoom((state) => state.authors);
  const tracks = useArrangement((state) => state.view?.tracks);
  /** ⚠ Moves on every operation the log takes — local, undone or a peer's. */
  const operations = useProject((state) => state.summary?.operations);

  /** ⚠ The newest read asked for; an older answer landing after it is dropped. */
  const asked = useRef(0);
  /** When the last read was issued, for the throttle below. */
  const lastRead = useRef(Number.NEGATIVE_INFINITY);

  // ⛔⛔ **READ AGAIN WHEN THE LOG MOVES — AT MOST ONCE PER `REREAD_MS`.**
  //
  // ▶ It was read ONCE, on mount — and the panel mounts the moment the second
  // peer arrives, before anybody has written anything. So a room that worked
  // for an hour ended on a sheet saying nobody had contributed, and the only
  // way to a true one was to leave and rejoin.
  //
  // ⚠ **Throttled, not per operation**, because the reason it was read once is
  // still true: the derivation walks the whole log, and a fader drag is an
  // operation per frame. The trailing read means the sheet always ends on the
  // log as it stands once the burst is over.
  useEffect(() => {
    const read = async () => {
      lastRead.current = Date.now();
      asked.current += 1;
      const mine = asked.current;
      // ⚠ **Together, not one after the other.** ▶ The channel map does not
      // depend on the sheet, and the sheet walks the whole operation log — so
      // serialising them meant the second request was not even issued until the
      // derivation came back.
      const [next, pairs] = await Promise.all([
        callBackend<Sheet>('split_sheet'),
        callBackend<[string, string][]>('split_sheet_channels'),
      ]);
      // ⛔ Two reads can be in flight now: the older walk must not land last.
      if (mine !== asked.current) return;
      if (next) setSheet(next);
      if (pairs) setChannels(new Map(pairs));
    };
    const wait = lastRead.current + REREAD_MS - Date.now();
    // ⚠ Straight away when nothing was read recently — on mount above all, so
    // opening the panel shows the sheet rather than a second of nothing.
    if (wait <= 0) {
      void read();
      return;
    }
    const timer = setTimeout(() => {
      void read();
    }, wait);
    return () => {
      clearTimeout(timer);
    };
  }, [operations]);

  /**
   * ⛔ **An id becomes a name, or it stays an id.**
   *
   * ▶ Author → channel → roster handle. ⚠ **Never a guess**: an author with no
   * channel on this machine keeps a shortened id, because printing somebody
   * else's handle beside their work would be a false statement in a document
   * people sign.
   */
  const nameOf = (author: string): string => {
    // ⛔⛔ **THIS PRODUCER'S OWN ROW IS THEIR OWN NAME** — CRB13, RC review of
    // 2026-09-24. ▶ The binding only ever holds OTHER channels, so the row for
    // the work done at this machine printed as a hex id in a document people
    // sign. `myAuthor` is the answer Rust gives for this machine.
    const peer =
      author === myAuthor && me !== null ? me : (channels.get(author) ?? introduced.get(author));
    const member = peer === undefined ? undefined : members.find((one) => one.id === peer);
    return member === undefined ? author.slice(0, 8) : displayName(member);
  };

  /**
   * ⚠ Track ids resolved against this machine's own arrangement.
   *
   * ▶ **Built once per track list, not scanned per id.** A contributor's `parts`
   * can hold one id per track they touched, so on FR-013's 200-track project the
   * nested `find` was 40 000 comparisons per contributor, on every render — and
   * `view` gets a new identity on every gesture.
   */
  const nameByTrack = useMemo(
    () => new Map((tracks ?? []).map((track) => [track.id, track.name])),
    [tracks],
  );
  const partsOf = (ids: readonly string[]): string =>
    ids.map((id) => nameByTrack.get(id) ?? id.slice(0, 8)).join(', ');

  return (
    <section className="wavelyne-split-sheet" data-testid="split-sheet">
      <h3 className="wavelyne-split-sheet-title">{t('room.splitSheet')}</h3>

      {/*
        ⛔ **ONE CHAIN, BECAUSE THE STATES ARE EXCLUSIVE.**

        ▶ They were independent conditions once, kept apart by an invariant held
        **by hand** rather than by the expression. ⚠ In a document people SIGN,
        two of them on screen at once is not a layout bug — it is a contradiction
        about who wrote the music.
      */}
      {sheet === null ? null : sheet.contributions.length === 0 ? (
        <p className="wavelyne-split-sheet-empty" data-testid="split-sheet-empty">
          {t('room.splitSheetEmpty')}
        </p>
      ) : (
        <>
          <ul className="wavelyne-split-sheet-list">
            {sheet.contributions.map((row) => (
              <li
                key={row.author}
                className="wavelyne-split-sheet-row"
                data-testid={`split-sheet-row-${row.author}`}
              >
                <span className="wavelyne-split-sheet-author">{nameOf(row.author)}</span>
                {/*
                  ⚠ The share is computed here from two integers rather than sent
                  as a float, so the number on screen and the number in the log
                  cannot drift. A zero denominator reads as 0 %, never as NaN.
                */}
                <span className="wavelyne-split-sheet-share" data-testid="split-sheet-share">
                  {sheet.totalOperations > 0
                    ? Math.round((row.operations / sheet.totalOperations) * 100)
                    : 0}
                  %
                </span>
                {/*
                  ⚠ **Track names, not roles.** § F-03 models Drums/Melody/Chords,
                  and no such field exists on a `Track`; inferring one from the
                  drum kit would put a confidently wrong word in a signed document.
                */}
                <span className="wavelyne-split-sheet-parts">{partsOf(row.parts)}</span>
                {/*
                  ⚠ **What the numbers actually are**, so nobody reads the share
                  as a settled percentage of a song. It is a fraction of the
                  operations in this log and nothing more.
                */}
                <span className="wavelyne-split-sheet-counts">
                  {t('room.splitSheetCounts', {
                    notes: row.notes,
                    clips: row.clips,
                    devices: row.devices,
                  })}
                </span>
              </li>
            ))}
          </ul>
          {/*
            ⛔⛔ **THE SENTENCE THAT KEEPS A SIGNED DOCUMENT HONEST.**

            ▶ The shares are arithmetic over the log — they are not an agreement
            about a song, and the handles beside them are unverified. ⚠ § F-03's
            negotiated half is where a real split is agreed; this is the evidence
            people bring to that conversation, and saying so is the difference
            between a useful record and a false claim.
          */}
          <p className="wavelyne-split-sheet-caveat" data-testid="split-sheet-caveat">
            {t('room.splitSheetCaveat')}
          </p>
        </>
      )}
    </section>
  );
}
