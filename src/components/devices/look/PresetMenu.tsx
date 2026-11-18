/**
 * ⛔⛔ **A DEVICE'S FACTORY PRESETS, ON ITS FACE AND ON ITS CARD** — TASK-679C (the coordinator's
 * word of 2026-11-15, from the release window: no face drew a preset picker, and every device
 * has a factory library).
 *
 * - **The trigger**: on a face, the preset's name (marked *edited* once a control moves since it
 *   was put on) and a chevron; on a card, an icon cap, the name under the device's own.
 * - **The sheet**: a search field (a preset's name or any of its tags, every word), then the
 *   library by category (each preset's first tag, its kind), each preset with its next two tags.
 *   Arrow keys move, Enter puts one on, Escape closes and returns to the trigger.
 * - **Putting one on** is one undo step (`factory_apply`), the open panel and the rack read again
 *   after it, as a knob's change is.
 *
 * ⚠ A device whose library is empty draws its trigger disabled, saying why.
 */

import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import type { FactoryEntry } from '../../../bindings/FactoryEntry';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackendResult } from '../../../lib/backend';
import { landParamChanged, refreshRack } from '../../../state/plugins';
import { Glyph } from '../../glyphs/Glyph';
import { Chevron } from '../../kit/Dropdown';
import { pageIsRtl, place, tipOf } from '../../kit/layer';

import { filterPresets, groupPresets, libraryOf } from './parts';
import { clearRefused, markRefused, usePresetMark } from './presetMark';

