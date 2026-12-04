/**
 * ⛔⛔ **THE MODULATION DOCK** — TASK-674 (TASK-669's drag-and-drop, the face's half): the eight
 * macros and the synth's modulation sources along the foot of the face, in sight from every
 * section, so a source can be dragged onto any knob wherever the producer is.
 *
 * - **Drag a source and let go over a knob** the matrix can move: it is routed there at half
 *   depth (`Matrix::assign`, one undo step); let go over the same knob again and its depth is
 *   set again. The knob under the pointer lights while a drag is on (`useModDrag`).
 * - **Press a source** (the keyboard's way, and a click without a drag): the matrix opens with a
 *   new routing from it, its destination chosen from a list.
 * - Each envelope's and LFO's chip shows its level now, measured (`wavetable_live`): nothing
 *   while no voice sounds or nothing reads it.
 *
 * ⛔ Pointer events, never HTML5 drag: WebView2 hands every in-page HTML5 drag to the shell's
 * file drop (`lib/pointerDrag.ts`'s note).
 */

import { useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { SourceEntry } from '../../../bindings/SourceEntry';
import { Dropdown } from '../../kit/Dropdown';
import { Group } from '../../kit/Panel';
import { Ctl } from './controls';
import { useFace, useModDrag } from './face';
import { useLive } from './live';

/** How far a pointer travels before a press becomes a drag, px. */
const DRAG_FROM = 4;
/** The depth a dropped source is routed at. */
export const DROP_AMOUNT = 0.5;

/** The families the dock shows as chips, by their first id and count. */
const FAMILIES: readonly {
  readonly key: string;
  readonly first: number;
  readonly count: number;
  readonly label: (t: TFunction) => string;
}[] = [
  { key: 'envelopes', first: 1, count: 4, label: (t) => t('wavetable.dock.envelopes') },
  { key: 'lfos', first: 8, count: 10, label: (t) => t('wavetable.dock.lfos') },
  { key: 'msegs', first: 48, count: 4, label: (t) => t('wavetable.dock.msegs') },
  { key: 'randoms', first: 52, count: 4, label: (t) => t('wavetable.dock.randoms') },
];

/** The control ids of the eight macros. */
export const MACRO_IDS = Array.from({ length: 8 }, (_, n) => `macro${String(n + 1)}`);

/** ⛔ The knob a point lies over, by the index its drop target carries — or `null`. */
function targetAt(x: number, y: number): number | null {
  // ⚠ A page with no layout (a test's) has no point to look under.
  const under =
    typeof document.elementFromPoint === 'function' ? document.elementFromPoint(x, y) : null;
  const found = under?.closest<HTMLElement>('[data-wt-dest]');
  const index = found?.dataset['wtDest'];
  return index === undefined ? null : Number(index);
}

/** A chip's live reading: an envelope's level or an LFO's value, `0 ..= 1` of its bar. */
function useReading(device: string, id: number): number | undefined {
  return useLive(device, (live) => {
    if (id >= 1 && id <= 4) return live.envelopes[id - 1] ?? undefined;
    if (id >= 8 && id <= 17) {
      const value = live.lfos[id - 8];
      return value === null || value === undefined ? undefined : (value + 1) / 2;
    }
    return undefined;
  });
}

/** ⛔ One source, to drag or to press. */
function SourceChip({
  source,
  short,
  onAssign,
  onPick,
}: {
  readonly source: SourceEntry;
  /** What the chip shows (the source's number, its family said once beside the row). */
  readonly short: string;
  readonly onAssign: (source: number, destination: number) => void;
  readonly onPick: (source: number) => void;
}) {
  const { t } = useTranslation();
  const { device } = useFace();
  const reading = useReading(device, source.id);
  const start = useRef<{ readonly x: number; readonly y: number } | null>(null);
  const dragged = useRef(false);
  const dragging = useModDrag((state) => state.source?.id === source.id);

  const onPointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    start.current = { x: event.clientX, y: event.clientY };
    dragged.current = false;
  };
  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const from = start.current;
    if (from === null) return;
    if (!dragged.current) {
      if (Math.hypot(event.clientX - from.x, event.clientY - from.y) < DRAG_FROM) return;
      dragged.current = true;
      useModDrag.setState({ source, over: null });
    }
    useModDrag.setState({ over: targetAt(event.clientX, event.clientY) });
  };
  const finish = (event: PointerEvent<HTMLButtonElement>, cancelled: boolean) => {
    const was = dragged.current;
    start.current = null;
    if (!was) return;
    const over = cancelled ? null : targetAt(event.clientX, event.clientY);
    useModDrag.setState({ source: null, over: null });
    if (over !== null) onAssign(source.id, over);
  };

  return (
    <button
      type="button"
      className="wavelyne-wt-chip"
      data-dragging={dragging ? 'true' : undefined}
      data-testid={`wt-source-${String(source.id)}`}
      aria-label={t('wavetable.dock.source', { source: source.name })}
      data-tip={t('wavetable.dock.dragHint', { source: source.name })}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={(event) => finish(event, false)}
      onPointerCancel={(event) => finish(event, true)}
      onClick={() => {
        // ⚠ A drag ends in a click too; only a press that never moved picks.
        if (!dragged.current) onPick(source.id);
        dragged.current = false;
      }}
    >
      <span className="wavelyne-wt-chip-name">{short}</span>
      {reading !== undefined && (
        <span className="wavelyne-wt-chip-meter" aria-hidden="true">
          <span
            className="wavelyne-wt-chip-fill"
            data-testid={`wt-source-${String(source.id)}-level`}
            style={{
              inlineSize: `${String(Math.round(Math.max(0, Math.min(1, reading)) * 100))}%`,
            }}
          />
        </span>
      )}
    </button>
  );
}

