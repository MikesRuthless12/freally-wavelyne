/**
 * ⛔⛔ **THE STAGE FOR EVERYONE** — Phase M3, TASK-386 (charter rule 6; PRD FR-104 and § 8.10;
 * Handscore's FR-043): every control reachable by keyboard and named for a screen reader, the
 * stage itself named for what it shows, a live region only where something really changes,
 * reduced motion honoured with no glide, and both themes readable. The app leg's `@stage.a11y`.
 *
 * ▶ **axe over the stage in each of its states** (§ 8.10: empty, loading, standing — a piano, a
 * guitar, a bass, the pads, the kit — live, standing still, and the fallback), in both themes,
 * under the AA rule set `e2e/a11y.spec.ts` uses. The real `StagePanel` and `StageView`, on a fake
 * stage (`test/fakeStage.ts`) and a fake bridge.
 *
 * ⚠ **What axe cannot do here.** jsdom lays nothing out, so axe's colour contrast can only come
 * back undecided, never a violation, and the markup is the same in both themes. So the contrast is
 * measured where it is decided — every colour `stage.css` draws text in, on every ground it draws
 * on, from the tokens of each theme (`styles/tokens.parse.ts`), the canvas's focus ring with them —
 * and the two themes' axe runs hold the markup to the rules in each. Anything else axe leaves
 * undecided fails, unless jsdom is why ([`JSDOM_UNDECIDED`]). The release window's own contrast is
 * the app leg's.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import GENERATIONS from '../score/test/ipc-generations.json';
import type { ArrangementView } from '../bindings/ArrangementView';
import type { Arrangement, HandPlan } from '../bindings/score';
import type { SheetsAnswer, StageAnswer, StageStand } from '../score/lib/bridge-types';
import type * as BackendModule from '../lib/backend';
import type * as TransportModule from '../score/state/transport';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';
import { useArrangement, useMixer } from '../state/seam';
import {
  contrastRatio,
  resolveColour,
  stripComments,
  themeDeclarations,
} from '../styles/tokens.parse';
import { resetFollowForTest } from './follow';
import { kitPick } from '../test/kit';
import { useLiveStage } from './live';
import { calls, fakeModule, standHands, told, webgl2 } from './test/fakeStage';
import { resetViewsForTest, setView } from './views';
import { StagePanel } from './StagePanel';

/** The bridge (`stage_get`), answering what the case stands. */
const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn((_command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(undefined),
  ),
}));
vi.mock('../score/lib/ipc', () => ({ invoke }));
vi.mock('../state/mixer', () => ({
  pressSolo: vi.fn(() => Promise.resolve()),
  soloAlone: vi.fn(() => Promise.resolve()),
}));
vi.mock('../score/state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  followTransport: () => () => undefined,
}));
/** The stage's door: a stage that keeps what it is told. */
const door = vi.hoisted(() => ({ loadStage: vi.fn() }));
vi.mock('./open', () => door);
/** The app's commands the live keys ask (`keys_held`, `midi_input_wheels`). */
const backend = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string): Promise<unknown> => Promise.resolve(undefined)),
}));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<typeof BackendModule>()),
  callBackend: backend.callBackend,
}));
/** WebView2 (`true`) unless a case stands the stage in WebKit (`lib/paints3d.ts`). */
const engine = vi.hoisted(() => ({ paints3d: vi.fn(() => true) }));
// ⚠ The rule's other parts are the real ones (`stage/plays.ts` asks them when this answers no).
vi.mock('../lib/paints3d', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  ...engine,
}));

/** The AA rule set, as `e2e/a11y.spec.ts` runs it over the window. */
const RULES = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

/**
 * ⚠ **What jsdom leaves axe unable to decide, each for its own reason** — and nothing else may be
 * left undecided (below):
 *
 * - `form-field-multiple-labels`: jsdom's selector engine matches `label[for=""]` — axe's query for
 *   a field with no `id` — to every `<label>` on the page, so each header select reads as having
 *   all of them (2026-10-31: the follow picker "labelled" by the toggles' rows). Each has one, its
 *   own wrapper, and its name is held by the keyboard cases below.
 */
const JSDOM_UNDECIDED = new Set(['form-field-multiple-labels']);

/**
 * axe over `root`: each violation, by rule and element, with why — and anything axe could not
 * decide that jsdom does not explain, so an undecided rule is never a silent pass.
 *
 * ⚠ `color-contrast` is off here: with no layout it errors on every node and can only come back
 * undecided. The contrast is measured where it is decided, from the tokens (the last `describe`).
 */
