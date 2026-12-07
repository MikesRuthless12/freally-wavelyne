/**
 * ⛔ **THE VERDICTS OF PHASES M7 TO M10'S RELEASE-WINDOW PROBE** (`probe-m7.mjs`, TASK-488;
 * `lib/probe-layout.mjs`): the tally and its coverage ids, a panel's rendered keys, its controls'
 * names, a tooltip, a disabled control's press, the ten relaunches' windows, the corpus Find
 * Similar is given and its ranking, the pairing's address and its token. `probe-m7.mjs` judges a
 * window no unit test reaches with these, so each is pinned here on readings worked out by hand,
 * and ⛔ each against the vacuous pass: nothing read, nothing pressed, nothing to compare.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import {
  aloneVerdict,
  axWithin,
  coverageGaps,
  disabledVerdict,
  domSubtree,
  editorWindowSize,
  editorWindowVerdict,
  handsVerdict,
  idsIn,
  keysVerdict,
  lanUrl,
  lookChanged,
  namesVerdict,
  newCalls,
  onTheBar,
  paintedRun,
  physicalOf,
  pickWindow,
  placesToLeave,
  pointLands,
  rawIdName,
  readingOf,
  recordsSteady,
  reopenRuns,
  sceneTook,
  similarCorpus,
  similarRanked,
  spanOf,
  spread,
  steadyPart,
  tally,
  tipVerdict,
  tipWords,
  tokenGuarded,
  wav16,
  whyVerdict,
  zoomVerdict,
} from './lib/probe-layout.mjs';
import { readWav } from './lib/probe-audio.mjs';
import { frameFor, parseWindowList } from './lib/probe-os-window.mjs';

describe('the tally and its coverage ids', () => {
  it('reads every @id a check names, and none from words with a dot', () => {
    expect(idsIn('@arrange.zoom-bar: its ends zoom; @arrange.zoom-bar-preview drawn')).toEqual([
      'arrange.zoom-bar',
      'arrange.zoom-bar-preview',
    ]);
    expect(idsIn('the Mixer, open at 1.5×, is back')).toEqual([]);
    expect(idsIn(undefined)).toEqual([]);
  });

  it('counts, names the failed, and keeps each id’s passes and failures', () => {
    const run = tally([
      { name: '@launch.clips: a slot launches', ok: true },
      { name: '@launch.clips: … and stops', ok: false },
      { name: 'the guard', ok: true },
    ]);
    expect(run).toMatchObject({ total: 3, passed: 2, failed: 1, green: false });
    expect(run.failedNames).toEqual(['@launch.clips: … and stops']);
    expect(run.byId.get('launch.clips')).toEqual({ passed: 1, failed: 1 });
  });

  it('⛔ a run of no checks is never green', () => {
    expect(tally([]).green).toBe(false);
    expect(tally([{ name: 'x', ok: true }]).green).toBe(true);
  });

  it('says the ids coverage.json does not list yet, and the ids wanted but never driven', () => {
    expect(
      coverageGaps({
        named: ['mixsir.pair', 'stage.parts', 'stage.parts'],
        listed: ['mixsir.pair', 'record.backroll'],
        wanted: ['mixsir.pair', 'stage.parts', 'record.backroll'],
      }),
    ).toEqual({ unlisted: ['stage.parts'], undriven: ['record.backroll'] });
  });
});

describe('a panel’s rendered keys (TASK-437I)', () => {
  it('passes its one main key, and a panel with none', () => {
    expect(keysVerdict([{ testId: 'room-create', primary: true }]).ok).toBe(true);
    expect(keysVerdict([]).ok).toBe(true);
  });

  it('⛔ fails a second key, and a key that is not the main one', () => {
    const two = keysVerdict([
      { testId: 'a', primary: true },
      { testId: 'b', primary: true },
    ]);
    expect(two.ok).toBe(false);
    expect(two.why).toMatch(/2 rendered keys/);
    const plain = keysVerdict([{ testId: 'c', primary: false }]);
    expect(plain.ok).toBe(false);
    expect(plain.why).toMatch(/not the panel's main key: c/);
  });

  it('takes a panel’s own allowance, and ⛔ never passes keys not read', () => {
    expect(keysVerdict([{ testId: 'a', primary: true }], 0).ok).toBe(false);
    expect(keysVerdict(null).ok).toBe(false);
  });
});

describe('a control’s name (TASK-437I)', () => {
  it('⛔ tells a raw id from words', () => {
    for (const raw of [
      'panels.mixer',
      'arrange.tools.paint',
      'Play {{count}} bars',
      'device-open-12',
      'cutoff_hz',
      'gainDb',
    ]) {
      expect(rawIdName(raw), raw).toBe(true);
    }
    for (const words of [
      'Mixer',
      'Play',
      'BPM',
      'dB',
      'C#4',
      '1.5',
      '0.16.0',
      'Snap to the grid',
      'probe-pluck.wav',
      'Kick and Bass Match',
      '',
    ]) {
      expect(rawIdName(words), words).toBe(false);
    }
  });

  it('passes every control named in words', () => {
    const verdict = namesVerdict([
      { role: 'button', name: 'Play', testId: 'transport-play' },
      { role: 'combobox', name: 'Snap', testId: 'arrange-snap' },
    ]);
    expect(verdict.ok).toBe(true);
    expect(verdict.why).toMatch(/2 controls/);
  });

  it('⛔ fails an unnamed control and one named by its key, naming each', () => {
    const verdict = namesVerdict([
      { role: 'button', name: '', testId: 'bare' },
      { role: 'tab', name: 'settings.tabs.audio', testId: 'settings-tab-audio' },
      { role: 'button', name: 'Fine', testId: 'ok' },
    ]);
    expect(verdict.ok).toBe(false);
    expect(verdict.unnamed.map((each) => each.testId)).toEqual(['bare']);
    expect(verdict.raw.map((each) => each.testId)).toEqual(['settings-tab-audio']);
    expect(verdict.why).toMatch(/1 unnamed: button bare; 1 named by a raw id/);
  });

  it('⛔ never passes a panel whose controls were not read', () => {
    expect(namesVerdict([]).ok).toBe(false);
    expect(namesVerdict(null).ok).toBe(false);
  });

  it('takes a panel’s DOM by its test id, and its interactive nodes from the full tree', () => {
    const document = {
      backendNodeId: 1,
      attributes: [],
      children: [
        {
          backendNodeId: 20,
          attributes: ['class', 'x', 'data-testid', 'transport'],
          children: [
            { backendNodeId: 30, attributes: ['data-testid', 'transport-play'] },
            { backendNodeId: 40, attributes: [] },
            { backendNodeId: 50, attributes: ['data-testid', 'transport-tempo'] },
          ],
        },
        { backendNodeId: 90, attributes: ['data-testid', 'elsewhere'] },
      ],
    };
    const subtree = domSubtree(document, 'transport');
    expect([...subtree.keys()]).toEqual([20, 30, 40, 50]);
    expect(domSubtree(document, 'nowhere')).toBeNull();
    const nodes = [
      { role: { value: 'RootWebArea' }, backendDOMNodeId: 1 },
      { role: { value: 'generic' }, backendDOMNodeId: 20 },
      { role: { value: 'button' }, name: { value: 'Play' }, backendDOMNodeId: 30 },
      { role: { value: 'button' }, name: { value: 'Hidden' }, ignored: true, backendDOMNodeId: 40 },
      {
        role: { value: 'slider' },
        name: { value: '' },
        properties: [{ name: 'disabled', value: { value: true } }],
        backendDOMNodeId: 50,
      },
      { role: { value: 'button' }, name: { value: 'Elsewhere' }, backendDOMNodeId: 90 },
    ];
    expect(axWithin(nodes, subtree)).toEqual([
      { role: 'button', name: 'Play', testId: 'transport-play', disabled: false },
      { role: 'slider', name: '', testId: 'transport-tempo', disabled: true },
    ]);
    expect(axWithin(nodes, null)).toBeNull();
  });
});

describe('a tooltip, and a capped walk', () => {
  it('passes the tip shown, the spaces folded, and fails another or none', () => {
    expect(tipVerdict('Snap to\nthe grid', '  Snap to the grid  (S) ').ok).toBe(true);
    expect(tipVerdict('Snap', 'Metre').ok).toBe(false);
    expect(tipVerdict('Snap', null).why).toMatch(/never showed/);
    expect(tipVerdict('', 'anything').ok).toBe(false);
  });

  it('walks every item up to the cap, else the cap spread from first to last', () => {
    expect(spread(3, 5)).toEqual([0, 1, 2]);
    expect(spread(10, 4)).toEqual([0, 3, 6, 9]);
    expect(spread(10, 1)).toEqual([0]);
    expect(spread(0, 4)).toEqual([]);
  });
});

describe('disabled means disabled (TASK-430A)', () => {
  const quiet = { summary: { ops: 3 }, controls: 'a|b', open: 0 };
  const still = { pressed: true, calls: [], before: quiet, after: { ...quiet }, look: [] };

  it('reads a hover look and the calls the press made', () => {
    expect(
      lookChanged(
        { color: 'rgb(1, 1, 1)', opacity: '0.4' },
        { color: 'rgb(9, 9, 9)', opacity: '0.4' },
        ['color', 'opacity'],
      ),
    ).toEqual(['color: rgb(1, 1, 1) → rgb(9, 9, 9)']);
    expect(lookChanged(null, {})).toBeNull();
    expect(newCalls(['audio_status', 'mixer_state', 'audio_status'], ['audio_status'])).toEqual([
      'mixer_state',
    ]);
  });

  it('passes a control that answered nothing', () => {
    expect(disabledVerdict(still)).toEqual({ ok: true, why: 'nothing answered' });
  });

  it('⛔ fails a call, a change to the window and a hover look, each named', () => {
    const verdict = disabledVerdict({
      ...still,
      calls: ['transport_play', 'transport_play'],
      after: { ...quiet, summary: { ops: 4 } },
      look: ['transform: none → translateY(-1px)'],
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toMatch(/asked transport_play;/);
    expect(verdict.why).toMatch(/the window changed: summary/);
    expect(verdict.why).toMatch(/a hover look: transform/);
  });

  it('⛔ fails a disabled tip that never showed or says only the name, and passes one that says why', () => {
    const verdict = whyVerdict([
      { testId: 'a', name: 'Zoom in', shown: '' },
      { testId: 'b', name: 'Zoom out', shown: ' Zoom  out ' },
      { testId: 'c', name: 'Back', shown: 'Back — nothing is launched' },
    ]);
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toMatch(/1 never showed: a; 1 say only their name: b "/);
    expect(
      whyVerdict([{ testId: 'c', name: 'Back', shown: 'Back — nothing is launched' }]),
    ).toEqual({ ok: true, why: '1 tip(s), each saying why: "Back — nothing is launched"' });
    expect(whyVerdict([])).toBeNull();
  });

  it('takes the key’s words off the end of a tip', () => {
    expect(tipWords('Close settingsEscape', 'Escape')).toBe('Close settings');
    expect(tipWords('Mixer · Ctrl+4', '')).toBe('Mixer · Ctrl+4');
    expect(tipWords(null, 'x')).toBe('');
  });

  it('⛔ a press that never reached the control proves nothing', () => {
    expect(disabledVerdict({ ...still, pressed: 'transport-play covers it' }).ok).toBe(false);
    expect(disabledVerdict({ ...still, pressed: false }).ok).toBe(false);
    expect(disabledVerdict({ ...still, look: null }).why).toMatch(/look was not read/);
    expect(disabledVerdict({ ...still, before: undefined }).why).toMatch(/not read/);
  });

  it('keeps only what held still with nothing pressed, so a clock never passes for an answer', () => {
    const first = { summary: 'a', clock: '0:01', 'el:play': 'false', open: 0 };
    const second = { summary: 'a', clock: '0:02', 'el:play': 'false', open: 0 };
    const { keys, reading } = steadyPart(first, second);
    expect(keys).toEqual(['summary', 'el:play', 'open']);
    expect(reading).toEqual({ summary: 'a', 'el:play': 'false', open: 0 });
    // A press that ran the clock on changes nothing steady; one that lit Play does.
    const still = readingOf({ ...second, clock: '0:03' }, keys);
    expect(
      disabledVerdict({ pressed: true, calls: [], before: reading, after: still, look: [] }).ok,
    ).toBe(true);
    const lit = readingOf({ ...second, 'el:play': 'true' }, keys);
    expect(
      disabledVerdict({ pressed: true, calls: [], before: reading, after: lit, look: [] }).why,
    ).toMatch(/the window changed: el:play/);
    // ⚠ A key gone after the press reads as a change, never as the same.
    expect(readingOf({}, ['open'])).toEqual({ open: null });
  });

  it('says whether the pointer’s point lands on the control', () => {
    expect(pointLands({ inside: true })).toBe(true);
    expect(pointLands({ inside: false, testId: 'scrim' })).toBe('scrim covers it');
    expect(pointLands(null)).toBe('nothing at its point');
  });
});

describe('the windows reopen, ten times (TASK-430A)', () => {
  const left = {
    mixer: { x: 64, y: 96, width: 1012, height: 576 },
    room: { x: 900, y: 120, width: 620, height: 704 },
  };
  const back = { lit: { mixer: 'true', room: 'true' }, places: structuredClone(left) };
  const ids = ['mixer', 'room'];

  it('converts a place to physical pixels and finds its window among the platform’s', () => {
    expect(physicalOf(left.mixer, 1.5)).toEqual({ x: 96, y: 144, width: 1518, height: 864 });
    expect(physicalOf(null, 1.5)).toBeNull();
    const candidates = [
      { handle: 1, x: 0, y: 0, width: 2560, height: 1400 },
      { handle: 2, x: 97, y: 144, width: 1518, height: 865 },
      { handle: 3, x: 96, y: 144, width: 1600, height: 864 },
    ];
    expect(pickWindow(candidates, { x: 96, y: 144, width: 1518, height: 864 })?.handle).toBe(2);
    expect(pickWindow(candidates, { x: 500, y: 500, width: 10, height: 10 })).toBeNull();
    expect(pickWindow(null, { x: 0, y: 0, width: 1, height: 1 })).toBeNull();
  });

  it('reads the platform’s window list and frames a client area inside its borders', () => {
    const listed = parseWindowList(
      [
        '131234|103|152|1518|864|96|144|1532|879|Freally Wavelyne — mixer',
        'not a window line',
        '99|x|0|0|0|0|0|0|0|bad',
        '',
      ].join('\r\n'),
    );
    expect(listed).toEqual([
      {
        handle: 131234,
        client: { x: 103, y: 152, width: 1518, height: 864 },
        frame: { x: 96, y: 144, width: 1532, height: 879 },
        title: 'Freally Wavelyne — mixer',
      },
    ]);
    // The borders kept: 7 px left, 8 px top, 14 px wider and 15 px taller than the client.
    expect(frameFor(listed[0], { x: 200, y: 300, width: 1000, height: 600 })).toEqual({
      x: 193,
      y: 292,
      width: 1014,
      height: 615,
    });
    expect(parseWindowList(undefined)).toEqual([]);
  });

  it('places the windows away from their defaults, on whole pixels at 125, 150 and 175 %', () => {
    const at = placesToLeave({ x: 0, y: 0, width: 1707, height: 912 });
    for (const place of Object.values(at)) {
      for (const value of Object.values(place)) expect(value % 4).toBe(0);
      expect(place.x + place.width).toBeLessThanOrEqual(1707);
      expect(place.y + place.height).toBeLessThanOrEqual(912);
    }
    expect(at.mixer).not.toMatchObject({ width: 1100, height: 520 });
  });

  it('passes ten launches each back to the pixel', () => {
    const verdict = reopenRuns(
      left,
      Array.from({ length: 10 }, () => back),
      ids,
    );
    expect(verdict.ok).toBe(true);
    expect(verdict.why).toMatch(/10 of 10 launches/);
  });

  it('⛔ fails the one launch in ten that brought the Mixer back taller (0.12.0’s bug)', () => {
    const launches = Array.from({ length: 10 }, () => structuredClone(back));
    launches[2].places.mixer = { ...left.mixer, height: 676 };
    const verdict = reopenRuns(left, launches, ids);
    expect(verdict.ok).toBe(false);
    expect(verdict.each.filter((each) => !each.ok).map((each) => each.launch)).toEqual([3]);
    expect(verdict.why).toMatch(/1 of 10 launches off: launch 3: mixer left 1012×576/);
  });

  it('⛔ holds a pixel’s slack, never more, and a window not lit is a window not back', () => {
    const off = (by) => [{ ...back, places: { ...left, room: { ...left.room, x: 900 + by } } }];
    expect(reopenRuns(left, off(1), ids).ok).toBe(true);
    expect(reopenRuns(left, off(2), ids).ok).toBe(false);
    expect(reopenRuns(left, [{ ...back, lit: { mixer: 'true', room: 'false' } }], ids).why).toMatch(
      /room not open/,
    );
  });

  it('⛔ holds every quit’s stored place to the first, as 0.12.0’s bad quit did not', () => {
    const mixer = { x: 96, y: 144, width: 1518, height: 864, maximized: false };
    const room = { x: 1350, y: 180, width: 930, height: 1056, maximized: false };
    const steady = Array.from({ length: 11 }, () => ({ mixer: { ...mixer }, room: { ...room } }));
    expect(recordsSteady(steady, ids)).toMatchObject({ ok: true });
    const grew = structuredClone(steady);
    grew[3].mixer.height = 1070;
    expect(recordsSteady(grew, ids).why).toMatch(/mixer at quit 4: 1518×1070 .* not 1518×864/);
    expect(recordsSteady([{ mixer, room: null }], ids).why).toMatch(/room not stored/);
    expect(recordsSteady([], ids).ok).toBe(false);
  });

  it('⛔ no relaunch, or a window never placed at the quit, is never a pass', () => {
    expect(reopenRuns(left, [], ids).ok).toBe(false);
    expect(reopenRuns({ mixer: null, room: left.room }, [back], ids).ok).toBe(false);
  });
});

describe('the Editor’s window first opens at its size (TASK-398B, probe-m4)', () => {
  // ⛔ R9-4: from the source the app is built from, so a size the layout pass changed (TASK-437D:
  // 1014 became 928) is the size the probe looks for — never a number written into the probe.
  const size = editorWindowSize(
    readFileSync(join(process.cwd(), 'crates', 'wavelyne-app', 'src', 'window.rs'), 'utf8'),
  );
  /** The owner's screen: 2560 × 1600 at 150 %. */
  const work = { width: 1707, height: 1019 };

  it('reads the size window.rs opens it at', () => {
    expect(size).not.toBeNull();
    expect(editorWindowSize('pub const EDITOR_WINDOW_WIDTH: u32 = 1_360;')).toBeNull();
    expect(
      editorWindowSize(
        'pub const EDITOR_WINDOW_WIDTH: u32 = 1_360;\npub const EDITOR_WINDOW_HEIGHT: u32 = 928;',
      ),
    ).toEqual({ width: 1360, height: 928 });
  });

  it('⛔ passes the window Rust opens, and fails one at another size', () => {
    expect(editorWindowVerdict({ ...size }, work, size).ok).toBe(true);
    expect(
      editorWindowVerdict({ width: size.width, height: size.height + 86 }, work, size).ok,
    ).toBe(false);
    // ⚠ A work area smaller than the size: the work area's.
    const small = { width: 1280, height: 680 };
    expect(editorWindowVerdict({ width: 1280, height: 680 }, small, size).ok).toBe(true);
  });

  it('⛔ no window or no size read is never a pass', () => {
    expect(editorWindowVerdict(null, work, size).ok).toBe(false);
    expect(editorWindowVerdict({ ...size }, work, null).ok).toBe(false);
  });
});