/** ⛔⛔ **The dock.** */
export function ModDock({
  sources,
  onAssign,
  onPick,
}: {
  readonly sources: readonly SourceEntry[];
  readonly onAssign: (source: number, destination: number) => void;
  readonly onPick: (source: number) => void;
}) {
  const { t } = useTranslation();
  const [more, setMore] = useState('');
  const byId = new Map(sources.map((source) => [source.id, source] as const));
  const shown = new Set(
    FAMILIES.flatMap(({ first, count }) => Array.from({ length: count }, (_, n) => first + n)),
  );
  const macros = Array.from({ length: 8 }, (_, n) => 24 + n);
  const others = sources.filter((source) => !shown.has(source.id) && !macros.includes(source.id));
  const picked = byId.get(Number(more));

  return (
    <section
      className="wavelyne-wt-dock"
      aria-label={t('wavetable.dock.label')}
      data-testid="wt-dock"
    >
      <Group label={t('wavetable.dock.macros')} testId="wt-dock-macros">
        <div className="wavelyne-wt-macros">
          {MACRO_IDS.map((id, n) => {
            const source = byId.get(24 + n);
            return (
              <div key={id} className="wavelyne-wt-macro">
                <Ctl id={id} />
                {source !== undefined && (
                  <SourceChip
                    source={source}
                    short={String(n + 1)}
                    onAssign={onAssign}
                    onPick={onPick}
                  />
                )}
              </div>
            );
          })}
        </div>
      </Group>
      {FAMILIES.map(({ key, first, count, label }) => (
        <Group key={key} label={label(t)} testId={`wt-dock-${key}`}>
          <div className="wavelyne-wt-chips">
            {Array.from({ length: count }, (_, n) => byId.get(first + n))
              .filter((source): source is SourceEntry => source !== undefined)
              .map((source, n) => (
                <SourceChip
                  key={source.id}
                  source={source}
                  short={String(n + 1)}
                  onAssign={onAssign}
                  onPick={onPick}
                />
              ))}
          </div>
        </Group>
      ))}
      <Group label={t('wavetable.dock.more')} testId="wt-dock-more">
        <div className="wavelyne-wt-chips">
          <Dropdown
            label={t('wavetable.dock.moreSources')}
            testId="wt-dock-more-pick"
            value={more}
            options={[
              { value: '', label: t('wavetable.dock.chooseSource'), disabled: true },
              ...others.map((source) => ({ value: String(source.id), label: source.name })),
            ]}
            onChange={setMore}
          />
          {picked !== undefined && (
            <SourceChip source={picked} short={picked.name} onAssign={onAssign} onPick={onPick} />
          )}
        </div>
      </Group>
    </section>
  );
}
