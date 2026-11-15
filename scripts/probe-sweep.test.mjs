/**
 * ⛔ **THE VERDICTS OF PHASES M12 TO M14'S RELEASE-WINDOW PROBE** (`probe-m12-14.mjs`;
 * `lib/probe-sweep.mjs`): its command line and `--only`, a reading against a dash, the toggles'
 * four looks, the fleet cursor, a move read back, the inventory, a feature's controls, the web
 * view's connections, the audio thread, and the performance meter's place and lists. The probe
 * judges a window no unit test reaches with these, so each is pinned here on readings worked out
 * by hand, and ⛔ each against the vacuous pass: nothing read, nothing pressed, nothing to compare.
 */

import { describe, expect, it } from 'vitest';

import {
  audioThreadVerdict,
  boxesCross,
  gapsVerdict,
  gridNamedVerdict,
  hitSaid,
  overlapHits,
  overlapVerdict,
  pokesOut,
  changedIds,
  cursorVerdict,
  featureVerdict,
  figuresVerdict,
  heaviestVerdict,
  inventoryVerdict,
  leftOf,
  liveReading,
  outboundVerdict,
  parseProbeArgs,
  readBack,
  sameColor,
  selected,
  toggleLookVerdict,
} from './lib/probe-sweep.mjs';

describe('the command line', () => {
  it('takes an out folder, a subset, a theme and the outbound script', () => {
    const args = parseProbeArgs([
      'C:/out',
      '--only=devices.eq,@shell.cursor',
      '--themes=dark',
      '--outbound=C:/x/webview-outbound.mjs',
    ]);
    expect(args.out).toBe('C:/out');
    expect([...args.only]).toEqual(['devices.eq', 'shell.cursor']);
    expect(args.themes).toEqual(['dark']);
    expect(args.outbound).toBe('C:/x/webview-outbound.mjs');
    expect(args.midiToEffects).toBe(false);
  });

  it('keeps the themes in run order, light first, whatever order they are asked in', () => {
    expect(parseProbeArgs(['o', '--themes=dark,light']).themes).toEqual(['light', 'dark']);
    expect(parseProbeArgs(['o']).themes).toEqual(['light', 'dark']);
  });

  it('refuses what it does not know, an empty subset and a missing out folder', () => {
    expect(parseProbeArgs(['o', '--themes=sepia']).error).toMatch(/--themes/);
    expect(parseProbeArgs(['o', '--only=']).error).toMatch(/--only/);
    expect(parseProbeArgs(['o', '--fast']).error).toMatch(/unknown/);
    expect(parseProbeArgs([]).error).toMatch(/<out>/);
    expect(parseProbeArgs(['o', 'p']).error).toMatch(/one <out>/);
  });

  it('takes another debugger port, and refuses one that is not a port', () => {
    expect(parseProbeArgs(['o', '--port=9301']).port).toBe(9301);
    expect(parseProbeArgs(['o']).port).toBe(null);
    expect(parseProbeArgs(['o', '--port=80']).error).toMatch(/--port/);
  });

  it('leaves the display its own frame rate when asked', () => {
    expect(parseProbeArgs(['o']).nativeFrames).toBe(false);
    expect(parseProbeArgs(['o', '--native-frames']).nativeFrames).toBe(true);
  });

  it('lists its ids with no out folder', () => {
    expect(parseProbeArgs(['--ids']).listIds).toBe(true);
  });
});

describe('--only', () => {
  const only = new Set(['devices.eq', 'shell.cursor']);

  it('runs an id asked for and everything under a prefix asked for', () => {
    expect(selected(only, ['devices.eq.face'])).toBe(true);
    expect(selected(only, ['devices.eq'])).toBe(true);
    expect(selected(only, ['shell.cursor'])).toBe(true);
  });

  it('never runs a neighbour whose id only starts with the same letters', () => {
    expect(selected(only, ['devices.equaliser'])).toBe(false);
    expect(selected(only, ['devices.compressor', 'devices.compressor.face'])).toBe(false);
  });

  it('runs everything with no subset', () => {
    expect(selected(null, ['anything'])).toBe(true);
  });
});

