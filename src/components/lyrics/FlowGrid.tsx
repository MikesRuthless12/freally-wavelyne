/**
 * ⛔⛔ **THE FLOW GRID** — TASK-395, FR-109 (Freally Handscore's FR-130), for
 * rap: each bar the lane's words are sung in, as a row of sixteenths — every
 * syllable in its cell, a line's last word in its rhyme's colour, the
 * syllables counted, a mark where the bar's last one lands on its last beat —
 * and **the pocket**: how far the syllables sit ahead of the grid or behind it.
 *
 * ⛔ **From the syllables as the sheet stores them** (`lyrics_craft`'s `flow`),
 * so the grid shows exactly what the prompter lights; the page lays it out and
 * never places a syllable itself. A line not yet split into syllables has none
 * on the grid, and the grid says how to get them.
 *
 * ⛔⛔ **Rap it** (Handscore's FR-161, read in a DAW): the selected take on the lyric sheet's
 * track — a recorded vocal, or a flow tapped on one key — timed syllable by syllable against the
 * stored syllables (`lyrics_rap`): how many were heard, its pocket, and in each cell how early or
 * late its syllable came. ⛔ An analysis of a take the producer recorded: it opens no input,
 * writes nothing and generates nothing.
 *
 * ⚠ **A floating layer, as the floating prompter is** (`prompter.css`'s z-index
 * map: over the application at 40, under every modal), because the lane is one
 * short row of the arrangement and the grid is many. `Esc` puts it away, and
 * only it: the key goes no further (SB16's rule, `PrompterView`).
 */

import { useEffect } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import type { LyricCraft } from '../../bindings/LyricCraft';
import type { RappedTake } from '../../bindings/RappedTake';
import { closeFlow, rapIt, useLyricCraft } from '../../lyrics/craft';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { signed } from '../mixer/pan';

import { cellsPerBar, pocketText, rhymeName } from './checks';

