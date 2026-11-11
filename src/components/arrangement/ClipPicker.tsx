/**
 * ⛔⛔ **THE PICKER, BESIDE THE TRACKS** — TASK-437O (the owner, 2026-11-04: *"the
 * patterns you can click and put into the actual arrangement view like you can
 * in FL Studio"*).
 *
 * Every pattern of the Pattern Rack, every MIDI pattern and every audio clip,
 * the current one lit; a press picks one and chooses the paint tool, and then a
 * click on a lane drops it (`Timeline`'s paint). ⚠ A listbox a producer lands
 * in, so focus stays on the list and `aria-activedescendant` says which entry
 * the arrows are on; Enter or Space picks it.
 *
 * ⚠ It re-reads itself when the clips move or the rack's patterns change, so a
 * pattern made or deleted elsewhere is listed — or let go — at once.
 */

import { useEffect, useId, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { PaletteItem } from '../../bindings/PaletteItem';
import type { TimeSigMark } from '../../bindings/TimeSigMark';
import { FOUR_FOUR, ticksPerBar } from '../../lib/bars';
import { useArrangement } from '../../state/arrangement';
import { usePatternRack } from '../../state/patternrack';
import {
  PICKER_FILTERS,
  PICKER_SORTS,
  hearItem,
  keyOf,
  listedItems,
  pick,
  refreshPalette,
  setPickerFilter,
  setPickerSort,
  setPickerUnused,
  usePicker,
} from '../../state/picker';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';

/**
 * How long an entry is, said in bars of the project's opening metre. ⛔ R2-4 (488.2): a bar
 * is `ticksPerBar`'s — its denominator counts too, so a bar of 6/8 is three quarters, not six.
 */
function lengthOf(item: PaletteItem, ppq: number, metre: TimeSigMark): string {
  const bars = item.lengthTicks / ticksPerBar(metre, ppq);
  return Number.isInteger(bars) ? String(bars) : bars.toFixed(2).replace(/\.?0+$/u, '');
}

export function ClipPicker() {
  const { t } = useTranslation();
  const id = useId();
  // ⛔ TASK-437S: what the filter, *unused only* and the sort leave, in that order.
  const all = usePicker((state) => state.items);
  const filter = usePicker((state) => state.filter);
  const unused = usePicker((state) => state.unused);
  const sort = usePicker((state) => state.sort);
  const items = listedItems({ items: all, filter, unused, sort });
  const current = usePicker((state) => state.current);
  const revision = useArrangement((state) => state.view?.clipRevision);
  const ppq = useArrangement((state) => state.view?.ppq ?? 960);
  const metre = useArrangement((state) => state.view?.timeSigMap[0]) ?? FOUR_FOUR;
  const rackPatterns = usePatternRack((state) => state.view?.patterns);
  const [active, setActive] = useState(0);

  useEffect(() => {
    void refreshPalette();
  }, [revision, rackPatterns]);

  const at = Math.min(active, Math.max(0, items.length - 1));
  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>): void => {
    const last = items.length - 1;
    const go = (row: number): void => {
      event.preventDefault();
      setActive(Math.max(0, Math.min(last, row)));
    };
    switch (event.key) {
      case 'ArrowDown':
        go(at + 1);
        return;
      case 'ArrowUp':
        go(at - 1);
        return;
      case 'Home':
        go(0);
        return;
      case 'End':
        go(last);
        return;
      case 'Enter':
      case ' ': {
        event.preventDefault();
        const item = items[at];
        if (item !== undefined) pick(keyOf(item));
        return;
      }
      default:
    }
  };

  return (
    <aside className="wavelyne-arr-picker" data-testid="arrangement-picker">
      <span id={`${id}-label`} className="wavelyne-kit-eng">
        {t('arrangement.picker')}
      </span>
      {/* ⛔ TASK-437S: the type, *unused only*, the order, and a press to hear one. */}
      <div
        className="wavelyne-arr-picker-tools"
        role="group"
        aria-label={t('arrangement.pickerTools')}
      >
        <Dropdown
          label={t('arrangement.pickerFilter')}
          hideLabel
          value={filter}
          width="7em"
          testId="arrangement-picker-filter"
          hint={t('hints.pickerFilter')}
          options={PICKER_FILTERS.map((each) => ({
            value: each,
            label: t(`arrangement.pickerFilters.${each}`),
          }))}
          onChange={setPickerFilter}
        />
        <IconToggle
          label={t('arrangement.pickerUnused')}
          glyph="unlink"
          size="sm"
          on={unused}
          onChange={setPickerUnused}
          data-hint={t('hints.pickerUnused')}
          testId="arrangement-picker-unused"
        />
        <Dropdown
          label={t('arrangement.pickerSort')}
          hideLabel
          value={sort}
          width="7em"
          testId="arrangement-picker-sort"
          hint={t('hints.pickerSort')}
          options={PICKER_SORTS.map((each) => ({
            value: each,
            label: t(`arrangement.pickerSorts.${each}`),
          }))}
          onChange={setPickerSort}
        />
        <IconButton
          label={t('arrangement.pickerHear')}
          glyph="play"
          size="sm"
          disabled={items[at] === undefined}
          data-hint={t('hints.pickerHear')}
          testId="arrangement-picker-hear"
          onClick={() => {
            const chosen = items[at];
            if (chosen !== undefined) hearItem(chosen);
          }}
        />
      </div>
      {items.length === 0 ? (
        <p className="wavelyne-arr-picker-empty" data-testid="arrangement-picker-empty">
          {t('arrangement.pickerEmpty')}
        </p>
      ) : (
        <ul
          role="listbox"
          tabIndex={0}
          className="wavelyne-arr-picker-list"
          aria-labelledby={`${id}-label`}
          aria-activedescendant={`${id}-o${String(at)}`}
          data-hint={t('hints.picker')}
          onKeyDown={onKeyDown}
        >
          {items.map((item, row) => {
            const key = keyOf(item);
            const chosen = key === current;
            return (
              <li
                key={key}
                id={`${id}-o${String(row)}`}
                role="option"
                className="wavelyne-arr-picker-option"
                aria-selected={chosen}
                data-active={row === at}
                data-kind={item.kind}
                data-testid={`arrangement-picker-${key}`}
                onClick={() => {
                  setActive(row);
                  pick(key);
                }}
              >
                <span
                  className="wavelyne-kit-led"
                  data-state={chosen ? 'on' : 'off'}
                  aria-hidden="true"
                />
                <span className="wavelyne-arr-picker-name">{item.name}</span>
                <span className="wavelyne-arr-picker-detail">
                  {t(`arrangement.pickerKind.${item.kind}`)} ·{' '}
                  {t('arrangement.pickerBars', { bars: lengthOf(item, ppq, metre) })}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </aside>
  );
}
