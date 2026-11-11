/**
 * The Categories screen — EXP-03, and the § 9 gates it is responsible for.
 *
 * ⛔ **Gates 11, 12 and 13 live here.** 12 asserts the order *is* alphabetical
 * rather than whatever `Place::ALL` happened to list; 13 asserts the count on a
 * row is the count the roster gave, so the browser and the roster cannot drift;
 * 11 asserts a category this build has never seen lands in its alphabetical
 * place rather than being appended.
 *
 * ⚠ **Every one of these was watched failing first**, against the screen as it
 * shipped: it drew `home.places` in backend order, rendered no count at all, and
 * had no headings for a sticky rule to apply to.
 */

import { render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

/*
  ⛔⛔ **THE REAL CATALOGUES, AND THE GATE IS WORTHLESS WITHOUT THEM.**

  Every other test in this folder runs with no i18next instance, so `t()` echoes
  the key it was given. ⚠ That would quietly gut gate 12: the keys are
  `places.audioEffects`, `places.drumPacks`, `places.instruments`,
  `places.midiEffects`, `places.plugins` — **already in alphabetical order by
  key**, so a sort comparing echoed keys passes whether the screen sorts the
  shown names or not, and goes on passing after the sort is deleted.

  ▶ A side-effect import initialises the same instance the app uses, so the
  order asserted below is the order a producer reads.
*/
import '../../i18n';
import { Browser } from './Browser';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';

/**
 * ⚠ **Deliberately NOT in `Place::ALL`'s order.** If the screen ever stops
 * sorting, these arrive instruments-first and gate 12 says so.
 */
const HOME: Home = {
  places: [
    { place: 'instruments', labelKey: 'places.instruments', count: 14, needsNotes: true },
    { place: 'drumPacks', labelKey: 'places.drumPacks', count: 11, needsNotes: false },
    { place: 'audioEffects', labelKey: 'places.audioEffects', count: 45, needsNotes: false },
    { place: 'midiEffects', labelKey: 'places.midiEffects', count: 16, needsNotes: true },
    { place: 'plugins', labelKey: 'places.plugins', count: 3, needsNotes: false },
  ],
  roots: [
    // ⚠ An unplugged external drive, and a folder that is there.
    { name: 'Orchid', path: 'D:\\Packs\\Soundlab — Orchid', available: false },
    { name: 'Splice', path: 'C:\\Users\\mike\\Splice', available: true },
  ],
  kits: [],
};

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  useBrowser.setState({ home: HOME });
});

const shownNames = (): string[] =>
  within(screen.getByTestId('browser-places'))
    .getAllByRole('button')
    .map((button) => button.textContent ?? '');

describe('gate 12 — the categories are in alphabetical order', () => {
  it('sorts by the shown name, not by the order the backend listed them', () => {
    render(<Browser />);

    // ⛔ **Asserted as a sequence, not as a set.** `toContain` five times passes
    // on any ordering at all, which is exactly how an ordering gate ships green
    // while the screen is wrong.
    const names = shownNames();
    expect(names).toHaveLength(5);
    expect(names.map((n) => n.replace(/\d+|›/g, '').trim())).toEqual([
      'Audio Effects',
      'Drum Packs',
      'Instruments',
      'MIDI Effects',
      'Plugins',
    ]);
  });

  it('⛔ the backend order is NOT alphabetical, so the sort is load-bearing', () => {
    // ⚠ This is the guard on the test above: if `Place::ALL` were already
    // alphabetical, gate 12 would pass without the screen sorting anything and
    // would go on passing after the sort was deleted.
    expect(HOME.places.map((p) => p.place)).not.toEqual(
      [...HOME.places].map((p) => p.place).sort(),
    );
  });
});

describe('gate 13 — a count on a row is the roster’s count', () => {
  it('draws the number the backend gave for every place', () => {
    render(<Browser />);

    for (const row of HOME.places) {
      const button = screen.getByTestId(`browser-place-${row.place}`);
      expect(button.textContent).toContain(String(row.count));
    }
  });

  it('⛔ renders a count at all — the screen shipped drawing none', () => {
    render(<Browser />);
    expect(screen.getAllByTestId('browser-place-count')).toHaveLength(5);
  });
});

