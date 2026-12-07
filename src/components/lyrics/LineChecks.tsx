/**
 * ⛔⛔ **ONE LINE OF THE LANE, WITH ITS CHECKS ON IT** — TASK-395, FR-109
 * (Freally Handscore's FR-091, FR-128).
 *
 * A line block's words, its syllables drawn as the marks read them
 * (`lyrics/marks.ts`, the marks themselves never shown), and — each by its own
 * toggle, all from `lyrics_craft` (`lyrics/craft.ts`):
 *
 * - **Stress**: the syllable each word of two or more is stressed on, bold and
 *   overlined — a shape as well as a weight, never colour alone;
 * - **Rhymes**: the line's last word in its rhyme's colour, its letter in its
 *   section's scheme before it, and the section's whole scheme on its first
 *   line; a stock phrase flagged *common*, never wrong;
 * - **the fit**, always where the track plays notes: the line's syllables
 *   against the notes its span covers — fits, *n* too many, *n* free — and a
 *   word a rest breaks.
 *
 * ⛔ **Every finding is Rust's**: nothing here stresses, rhymes or counts.
 * Each one is said in the block's title as well as drawn (WCAG 1.4.1).
 */

import { useTranslation } from 'react-i18next';

import type { LyricLine } from '../../bindings/LyricLine';
import type { LyricLineCraft } from '../../bindings/LyricLineCraft';
import type { LyricSection } from '../../bindings/LyricSection';
import type { CraftView } from '../../lyrics/craft';
import { marks } from '../../lyrics/marks';

import { fitSentence } from './checks';

/** ⛔ One line's words, with the checks the toggles show. */
export function LineChecks({
  line,
  craft,
  section,
  index,
  view,
}: {
  line: LyricLine;
  craft: LyricLineCraft | undefined;
  section: LyricSection | undefined;
  index: number;
  view: CraftView;
}) {
  const { t } = useTranslation();
  // ⚠ No checks yet (nothing answered): the line as the sheet holds it.
  if (craft === undefined) return <>{line.text}</>;
  const read = marks(line.text);
  // ⚠ Where the line's last word starts: its syllables take the rhyme's colour.
  let lastWord = 0;
  read.forEach((mark, i) => {
    if (mark.wordStart) lastWord = i;
  });
  const rhyme = view.rhymes ? craft.rhyme?.kind : undefined;
  const fit = fitSentence(t, craft);
  return (
    <>
      {view.rhymes && section !== undefined && section.first === index && section.scheme !== '' && (
        <span className="wavelyne-lyric-scheme" data-testid={`lyric-scheme-${index}`}>
          {section.scheme}
        </span>
      )}
      {view.rhymes && craft.letter !== null && (
        <span className="wavelyne-lyric-letter" data-testid={`lyric-letter-${index}`}>
          {craft.letter}
        </span>
      )}
      {read.map((mark, i) => (
        <span
          key={i}
          className="wavelyne-lyric-syllable"
          data-stressed={view.stress && craft.stressed.includes(i) ? true : undefined}
          data-rhyme={rhyme !== undefined && i >= lastWord ? rhyme : undefined}
          data-testid={`lyric-syllable-${index}-${i}`}
        >
          {mark.text}
        </span>
      ))}
      {view.rhymes && craft.common.length > 0 && (
        <span className="wavelyne-lyric-common">{t('score:songTools.common')}</span>
      )}
      {fit !== undefined && craft.fit !== null && (
        <span
          className="wavelyne-lyric-fit"
          data-fit={craft.fit.kind}
          data-fitted={craft.fitted}
          data-broken={craft.broken.length > 0 ? true : undefined}
          data-testid={`lyric-fit-${index}`}
        >
          {craft.fit.kind === 'long'
            ? `+${craft.fit.by}`
            : craft.fit.kind === 'free'
              ? `−${craft.fit.notes}`
              : `${craft.asks}/${craft.notes}`}
        </span>
      )}
    </>
  );
}