async function violations(root: Element): Promise<string[]> {
  const result = await axe.run(root, {
    runOnly: { type: 'tag', values: RULES },
    rules: { 'color-contrast': { enabled: false } },
  });
  const said = (kind: string, id: string, nodes: axe.NodeResult[]) =>
    nodes.map(
      ({ target, failureSummary }) => `${kind}${id} at ${target.join(' ')}: ${failureSummary}`,
    );
  return [
    ...result.violations.flatMap(({ id, nodes }) => said('', id, nodes)),
    ...result.incomplete
      .filter(({ id }) => !JSDOM_UNDECIDED.has(id))
      .flatMap(({ id, nodes }) => said('undecided: ', id, nodes)),
  ];
}

/** The project's tracks: `[id, kind, name, drumKit?, armed?]`. */
function project(tracks: [string, string, string, boolean?, boolean?][]): void {
  useArrangement.setState({
    view: {
      tracks: tracks.map(([id, kind, name, drumKit = false, armed = false]) => ({
        id,
        kind,
        name,
        drumKit,
        armed,
        soloed: false,
      })),
    } as unknown as ArrangementView,
  });
}

/** `stage_get`'s answer, standing `stand`. */
const answer = (stand: StageStand): StageAnswer => ({
  revision: '1',
  song: {
    arrangement: { id: '1', bpm: 120, loopTicks: 3840, parts: [] } as unknown as Arrangement,
    handPlan: { arrangementId: '1', events: [] } as unknown as HandPlan,
    stand,
  },
});

/** `sheets_get`'s answer for a song with no sheet: the stage's music desk asks for it too. */
const NO_SHEETS: SheetsAnswer = { song: { revision: '0', maps: null }, tracks: [], stamp: '0' };

/**
 * ⛔ The bridge standing `stand`: `stage_get` answers it, and the desk's `sheets_get` holds no
 * sheet (one answer for every command handed the desk the stage's: 28 rejections, M4's close).
 */
function stands(stand: StageStand): void {
  invoke.mockImplementation((command: string) =>
    Promise.resolve(command === 'sheets_get' ? NO_SHEETS : answer(stand)),
  );
}

/** A guitar's or a bass's stand. */
function neck(asset: string, model: string, plays: string, strings: number): StageStand {
  const card = GENERATIONS.instruments.find((c) => c.asset === asset)!;
  return {
    kind: 'guitar',
    card: { asset, model, fretted: card.fretted! },
    plays,
    strings,
  } as StageStand;
}

const PAD_NOTES = Array.from({ length: 16 }, (_, i) => 36 + i);

/** What each standing state stands, on which track. */
const STANDS = {
  piano: { track: 'k', stand: { kind: 'piano', piano: 'grand' } as StageStand },
  guitar: { track: 'k', stand: neck('electric', 'electric', 'melody', 6) },
  bass: { track: 'k', stand: neck('pluckBass', 'pluckBass5', 'bass', 5) },
  pads: { track: 'd', stand: { kind: 'pads', notes: PAD_NOTES } as StageStand },
  kit: { track: 'd', stand: { kind: 'kit', leftHanded: false } as StageStand },
} as const;

/** The panel following `track` with `stand` standing, its stage up and every model in. */
async function standing(
  { track, stand }: { track: string; stand: StageStand },
  armed = false,
): Promise<void> {
  project([
    ['k', 'midi', 'Keys', false, armed && track === 'k'],
    ['d', 'midi', 'Drums', true, armed && track === 'd'],
  ]);
  stands(stand);
  useMixer.setState({ selected: track });
  render(<StagePanel />);
  const kind =
    stand.kind === 'guitar' ? 'setGuitar' : stand.kind === 'piano' ? 'setPiano' : 'setPads';
  await waitFor(() => expect(calls(kind).length).toBeGreaterThan(0));
  await waitFor(() => expect(screen.queryByTestId('stage-loading')).toBeNull());
  // ⚠ What the bridge answered stands, not the grand at rest before it.
  await waitFor(() => expect(screen.getByTestId('stage')).not.toHaveAccessibleName('Stage'));
}

beforeEach(() => {
  told.length = 0;
  invoke.mockReset();
  backend.callBackend.mockReset();
  backend.callBackend.mockResolvedValue(undefined);
  door.loadStage.mockReset();
  door.loadStage.mockResolvedValue(fakeModule());
  engine.paints3d.mockReturnValue(true);
  resetFollowForTest();
  resetViewsForTest();
  resetPreferencesForTest();
  useLiveStage.setState({ stage: null });
  useMixer.setState({ selected: null });
  webgl2(true);
  document.documentElement.style.setProperty('--color-bg', 'rgb(9, 12, 9)');
  document.documentElement.style.setProperty('--color-focus', 'rgb(1, 2, 3)');
});