describe('Find Similar’s corpus and its ranking (TASK-484)', () => {
  const corpus = similarCorpus(8000);

  it('synthesizes the same corpus every run, each a WAV that reads back', () => {
    expect(similarCorpus(8000).map((each) => [...each.channels[0].slice(0, 64)])).toEqual(
      corpus.map((each) => [...each.channels[0].slice(0, 64)]),
    );
    expect(corpus.filter((each) => each.kind === 'reference')).toHaveLength(1);
    expect(corpus.filter((each) => each.kind === 'variant').length).toBeGreaterThanOrEqual(3);
    for (const each of corpus) {
      const wav = readWav(wav16(each.channels, each.rate));
      expect(wav).toMatchObject({ format: 'pcm', bits: 16, channels: 1, sampleRate: 8000 });
      expect(wav.frames).toBe(each.channels[0].length);
    }
    // ⛔ The copy is the reference byte for byte.
    const bytes = (name) => wav16(corpus.find((each) => each.name === name).channels, 8000);
    expect(bytes('probe-pluck-a3-copy.wav')).toEqual(bytes('probe-pluck-a3.wav'));
  });

  const row = (name, score) => ({ name: `C:\\x\\${name}`, score, reason: 'the same sound' });

  it('passes the copy first and every variant above every negative', () => {
    const verdict = similarRanked(
      [
        row('probe-pluck-a3-copy.wav', 100),
        row('probe-pluck-a3-quieter.wav', 96),
        row('probe-pluck-b3.wav', 80),
        row('probe-noise-1.wav', 12),
      ],
      corpus,
    );
    expect(verdict.ok).toBe(true);
    expect(verdict.why).toMatch(/3 variant\(s\) first/);
  });

  it('⛔ fails a negative above a variant, the copy missing, a bad score and the reference itself', () => {
    expect(
      similarRanked(
        [
          row('probe-pluck-a3-copy.wav', 100),
          row('probe-chord.wav', 70),
          row('probe-pluck-b3.wav', 60),
        ],
        corpus,
      ).why,
    ).toMatch(/a negative \(.*probe-chord\.wav\) ranked above a variant/);
    expect(similarRanked([row('probe-pluck-b3.wav', 90)], corpus).why).toMatch(/copy not found/);
    expect(similarRanked([row('probe-pluck-a3-copy.wav', 140)], corpus).why).toMatch(
      /no score in 0–100/,
    );
    expect(
      similarRanked([row('probe-pluck-a3.wav', 100), row('probe-pluck-a3-copy.wav', 100)], corpus)
        .why,
    ).toMatch(/like itself/);
    expect(similarRanked([], corpus).ok).toBe(false);
  });
});

