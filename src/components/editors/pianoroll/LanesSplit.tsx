/**
 * ⛔⛔ **THE SPLITTER BETWEEN THE NOTES AND THEIR LANES** — TASK-437D (the owner,
 * 2026-11-04: *"it's piano roll is too small, the Automation lanes are great"*).
 *
 * The lanes under the roll — automation, takes, velocity, deviation, chance, the
 * CC lanes — sit in one box this boundary sizes; the roll takes the rest. Dragged
 * up, the lanes grow; the arrow keys move it 16 px, Home and End go to its floor
 * (one velocity lane) and its ceiling. Remembered per machine
 * (`Preferences.editorLanes`).
 *
 * ⚠ Not the region `Splitter`: that one sizes a region (`panelSizes`), and these
 * lanes are inside one.
 */

import { useRef } from 'react';
import { useTranslation } from 'react-i18next';

import {
  EDITOR_LANES_MAX,
  EDITOR_LANES_MIN,
  clampEditorLanes,
  usePreferences,
} from '../../../state/preferences';

/** How far an arrow key moves it. */
const KEY_STEP = 16;

function setLanes(height: number): void {
  const { editorLanes, update } = usePreferences.getState();
  const next = clampEditorLanes(height);
  if (next !== editorLanes) update({ editorLanes: next });
}

export function LanesSplit() {
  const { t } = useTranslation();
  const height = usePreferences((state) => state.editorLanes);
  const start = useRef<{ y: number; height: number } | null>(null);
  const label = t('splitter.resize', { region: t('editor.lanes') });

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="horizontal"
      aria-label={label}
      aria-valuenow={height}
      aria-valuemin={EDITOR_LANES_MIN}
      aria-valuemax={EDITOR_LANES_MAX}
      data-tip={label}
      data-testid="roll-lanes-split"
      className="wavelyne-roll-split"
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        start.current = { y: event.clientY, height };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        const from = start.current;
        if (from === null) return;
        // ⚠ Up grows the lanes: they are BELOW the boundary.
        setLanes(from.height - (event.clientY - from.y));
      }}
      onPointerUp={() => {
        start.current = null;
      }}
      onPointerCancel={() => {
        start.current = null;
      }}
      onKeyDown={(event) => {
        if (event.key === 'ArrowUp') setLanes(height + KEY_STEP);
        else if (event.key === 'ArrowDown') setLanes(height - KEY_STEP);
        else if (event.key === 'Home') setLanes(EDITOR_LANES_MIN);
        else if (event.key === 'End') setLanes(EDITOR_LANES_MAX);
        else return;
        event.preventDefault();
      }}
    />
  );
}