afterEach(() => {
  vi.restoreAllMocks();
  document.documentElement.style.removeProperty('--color-bg');
  document.documentElement.style.removeProperty('--color-focus');
});

describe('the axe harness', () => {
  it('finds what it is there to find — a green here is never a harness that runs nothing', async () => {
    const { container } = render(
      <section aria-label="Stage">
        <select data-testid="nameless">
          <option>One</option>
        </select>
      </section>,
    );
    expect((await violations(container)).join('\n')).toMatch(/^select-name at /);
  });
});

describe.each(['dark', 'light'] as const)(
  '⛔ axe over the stage, no violation — %s theme',
  (theme) => {
    beforeEach(() => {
      document.documentElement.dataset.theme = theme;
    });

    it('empty: no MIDI track to follow', async () => {
      project([['a', 'audio', 'Vox']]);
      useMixer.setState({ selected: 'a' });
      const { container } = render(<StagePanel />);
      expect(screen.getByTestId('stage-empty')).toBeVisible();
      expect(await violations(container)).toEqual([]);
    });

    it('loading: the determinate bar while the models land', async () => {
      door.loadStage.mockResolvedValue(fakeModule(false, true));
      project([['k', 'midi', 'Keys']]);
      stands(STANDS.piano.stand);
      useMixer.setState({ selected: 'k' });
      const { container } = render(<StagePanel />);
      await waitFor(() => expect(calls('setPiano').length).toBeGreaterThan(0));
      expect(screen.getByTestId('stage-loading')).toBeVisible();
      expect(await violations(container)).toEqual([]);
      act(() => standHands());
    });

    it.each(Object.keys(STANDS) as (keyof typeof STANDS)[])('standing: %s', async (name) => {
      await standing(STANDS[name]);
      expect(await violations(document.body)).toEqual([]);
    });

    it('live: the keys answering, the wheels read out', async () => {
      backend.callBackend.mockImplementation((command: string) =>
        Promise.resolve(
          command === 'keys_held'
            ? [60]
            : command === 'midi_input_wheels'
              ? { bend: 2, modulation: 0.5, pressure: 0 }
              : true,
        ),
      );
      await standing(STANDS.piano, true);
      await screen.findByTestId('stage-wheels');
      expect(await violations(document.body)).toEqual([]);
    });

    it('standing still, where the engine cannot composite in 3D (TASK-385)', async () => {
      engine.paints3d.mockReturnValue(false);
      await standing(STANDS.piano);
      expect(screen.getByTestId('stage-still')).toBeVisible();
      expect(await violations(document.body)).toEqual([]);
    });

    it('the fallback: no WebGL2', async () => {
      webgl2(false);
      project([['k', 'midi', 'Keys']]);
      stands(STANDS.piano.stand);
      useMixer.setState({ selected: 'k' });
      const { container } = render(<StagePanel />);
      expect(screen.getByTestId('stage-fallback')).toBeVisible();
      expect(await violations(container)).toEqual([]);
    });
  },
);

