import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { violations } from '../../test/axe';
import { useShortcuts } from '../../lib/useShortcuts';
import { runEditorCommand } from '../../state/arrangement';
import { togglePlayback } from '../../state/transport';
import { useModalKeys } from '../motion/useModal';

// ⚠ The transport's toggle watched, never run: a key the open list answers must not reach it.
vi.mock('../../state/transport', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  togglePlayback: vi.fn(() => Promise.resolve()),
}));
// ⚠ And the editor's keys (Delete, the nudges) watched, never run, for the same reason.
vi.mock('../../state/arrangement', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  runEditorCommand: vi.fn(),
}));

import { Dropdown, MultiDropdown, type Choice } from './Dropdown';
import { summary } from './summary';
import { IconButton, IconToggle } from './IconButton';
import { IconMenu, type MenuItem } from './IconMenu';
import { place } from './layer';
import { Display, LedWord, PanelHeader } from './Panel';
import { Segmented } from './Segmented';
import { Tabs } from './Tabs';
import { TIP_DELAY_MS, TooltipLayer } from './Tooltip';

/**
 * ⛔ TASK-437B — the layout pass's components (the owner's pick, direction C):
 * each a real control with its role, its keys, its name, and disabled meaning
 * disabled (TASK-430A).
 */

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const HEAR: readonly Choice<'flat' | 'phone' | 'car'>[] = [
  { value: 'flat', label: 'Flat' },
  { value: 'phone', label: 'Phone' },
  { value: 'car', label: 'Car' },
];

function HearAs({ start = 'flat' as 'flat' | 'phone' | 'car', onChange = (_: string) => {} }) {
  const [value, setValue] = useState(start);
  return (
    <Dropdown
      label="Hear it as"
      value={value}
      options={HEAR}
      testId="hear"
      onChange={(next) => {
        setValue(next);
        onChange(next);
      }}
    />
  );
}