export function PresetMenu({
  typeId,
  track,
  device,
  deviceName,
  size,
  testId,
}: {
  readonly typeId: string;
  readonly track: string | undefined;
  readonly device: string;
  /** The device's own name, for the menu's accessible name. */
  readonly deviceName: string;
  /** On a face, the trigger says the preset's name; on a card, it is a cap. */
  readonly size: 'face' | 'card';
  readonly testId: string;
}) {
  const { t } = useTranslation();
  // ⛔ The tags in the producer's language (TASK-679C, note 5); the English tag stays the id.
  const { t: tagT } = useTranslation('tags');
  const wordFor = useCallback((tag: string) => tagT(tag, { defaultValue: tag }), [tagT]);
  const id = useId();
  const listId = `${id}-list`;
  const [entries, setEntries] = useState<readonly FactoryEntry[]>([]);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const sheet = useRef<HTMLDivElement | null>(null);
  const search = useRef<HTMLInputElement | null>(null);
  const mark = usePresetMark(device);

  useEffect(() => {
    let current = true;
    void libraryOf(typeId).then((list) => {
      if (current) setEntries(list);
    });
    return () => {
      current = false;
    };
  }, [typeId]);

  const groups = useMemo(
    () => groupPresets(filterPresets(entries, query, wordFor), t('look.presetOther')),
    [entries, query, t, wordFor],
  );
  const flat = useMemo(() => groups.flatMap((group) => group.entries), [groups]);

  const close = (refocus: boolean) => {
    setOpen(false);
    setQuery('');
    setAt(null);
    if (refocus) trigger.current?.focus();
  };

  useLayoutEffect(() => {
    if (!open || trigger.current === null || sheet.current === null) return;
    const box = sheet.current.getBoundingClientRect();
    const spot = place(
      trigger.current.getBoundingClientRect(),
      { width: box.width, height: box.height },
      { width: window.innerWidth, height: window.innerHeight },
      { rtl: pageIsRtl() },
    );
    setAt({ left: spot.left, top: spot.top });
  }, [open]);

  useEffect(() => {
    if (open) search.current?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return undefined;
    const away = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (target === null) return;
      if (sheet.current?.contains(target) === true || trigger.current?.contains(target) === true) {
        return;
      }
      setOpen(false);
      setQuery('');
      setAt(null);
    };
    document.addEventListener('pointerdown', away);
    return () => {
      document.removeEventListener('pointerdown', away);
    };
  }, [open]);

  const choose = (entry: FactoryEntry | undefined) => {
    if (entry === undefined) return;
    close(true);
    if (track === undefined) return;
    void callBackendResult<ParamChanged>('factory_apply', {
      track,
      device,
      index: entry.index,
    }).then(({ value: changed, error }) => {
      if (changed === undefined) {
        markRefused(device, error === undefined || error === '' ? t('look.presetRefused') : error);
        return;
      }
      // ⛔ The mark is the project's (`presetMark.ts`): the answer's panel carries it, and the
      // rack read again carries it on the card.
      clearRefused(device);
      landParamChanged(device, changed);
      void refreshRack(track);
    });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const last = flat.length - 1;
    if (event.key === 'ArrowDown') setActive((now) => Math.min(last, now + 1));
    else if (event.key === 'ArrowUp') setActive((now) => Math.max(0, now - 1));
    else if (event.key === 'Home') setActive(0);
    else if (event.key === 'End') setActive(Math.max(0, last));
    else if (event.key === 'Enter') choose(flat[active]);
    else if (event.key === 'Escape') close(true);
    else return;
    event.preventDefault();
  };

  const label = t('look.presetsOf', { name: deviceName });
  const disabled = entries.length === 0 || track === undefined;
  const optionId = (index: number) => `${id}-o${String(index)}`;
  let row = -1;

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="wavelyne-look-presets"
        data-size={size}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label={
          mark === undefined
            ? label
            : `${label} — ${mark.name}${mark.edited ? ` (${t('look.edited')})` : ''}`
        }
        data-tip={tipOf(label, disabled, t('look.noPresets'))}
        disabled={disabled}
        data-testid={testId}
        onClick={() => {
          if (open) close(false);
          else {
            setActive(0);
            setOpen(true);
          }
        }}
      >
        <Glyph name="knobs" size={16} />
        {size === 'face' && (
          <span className="wavelyne-look-presets-name">{mark?.name ?? t('look.presets')}</span>
        )}
        {size === 'face' && mark?.edited === true && (
          <span className="wavelyne-look-presets-edited" data-testid={`${testId}-edited`}>
            {t('look.edited')}
          </span>
        )}
        {size === 'face' && (
          <span className="wavelyne-look-presets-chevron" aria-hidden="true">
            <Chevron />
          </span>
        )}
      </button>
      {open &&
        createPortal(
          <div
            ref={sheet}
            className="wavelyne-look-presets-sheet"
            role="dialog"
            aria-label={label}
            data-testid={`${testId}-sheet`}
            data-placed={at === null ? 'false' : 'true'}
            style={at === null ? undefined : { left: at.left, top: at.top }}
          >
            <input
              ref={search}
              type="search"
              className="wavelyne-look-presets-search"
              placeholder={t('look.presetSearch')}
              aria-label={t('look.presetSearch')}
              aria-controls={listId}
              aria-activedescendant={flat.length > 0 ? optionId(active) : undefined}
              value={query}
              data-testid={`${testId}-search`}
              onChange={(event) => {
                setQuery(event.target.value);
                setActive(0);
              }}
              onKeyDown={onKeyDown}
            />
            <div
              id={listId}
              role="listbox"
              aria-label={label}
              className="wavelyne-look-presets-list"
            >
              {groups.map((group) => (
                <div
                  key={group.tag}
                  role="group"
                  aria-labelledby={`${id}-g-${group.tag}`}
                  className="wavelyne-look-presets-group"
                >
                  <div id={`${id}-g-${group.tag}`} className="wavelyne-look-presets-group-name">
                    {wordFor(group.tag)}
                  </div>
                  {group.entries.map((entry) => {
                    row += 1;
                    const here = row;
                    return (
                      <div
                        key={entry.index}
                        id={optionId(here)}
                        role="option"
                        aria-selected={mark?.name === entry.name}
                        data-active={here === active ? 'true' : 'false'}
                        className="wavelyne-look-presets-option"
                        data-testid={`${testId}-option-${String(entry.index)}`}
                        onPointerMove={() => {
                          setActive(here);
                        }}
                        onClick={() => {
                          choose(entry);
                        }}
                      >
                        <span className="wavelyne-look-presets-option-name">{entry.name}</span>
                        <span className="wavelyne-look-presets-option-tags">
                          {entry.tags.slice(1, 3).map(wordFor).join(' · ')}
                        </span>
                      </div>
                    );
                  })}
                </div>
              ))}
              {flat.length === 0 && (
                <div className="wavelyne-look-presets-none" role="status">
                  {t('look.presetNoMatch')}
                </div>
              )}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
