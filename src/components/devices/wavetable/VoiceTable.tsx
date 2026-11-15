/**
 * ⛔⛔ **THE VOICE TABLE, DRAWN** — TASK-674 (TASK-669's voice table): one row a voice, in the
 * order the voices are struck (the table repeats past its last row), each row two values the
 * matrix reads as sources (*Voice Table A* and *B*, with its index).
 *
 * - **Two lanes of bars**, one a value: drag across a lane to draw (one edit when the press lets
 *   go); each bar is a slider the arrows move (one edit a step).
 * - **How many rows**, typed (1–32); *Take the table off* plays none (eight rows of nothing).
 *
 * ⛔ Every change is the `voiceTable` edit, one undo step.
 */

import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { VoiceRowView } from '../../../bindings/VoiceRowView';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';

/** The most rows (`VOICE_ROWS`) and the rows a fresh table starts with. */
export const MOST_ROWS = 32;
const FRESH_ROWS = 8;

type Lane = 'a' | 'b';

interface Props {
  /** The table as the patch holds it (empty: none). */
  readonly rows: readonly VoiceRowView[];
  /** ⛔ One change of the whole table (empty takes it off). */
  readonly onTable: (rows: VoiceRowView[]) => void;
}

const clamp = (value: number) => Math.max(-1, Math.min(1, value));

/** ⛔⛔ **The voice table.** */
export function VoiceTable({ rows, onTable }: Props) {
  const { t } = useTranslation();
  const [held, setHeld] = useState<readonly VoiceRowView[]>(rows);
  const painting = useRef<Lane | null>(null);
  useEffect(() => setHeld(rows), [rows]);
  const on = held.length > 0;
  const shown = on ? held : Array.from({ length: FRESH_ROWS }, () => ({ a: 0, b: 0 }));

  const send = (next: VoiceRowView[]) => {
    setHeld(next);
    onTable(next);
  };
  const set = (list: readonly VoiceRowView[], row: number, lane: Lane, value: number) =>
    list.map((each, at) => (at === row ? { ...each, [lane]: clamp(value) } : each));
  /** The row and the value under a press in a lane. */
  const under = (event: PointerEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return null;
    const row = Math.floor(((event.clientX - box.left) / box.width) * shown.length);
    const value = 1 - ((event.clientY - box.top) / box.height) * 2;
    return { row: Math.max(0, Math.min(shown.length - 1, row)), value };
  };
  const onDown = (event: PointerEvent<HTMLElement>, lane: Lane) => {
    if (event.button !== 0) return;
    const hit = under(event);
    if (hit === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    painting.current = lane;
    setHeld(set(shown, hit.row, lane, hit.value));
  };
  const onMove = (event: PointerEvent<HTMLElement>, lane: Lane) => {
    if (painting.current !== lane) return;
    const hit = under(event);
    if (hit !== null)
      setHeld((list) => set(list.length > 0 ? list : shown, hit.row, lane, hit.value));
  };
  const onUp = () => {
    if (painting.current === null) return;
    painting.current = null;
    onTable([...held]);
  };
  const onKey = (event: KeyboardEvent<HTMLElement>, row: number, lane: Lane, value: number) => {
    const by =
      event.key === 'ArrowUp' || event.key === 'ArrowRight'
        ? 0.05
        : event.key === 'ArrowDown' || event.key === 'ArrowLeft'
          ? -0.05
          : 0;
    if (by === 0) return;
    event.preventDefault();
    send(set(shown, row, lane, value + (event.shiftKey ? by / 5 : by)));
  };

  const lane = (which: Lane, name: string) => (
    <div
      className="wavelyne-wt-voice-lane"
      role="group"
      aria-label={name}
      data-testid={`wt-voice-table-${which}`}
      onPointerDown={(event) => onDown(event, which)}
      onPointerMove={(event) => onMove(event, which)}
      onPointerUp={onUp}
      onPointerCancel={onUp}
    >
      {shown.map((row, at) => {
        const value = row[which];
        return (
          <span
            key={at}
            role="slider"
            tabIndex={0}
            className="wavelyne-wt-voice-bar"
            aria-label={t('wavetable.voiceTable.row', { lane: name, n: at + 1 })}
            aria-valuemin={-100}
            aria-valuemax={100}
            aria-valuenow={Math.round(value * 100)}
            aria-valuetext={`${String(Math.round(value * 100))} %`}
            data-testid={`wt-voice-table-${which}-${String(at + 1)}`}
            onKeyDown={(event) => onKey(event, at, which, value)}
          >
            <span
              className="wavelyne-wt-voice-fill"
              data-sign={value < 0 ? 'down' : 'up'}
              aria-hidden="true"
              style={{ blockSize: `${String(Math.round(Math.abs(value) * 50))}%` }}
            />
          </span>
        );
      })}
    </div>
  );

  return (
    <Group label={t('wavetable.voiceTable.label')} testId="wt-voice-table">
      <p className="wavelyne-wt-note">{t('wavetable.voiceTable.note')}</p>
      <div className="wavelyne-wt-controls">
        <NumberField
          label={t('wavetable.voiceTable.rows')}
          value={shown.length}
          min={1}
          max={MOST_ROWS}
          width="5em"
          testId="wt-voice-table-rows"
          onCommit={(count) =>
            send(Array.from({ length: count }, (_, at) => shown[at] ?? { a: 0, b: 0 }))
          }
        />
        <IconButton
          glyph="erase"
          size="sm"
          label={t('wavetable.voiceTable.takeOff')}
          testId="wt-voice-table-off"
          disabled={!on}
          onClick={() => send([])}
        />
      </div>
      {lane('a', t('wavetable.voiceTable.a'))}
      {lane('b', t('wavetable.voiceTable.b'))}
    </Group>
  );
}