describe('⛔ every control reachable by keyboard, in the header’s order, and named', () => {
  /** Tab from the top of the page through the panel: each stop, by its test id. */
  async function stops(): Promise<string[]> {
    const user = userEvent.setup();
    const seen: string[] = [];
    for (let i = 0; i < 20; i += 1) {
      await user.tab();
      const at = document.activeElement as HTMLElement | null;
      const id = at?.dataset.testid;
      if (at === null || at === document.body || id === undefined || seen.includes(id)) break;
      seen.push(id);
    }
    return seen;
  }

  it('a piano: the track, the instrument, its labels and fingers, the view, then the stage', async () => {
    await standing(STANDS.piano);
    // ⛔ A segmented switch (TASK-437I) is one stop: its chosen segment.
    expect(await stops()).toEqual([
      'stage-follow',
      'stage-instrument',
      'stage-labels-all',
      'stage-finger-numbers',
      'stage-view-shot',
      'stage-quality-auto',
      'stage-skin-tone-3',
      'stage',
    ]);
    const named: [string, string | RegExp][] = [
      // ⛔ TASK-437J: the kit's multi-select — its name, then what it holds (*All*).
      ['stage-follow', 'Follow All'],
      // ⚠ A kit dropdown is named by its label and what it holds; its fuller words describe it.
      ['stage-instrument', /^Instrument/],
      ['stage-labels', 'Key labels'],
      ['stage-finger-numbers', 'Finger numbers'],
      ['stage-view-shot', /^View/],
      ['stage-quality', 'Quality'],
      ['stage-skin-tone', 'Skin tone'],
      ['stage', 'Stage: Grand Piano, following Keys'],
    ];
    for (const [id, name] of named) expect(screen.getByTestId(id)).toHaveAccessibleName(name);
  });

  it('a guitar: Plays, Backing, the player’s hand and the fret wire between', async () => {
    await standing(STANDS.guitar);
    expect(await stops()).toEqual([
      'stage-follow',
      'stage-instrument',
      'stage-plays-melody',
      'stage-backing',
      'stage-left-handed',
      'stage-fret-wire',
      'stage-fret-metal-nickelSilver',
      'stage-finger-numbers',
      'stage-view-shot',
      'stage-quality-auto',
      'stage-skin-tone-3',
      'stage',
    ]);
    const named: [string, string | RegExp][] = [
      ['stage-plays', 'Plays'],
      ['stage-backing', 'Backing'],
      ['stage-left-handed', 'Left-handed'],
      ['stage-fret-wire', /^Fret wire/],
      ['stage-fret-metal', 'Material'],
      ['stage', 'Stage: Electric Guitar, following Keys'],
    ];
    for (const [id, name] of named) expect(screen.getByTestId(id)).toHaveAccessibleName(name);
  });

  it('a five-string bass: its strings in Plays’ place', async () => {
    await standing(STANDS.bass);
    const order = await stops();
    expect(order.slice(0, 4)).toEqual([
      'stage-follow',
      'stage-instrument',
      'stage-strings-5',
      'stage-backing',
    ]);
    expect(screen.getByTestId('stage-strings')).toHaveAccessibleName('Strings');
  });

  it('the kit: the drummer’s hand after the instrument', async () => {
    await standing(STANDS.kit);
    expect(await stops()).toEqual([
      'stage-follow',
      'stage-instrument',
      'stage-kit-left-handed',
      'stage-view-shot',
      'stage-quality-auto',
      'stage-skin-tone-3',
      'stage',
    ]);
    expect(screen.getByTestId('stage-kit-left-handed')).toHaveAccessibleName('Left-handed');
    expect(screen.getByTestId('stage')).toHaveAccessibleName('Stage: Drum kit, following Drums');
  });

  it('shows each stop its ring: the page’s on the header, and no ring taken that nothing draws', () => {
    const sheet = (file: string) => stripComments(readFileSync(join(__dirname, file), 'utf8'));
    // ⚠ The header's selects wear the page's own ring (the kit's 2 px, `index.css`)…
    expect(sheet('../styles/index.css')).toMatch(
      /:focus-visible\s*\{\s*outline:\s*2px solid var\(--color-focus\)/,
    );
    // …and the only ring the stage takes away is the one its canvas draws (TASK-385).
    const taken = [...sheet('stage.css').matchAll(/([^{}]+)\{[^{}]*outline:\s*none/g)].map(
      ([, selector]) => (selector ?? '').trim(),
    );
    expect(taken).toEqual([".wavelyne-stage[data-ring='canvas']:focus-visible"]);
  });
});

describe('⛔ the stage, named for what it shows', () => {
  it('says what stands and what it follows, kept current, and how to work it', async () => {
    await standing(STANDS.piano);
    const stage = screen.getByTestId('stage');
    expect(stage).toHaveAccessibleName('Stage: Grand Piano, following Keys');
    // ⚠ Its own keys, as this machine has them mapped (`lib/shortcuts.ts`).
    expect(stage).toHaveAccessibleDescription('V and Shift+V change the view.');
    // ⚠ The picture is the stage's: a screen reader is not read it a second time.
    expect(screen.getByTestId('stage-canvas')).toHaveAttribute('aria-hidden', 'true');
    // Another piano chosen for the track: the name follows it.
    stands({ kind: 'piano', piano: 'upright' });
    kitPick('stage-instrument', 'upright');
    await waitFor(() => expect(stage).toHaveAccessibleName('Stage: Upright Piano, following Keys'));
    act(() => usePreferences.getState().update({ shortcuts: { 'stage.viewNext': 'N' } }));
    expect(stage).toHaveAccessibleDescription('N and Shift+V change the view.');
  });

  it('says, while it plays live, that a keyboard’s keys go down on it — the one door, no second bed', async () => {
    await standing(STANDS.piano, true);
    expect(screen.getByTestId('stage')).toHaveAccessibleDescription(
      "V and Shift+V change the view. Live: notes played on a MIDI keyboard, or typed while the piano roll's keyboard is open, show on the stage.",
    );
  });

  it('is plain “Stage” with nothing to stand — the fallback names why instead', () => {
    webgl2(false);
    project([['k', 'midi', 'Keys']]);
    stands(STANDS.piano.stand);
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    expect(screen.getByTestId('stage')).toHaveAccessibleName('Stage');
    expect(screen.getByTestId('stage-fallback')).toHaveAttribute('role', 'status');
  });
});

describe('⛔ a live region only where something really changes', () => {
  it('reads the wheels out on demand, never announcing every move of one', async () => {
    backend.callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'keys_held'
          ? []
          : command === 'midi_input_wheels'
            ? { bend: 2, modulation: 0, pressure: 0 }
            : true,
      ),
    );
    await standing(STANDS.piano, true);
    const wheels = await screen.findByTestId('stage-wheels');
    // ⚠ An `<output>` is a polite live region by its role: a wheel moved is dozens a second.
    expect(wheels).toHaveAttribute('aria-live', 'off');
    expect(wheels).toHaveAccessibleName("The MIDI keyboard's wheels");
  });

  it('says Auto’s lowering once, as a status — a real change', async () => {
    await standing(STANDS.piano);
    const stage = useLiveStage.getState().stage as unknown as { onQualityLowered: () => void };
    act(() => stage.onQualityLowered());
    expect(screen.getByTestId('stage-quality-lowered')).toHaveAttribute('role', 'status');
  });
});

