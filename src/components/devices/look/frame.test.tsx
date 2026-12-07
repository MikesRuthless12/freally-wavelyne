/**
 * ⛔⛔ **EVERY STOCK DEVICE IS DRAWN IN THE LOOK** — TASK-679C, its last step (the owner,
 * 2026-11-16: *"now can you have the rest of my stock plugins look that good?"*). Twenty-six
 * stock devices drew a face of their own before the look. Each keeps its editors and is drawn
 * now as every other stock device is (`OwnFrame.tsx`, `frame.css`):
 *
 * - no stock device stands outside the look: it wears a look face, or its own face is in the
 *   look's frame;
 * - the frame is the panel's body, under the look's display (the device's own picture by the
 *   one rule), in its family's accent — except a face that draws its own picture as its editor;
 * - every control of every family of older faces is a cell of the look's grid, under its own
 *   test id, at its own place through the one door, as what its family's own room says it is;
 * - the frame's stylesheet names no family's class, sets no cursor and touches no toggle.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { ReactElement } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { Face } from '../../../bindings/Face';
import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend } from '../../../lib/backend';
import { resetFaces } from '../../../state/faces';
import { usePanels } from '../../../state/panels';
import { stripComments } from '../../../styles/tokens.parse';
import { panelParam } from '../../../test/devices';
import { Control as EchoControl } from '../echoreverb/Control';
import { FaceControl as DynControl } from '../faceParts';
import { FaceControl as FlagshipControl } from '../flagship/FaceControl';
import { TapeFace } from '../flagship/TapeFace';
import { FaceControl as M12Control } from '../m12faces/FaceControl';
import { Control as M13bControl } from '../m13b/Control';
import { Control as M13cControl } from '../m13c/Control';
import { OWN_CONTROLS, OWN_PICTURE } from '../ownControls';
import { ShaperControl } from '../shaper/ShaperControl';

import { Cell, CellFrame, ParamCell } from './Cell';
import { LOOKS } from './layouts';
import { OwnFrame } from './OwnFrame';
import { KNOB_PX } from './parts';
import { inTheFrame, wearsTheLook } from './wears';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly face: Face;
  readonly params: readonly PanelParam[];
}

const ROSTER = JSON.parse(readFileSync(join(__dirname, 'roster.json'), 'utf8')) as {
  readonly order: readonly string[];
  readonly devices: Readonly<Record<string, RosterDevice>>;
};

function deviceOf(type: string): RosterDevice {
  const device = ROSTER.devices[type];
  if (device === undefined) throw new Error(`${type} is not on the roster`);
  return device;
}

beforeEach(() => {
  usePanels.setState({ awake: true });
  vi.mocked(callBackend).mockImplementation(() => Promise.resolve(undefined as never));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  resetFaces();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}

describe('⛔ no stock device stands outside the look', () => {
  it('each wears a look face, or its own face is in the look’s frame: one or the other', () => {
    for (const type of ROSTER.order) {
      expect(wearsTheLook(type) !== inTheFrame(type), type).toBe(true);
    }
  });

  it('the frame holds every face of its own that the look does not draw whole', () => {
    const framed = [...OWN_CONTROLS].filter((type) => inTheFrame(type)).sort();
    // ⚠ Wavelyne Reverb and Wavelyne Delay drew a face of their own once: the look draws them
    // whole now (`LOOKS`), so they are not framed a second time.
    expect(framed).not.toContain('reverb');
    expect(framed).not.toContain('delay');
    expect(framed).toHaveLength(26);
    for (const type of framed) {
      expect(LOOKS[type], type).toBeUndefined();
      // ⛔ And each is a device the engine makes.
      expect(ROSTER.devices[type], type).toBeDefined();
    }
    // ⚠ A face that draws its own picture is one of them.
    for (const type of OWN_PICTURE) expect(inTheFrame(type), type).toBe(true);
  });
});

describe('⛔ an older face of its own, in the look’s frame', () => {
  /** `type`'s frame, around a stand-in for its face. */
  function frame(type: string) {
    const device = deviceOf(type);
    render(
      <OwnFrame
        typeId={type}
        domain={device.domain}
        visual={device.face.visual}
        track="track-1"
        device="dev-1"
        params={device.params}
      >
        <div data-testid="its-face">its own face</div>
      </OwnFrame>,
    );
    return screen.getByTestId(`look-frame-${type}`);
  }

  it('is a look face in its family’s accent, the device’s own face inside it', () => {
    const tape = frame('tape');
    expect(tape).toHaveClass('wavelyne-look-face');
    expect(tape).toHaveAttribute('data-own', 'true');
    expect(tape).toHaveAttribute('data-family', 'colour');
    expect(tape).toHaveAttribute('data-pictured', 'true');
    expect(tape.contains(screen.getByTestId('its-face'))).toBe(true);
    cleanup();
    expect(frame('plate')).toHaveAttribute('data-family', 'space');
    cleanup();
    expect(frame('gate')).toHaveAttribute('data-family', 'dynamics');
    cleanup();
    expect(frame('wavetable')).toHaveAttribute('data-family', 'instrument');
  });

  it('⛔ draws the look’s display over the face: the device’s own picture, by the one rule', async () => {
    const tape = frame('tape');
    await settle();
    // ⛔ Asked of the engine as any look face asks: an effect's declared picture first.
    expect(callBackend).toHaveBeenCalledWith('shape_view', { track: 'track-1', device: 'dev-1' });
    const picture = screen.getByTestId('tape-picture');
    expect(picture).toHaveClass('wavelyne-look-screen');
    expect(picture).toHaveAttribute('data-size', 'face');
    expect(tape.contains(picture)).toBe(true);
    // ⚠ Over the face: the display first, then what the device draws itself.
    expect(
      picture.compareDocumentPosition(screen.getByTestId('its-face')) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    cleanup();
    vi.clearAllMocks();
    // ⚠ An instrument's is its note.
    frame('wavetable');
    await settle();
    expect(callBackend).toHaveBeenCalledWith('note_view', { track: 'track-1', device: 'dev-1' });
    expect(callBackend).not.toHaveBeenCalledWith('shape_view', expect.anything());
  });

  it('⛔ a face that draws its own picture is given no second one, and asks the engine for none', async () => {
    for (const type of OWN_PICTURE) {
      const framed = frame(type);
      await settle();
      expect(screen.queryByTestId(`${type}-picture`), type).toBeNull();
      for (const command of ['shape_view', 'time_view', 'note_view']) {
        expect(callBackend, `${type}: ${command}`).not.toHaveBeenCalledWith(
          command,
          expect.anything(),
        );
      }
      // ⚠ As wide as a pictured face: its own picture needs the room.
      expect(framed, type).toHaveAttribute('data-pictured', 'true');
      cleanup();
      vi.clearAllMocks();
    }
  });

  it('⛔ a whole face in the frame: every control a cell of the look, under its own test id', () => {
    const device = deviceOf('tape');
    const onParam = vi.fn();
    render(
      <OwnFrame
        typeId="tape"
        domain={device.domain}
        visual={device.face.visual}
        track="track-1"
        device="dev-1"
        params={device.params}
      >
        <TapeFace track="track-1" device="dev-1" params={device.params} onParam={onParam} />
      </OwnFrame>,
    );
    const face = screen.getByTestId('face-tape');
    expect(screen.getByTestId('look-frame-tape').contains(face)).toBe(true);
    const cells = [...face.querySelectorAll('.wavelyne-look-cell')];
    expect(cells.length).toBeGreaterThan(8);
    for (const cell of cells) {
      const id = cell.getAttribute('data-control') ?? '';
      // ⛔ Named, and the name is the control's own in the producer's language.
      expect(cell.querySelector('.wavelyne-look-name')?.textContent ?? '', id).not.toBe('');
      // ⛔ Its test id is the face's own, as every probe and spec knows it.
      expect(cell.querySelector(`[data-testid^="tape-param-${id}"]`), id).not.toBeNull();
    }
    // ⛔ The main row's knobs are the look's main cells, and a turn goes through the one door
    // at the control's own place.
    const drive = screen.getByTestId('tape-param-input');
    expect(drive.closest('.wavelyne-look-cell')).toHaveAttribute('data-size', 'main');
    fireEvent.keyDown(drive, { key: 'ArrowUp' });
    const at = device.params.findIndex((param) => param.id === 'input');
    expect(onParam).toHaveBeenCalledTimes(1);
    expect(onParam.mock.calls[0]?.[0]).toBe(at);
  });
});