describe('the arrangement’s flows (TASK-437O, 437P, 437S)', () => {
  it('reads the zoom bar’s span from its words, a decimal comma too', () => {
    expect(spanOf('Bars 3 to 11')).toEqual({ from: 3, to: 11 });
    expect(spanOf('Takte 1,5 bis 9,25')).toEqual({ from: 1.5, to: 9.25 });
    expect(spanOf('nothing')).toBeNull();
    expect(spanOf(null)).toBeNull();
  });

  const span = (from, to) => ({ from, to });
  it('⛔ tells each gesture on the bar by what it held and what it moved', () => {
    expect(zoomVerdict('end', span(1, 9), span(1, 13)).ok).toBe(true);
    expect(zoomVerdict('end', span(1, 9), span(3, 13)).ok).toBe(false); // the start moved too
    expect(zoomVerdict('start', span(1, 9), span(4, 9)).ok).toBe(true);
    expect(zoomVerdict('start', span(1, 9), span(4, 12)).ok).toBe(false);
    expect(zoomVerdict('scroll', span(1, 9), span(3, 11)).ok).toBe(true);
    expect(zoomVerdict('scroll', span(1, 9), span(3, 9)).ok).toBe(false); // a zoom, not a scroll
    expect(zoomVerdict('zoomIn', span(1, 9), span(1, 6)).ok).toBe(true);
    expect(zoomVerdict('fit', span(4, 9), span(1, 16), { songBars: 16 }).ok).toBe(true);
    expect(zoomVerdict('fit', span(1, 9), span(1, 9), { songBars: 16 }).ok).toBe(false);
  });

  it('⛔ never passes a span not read, a span that did not move, or a gesture it does not know', () => {
    expect(zoomVerdict('end', null, span(1, 2)).ok).toBe(false);
    expect(zoomVerdict('end', span(1, 9), span(1, 9)).ok).toBe(false);
    expect(zoomVerdict('wobble', span(1, 9), span(1, 12)).why).toMatch(/no gesture/);
  });

  const clip = (id, startTick, trackId = 't2', sourceId = 'p1') => ({
    id,
    startTick,
    trackId,
    sourceId,
  });
  const before = [clip('k1', 0, 't1', 'p1')];
  const BAR = 3840;

  it('passes a stroke of linked copies, a bar apart, from the snap', () => {
    const after = [...before, clip('c2', 3 * BAR), clip('c1', 2 * BAR), clip('c3', 4 * BAR)];
    const verdict = paintedRun({
      before,
      after,
      track: 't2',
      source: 'p1',
      lengthTicks: BAR,
      bar: BAR,
      atLeast: 2,
    });
    expect(verdict.ok).toBe(true);
    expect(verdict.clips.map((each) => each.id)).toEqual(['c1', 'c2', 'c3']);
    expect(verdict.why).toMatch(/3 linked copies from tick 7680/);
  });

  it('⛔ fails a copy (another source), a gap, an off-snap start, too few and nothing', () => {
    const run = (after, atLeast = 1) =>
      paintedRun({ before, after, track: 't2', source: 'p1', lengthTicks: BAR, bar: BAR, atLeast });
    expect(run([...before, clip('c1', BAR, 't2', 'p9')]).why).toMatch(/another source/);
    expect(run([...before, clip('c1', BAR), clip('c2', 3 * BAR)]).why).toMatch(/7680 ticks after/);
    expect(run([...before, clip('c1', BAR + 960)]).why).toMatch(/off the 3840-tick snap/);
    expect(run([...before, clip('c1', BAR)], 2).why).toMatch(/1 of 2 copies/);
    expect(run(before).ok).toBe(false);
  });

  it('⛔ R9-6: Add a scene took the clip under the playhead, never an empty row', () => {
    const view = (slots) => ({ scenes: [{ name: 'Scene 1', slots }] });
    expect(sceneTook(view([{ track: 't1', clip: 'c1' }]), 't1').ok).toBe(true);
    expect(sceneTook(view([]), 't1').ok, '⛔ an empty row passed').toBe(false);
    expect(sceneTook(view([{ track: 't2', clip: 'c2' }]), 't1').ok).toBe(false);
    expect(sceneTook(view([{ track: 't1', clip: null }]), 't1').ok).toBe(false);
    expect(sceneTook({ scenes: [] }, 't1').ok).toBe(false);
    expect(sceneTook(null, 't1').ok).toBe(false);
  });

  it('⛔ holds a launch to the next bar line after the press', () => {
    expect(onTheBar({ at: 2 * BAR }, BAR + 100, BAR).ok).toBe(true);
    expect(onTheBar({ at: 3 * BAR }, 2 * BAR - 200, BAR).ok).toBe(true); // the last beat: the bar after
    expect(onTheBar({ at: BAR + 100 }, BAR + 100, BAR).why).toMatch(/off the bar/);
    expect(onTheBar({ at: 5 * BAR }, BAR + 100, BAR).why).toMatch(/not its next bar/);
    // ⛔ R9-5: a bar late is a bar late — the bar after the next is the launch's only when the
    // press was in the bar's last beat (`launch::boundary`'s beat of lead), never early in it.
    expect(onTheBar({ at: 3 * BAR }, BAR + 100, BAR).why).toMatch(/not its next bar/);
    expect(onTheBar({ at: 3 * BAR }, BAR + BAR / 2, BAR).ok).toBe(false);
    expect(onTheBar({ at: 3 * BAR }, 2 * BAR - 200, BAR, BAR / 4).ok).toBe(true);
    expect(onTheBar(null, 0, BAR).ok).toBe(false);
    expect(onTheBar({ at: BAR }, Number.NaN, BAR).ok).toBe(false);
  });
});