describe('a reading', () => {
  it('is a figure: a level, a frequency, a percentage', () => {
    expect(liveReading('−12.4 dB').ok).toBe(true);
    expect(liveReading('2.1 kHz').ok).toBe(true);
    expect(liveReading('48 %').ok).toBe(true);
  });

  it('is never empty, never a dash, never words where a figure is wanted', () => {
    expect(liveReading('').ok).toBe(false);
    expect(liveReading('—').ok).toBe(false);
    expect(liveReading(' – ').ok).toBe(false);
    expect(liveReading('-- dB'.replace(' dB', '')).ok).toBe(false);
    expect(liveReading('Measuring').ok).toBe(false);
    expect(liveReading(null).ok).toBe(false);
  });

  it('takes a state in words where the readout is a light', () => {
    expect(liveReading('Sibilant', { words: true }).ok).toBe(true);
    expect(liveReading('—', { words: true }).ok).toBe(false);
  });

  it('judges a set of figures: none read, or one dash, is a fail', () => {
    expect(figuresVerdict([]).ok).toBe(false);
    expect(
      figuresVerdict([
        { testId: 'a', text: '1.0 dB' },
        { testId: 'b', text: '—' },
      ]),
    ).toMatchObject({ ok: false });
    expect(figuresVerdict([{ testId: 'a', text: 'C4', words: true }]).ok).toBe(true);
    expect(figuresVerdict([{ testId: 'a', text: '44.1 kHz' }]).ok).toBe(true);
  });
});

