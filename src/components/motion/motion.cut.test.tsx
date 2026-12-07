/**
 * § F-22's two rules, as gates.
 *
 * 1. ⛔ **Never a second wipe implementation.** One gesture everywhere is the
 *    whole premise — "a signature recognisable from a two-second clip" — and it
 *    survives exactly as long as nobody hand-rolls a `clip-path` for one modal
 *    in a hurry. That is a scan, because it is not a claim a reviewer can hold
 *    in their head across a codebase.
 *
 * 2. ⛔ **Reduced motion is a different path, not a faster one.** The wipe layer
 *    is never mounted under the setting, and neither is the blade. Shortening
 *    the duration would still move a blade across the screen, just briefly,
 *    which is exactly what makes somebody with a vestibular disorder ill.
 */

import { act, render, screen } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { isTestFile, walk } from '../../test/files';
import { stripComments } from '../../styles/tokens.parse';

import { CutSweep } from './Cut';
import { useCut } from './useCut';

/**
 * A minimal consumer of `useCut`.
 *
 * ⚠ There is no `<Cut>` wrapper to test any more, and its absence is the
 * point: `.wavelyne-cut` sets `mask-image`, which creates a stacking context, so a
 * modal wrapped in one had its scrim trapped inside it and the layout's
 * splitters painted over the dialog. Every consumer now puts the class on its
 * own element — which is what this stands in for.
 */
function Subject({ show, children }: { show: boolean; children: React.ReactNode }) {
  const cut = useCut(show);
  if (!cut.rendered) return null;
  if (cut.className === 'wavelyne-fade') {
    return (
      <div className="wavelyne-fade" data-cut={cut.direction} data-testid="subject">
        {children}
      </div>
    );
  }
  return (
    <div className="wavelyne-cut" data-cut={cut.direction} data-testid="subject">
      {children}
    </div>
  );
}

const SRC = join(__dirname, '..', '..');

/**
 * A file's code, without its prose.
 *
 * ⚠ Watched happening: the first version of this scan flagged `tokens.css`,
 * whose comment **explains why `clip-path` is not used**. A gate that fires on
 * its own documentation is a gate somebody deletes rather than reads — and the
 * glyph token test learned the same lesson one directory over.
 */
const codeOf = (file: string): string =>
  stripComments(readFileSync(file, 'utf8')).replace(/\/\/.*$/gm, '');