describe('⛔ every family’s control is a cell of the look', () => {
  const knob = panelParam('drive', 3, [], { min: 0, max: 10, readout: '3.0 dB' });
  const onOff = panelParam('link', 1, ['Off', 'On']);
  const short = panelParam('mode', 1, ['A', 'B', 'C']);
  const long = panelParam('kind', 2, [
    'A very long first choice',
    'A very long second choice',
    'A very long third choice',
    'A very long fourth choice',
    'A very long fifth choice',
    'A very long sixth choice',
    'A very long seventh choice',
  ]);

  /** Each family's control, drawing `param` at place 4 under the test id it has always had. */
  const FAMILIES: readonly {
    readonly name: string;
    readonly testId: (id: string) => string;
    readonly draw: (
      param: PanelParam,
      onParam: (at: number, value: number) => void,
    ) => ReactElement;
  }[] = [
    {
      name: 'Phase M13’s six',
      testId: (id) => `x-param-${id}`,
      draw: (param, onParam) => (
        <FlagshipControl
          found={{ param, index: 4 }}
          onParam={onParam}
          testId={`x-param-${param.id}`}
        />
      ),
    },
    {
      name: 'the rooms',
      testId: (id) => `param-${id}`,
      draw: (param, onParam) => <M13bControl found={{ param, index: 4 }} onParam={onParam} />,
    },
    {
      name: 'Phase M12’s flagship faces',
      testId: (id) => `x-${id}`,
      draw: (param, onParam) => (
        <M12Control param={param} index={4} onParam={onParam} testId={`x-${param.id}`} />
      ),
    },
    {
      name: 'Pitch Delay, Lo-Fi and Stutter',
      testId: (id) => `x-param-${id}`,
      draw: (param, onParam) => (
        <M13cControl found={{ param, index: 4 }} onParam={onParam} prefix="x" />
      ),
    },
    {
      name: 'Echo Reverb',
      testId: (id) => `param-${id}`,
      draw: (param, onParam) => <EchoControl found={{ param, index: 4 }} onParam={onParam} />,
    },
    {
      name: 'the band and gate faces',
      testId: (id) => `x-${id}`,
      draw: (param, onParam) => (
        <DynControl param={param} index={4} onParam={onParam} testId={`x-${param.id}`} />
      ),
    },
    {
      name: 'Shaper',
      testId: (id) => `shaper-param-${id}`,
      draw: (param, onParam) => <ShaperControl param={param} index={4} onParam={onParam} />,
    },
  ];

  for (const family of FAMILIES) {
    it(`${family.name}: a knob named above its cap, its value in its window, turned at its own place`, () => {
      const onParam = vi.fn();
      render(family.draw(knob, onParam));
      const slider = screen.getByTestId(family.testId('drive'));
      expect(slider).toHaveAttribute('role', 'slider');
      const cell = slider.closest('.wavelyne-look-cell');
      expect(cell).not.toBeNull();
      expect(cell).toHaveAttribute('data-kind', 'knob');
      expect(cell).toHaveAttribute('data-control', 'drive');
      const name = cell?.querySelector('.wavelyne-look-name');
      expect(name?.textContent).toBe(slider.getAttribute('aria-label'));
      expect(name?.compareDocumentPosition(slider)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
      const value = cell?.querySelector('.wavelyne-knob-readout');
      expect(value?.textContent).toBe('3.0 dB');
      fireEvent.keyDown(slider, { key: 'ArrowUp' });
      expect(onParam).toHaveBeenCalledTimes(1);
      expect(onParam.mock.calls[0]?.[0]).toBe(4);
    });

    it(`${family.name}: a switch is the kit’s icon toggle, a choice a segmented switch or a dropdown`, () => {
      const onParam = vi.fn();
      render(family.draw(onOff, onParam));
      const toggle = screen.getByTestId(family.testId('link'));
      expect(toggle).toHaveAttribute('aria-pressed', 'true');
      expect(toggle.closest('.wavelyne-look-cell')).toHaveAttribute('data-kind', 'toggle');
      fireEvent.click(toggle);
      expect(onParam).toHaveBeenLastCalledWith(4, 0);
      cleanup();
      // ⛔ Three short choices fit a segment in every family's room.
      render(family.draw(short, onParam));
      const segment = document.querySelector('.wavelyne-look-cell');
      expect(segment).toHaveAttribute('data-kind', 'segmented');
      expect(segment?.querySelectorAll('[role="radio"]')).toHaveLength(3);
      cleanup();
      // ⛔ Seven long ones fit none: a dropdown, named above it.
      render(family.draw(long, onParam));
      const dropdown = document.querySelector('.wavelyne-look-cell');
      expect(dropdown).toHaveAttribute('data-kind', 'dropdown');
      expect(dropdown?.querySelector('.wavelyne-look-name')?.textContent ?? '').not.toBe('');
    });
  }
});

describe('⛔ what a face may tell a cell', () => {
  const found = { param: panelParam('link', 0, ['Off', 'On']), index: 2 };

  it('the kind its own room decides, over the rule’s', () => {
    const param = panelParam('mode', 0, ['One', 'Two', 'Three']);
    render(<Cell found={{ param, index: 0 }} onParam={vi.fn()} size="detail" kind="dropdown" />);
    expect(document.querySelector('.wavelyne-look-cell')).toHaveAttribute('data-kind', 'dropdown');
  });

  it('a shorter name, its own choices, and a switch with no second caption', () => {
    const count = panelParam('bands', 3, [], { min: 1, max: 4 });
    const onParam = vi.fn();
    render(
      <ParamCell
        param={count}
        index={5}
        onParam={onParam}
        size="detail"
        kind="segmented"
        label="Bands"
        choices={['1', '2', '3', '4'].map((value) => ({ value, label: value }))}
      />,
    );
    const cell = document.querySelector('.wavelyne-look-cell');
    expect(cell?.querySelector('.wavelyne-look-name')?.textContent).toBe('Bands');
    const radios = [...(cell?.querySelectorAll('[role="radio"]') ?? [])];
    expect(radios.map((radio) => radio.textContent)).toEqual(['1', '2', '3', '4']);
    expect(radios[2]).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(radios[0] as Element);
    expect(onParam).toHaveBeenLastCalledWith(5, 1);
    cleanup();
    render(<Cell found={found} onParam={vi.fn()} size="detail" bare />);
    const bare = document.querySelector('.wavelyne-look-cell');
    expect(bare).toHaveAttribute('data-bare', 'true');
    expect(bare?.querySelector('.wavelyne-look-name')).toBeNull();
    // ⚠ Still named for a reader: the toggle says what it is.
    expect(screen.getByTestId('param-link')).toHaveAttribute('aria-label');
  });

  it('its own drawing for a switch, in place of a glyph', () => {
    render(
      <Cell found={found} onParam={vi.fn()} size="detail" icon={<svg data-testid="own-icon" />} />,
    );
    expect(
      screen.getByTestId('param-link').querySelector('[data-testid="own-icon"]'),
    ).not.toBeNull();
  });

  it('a control the face draws itself wears the cell’s frame: its name above', () => {
    render(
      <CellFrame control="cutoff" size="main" name="Cutoff">
        <button type="button">its own knob</button>
      </CellFrame>,
    );
    const cell = document.querySelector('.wavelyne-look-cell');
    expect(cell).toHaveAttribute('data-size', 'main');
    expect(cell).toHaveAttribute('data-kind', 'knob');
    expect(cell).toHaveAttribute('data-control', 'cutoff');
    expect(cell?.querySelector('.wavelyne-look-name')?.textContent).toBe('Cutoff');
    expect(cell?.textContent).toContain('its own knob');
  });

  it('the two sizes of knob are the look’s: a main control larger than a detail', () => {
    const param = panelParam('drive', 3, [], { min: 0, max: 10 });
    render(<Cell found={{ param, index: 0 }} onParam={vi.fn()} size="main" />);
    expect(screen.getByTestId('param-drive').style.width).toBe(`${String(KNOB_PX.main)}px`);
    cleanup();
    render(<Cell found={{ param, index: 0 }} onParam={vi.fn()} size="detail" />);
    expect(screen.getByTestId('param-drive').style.width).toBe(`${String(KNOB_PX.detail)}px`);
    expect(KNOB_PX.main).toBeGreaterThan(KNOB_PX.detail);
  });
});

describe('⛔ the frame’s stylesheet', () => {
  const css = stripComments(readFileSync(join(__dirname, 'frame.css'), 'utf8'));
  /** Every rule: its selector and its body. */
  const rules = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((rule) => ({
    selector: (rule[1] ?? '').trim().replace(/\s+/g, ' '),
    body: rule[2] ?? '',
  }));

  it('has rules, and every one is under the frame: a face drawn outside it is as it was', () => {
    expect(rules.length).toBeGreaterThan(6);
    for (const { selector } of rules) {
      for (const part of selector.split(/,(?![^()]*\))/)) {
        expect(part.trim(), selector).toMatch(/^\.wavelyne-look-face\[data-own='true'\]/);
      }
    }
  });

  it('⛔ names no family’s class: a class is styled in one stylesheet only', () => {
    const named = new Set(css.match(/\.wavelyne-[a-z0-9-]+/g) ?? []);
    const own = [...named].filter(
      (name) => !name.startsWith('.wavelyne-look-') && !name.startsWith('.wavelyne-kit-'),
    );
    expect(own).toEqual([]);
  });

  it('⛔ tokens only, sets no cursor, and touches no toggle’s four looks', () => {
    for (const { selector, body } of rules) {
      expect(body, selector).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
      expect(body, selector).not.toMatch(/\bcursor\s*:/);
      expect(selector, selector).not.toMatch(/aria-pressed|aria-checked|data-on/);
      // ⚠ Logical properties only: Arabic runs right to left.
      expect(body, selector).not.toMatch(
        /\b(margin|padding|border)-(left|right)\b|\b(left|right)\s*:/,
      );
    }
  });
});