describe('the stage’s parts (TASK-437J)', () => {
  const wanted = ['melody', 'chords', 'bass', 'counter'];
  const played = (part, hand, n) => Array.from({ length: n }, () => ({ part, hand }));

  it('passes four parts, the bass and chords on the left, the melody and counter on the right', () => {
    const events = [
      ...played('bass', 'left', 8),
      ...played('chords', 'left', 12),
      ...played('melody', 'right', 9),
      ...played('melody', 'left', 1), // a note two hands could not reach
      ...played('counter', 'right', 6),
    ];
    const verdict = handsVerdict(events, wanted);
    expect(verdict.ok).toBe(true);
    expect(verdict.why).toMatch(/melody 9\/10 right/);
  });

  it('⛔ fails a part missing, a part in the wrong hand, an unticked part, and nothing', () => {
    expect(handsVerdict(played('bass', 'left', 3), wanted).why).toMatch(/no melody played/);
    expect(
      handsVerdict([...played('bass', 'right', 5), ...played('bass', 'left', 1)], ['bass']).why,
    ).toMatch(/bass in the left hand on 17 %/);
    expect(
      handsVerdict([...played('bass', 'left', 2), ...played('counter', 'right', 1)], ['bass']).why,
    ).toMatch(/parts not ticked played: counter/);
    expect(handsVerdict([], wanted).ok).toBe(false);
  });

  it('⛔ holds one part ticked alone to that part', () => {
    const part = (kind, n) => ({ kind, notes: Array.from({ length: n }, (_, id) => ({ id })) });
    expect(aloneVerdict([part('bass', 8)], 'bass')).toEqual({
      ok: true,
      why: 'bass alone, 8 notes',
    });
    expect(aloneVerdict([part('bass', 8), part('melody', 2)], 'bass').ok).toBe(false);
    expect(aloneVerdict([part('bass', 0)], 'bass').ok).toBe(false);
    expect(aloneVerdict(undefined, 'bass').ok).toBe(false);
  });
});