describe('gate 11 — a category this build has never seen', () => {
  it('appears in its alphabetical place rather than being appended', () => {
    useBrowser.setState({
      home: {
        ...HOME,
        // A place a later version added. ⚠ Its label key is absent from the
        // catalogue, so i18n echoes the key — which still sorts, and still
        // proves the row is not dropped.
        places: [
          ...HOME.places,
          { place: 'blueprints' as never, labelKey: 'Blueprints', count: 2, needsNotes: false },
        ],
      },
    });
    render(<Browser />);

    const names = shownNames().map((n) => n.replace(/\d+|›/g, '').trim());
    expect(names).toHaveLength(6);
    expect(names.indexOf('Blueprints')).toBe(1); // after Audio Effects, before Drum Packs
    expect(names.indexOf('Blueprints')).toBeLessThan(names.indexOf('Drum Packs'));
  });
});

describe('§ 3 — folders are listed by name, with the path only as a title', () => {
  it('draws the name and hides the path on the tooltip (gate 8)', () => {
    render(<Browser />);

    // ⚠ Read the NAME element rather than the row's whole text — the row also
    // carries the unplugged mark, and asserting on `textContent` would make this
    // gate about the mark's wording instead of about the path staying off screen.
    const roots = within(screen.getByTestId('browser-roots')).getAllByRole('button');
    const names = roots.map((r) => r.querySelector('.wavelyne-browser-name')?.textContent);
    expect(names).toEqual(['Orchid', 'Splice']);
    // ⛔ The path is a string that pushes every row off a 280px rail. It rides
    // on the tooltip — the kit's, TASK-437I — for two folders that share a name.
    expect(roots[0]).toHaveAttribute('data-tip', 'D:\\Packs\\Soundlab — Orchid');
    expect(roots[0]).not.toHaveAttribute('title');
    expect(roots[0]?.textContent).not.toContain('Soundlab');
  });
});

describe('§ 3 — an unplugged drive keeps its place and is marked', () => {
  it('⛔ does not remove the row', () => {
    render(<Browser />);

    // A producer who unplugged their sample disk has not left the library.
    const roots = within(screen.getByTestId('browser-roots')).getAllByRole('button');
    expect(roots).toHaveLength(2);
    expect(roots[0]?.textContent).toContain('Orchid');
  });

  it('marks it with a word, not only a colour', () => {
    render(<Browser />);

    const gone = screen.getAllByTestId('browser-root-gone');
    expect(gone).toHaveLength(1);
    expect(gone[0]?.textContent).toBe('Unavailable');
    // ⚠ And the folder that IS there carries no mark.
    expect(screen.getByTestId('browser-roots').textContent).toContain('Splice');
  });

  it('⚠ stays removable — forgetting an unplugged folder is a real thing to want', () => {
    render(<Browser />);

    const roots = within(screen.getByTestId('browser-roots')).getAllByRole('button');
    // A `disabled` button cannot be right-clicked, so the row must not be one.
    expect(roots[0]).not.toBeDisabled();
  });
});

describe('§ 3 — one scroller, categories first, with headings between', () => {
  it('puts both lists inside a single scrolling pane', () => {
    render(<Browser />);

    const scroller = screen.getByTestId('browser-categories');
    // ⛔ Two panes with their own scrollbars would each take half the rail —
    // the thing § 3 rules out by name.
    expect(within(scroller).getByTestId('browser-places')).toBeInTheDocument();
    expect(within(scroller).getByTestId('browser-roots')).toBeInTheDocument();
    expect(within(scroller).getByTestId('browser-add-folder')).toBeInTheDocument();
  });

  it('heads each list, so folder names cannot read as more categories', () => {
    render(<Browser />);

    const headings = screen.getAllByRole('heading');
    expect(headings.map((h) => h.textContent)).toEqual(['Categories', 'Folders']);
  });

  it('⛔ `+ Add Folder` sits BELOW the categories, inside the pane', () => {
    render(<Browser />);

    const scroller = screen.getByTestId('browser-categories');
    const places = screen.getByTestId('browser-places');
    const add = screen.getByTestId('browser-add-folder');

    // `compareDocumentPosition` rather than reading indices out of a query:
    // the question is "is it after", and that is what the DOM can answer.
    expect(places.compareDocumentPosition(add) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(scroller.contains(add)).toBe(true);
  });
});