describe('the icon button and the icon toggle', () => {
  it('is a real button named by its label, its tooltip the name and the shortcut', () => {
    const press = vi.fn();
    render(<IconButton label="Quantize" shortcut="Q" glyph="pencil" onClick={press} />);
    const button = screen.getByRole('button', { name: 'Quantize' });
    expect(button.getAttribute('data-tip')).toBe('Quantize');
    expect(button.getAttribute('data-tip-key')).toBe('Q');
    fireEvent.click(button);
    expect(press).toHaveBeenCalledTimes(1);
  });

  it('⛔ disabled, it takes no press and its tooltip says why', () => {
    const press = vi.fn();
    render(
      <IconButton label="Glue" disabled disabledReason="Select two notes first" onClick={press} />,
    );
    const button = screen.getByRole('button', { name: 'Glue' });
    expect(button).toBeDisabled();
    fireEvent.click(button);
    expect(press).not.toHaveBeenCalled();
    expect(button.getAttribute('data-tip')).toBe('Glue — Select two notes first');
  });

  it('a toggle says its state, flips on a press, and wears the LED pip', () => {
    const change = vi.fn();
    const { rerender } = render(<IconToggle label="Repeat" on={false} onChange={change} />);
    const toggle = screen.getByRole('button', { name: 'Repeat' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
    fireEvent.click(toggle);
    expect(change).toHaveBeenCalledWith(true);
    rerender(<IconToggle label="Repeat" on onChange={change} />);
    expect(screen.getByRole('button', { name: 'Repeat' }).getAttribute('aria-pressed')).toBe(
      'true',
    );
  });

  it('⛔ a disabled toggle does not flip', () => {
    const change = vi.fn();
    render(<IconToggle label="Velocity range" on={false} disabled onChange={change} />);
    fireEvent.click(screen.getByRole('button', { name: 'Velocity range' }));
    expect(change).not.toHaveBeenCalled();
  });
});

describe('the dropdown — one of many', () => {
  it('is a field with a listbox popup, named by its label, showing its value', () => {
    render(<HearAs />);
    const field = screen.getByRole('button', { name: /Hear it as/ });
    expect(field.getAttribute('aria-haspopup')).toBe('listbox');
    expect(field.getAttribute('aria-expanded')).toBe('false');
    expect(field.textContent).toContain('Flat');
  });

  it('opens on a press, ticks the value, and a press on an option chooses and closes', () => {
    const change = vi.fn();
    render(<HearAs onChange={change} />);
    fireEvent.click(screen.getByTestId('hear'));
    const list = screen.getByRole('listbox');
    expect(within(list).getByRole('option', { name: 'Flat' }).getAttribute('aria-selected')).toBe(
      'true',
    );
    fireEvent.click(within(list).getByRole('option', { name: 'Car' }));
    expect(change).toHaveBeenCalledWith('car');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(screen.getByTestId('hear').textContent).toContain('Car');
  });

  it('⛔ the keyboard: ArrowDown opens, arrows move, Enter chooses, focus comes back', () => {
    const change = vi.fn();
    render(<HearAs onChange={change} />);
    const field = screen.getByTestId('hear');
    field.focus();
    fireEvent.keyDown(field, { key: 'ArrowDown' });
    const list = screen.getByRole('listbox');
    expect(document.activeElement).toBe(list);
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    fireEvent.keyDown(list, { key: 'Enter' });
    expect(change).toHaveBeenCalledWith('phone');
    expect(document.activeElement).toBe(field);
  });

  it('Home, End and type-ahead move; Escape closes without choosing', () => {
    const change = vi.fn();
    render(<HearAs onChange={change} />);
    const field = screen.getByTestId('hear');
    fireEvent.keyDown(field, { key: 'Enter' });
    const list = screen.getByRole('listbox');
    const active = () => list.querySelector('[data-active="true"]')?.textContent;
    fireEvent.keyDown(list, { key: 'End' });
    expect(active()).toBe('Car');
    fireEvent.keyDown(list, { key: 'Home' });
    expect(active()).toBe('Flat');
    fireEvent.keyDown(list, { key: 'p' });
    expect(active()).toBe('Phone');
    fireEvent.keyDown(list, { key: 'Escape' });
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(change).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(field);
  });

  it('a press outside closes it', () => {
    render(<HearAs />);
    fireEvent.click(screen.getByTestId('hear'));
    expect(screen.getByRole('listbox')).toBeTruthy();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('⛔ disabled, it never opens', () => {
    render(
      <Dropdown
        label="Hear it as"
        value="flat"
        options={HEAR}
        disabled
        testId="hear"
        onChange={() => {}}
      />,
    );
    fireEvent.click(screen.getByTestId('hear'));
    fireEvent.keyDown(screen.getByTestId('hear'), { key: 'ArrowDown' });
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('skips a disabled option', () => {
    render(
      <Dropdown
        label="Rate"
        value="a"
        options={[
          { value: 'a', label: 'A' },
          { value: 'b', label: 'B', disabled: true },
          { value: 'c', label: 'C' },
        ]}
        testId="rate"
        onChange={() => {}}
      />,
    );
    fireEvent.click(screen.getByTestId('rate'));
    const list = screen.getByRole('listbox');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    expect(list.querySelector('[data-active="true"]')?.textContent).toBe('C');
  });
});

describe('the multi-select dropdown — several of many', () => {
  const DEST: readonly Choice<string>[] = [
    { value: 'spotify', label: 'Spotify' },
    { value: 'apple', label: 'Apple Music' },
    { value: 'cd', label: 'CD (Red Book)' },
    { value: 'club', label: 'Club / DJ' },
  ];

  function Destinations({ start = ['spotify', 'cd'] }: { start?: string[] }) {
    const [value, setValue] = useState(start);
    return (
      <MultiDropdown
        label="A master for each destination"
        value={value}
        options={DEST}
        testId="dest"
        onChange={setValue}
      />
    );
  }

  it('summarises what is ticked, and counts it', () => {
    const more = (rest: number) => `+${String(rest)}`;
    expect(summary([], 'None', more)).toBe('None');
    expect(summary(['Spotify', 'CD'], 'None', more)).toBe('Spotify, CD');
    expect(summary(['Spotify', 'CD', 'Club', 'Tidal'], 'None', more)).toBe('Spotify, CD +2');
    render(<Destinations />);
    expect(screen.getByTestId('dest').textContent).toContain('Spotify, CD (Red Book)');
    expect(screen.getByTestId('dest').querySelector('.wavelyne-kit-count')?.textContent).toBe('2');
  });

  it('is multiselectable, ticks and unticks, and stays open', () => {
    render(<Destinations />);
    fireEvent.click(screen.getByTestId('dest'));
    const list = screen.getByRole('listbox');
    expect(list.getAttribute('aria-multiselectable')).toBe('true');
    fireEvent.click(within(list).getByRole('option', { name: 'Club / DJ' }));
    expect(screen.getByRole('listbox')).toBeTruthy();
    expect(
      within(list).getByRole('option', { name: 'Club / DJ' }).getAttribute('aria-selected'),
    ).toBe('true');
    expect(screen.getByTestId('dest').textContent).toContain('+1');
  });

  it('⛔ All ticks every one, then none; some ticked shows it mixed', () => {
    render(<Destinations />);
    fireEvent.click(screen.getByTestId('dest'));
    const all = screen.getByTestId('dest-all');
    expect(all.querySelector('[data-mixed="true"]')).not.toBeNull();
    fireEvent.click(all);
    expect(all.getAttribute('aria-selected')).toBe('true');
    expect(screen.getByTestId('dest').querySelector('.wavelyne-kit-count')?.textContent).toBe('4');
    fireEvent.click(all);
    expect(screen.getByTestId('dest').querySelector('.wavelyne-kit-count')?.textContent).toBe('0');
    expect(screen.getByTestId('dest').textContent).toContain('None');
  });

  it('⚠ says what nothing ticked means: None by default, a filter’s own word when given', () => {
    render(
      <>
        <MultiDropdown label="Dest" value={[]} options={DEST} testId="none" onChange={() => {}} />
        <MultiDropdown
          label="Family"
          value={[]}
          options={DEST}
          testId="any"
          emptyLabel="Any"
          onChange={() => {}}
        />
      </>,
    );
    const shown = (id: string) =>
      screen.getByTestId(id).querySelector('.wavelyne-kit-selwin-value')?.textContent;
    expect(shown('none')).toBe('None');
    expect(shown('any')).toBe('Any');
  });

  it('⛔ says All when every one is ticked (TASK-437J), and names them when some are', () => {
    render(<Destinations start={['spotify', 'apple', 'cd', 'club']} />);
    expect(
      screen.getByTestId('dest').querySelector('.wavelyne-kit-selwin-value')?.textContent,
    ).toBe('All');
    fireEvent.click(screen.getByTestId('dest'));
    fireEvent.click(within(screen.getByRole('listbox')).getByRole('option', { name: 'Club / DJ' }));
    expect(
      screen.getByTestId('dest').querySelector('.wavelyne-kit-selwin-value')?.textContent,
    ).toBe('Spotify, Apple Music +1');
  });

  it('Space ticks the active row from the keyboard', () => {
    render(<Destinations start={[]} />);
    fireEvent.keyDown(screen.getByTestId('dest'), { key: 'ArrowDown' });
    const list = screen.getByRole('listbox');
    fireEvent.keyDown(list, { key: ' ' });
    expect(
      within(list).getByRole('option', { name: 'Spotify' }).getAttribute('aria-selected'),
    ).toBe('true');
  });
});

describe('⛔ the status bar’s line, under the pointer (the arrangement’s report)', () => {
  it('a dropdown, a multi-select and a segmented switch each carry their hint', () => {
    const ONE: readonly Choice<string>[] = [{ value: 'a', label: 'A' }];
    render(
      <>
        <Dropdown
          label="Snap"
          value="a"
          options={ONE}
          testId="one"
          hint="Snap hint"
          onChange={() => {}}
        />
        <MultiDropdown
          label="Many"
          value={['a']}
          options={ONE}
          testId="many"
          hint="Many hint"
          onChange={() => {}}
        />
        <Segmented
          label="Tool"
          value="a"
          options={ONE}
          testId="seg"
          hint="Tool hint"
          onChange={() => {}}
        />
      </>,
    );
    // ⚠ As `status/hints.ts` reads it: the nearest `[data-hint]` from what the pointer is over.
    const hintOf = (id: string) =>
      screen.getByTestId(id).closest<HTMLElement>('[data-hint]')?.dataset.hint;
    expect(hintOf('one')).toBe('Snap hint');
    expect(hintOf('many')).toBe('Many hint');
    expect(hintOf('seg')).toBe('Tool hint');
  });
});

describe('the segmented switch', () => {
  function Tools({ onChange = (_: string) => {} }) {
    const [tool, setTool] = useState<'select' | 'draw' | 'erase'>('draw');
    return (
      <Segmented
        label="Tool"
        value={tool}
        testId="tool"
        options={[
          { value: 'select', label: 'Select', glyph: 'pencil' },
          { value: 'draw', label: 'Draw', glyph: 'pencil' },
          { value: 'erase', label: 'Erase', glyph: 'pencil', disabled: true },
        ]}
        onChange={(next) => {
          setTool(next);
          onChange(next);
        }}
      />
    );
  }

  it('is a radio group, one tab stop, each icon segment named', () => {
    render(<Tools />);
    const group = screen.getByRole('radiogroup', { name: 'Tool' });
    const radios = within(group).getAllByRole('radio');
    expect(radios.map((r) => r.getAttribute('aria-label'))).toEqual(['Select', 'Draw', 'Erase']);
    expect(radios.map((r) => r.tabIndex)).toEqual([-1, 0, -1]);
  });

  it('⛔ the arrows move and choose, skipping a disabled one', () => {
    const change = vi.fn();
    render(<Tools onChange={change} />);
    const draw = screen.getByRole('radio', { name: 'Draw' });
    fireEvent.keyDown(draw, { key: 'ArrowRight' });
    expect(change).toHaveBeenLastCalledWith('select');
    fireEvent.click(screen.getByRole('radio', { name: 'Erase' }));
    expect(change).not.toHaveBeenCalledWith('erase');
  });
});

describe('the icon menu', () => {
  it('opens a menu of items, acts on one, and closes', () => {
    const stretch = vi.fn();
    render(
      <IconMenu
        label="Stretch"
        glyph="pencil"
        testId="stretch"
        items={[
          { id: 'half', label: 'Half time', onSelect: stretch },
          { id: 'double', label: 'Double time', onSelect: () => {} },
        ]}
      />,
    );
    const button = screen.getByRole('button', { name: 'Stretch' });
    expect(button.getAttribute('aria-haspopup')).toBe('menu');
    fireEvent.keyDown(button, { key: 'ArrowDown' });
    const menu = screen.getByRole('menu');
    expect(within(menu).getAllByRole('menuitem')).toHaveLength(2);
    fireEvent.keyDown(menu, { key: 'Enter' });
    expect(stretch).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(button);
  });
});

describe('the tab rail, the panel header, the LED word and the display', () => {
  it('a tablist whose arrows move and choose', () => {
    function Rail() {
      const [tab, setTab] = useState<'masters' | 'speakers'>('masters');
      return (
        <Tabs
          label="Final check"
          value={tab}
          onChange={setTab}
          tabs={[
            { value: 'masters', label: 'Masters', panelId: 'p-masters' },
            { value: 'speakers', label: 'Speakers', panelId: 'p-speakers' },
          ]}
        />
      );
    }
    render(<Rail />);
    const masters = screen.getByRole('tab', { name: 'Masters' });
    expect(masters.getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(masters, { key: 'ArrowRight' });
    expect(screen.getByRole('tab', { name: 'Speakers' }).getAttribute('aria-selected')).toBe(
      'true',
    );
  });

  it('⛔ down the side (Settings, TASK-437I): Up and Down move and choose, Left and Right do not', () => {
    function Side() {
      const [tab, setTab] = useState<'general' | 'audio' | 'midi'>('general');
      return (
        <Tabs
          label="Settings"
          orientation="vertical"
          value={tab}
          onChange={setTab}
          tabs={[
            { value: 'general', label: 'General', panelId: 'p' },
            { value: 'audio', label: 'Audio', panelId: 'p', id: 't-audio' },
            { value: 'midi', label: 'MIDI', panelId: 'p', id: 't-midi' },
          ]}
        />
      );
    }
    render(<Side />);
    const rail = screen.getByRole('tablist');
    expect(rail).toHaveAttribute('aria-orientation', 'vertical');
    expect(rail).toHaveClass('wavelyne-kit-tabs');
    const chosen = () => screen.getByRole('tab', { selected: true }).textContent;
    const general = screen.getByRole('tab', { name: 'General' });
    expect(general).toHaveClass('wavelyne-kit-tab');
    fireEvent.keyDown(general, { key: 'ArrowRight' });
    expect(chosen()).toBe('General');
    fireEvent.keyDown(general, { key: 'ArrowDown' });
    expect(chosen()).toBe('Audio');
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Audio' }), { key: 'ArrowUp' });
    expect(chosen()).toBe('General');
    // ⚠ Wrapping at both ends, as the rail across does.
    fireEvent.keyDown(screen.getByRole('tab', { name: 'General' }), { key: 'ArrowUp' });
    expect(chosen()).toBe('MIDI');
  });

  it('a header with its title and actions; an LED never without its word; a display', () => {
    render(
      <>
        <PanelHeader title="Final check" actions={<IconButton label="Close" glyph="pencil" />} />
        <LedWord state="on" testId="led">
          Ready on your network
        </LedWord>
        <Display label="The masters" readouts={[{ label: 'LUFS', value: '−14.03' }]} />
      </>,
    );
    expect(screen.getByRole('heading', { name: 'Final check' })).toBeTruthy();
    expect(screen.getByTestId('led').textContent).toBe('Ready on your network');
    expect(screen.getByRole('group', { name: 'The masters' }).textContent).toContain('−14.03');
  });
});

describe('the tooltip', () => {
  it('⛔ shows after its delay under the pointer, with the shortcut; Escape dismisses it', () => {
    vi.useFakeTimers();
    render(
      <>
        <TooltipLayer />
        <IconButton label="Quantize" shortcut="Q" glyph="pencil" />
      </>,
    );
    const button = screen.getByRole('button', { name: 'Quantize' });
    fireEvent.pointerOver(button);
    expect(screen.queryByRole('tooltip')).toBeNull();
    act(() => {
      vi.advanceTimersByTime(TIP_DELAY_MS + 10);
    });
    expect(screen.getByRole('tooltip').textContent).toBe('QuantizeQ');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByRole('tooltip')).toBeNull();
  });

  it('⛔ shows at once on keyboard focus, never on a pointer focus (told by the press)', () => {
    render(
      <>
        <TooltipLayer />
        <IconButton label="Humanize" shortcut="H" glyph="pencil" />
      </>,
    );
    const button = screen.getByRole('button', { name: 'Humanize' });
    fireEvent.pointerDown(button);
    act(() => {
      button.focus();
    });
    expect(screen.queryByRole('tooltip')).toBeNull();
    act(() => {
      button.blur();
    });
    fireEvent.keyDown(document, { key: 'Tab' });
    act(() => {
      button.focus();
    });
    expect(screen.getByRole('tooltip').textContent).toContain('Humanize');
  });
});

describe('⛔ 488.2: an open list keeps its keys, and gives the focus back on Tab', () => {
  afterEach(() => {
    vi.mocked(togglePlayback).mockClear();
    vi.mocked(runEditorCommand).mockClear();
  });

  /** The window's one shortcut dispatcher, as the app mounts it. */
  function Keys() {
    useShortcuts(true);
    return null;
  }

  const menu = (
    items: readonly MenuItem[] = [{ id: 'half', label: 'Half time', onSelect: () => {} }],
  ) => <IconMenu label="Stretch" glyph="pencil" testId="menu" items={items} />;

  it('⛔ each list takes the focus once it is shown — Chromium and WebKit refuse a hidden one', () => {
    const original = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'focus')?.value as (
      this: HTMLElement,
      options?: FocusOptions,
    ) => void;
    // ⚠ As both engines do (and jsdom does not): `visibility: hidden` refuses the focus.
    const focus = vi.spyOn(HTMLElement.prototype, 'focus').mockImplementation(function (
      this: HTMLElement,
      options?: FocusOptions,
    ) {
      if (this.closest('[style*="visibility: hidden"]') !== null) return;
      original.call(this, options);
    });
    try {
      render(
        <>
          <HearAs />
          <MultiDropdown
            label="Dest"
            value={[]}
            options={[{ value: 'a', label: 'A' }]}
            testId="multi"
            onChange={() => {}}
          />
          {menu()}
        </>,
      );
      for (const [opener, role] of [
        ['hear', 'listbox'],
        ['multi', 'listbox'],
        ['menu', 'menu'],
      ] as const) {
        fireEvent.keyDown(screen.getByTestId(opener), { key: 'ArrowDown' });
        expect(document.activeElement, opener).toBe(screen.getByRole(role));
        fireEvent.keyDown(screen.getByRole(role), { key: 'Escape' });
      }
    } finally {
      focus.mockRestore();
    }
  });

  it('⛔ Tab closes a dropdown’s list and puts the focus back on its field', () => {
    render(<HearAs />);
    const field = screen.getByTestId('hear');
    fireEvent.keyDown(field, { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('listbox'), { key: 'Tab' });
    expect(screen.queryByRole('listbox')).toBeNull();
    // ⚠ So the page's own Tab moves on from the field, never from the end of `<body>`.
    expect(document.activeElement).toBe(field);
  });

  it('⛔ Tab closes an icon menu and puts the focus back on its icon', () => {
    render(menu());
    const button = screen.getByTestId('menu');
    fireEvent.keyDown(button, { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Tab' });
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(button);
  });

  it('⛔ in a modal, Tab from an open list stays in the modal’s trap', () => {
    function Modal() {
      const keys = useModalKeys<HTMLDivElement>(true, () => {});
      return (
        <div ref={keys.ref} role="dialog" aria-label="Settings" onKeyDown={keys.onKeyDown}>
          <button type="button" data-testid="first">
            First
          </button>
          <HearAs />
        </div>
      );
    }
    render(<Modal />);
    fireEvent.keyDown(screen.getByTestId('hear'), { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('listbox'), { key: 'Tab' });
    // ⚠ The field is the dialog's last stop, so its trap wraps to the first.
    expect(document.activeElement).toBe(screen.getByTestId('first'));
  });

  it('⛔ Space chooses in a dropdown’s list and never plays the transport', () => {
    const change = vi.fn();
    render(
      <>
        <Keys />
        <HearAs onChange={change} />
      </>,
    );
    fireEvent.keyDown(screen.getByTestId('hear'), { key: 'ArrowDown' });
    const list = screen.getByRole('listbox');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    fireEvent.keyDown(list, { key: ' ', code: 'Space' });
    expect(change).toHaveBeenCalledWith('phone');
    expect(togglePlayback).not.toHaveBeenCalled();
  });

  it('⛔ Space ticks in a multi-select and acts in a menu, and never plays the transport', () => {
    const acted = vi.fn();
    render(
      <>
        <Keys />
        <MultiDropdown
          label="Dest"
          value={[]}
          options={[{ value: 'a', label: 'A' }]}
          testId="multi"
          onChange={() => {}}
        />
        {menu([{ id: 'half', label: 'Half time', onSelect: acted }])}
      </>,
    );
    fireEvent.keyDown(screen.getByTestId('multi'), { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('listbox'), { key: ' ', code: 'Space' });
    fireEvent.keyDown(screen.getByTestId('menu'), { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('menu'), { key: ' ', code: 'Space' });
    expect(acted).toHaveBeenCalledTimes(1);
    expect(togglePlayback).not.toHaveBeenCalled();
  });

  it('⛔ a key an open list does not answer never reaches the editor: Delete deletes nothing, the arrows nudge nothing', () => {
    render(
      <>
        <Keys />
        <HearAs />
        {menu()}
      </>,
    );
    // ⚠ The control: the same keys on the page do reach it.
    fireEvent.keyDown(document.body, { key: 'Delete' });
    expect(runEditorCommand).toHaveBeenCalledTimes(1);
    vi.mocked(runEditorCommand).mockClear();
    for (const [opener, role] of [
      ['hear', 'listbox'],
      ['menu', 'menu'],
    ] as const) {
      fireEvent.keyDown(screen.getByTestId(opener), { key: 'ArrowDown' });
      const list = screen.getByRole(role);
      for (const key of ['Delete', 'Backspace', 'ArrowLeft', 'ArrowRight']) {
        fireEvent.keyDown(list, { key });
      }
      expect(runEditorCommand, opener).not.toHaveBeenCalled();
      fireEvent.keyDown(list, { key: 'Escape' });
    }
  });

  it('⛔ the active row is kept in sight — on opening and as the keys move it — in a list taller than its window', () => {
    // ⚠ jsdom has no `scrollIntoView`; the engines do. Which element was asked is what counts.
    const asked: Element[] = [];
    const had = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollIntoView');
    Element.prototype.scrollIntoView = function (this: Element) {
      asked.push(this);
    };
    try {
      const bars = Array.from({ length: 16 }, (_, at) => ({
        value: String(at + 1),
        label: String(at + 1),
      }));
      render(
        <>
          <Dropdown label="Bars" value="14" options={bars} testId="bars" onChange={() => {}} />
          {menu(bars.map((bar) => ({ id: bar.value, label: bar.label, onSelect: () => {} })))}
        </>,
      );
      fireEvent.keyDown(screen.getByTestId('bars'), { key: 'ArrowDown' });
      const list = screen.getByRole('listbox');
      // ⚠ Opened on the chosen row, far down: that row is shown, not the top.
      expect(asked.at(-1)?.textContent).toBe('14');
      fireEvent.keyDown(list, { key: 'End' });
      expect(asked.at(-1)?.textContent).toBe('16');
      fireEvent.keyDown(list, { key: 'Home' });
      expect(asked.at(-1)?.textContent).toBe('1');
      fireEvent.keyDown(list, { key: 'Escape' });
      fireEvent.keyDown(screen.getByTestId('menu'), { key: 'ArrowUp' });
      expect(asked.at(-1)?.textContent).toBe('16');
    } finally {
      if (had === undefined) delete (Element.prototype as Partial<Element>).scrollIntoView;
      else Object.defineProperty(Element.prototype, 'scrollIntoView', had);
    }
  });

  it('⛔ an icon menu closes on a scroll outside it or the window resizing, as a dropdown’s list does', () => {
    render(menu());
    const button = screen.getByTestId('menu');
    fireEvent.click(button);
    // ⚠ A scroll inside the menu is the menu's own: it stays.
    fireEvent.scroll(screen.getByRole('menu'));
    expect(screen.queryByRole('menu')).not.toBeNull();
    // ⚠ Placed `fixed` from the icon: a scroll beneath it would leave it floating where the icon was.
    // (jsdom has no layout: the icon is moved by hand, as the scroll would.)
    const moved = vi
      .spyOn(button, 'getBoundingClientRect')
      .mockReturnValue(new DOMRect(0, -40, 28, 28));
    fireEvent.scroll(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
    moved.mockRestore();
    fireEvent.click(button);
    fireEvent(window, new Event('resize'));
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('⛔ an open list or menu stays open through a scroll that does not move its anchor, and closes on one that does', () => {
    // ▶ VC-2 (488.2's verify pass): ANY scroll in the window closed them, so the sheet reader
    // following playback (`scrollTo`) or a room chat's new line (`scrollIntoView`) shut the
    // arrangement's Arrange menu and the roll's Stretch, Chop and More menus under the producer.
    render(
      <>
        <div data-testid="pane">
          <HearAs />
          {menu()}
        </div>
        <div data-testid="elsewhere" />
      </>,
    );
    for (const [opener, role] of [
      ['hear', 'listbox'],
      ['menu', 'menu'],
    ] as const) {
      fireEvent.keyDown(screen.getByTestId(opener), { key: 'ArrowDown' });
      expect(screen.queryByRole(role), opener).not.toBeNull();
      // ⚠ Its own scroll (the active row kept in sight) and a scroll of a pane beside it: neither
      // moves the field or the icon it is placed from.
      fireEvent.scroll(screen.getByRole(role));
      fireEvent.scroll(screen.getByTestId('elsewhere'));
      expect(
        screen.queryByRole(role),
        `${opener}: a scroll that moved nothing closed it`,
      ).not.toBeNull();
      // ⚠ The pane holding its anchor scrolled it: placed `fixed`, it would float where the
      // anchor was. (jsdom has no layout: the anchor is moved by hand, as the scroll would.)
      const anchor = screen.getByTestId(opener);
      const moved = vi
        .spyOn(anchor, 'getBoundingClientRect')
        .mockReturnValue(new DOMRect(0, -40, 120, 28));
      fireEvent.scroll(screen.getByTestId('pane'));
      expect(screen.queryByRole(role), `${opener}: a scroll beneath it left it open`).toBeNull();
      moved.mockRestore();
      // ⚠ And the page's own scroll (its target is the document).
      fireEvent.keyDown(anchor, { key: 'ArrowDown' });
      const again = vi
        .spyOn(anchor, 'getBoundingClientRect')
        .mockReturnValue(new DOMRect(0, -40, 120, 28));
      fireEvent.scroll(document);
      expect(screen.queryByRole(role), `${opener}: the page scrolled and left it open`).toBeNull();
      again.mockRestore();
    }
  });

  it('⛔ a scroll of the pane holding its anchor that leaves the anchor where it stood keeps it open', () => {
    // ▶ 676's release check (Wavelyne Lo-Fi's type lists, Multiband's Slope): the face's panel —
    // scrolled once from code, `overflow: hidden` — fired a scroll at the press that left the field
    // exactly where it stood on screen (733.9 px before and after), and every list in it shut.
    render(
      <>
        <div data-testid="pane">
          <HearAs />
          {menu()}
        </div>
      </>,
    );
    for (const [opener, role] of [
      ['hear', 'listbox'],
      ['menu', 'menu'],
    ] as const) {
      fireEvent.keyDown(screen.getByTestId(opener), { key: 'ArrowDown' });
      fireEvent.scroll(screen.getByTestId('pane'));
      fireEvent.scroll(document);
      expect(
        screen.queryByRole(role),
        `${opener}: a scroll that moved nothing shut it`,
      ).not.toBeNull();
      fireEvent.keyDown(screen.getByRole(role), { key: 'Escape' });
    }
  });

  it('⛔ an icon menu opened from its end opens on its last item that can act', () => {
    render(
      menu([
        { id: 'a', label: 'Half time', onSelect: () => {} },
        { id: 'b', label: 'Double time', onSelect: () => {} },
        { id: 'c', label: 'Triple time', disabled: true, onSelect: () => {} },
      ]),
    );
    fireEvent.keyDown(screen.getByTestId('menu'), { key: 'ArrowUp' });
    expect(screen.getByRole('menu').querySelector('[data-active="true"]')?.textContent).toBe(
      'Double time',
    );
  });

  it('⛔ a list with nothing that can act, opened from its end or sent to End, points at no row', () => {
    /** The row a list names as active: none, or one that exists. */
    const pointsAt = (role: 'listbox' | 'menu'): string | null => {
      const active = screen.getByRole(role).getAttribute('aria-activedescendant');
      if (active !== null) expect(document.getElementById(active), active).not.toBeNull();
      return active;
    };
    render(
      <>
        {menu([
          { id: 'a', label: 'Half time', disabled: true, onSelect: () => {} },
          { id: 'b', label: 'Double time', disabled: true, onSelect: () => {} },
        ])}
        <Dropdown
          label="Hear"
          value="a"
          options={[
            { value: 'a', label: 'A', disabled: true },
            { value: 'b', label: 'B', disabled: true },
          ]}
          testId="none"
          onChange={() => {}}
        />
      </>,
    );
    fireEvent.keyDown(screen.getByTestId('menu'), { key: 'ArrowUp' });
    expect(pointsAt('menu')).toBeNull();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'End' });
    expect(pointsAt('menu')).toBeNull();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' });
    fireEvent.keyDown(screen.getByTestId('none'), { key: 'ArrowUp' });
    expect(pointsAt('listbox')).toBeNull();
    fireEvent.keyDown(screen.getByRole('listbox'), { key: 'End' });
    expect(pointsAt('listbox')).toBeNull();
  });

  it('⛔ All with nothing it could tick is disabled: no active look, and a press changes nothing', () => {
    const change = vi.fn();
    render(
      <MultiDropdown
        label="Dest"
        value={[]}
        options={[{ value: 'a', label: 'A', disabled: true }]}
        testId="multi"
        onChange={change}
      />,
    );
    fireEvent.click(screen.getByTestId('multi'));
    const all = screen.getByTestId('multi-all');
    expect(all.getAttribute('aria-disabled')).toBe('true');
    fireEvent.pointerMove(all);
    expect(all.getAttribute('data-active')).toBe('false');
    fireEvent.click(all);
    expect(change).not.toHaveBeenCalled();
  });
});

describe('a floating layer’s place', () => {
  const view = { width: 1000, height: 800 };
  const anchor = { left: 100, top: 700, right: 250, bottom: 730, width: 150, height: 30 };

  it('goes above an anchor near the foot, below one near the top, inside the window', () => {
    expect(place(anchor, { width: 200, height: 200 }, view).above).toBe(true);
    const low = { ...anchor, top: 100, bottom: 130 };
    expect(place(low, { width: 200, height: 200 }, view)).toEqual({
      left: 100,
      top: 134,
      above: false,
    });
    expect(place({ ...low, left: 950, right: 1000 }, { width: 200, height: 50 }, view).left).toBe(
      800,
    );
  });

  it('right to left, its end edge on the anchor’s end edge', () => {
    const low = { ...anchor, top: 100, bottom: 130 };
    expect(place(low, { width: 200, height: 50 }, view, { rtl: true }).left).toBe(50);
  });
});

describe.each(['dark', 'light'] as const)('⛔ axe over the kit — %s theme', (theme) => {
  afterEach(() => {
    delete document.documentElement.dataset.theme;
  });

  it('finds nothing, closed and with each list open', async () => {
    document.documentElement.dataset.theme = theme;
    render(
      <main>
        <PanelHeader title="Final check" actions={<IconButton label="Close" glyph="pencil" />} />
        <IconToggle label="Repeat" on onChange={() => {}} />
        <IconButton label="Glue" disabled glyph="pencil" />
        <HearAs />
        <Segmented
          label="Tool"
          value="draw"
          options={[
            { value: 'select', label: 'Select', glyph: 'pencil' },
            { value: 'draw', label: 'Draw', glyph: 'pencil' },
          ]}
          onChange={() => {}}
        />
        <MultiDropdown
          label="Destinations"
          value={['a']}
          options={[
            { value: 'a', label: 'Spotify' },
            { value: 'b', label: 'CD' },
          ]}
          testId="multi"
          onChange={() => {}}
        />
        <IconMenu
          label="Stretch"
          glyph="pencil"
          testId="menu"
          items={[{ id: 'half', label: 'Half time', onSelect: () => {} }]}
        />
        <LedWord state="on">Ready</LedWord>
        <Display label="Levels" readouts={[{ label: 'LUFS', value: '−14' }]} />
      </main>,
    );
    expect(await violations()).toEqual([]);
    fireEvent.click(screen.getByTestId('hear'));
    expect(await violations()).toEqual([]);
    fireEvent.pointerDown(document.body);
    fireEvent.click(screen.getByTestId('multi'));
    expect(await violations()).toEqual([]);
    fireEvent.pointerDown(document.body);
    fireEvent.click(screen.getByTestId('menu'));
    expect(await violations()).toEqual([]);
  });
});