describe('MixSir’s pairing (TASK-437)', () => {
  it('⛔ passes a private LAN address and fails loopback and the rest', () => {
    expect(lanUrl('http://192.168.1.20:47100/p/abc')).toMatchObject({
      ok: true,
      host: '192.168.1.20',
      port: 47100,
    });
    expect(lanUrl('http://10.0.0.5/').ok).toBe(true);
    expect(lanUrl('http://172.20.1.1:80/').ok).toBe(true);
    expect(lanUrl('http://127.0.0.1:47100/').why).toMatch(/loopback/);
    expect(lanUrl('http://8.8.8.8/').why).toMatch(/not a private/);
    expect(lanUrl('http://localhost:1/').ok).toBe(false);
    expect(lanUrl('ftp://192.168.1.2/').ok).toBe(false);
    expect(lanUrl('').ok).toBe(false);
  });

  it('⛔ passes the token answered and its absence refused, and nothing else', () => {
    const ok = { status: 200, body: '<html>mix</html>' };
    const refused = { status: 403, body: 'no' };
    expect(tokenGuarded({ withToken: ok, without: refused, token: 'tok' }).ok).toBe(true);
    expect(tokenGuarded({ withToken: ok, without: ok, token: 'tok' }).why).toMatch(/not a refusal/);
    expect(
      tokenGuarded({ withToken: ok, without: { status: 401, body: 'tok' }, token: 'tok' }).why,
    ).toMatch(/carries the token/);
    expect(tokenGuarded({ withToken: refused, without: refused, token: 'tok' }).ok).toBe(false);
    expect(tokenGuarded({ withToken: null, without: refused }).ok).toBe(false);
    expect(tokenGuarded({ withToken: ok, without: null }).ok).toBe(false);
  });
});