describe('⛔ reduced motion honoured: no glide, the hands still playing', () => {
  it('cuts the camera, and never stands the stage still for it', async () => {
    act(() => usePreferences.getState().update({ motion: { speed: 'normal', reduce: 'reduce' } }));
    await standing(STANDS.piano);
    act(() => setView('top'));
    expect(calls('setView').at(-1)).toEqual(['top', 'reduce']);
    expect(calls('setReducedMotion').at(-1)).toEqual([true]);
    // ⛔ The hands carry information (§ 8.10): the song plays on, every frame.
    expect(calls('setStill')).toEqual([]);
    expect(calls('setSong').length).toBeGreaterThan(0);
  });

  it('lays no crossfade over a piano changed under reduced motion', () => {
    const css = stripComments(readFileSync(join(__dirname, 'stage.css'), 'utf8'));
    expect(css).toMatch(
      /@media \(prefers-reduced-motion: reduce\)\s*\{\s*\.wavelyne-stage-canvas \+ canvas\s*\{\s*display:\s*none/,
    );
    expect(css).toMatch(
      /html\[data-motion='reduce'\] \.wavelyne-stage-canvas \+ canvas\s*\{\s*display:\s*none/,
    );
  });
});

describe.each(['dark', 'light'] as const)('⛔ both themes: the stage readable — %s', (theme) => {
  const dark = themeDeclarations('dark');
  const mapping = theme === 'dark' ? new Map<string, string>() : themeDeclarations('light');
  const ratio = (fg: string, bg: string) => {
    const a = resolveColour(fg, dark, mapping);
    const b = resolveColour(bg, dark, mapping);
    if (a === null || b === null) throw new Error(`${fg} on ${bg} does not resolve`);
    return contrastRatio(a, b);
  };
  /** Every rule of `stage.css`: its selector, and the colour and ground it names. */
  const rules = [
    ...stripComments(readFileSync(join(__dirname, 'stage.css'), 'utf8')).matchAll(
      /([^{}]+)\{([^{}]*)\}/g,
    ),
  ].map(([, selector, body]) => ({
    selector: (selector ?? '').trim(),
    colour: /(?:^|;|\s)color:\s*var\((--[\w-]+)\)/.exec(body ?? '')?.[1] ?? null,
    ground: /background:\s*var\((--[\w-]+)\)/.exec(body ?? '')?.[1] ?? null,
  }));
  const TEXT = ['--color-text', '--color-text-2'];
  const GROUNDS = ['--color-bg', '--color-surface', '--color-surface-2'];

  it('draws its words only in body text, on a ground, at 4.5:1 or better', () => {
    const coloured = rules.filter((rule) => rule.colour !== null);
    expect(coloured.length, 'no text colour found — the parser is broken').toBeGreaterThan(4);
    for (const { selector, colour, ground } of coloured) {
      expect(TEXT, `${selector}: ${colour}`).toContain(colour);
      // ⚠ A float carries its own ground; the rest sit on the stage's or the panel's.
      for (const on of ground === null ? GROUNDS : [ground]) {
        expect(GROUNDS, `${selector} on ${on}`).toContain(on);
        expect(ratio(colour!, on), `${selector}: ${colour} on ${on}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('rings the stage at 3:1 or better on its room, the canvas’s ring and the page’s alike', () => {
    expect(ratio('--color-focus', '--color-bg')).toBeGreaterThanOrEqual(3);
  });
});