/** Makes `prefers-reduced-motion: reduce` match, the way a real setting would. */
function setReducedMotion(reduced: boolean): void {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn((query: string) => ({
      matches: reduced && query.includes('prefers-reduced-motion'),
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
}

afterEach(() => {
  setReducedMotion(false);
});

describe('§ F-22: one wipe, and only one', () => {
  const stylesheets = walk(SRC).filter((file) => file.endsWith('.css'));
  const components = walk(SRC).filter((file) => /\.tsx?$/.test(file) && !isTestFile(file));

  it('finds files to scan at all', () => {
    expect(stylesheets.length).toBeGreaterThan(2);
    expect(components.length).toBeGreaterThan(5);
  });

  it('declares every cut keyframe in one stylesheet', () => {
    const declaring = stylesheets
      .filter((file) => /@keyframes\s+wavelyne-(cut|blade)/.test(codeOf(file)))
      .map((file) => relative(SRC, file).replaceAll('\\', '/'));
    expect(declaring).toEqual(['styles/motion.css']);
  });

  /**
   * ⛔ **The stylesheets allowed to clip, and why each one is.**
   *
   * ▶ `clip-path` and `mask-image` are how a second wipe gets written. This
   * list is what the rule here always said would happen — *"legitimate
   * elsewhere one day — a waveform clip, a meter mask — and when that day comes
   * this list grows **with a reason beside it**"*. That day came for the
   * browser's preview player.
   *
   * ⚠ **A reason, not a name.** An entry with no sentence beside it is a
   * suppression, and the next person cannot tell a considered exception from
   * somebody making a red test go quiet.
   */
  const MAY_CLIP: Readonly<Record<string, string>> = {
    'styles/motion.css': 'the wipe itself',
    // ⛔ **Not a wipe: a static clip that never animates.** The preview
    // waveform draws its outline twice and clips the second copy to
    // `--preview-progress`, so the part already played sits on a different
    // ground. It changes when the playhead moves and at no other time — no
    // transition, no keyframe, no duration on it. ⚠ Ported from Freally MIDI
    // Master, where the same rule and the same clip coexist.
    'styles/preview.css': 'the played part of the preview waveform',
  };

  const clipping = (): string[] =>
    stylesheets
      .filter((file) => /clip-path|mask-image/.test(codeOf(file)))
      .map((file) => relative(SRC, file).replaceAll('\\', '/'));

  it('lets no stylesheet but the listed ones reach for a wipe', () => {
    const offenders = clipping().filter((name) => MAY_CLIP[name] === undefined);
    expect(offenders, `a second wipe lives here:\n${offenders.join('\n')}`).toEqual([]);
  });

  it('⛔ every stylesheet allowed to clip still exists and still clips', () => {
    // ⚠ **A list that outlives its entries is a list nobody trusts.** An
    // allowance for a file that has since stopped clipping is a hole left open
    // for whatever lands in it next.
    const live = new Set(clipping());
    const stale = Object.keys(MAY_CLIP).filter((name) => !live.has(name));
    expect(stale, `allowed to clip and no longer does:\n${stale.join('\n')}`).toEqual([]);
  });

  it('lets no component animate a wipe inline', () => {
    const offenders = components
      .filter((file) => /clipPath|maskImage|WebkitMaskImage/.test(codeOf(file)))
      .map((file) => relative(SRC, file).replaceAll('\\', '/'));
    expect(offenders, `a component rolls its own wipe:\n${offenders.join('\n')}`).toEqual([]);
  });

  it('wipes IN to the opaque end and OUT to the transparent one', () => {
    // ⛔ **The bug this exists for.** The mask is three times the box: at
    // `0% 0%` the element shows the gradient's transparent third and is
    // **invisible**; at `100% 100%` it shows the opaque third and is fully
    // drawn. These were the wrong way round for a whole task — every modal,
    // every region and the splash faded to blank about 260 ms after appearing,
    // while staying perfectly clickable, because CSS masking does not affect hit
    // testing. `toBeVisible()`, `click()` and every attribute assertion in the
    // suite went on passing over an empty window. It was found by looking at a
    // screenshot.
    const css = readFileSync(join(SRC, 'styles', 'motion.css'), 'utf8');

    /**
     * The `from` and `to` mask positions of one keyframe block.
     *
     * ⚠ Found by `indexOf` rather than by a constructed `RegExp`. A pattern
     * built in a template literal silently loses its backslashes — `\s` becomes
     * a plain `s` — so the first version of this matched nothing, returned
     * `undefined` for both ends, and would have failed *whatever* the CSS said.
     */
    const framesOf = (name: string) => {
      const at = css.indexOf(`@keyframes ${name}`);
      expect(at, `motion.css has no @keyframes ${name}`).toBeGreaterThanOrEqual(0);
      const body = css.slice(at, css.indexOf('\n}', at));
      const positions = [...body.matchAll(/[^-]mask-position:\s*([^;]+);/g)].map((match) =>
        (match[1] ?? '').trim(),
      );
      expect(positions.length, `${name} sets no mask-position`).toBe(2);
      return { from: positions[0], to: positions[1] };
    };

    const entering = framesOf('wavelyne-cut-in');
    const leaving = framesOf('wavelyne-cut-out');

    expect(entering.to, 'an entrance must end fully drawn').toBe('100% 100%');
    expect(entering.from, 'an entrance must start hidden').toBe('0% 0%');
    expect(leaving.to, 'an exit must end hidden').toBe('0% 0%');
    expect(leaving.from, 'an exit must start fully drawn').toBe('100% 100%');
  });

  it('never lets the blade take a click', () => {
    // ⛔ § F-22: the cut never blocks input. A full-screen overlay that eats
    // clicks for 260 ms is a modal that cannot be dismissed by the first person
    // who tries — and it is invisible in every screenshot.
    const css = readFileSync(join(SRC, 'styles', 'motion.css'), 'utf8');
    const blade = /\.wavelyne-blade\s*\{([^}]*)\}/.exec(css);
    const sweep = /\.wavelyne-sweep\s*\{([^}]*)\}/.exec(css);
    expect(blade?.[1], 'the blade has no pointer-events rule').toMatch(/pointer-events:\s*none/);
    expect(sweep?.[1], 'the sweep has no pointer-events rule').toMatch(/pointer-events:\s*none/);
  });
});

describe('§ F-22: reduced motion is a different tree', () => {
  it('mounts the wipe layer when motion is allowed', () => {
    setReducedMotion(false);
    render(
      <Subject show>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveClass('wavelyne-cut');
    expect(screen.getByTestId('subject')).not.toHaveClass('wavelyne-fade');
  });

  it('never mounts the wipe layer under the setting', () => {
    // ⛔ THE assertion. Not "the duration is shorter" — the class that carries
    // the mask is not on the element at all.
    setReducedMotion(true);
    render(
      <Subject show>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveClass('wavelyne-fade');
    expect(screen.getByTestId('subject')).not.toHaveClass('wavelyne-cut');
  });

  it('renders no sweep at all under the setting', () => {
    setReducedMotion(true);
    const { container } = render(<CutSweep direction="in" />);
    // ⛔ Nothing, not a hidden something. The theme still changes; a blade does
    // not cross the screen while it does.
    expect(container).toBeEmptyDOMElement();
  });

  it('renders the sweep when motion is allowed', () => {
    setReducedMotion(false);
    render(<CutSweep direction="in" />);
    expect(screen.getByTestId('cut-sweep')).toBeInTheDocument();
    expect(screen.getByTestId('cut-sweep').firstElementChild).toHaveClass('wavelyne-blade');
  });

  it('keeps its children mounted while it leaves', () => {
    // ⚠ The whole reason `useCut` exists. React unmounts immediately, so an
    // exit animation needs something that outlives the decision to remove it.
    const { rerender } = render(
      <Subject show>
        <p>content</p>
      </Subject>,
    );
    rerender(
      <Subject show={false}>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveAttribute('data-cut', 'out');
    expect(screen.getByText('content')).toBeInTheDocument();
  });
});

describe('⛔ the mask is on only while the wipe runs (TASK-430A)', () => {
  // ▶ The Lessons region's wipe kept `data-cut="in"` for as long as the panel
  // was shown, so its mask — a stacking context — stayed on at rest and
  // clipped a fixed-position child (the Listen dialog, portalled out for it in
  // 425.5b; the arrangement's ClipMenu still inside). At rest it is `rest`,
  // which no mask rule matches.
  afterEach(() => {
    vi.useRealTimers();
  });

  it('settles to rest once the entry has run, and wipes again on the next show', () => {
    vi.useFakeTimers();
    setReducedMotion(false);
    const { rerender } = render(
      <Subject show>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveAttribute('data-cut', 'in');
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(screen.getByTestId('subject'), '⛔ the mask stayed on at rest').toHaveAttribute(
      'data-cut',
      'rest',
    );
    rerender(
      <Subject show={false}>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveAttribute('data-cut', 'out');
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    rerender(
      <Subject show>
        <p>content</p>
      </Subject>,
    );
    expect(screen.getByTestId('subject')).toHaveAttribute('data-cut', 'in');
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(screen.getByTestId('subject')).toHaveAttribute('data-cut', 'rest');
  });

  it('no mask rule matches a cut at rest', () => {
    const css = stripComments(readFileSync(join(SRC, 'styles', 'motion.css'), 'utf8'));
    expect(css).not.toMatch(/data-cut='rest'/);
    expect(css).toMatch(
      /\.wavelyne-cut\[data-cut='in'\],\s*\.wavelyne-cut\[data-cut='out'\]\s*\{\s*-webkit-mask-image/,
    );
  });
});