describe('the toggles’ four looks', () => {
  const tokens = {
    gray: 'rgb(140, 140, 140)',
    white: 'rgb(240, 240, 240)',
    ink: 'rgb(121, 217, 32)',
    fill: 'rgb(60, 160, 20)',
  };
  const look = (color, background = 'rgba(0, 0, 0, 0)') => ({ color, background });

  it('passes gray, white, green, green — green as an ink or as a fill', () => {
    expect(
      toggleLookVerdict({
        looks: {
          offRest: look('rgb(140, 140, 140)'),
          offHover: look('rgb(240,240,240)'),
          onRest: look('rgb(121, 217, 32)'),
          onHover: look('rgb(10, 10, 10)', 'rgb(60, 160, 20)'),
        },
        tokens,
      }).ok,
    ).toBe(true);
  });

  it('fails the hover rule winning over the on rule (white over a toggle that is on)', () => {
    const verdict = toggleLookVerdict({
      looks: {
        offRest: look(tokens.gray),
        offHover: look(tokens.white),
        onRest: look(tokens.ink),
        onHover: look(tokens.white),
      },
      tokens,
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toMatch(/on under the pointer/);
  });

  it('fails a look not read, and tokens not read', () => {
    expect(toggleLookVerdict({ looks: {}, tokens }).ok).toBe(false);
    const looks = {
      offRest: look(tokens.gray),
      offHover: look(tokens.white),
      onRest: look(tokens.ink),
      onHover: look(tokens.ink),
    };
    expect(toggleLookVerdict({ looks, tokens: null }).ok).toBe(false);
  });

  it('compares colours as the engine wrote them, spaces aside, and never two empties', () => {
    expect(sameColor('rgb(1, 2, 3)', 'rgb(1,2,3)')).toBe(true);
    expect(sameColor('', '')).toBe(false);
  });
});

describe('the fleet cursor', () => {
  const box = { present: true, shown: true, hover: true, native: false };

  it('passes the ring over a control, and a cursor that means something', () => {
    expect(cursorVerdict({ cursor: 'none', box }).ok).toBe(true);
    expect(cursorVerdict({ cursor: 'ew-resize', box }).ok).toBe(true);
    expect(cursorVerdict({ cursor: 'auto', typing: true, box }).ok).toBe(true);
  });

  it('fails the system’s arrow and hand, and no ring in the page', () => {
    expect(cursorVerdict({ cursor: 'pointer', box }).why).toMatch(/hand/);
    expect(cursorVerdict({ cursor: 'default', box }).ok).toBe(false);
    expect(cursorVerdict({ cursor: 'auto', box }).ok).toBe(false);
    expect(cursorVerdict({ cursor: 'none', box: { present: false } }).ok).toBe(false);
    expect(cursorVerdict({ cursor: 'none', box: { ...box, shown: false } }).ok).toBe(false);
  });
});

describe('a move read back', () => {
  const param = { id: 'gain', min: -24, max: 24 };

  it('passes a stored value at the end it was sent to', () => {
    expect(readBack({ param, want: 'max', before: { gain: 0 }, after: { gain: 24 } }).ok).toBe(
      true,
    );
    expect(readBack({ param, want: 'min', before: { gain: 24 }, after: { gain: -24 } }).ok).toBe(
      true,
    );
    expect(readBack({ param, want: 2, before: { gain: 0 }, after: { gain: 2 } }).ok).toBe(true);
  });

  it('fails a value short of its end, and a value missing from the answer', () => {
    expect(readBack({ param, want: 'max', before: { gain: 0 }, after: { gain: 12 } }).ok).toBe(
      false,
    );
    expect(readBack({ param, want: 'max', before: {}, after: {} }).ok).toBe(false);
  });

  it('passes a change to any value where no aim was given, never no change', () => {
    expect(readBack({ param, before: { gain: 0 }, after: { gain: 3 } }).ok).toBe(true);
    expect(readBack({ param, before: { gain: 0 }, after: { gain: 0 } }).ok).toBe(false);
  });

  it('takes a command’s answer for a control that is no stored value, only if it shows the move', () => {
    const same = { gain: 0 };
    expect(
      readBack({ before: same, after: same, answered: ['wavetable_patch'], moved: true }).ok,
    ).toBe(true);
    expect(
      readBack({ before: same, after: same, answered: ['wavetable_patch'], moved: false }).ok,
    ).toBe(false);
    expect(readBack({ before: same, after: same, answered: [], moved: true }).ok).toBe(false);
  });

  it('passes a view control by its own state or the view it opened, and only a view control', () => {
    const same = { gain: 0 };
    expect(readBack({ before: same, after: same, moved: true, local: true }).ok).toBe(true);
    expect(readBack({ before: same, after: same, revealed: 12, local: true }).why).toMatch(
      /12 control/,
    );
    expect(readBack({ before: same, after: same, moved: false, local: true }).ok).toBe(false);
    // ⚠ A control that names a stored value is judged by it, view or not.
    expect(
      readBack({
        param: { id: 'gain', min: 0, max: 1 },
        before: same,
        after: same,
        moved: true,
        local: true,
      }).ok,
    ).toBe(false);
  });

  it('names what changed', () => {
    expect(changedIds({ a: 1, b: 2 }, { a: 1, b: 3 })).toEqual(['b']);
    expect(changedIds(null, { a: 1 })).toEqual([]);
  });
});

describe('the inventory', () => {
  it('passes when every control seen was worked or said to be unworkable here', () => {
    const verdict = inventoryVerdict({
      seen: ['a', 'b', 'c'],
      worked: ['a', 'b'],
      skipped: new Map([['c', 'a system dialog']]),
    });
    expect(verdict.ok).toBe(true);
  });

  it('fails a control no step touched, by its key', () => {
    const verdict = inventoryVerdict({ seen: ['a', 'b'], worked: ['a'] });
    expect(verdict.ok).toBe(false);
    expect(verdict.untouched).toEqual(['b']);
  });

  it('fails a face with no control at all', () => {
    expect(inventoryVerdict({ seen: [], worked: [] }).ok).toBe(false);
  });
});

describe('a feature’s controls', () => {
  const params = ['threshold1', 'ratio1', 'attack1', 'release1', 'freq1', 'output'];

  it('passes when every control the feature names was swept and read back', () => {
    const verdict = featureVerdict({
      pattern: /^(threshold|ratio|attack|release)\d+$/,
      params,
      worked: ['threshold1', 'ratio1', 'attack1', 'release1'],
      needs: [/^ratio/],
    });
    expect(verdict.ok).toBe(true);
  });

  it('fails a control read back wrong, one never swept, and a part with no control', () => {
    const pattern = /^(threshold|ratio)\d+$/;
    expect(featureVerdict({ pattern, params, worked: ['threshold1'], failed: ['ratio1'] }).ok).toBe(
      false,
    );
    expect(featureVerdict({ pattern, params, worked: ['threshold1'] }).ok).toBe(false);
    expect(
      featureVerdict({ pattern, params, worked: ['threshold1', 'ratio1'], needs: [/^key/] }).why,
    ).toMatch(/no control for/);
  });

  it('fails a feature with no control on this build', () => {
    expect(featureVerdict({ pattern: /^tap/, params, worked: params }).ok).toBe(false);
  });
});

describe('nothing phones home', () => {
  const row = (remote) => ({ pid: 9, local: '127.0.0.1:5000', remote, state: 'ESTABLISHED' });

  it('passes a watch that saw only loopback', () => {
    expect(
      outboundVerdict({
        samples: 40,
        pids: [9],
        connections: [row('127.0.0.1:9239')],
        outbound: [],
      }).ok,
    ).toBe(true);
  });

  it('fails a connection off the machine, and names it', () => {
    const verdict = outboundVerdict({
      samples: 40,
      pids: [9],
      connections: [row('13.107.42.14:443')],
      outbound: [row('13.107.42.14:443')],
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toMatch(/13\.107\.42\.14:443/);
  });

  it('fails a watch that sampled nothing, or watched no process', () => {
    expect(outboundVerdict(null).ok).toBe(false);
    expect(outboundVerdict({ samples: 0, pids: [9], outbound: [] }).ok).toBe(false);
    expect(outboundVerdict({ samples: 3, pids: [], outbound: [] }).ok).toBe(false);
  });
});

describe('the audio thread', () => {
  const load = (late, peakUs = 1000) => ({
    meanUs: 500,
    peakUs,
    budgetUs: 5333,
    blocks: 180,
    late,
  });

  it('passes windows with no late block', () => {
    expect(audioThreadVerdict([load(0), load(0), load(0)]).ok).toBe(true);
  });

  it('fails a late block, and too few windows', () => {
    expect(audioThreadVerdict([load(0), load(2), load(0)]).ok).toBe(false);
    expect(audioThreadVerdict([load(0)]).ok).toBe(false);
    expect(audioThreadVerdict([]).ok).toBe(false);
  });
});

describe('the performance meter', () => {
  it('sits left of the panel buttons on one row', () => {
    const meter = { x: 600, y: 4, width: 300, height: 24 };
    expect(leftOf(meter, { x: 910, y: 2, width: 200, height: 28 }).ok).toBe(true);
    expect(leftOf(meter, { x: 850, y: 2, width: 200, height: 28 }).ok).toBe(false);
    expect(leftOf(meter, { x: 910, y: 60, width: 200, height: 28 }).ok).toBe(false);
    expect(leftOf(null, meter).ok).toBe(false);
  });

  it('lists its five heaviest of what is playing, never none and never more', () => {
    const items = (n) => Array.from({ length: n }, (_, at) => ({ name: `Load ${at + 1}` }));
    expect(heaviestVerdict({ items: items(5), sounding: 6 }).ok).toBe(true);
    expect(heaviestVerdict({ items: items(2), sounding: 2 }).ok).toBe(true);
    expect(heaviestVerdict({ items: items(3), sounding: 6 }).ok).toBe(false);
    expect(heaviestVerdict({ items: items(6), sounding: 6 }).ok).toBe(false);
    expect(heaviestVerdict({ items: [], sounding: 6 }).ok).toBe(false);
  });
});

describe('no words over a control', () => {
  const box = (x, y, width, height) => ({ x, y, width, height });
  const panel = box(0, 0, 300, 400);
  const part = (kind, id, rect, path, clip = { kind: 'root' }) => ({
    kind,
    id,
    text: id,
    rect,
    path,
    clip,
  });

  it('says two boxes cross only past a pixel each way', () => {
    expect(boxesCross(box(0, 0, 10, 10), box(5, 5, 10, 10))).toBe(true);
    expect(boxesCross(box(0, 0, 10, 10), box(9, 0, 10, 10))).toBe(false);
    expect(boxesCross(box(0, 0, 10, 10), box(10, 0, 10, 10))).toBe(false);
    expect(boxesCross(null, box(0, 0, 1, 1))).toBe(false);
  });

  it('says a box pokes out of its panel sideways, never down', () => {
    expect(pokesOut(box(-4, 10, 20, 10), panel)).toBe(true);
    expect(pokesOut(box(290, 10, 20, 10), panel)).toBe(true);
    expect(pokesOut(box(0.5, 390, 20, 30), panel)).toBe(false);
  });

  it('judges a crossing by what shows: an ellipsis cut short of its neighbour does not cross it', () => {
    const path = {
      ...part('text', 'plugin-path', box(10, 10, 900, 16), '0/1#t0', {
        kind: 'clip',
        rect: box(10, 10, 200, 16),
        ellipsis: true,
      }),
      shown: box(10, 10, 200, 16),
    };
    const next = part('text', 'not-there', box(240, 10, 60, 16), '0/2#t1');
    expect(overlapHits({ boxes: [path, next], root: box(0, 0, 400, 100) })).toHaveLength(0);
  });

  it('never says copies of the same words in one part cross', () => {
    const layer = (at) => part('text', 'wordmark', box(10 + at, 4, 120, 16), `0/1/${at}#t${at}`);
    expect(overlapHits({ boxes: [layer(0), layer(1), layer(2)], root: panel })).toHaveLength(0);
  });

  it('finds a name over the next control, and never a box inside another', () => {
    const hits = overlapHits({
      boxes: [
        part('text', 'param-mode', box(10, 10, 120, 16), '0/1/0#t0'),
        part('control', 'param-shape', box(100, 8, 80, 22), '0/2/1'),
        // a button's own words, inside it
        part('control', 'device-power', box(200, 50, 40, 20), '0/3'),
        part('text', 'device-power', box(205, 52, 30, 16), '0/3#t1'),
      ],
      root: panel,
    });
    expect(hits).toHaveLength(1);
    expect(hits[0].why).toBe('crosses');
    expect(hitSaid(hits[0])).toMatch(/param-mode .*crosses control param-shape/);
  });

  it('finds words past the panel and words cut off by their part, but not in a part that scrolls or ends in an ellipsis', () => {
    const clip = { kind: 'clip', rect: box(10, 10, 50, 20), id: 'cell', ellipsis: false };
    const hits = overlapHits({
      boxes: [
        part('text', 'label-left', box(-12, 100, 60, 16), '0/4#t0'),
        part('text', 'cut', box(12, 12, 90, 16), '0/5#t0', clip),
        part('text', 'dots', box(12, 40, 90, 16), '0/6#t0', { ...clip, ellipsis: true }),
        part('text', 'scrolls', box(-50, 200, 40, 16), '0/7#t0', { kind: 'scroll' }),
      ],
      root: panel,
    });
    expect(hits.map((hit) => [hit.why, hit.a.id])).toEqual([
      ['outside', 'label-left'],
      ['clipped', 'cut'],
    ]);
  });

  it('passes a panel with no crossing, never one not found or with nothing measured', () => {
    expect(overlapVerdict({ boxes: 40, hits: [] }).ok).toBe(true);
    expect(overlapVerdict(null).ok).toBe(false);
    expect(overlapVerdict({ boxes: 0, hits: [] }).ok).toBe(false);
  });
});

describe('a box’s air before its words', () => {
  it('passes 6 px and more, fails less, a box with no words, and nothing measured', () => {
    expect(gapsVerdict([{ id: 'a', text: 'Master', gap: 8 }]).ok).toBe(true);
    expect(gapsVerdict([{ id: 'a', text: 'Master', gap: 6 }]).ok).toBe(true);
    expect(gapsVerdict([{ id: 'a', text: 'Stems', gap: 3.5 }]).why).toMatch(/3\.5 px/);
    expect(gapsVerdict([{ id: 'a', text: '', gap: null }]).ok).toBe(false);
    expect(gapsVerdict([]).ok).toBe(false);
  });
});

describe('every knob of the generic grid named', () => {
  const knob = (over) => ({
    id: 'param-gain',
    label: 'Gain',
    name: 'Gain',
    readout: '0.0 dB',
    under: true,
    ...over,
  });

  it('passes knobs named under their values and dropdowns named above', () => {
    expect(
      gridNamedVerdict({
        knobs: [knob()],
        choices: [{ id: 'param-mode', label: 'Mode', above: true }],
      }).ok,
    ).toBe(true);
  });

  it('fails a knob with no name, a name not its own, no value, or a name not under it', () => {
    expect(gridNamedVerdict({ knobs: [knob({ name: '' })] }).why).toMatch(/no name drawn/);
    expect(gridNamedVerdict({ knobs: [knob({ name: 'dB' })] }).why).toMatch(/drawn "dB"/);
    expect(gridNamedVerdict({ knobs: [knob({ readout: '' })] }).why).toMatch(/no value/);
    expect(gridNamedVerdict({ knobs: [knob({ under: false })] }).why).toMatch(/not under/);
  });

  it('fails a dropdown named beside its box, and a grid with nothing read', () => {
    expect(
      gridNamedVerdict({ choices: [{ id: 'param-mode', label: 'Mode', above: false }] }).ok,
    ).toBe(false);
    expect(gridNamedVerdict({}).ok).toBe(false);
  });
});