/** ⛔ The grid's rows, for a craft that has syllables on it. */
function Rows({ craft, rapped }: { craft: LyricCraft; rapped: RappedTake | null }) {
  const { t } = useTranslation();
  const count = cellsPerBar(craft.meter);
  // ⚠ The timed take's offsets, by bar and sixteenth.
  const offsets = new Map(
    (rapped?.cells ?? []).map((cell) => [`${cell.bar}-${cell.cell}`, cell.ms]),
  );
  return (
    <div className="wavelyne-flow-rows">
      {craft.flow.map((bar) => {
        const cells = Array.from({ length: count }, (_, c) =>
          bar.cells.filter((cell) => cell.cell === c),
        );
        return (
          <div key={bar.bar} className="wavelyne-flow-bar" data-testid={`flow-bar-${bar.bar}`}>
            <span className="wavelyne-flow-num">
              {t('score:transport.bar', { n: bar.bar + 1 })}
            </span>
            <span
              className="wavelyne-flow-cells"
              style={{ gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))` }}
            >
              {cells.map((here, c) => {
                const rhyme = here.find((cell) => cell.rhyme !== null)?.rhyme ?? undefined;
                const ms = here.length > 0 ? offsets.get(`${bar.bar}-${c}`) : undefined;
                const timing =
                  ms === undefined
                    ? undefined
                    : ms === 0
                      ? t('score:lessons.listen.onTime')
                      : t(ms > 0 ? 'score:lessons.listen.late' : 'score:lessons.listen.early', {
                          ms: Math.abs(ms),
                        });
                const said = [rhyme === undefined ? undefined : rhymeName(t, rhyme), timing]
                  .filter(Boolean)
                  .join(' · ');
                return (
                  <span
                    key={c}
                    className="wavelyne-flow-cell"
                    data-beat={c % 4 === 0}
                    data-rhyme={rhyme}
                    data-off={ms}
                    title={said === '' ? undefined : said}
                    data-testid={`flow-${bar.bar}-${c}`}
                  >
                    {here.map((cell) => cell.text).join(' ')}
                    {ms !== undefined && (
                      <span className="wavelyne-flow-off" data-testid={`flow-off-${bar.bar}-${c}`}>
                        {signed(ms)}
                      </span>
                    )}
                  </span>
                );
              })}
            </span>
            <span className="wavelyne-flow-count" data-testid={`flow-count-${bar.bar}`}>
              {t('score:songTools.syllables', { n: bar.syllables })}
            </span>
            <span
              className="wavelyne-flow-four"
              data-four={bar.endsOnFour}
              title={bar.endsOnFour ? t('score:songTools.endsOnFour') : undefined}
              aria-label={bar.endsOnFour ? t('score:songTools.endsOnFour') : undefined}
              data-testid={`flow-four-${bar.bar}`}
            >
              {bar.endsOnFour ? '4' : ''}
            </span>
          </div>
        );
      })}
    </div>
  );
}

/**
 * ⛔ The grid, while its toggle is on. `track` is the lane's; `take` the one clip of it the
 * producer has selected — what *Rap it* times — or `null`.
 */
export function FlowGrid({ track, take }: { track: string; take: string | null }) {
  const { t } = useTranslation();
  const open = useLyricCraft((state) => state.flow);
  const craft = useLyricCraft((state) => state.craft);
  const rapped = useLyricCraft((state) => state.rapped);
  const rapping = useLyricCraft((state) => state.rapping);
  const rapProblem = useLyricCraft((state) => state.rapProblem);

  useEffect(() => {
    if (!open) return;
    const listener = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      closeFlow();
    };
    document.addEventListener('keydown', listener);
    return () => {
      document.removeEventListener('keydown', listener);
    };
  }, [open]);

  if (!open) return null;
  const sung = craft !== null && craft.flow.length > 0;
  const prosody = craft?.prosody;
  const weak = prosody?.weak
    .map(({ word, line }) => `${word} (${t('lyrics.lineN', { n: line + 1 })})`)
    .join(', ');
  return createPortal(
    <section
      className="wavelyne-flow"
      aria-label={t('score:songTools.flow')}
      data-testid="flow-grid"
    >
      <header className="wavelyne-flow-head">
        <h3 className="wavelyne-flow-title">{t('score:songTools.flow')}</h3>
        {sung && (
          <span className="wavelyne-flow-pocket" data-testid="flow-pocket">
            {pocketText(t, craft.pocket.lean, craft.pocket.off)}
          </span>
        )}
        {sung && prosody !== undefined && (
          <span
            className="wavelyne-flow-prosody"
            title={[
              t('score:songTools.prosodyTitle', { percent: prosody.percent }),
              weak ? t('score:songTools.prosodyWeak', { words: weak }) : '',
            ]
              .filter(Boolean)
              .join('\n')}
            data-testid="flow-prosody"
          >
            {t('score:songTools.prosody', { percent: prosody.percent })}
          </span>
        )}
        {/* ⛔ THE LAYOUT PASS (TASK-437I): *Rap it* is the flow grid's ONE rendered key. */}
        {sung && (
          <HardButton
            primary
            data-testid="flow-rap-it"
            data-tip={take === null ? t('lyrics.rapPick') : t('lyrics.rapTitle')}
            aria-label={take === null ? t('lyrics.rapPick') : t('lyrics.rapTitle')}
            disabled={take === null || rapping}
            onClick={() => {
              if (take !== null) void rapIt(track, take);
            }}
          >
            {t('score:lessons.listen.rapIt')}
          </HardButton>
        )}
        {rapping && (
          <span className="wavelyne-flow-pocket" role="status">
            {t('lyrics.rapping')}
          </span>
        )}
        {!rapping && rapped !== null && (
          <span className="wavelyne-flow-pocket" role="status" data-testid="flow-rapped">
            {t('score:lessons.listen.rapped', {
              matched: rapped.matched,
              syllables: rapped.syllables,
            })}{' '}
            · {pocketText(t, rapped.lean, rapped.off)}
          </span>
        )}
        {!rapping && rapProblem !== null && (
          <span className="wavelyne-flow-problem" role="status" data-testid="flow-rap-problem">
            {rapProblem}
          </span>
        )}
        <IconButton
          glyph="cancel"
          size="sm"
          label={t('lyrics.flowClose')}
          shortcut="Esc"
          testId="flow-close"
          onClick={closeFlow}
        />
      </header>
      {sung ? (
        <Rows craft={craft} rapped={rapped} />
      ) : (
        <p className="wavelyne-flow-hint" data-testid="flow-empty">
          {t('lyrics.flowEmpty')}
        </p>
      )}
    </section>,
    document.body,
  );
}
