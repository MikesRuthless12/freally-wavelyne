/**
 * ⛔⛔ **THE CROSS-SECTION** — TASK-465 (Freally Stratum's plan, FR-016): the column of rock the
 * drill passes through, drawn live — and the drill itself, dragged or moved by the keys.
 *
 * - **Where the engine may animate** (`paints3d()`: WebView2 with 3D compositing), WebGL2 draws
 *   it every frame while it sounds, the grains glinting with the level the engine measured
 *   coming out of the device (`useLiveFace`). ⛔ Silent, it settles and rests (TASK-679D): no
 *   frame is asked for until a level comes, a control moves or the column changes.
 * - ⛔ **Where it must stand still** — every WebKit (WKWebView, WebKitGTK), the fleet's rule, and
 *   under reduced motion — Canvas2D draws it once for each change, and says so. Its glints there
 *   show where the grains come from, not how loud they are: a still picture cannot carry a level.
 * - ⛔ **The keyboard's focus is told by the press** (never `:focus-visible` asked in a focus
 *   handler, which WebKit has not set yet), and where it stands still **its ring is drawn by the
 *   canvas itself** (`data-ring="canvas"`), since WebKit paints the page's ring under a canvas.
 * - **A slider to assistive technology**: `role="slider"`, the drill's percent its value, the
 *   layer it is in its text; ↑ ↓ ← → a percent, Page Up/Down ten, Home and End the ends.
 */

import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { paints3d } from '../../../lib/paints3d';
import { useKeyboardFocus } from '../../../lib/useKeyboardFocus';
import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import { clamp } from '../../controls/gesture';
import { LedWord } from '../../kit/Panel';
import {
  drillAt,
  glPainter,
  paintStill,
  REST_AFTER_FRAMES,
  ROCK_TOKENS,
  scene,
  SILENT_LEVEL,
  type GlPainter,
  type Ink,
  type Look,
} from './scene';
import type { Section } from './section';
import { cancelFrame, requestFrame } from '../../../lib/frameClock';

export interface CrossSectionProps {
  readonly section: Section;
  /** The controls the picture reads, besides the column. */
  readonly look: Omit<Look, 'level' | 'time'>;
  /** The device whose level the glints carry. */
  readonly device: string;
  /** The Drill control, `0 ..= 100`. */
  readonly drill: number;
  readonly onDrill: (percent: number) => void;
}

/** The theme's ink, read off the document's tokens — every colour a token's. */
function inkOf(ringed: boolean): Ink {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    ground: token('--color-surface'),
    steel: token('--color-text-2'),
    glow: token('--color-primary'),
    line: token('--color-bg'),
    spark: token('--color-text'),
    rock: ROCK_TOKENS.map(token),
    ring: ringed ? token('--color-focus') : null,
  };
}

/** ⚠ A still picture's glints: where the grains come from, at a fixed brightness. */
const STILL_LEVEL = 0.6;

/** What a key moves the drill by, or `null`. */
function keyed(key: string, at: number): number | null {
  switch (key) {
    case 'ArrowUp':
    case 'ArrowLeft':
      return at - 1;
    case 'ArrowDown':
    case 'ArrowRight':
      return at + 1;
    case 'PageUp':
      return at - 10;
    case 'PageDown':
      return at + 10;
    case 'Home':
      return 0;
    case 'End':
      return 100;
    default:
      return null;
  }
}

export function CrossSection({ section, look, device, drill, onDrill }: CrossSectionProps) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [flat] = useState(() => !paints3d());
  const reduced = useReducedMotion();
  const still = flat || reduced;
  // ⚠ A still picture carries no level, so it asks the engine for none.
  const live = useLiveFace(still ? undefined : device, 0);
  const level = live?.latest?.levelOut ?? 0;
  const levelNow = useRef(level);
  levelNow.current = level;
  // ⚠ The frame loop reads the column and the look as they stand, so moving a knob never
  // rebuilds the painter.
  const sectionNow = useRef(section);
  sectionNow.current = section;
  const lookNow = useRef(look);
  lookNow.current = look;
  const [keyboard, focus] = useKeyboardFocus();
  const ringed = still && keyboard;
  const dragging = useRef(false);
  const stillId = useId();
  const painter = useRef<GlPainter | null>(null);
  /** ⛔ TASK-679D: starts the live picture's loop again when it has come to rest. */
  const wake = useRef<(() => void) | null>(null);
  const [glFailed, setGlFailed] = useState(false);

  // ⛔ The live picture: WebGL2, a frame for every moment, while it may animate.
  useEffect(() => {
    const element = canvas.current;
    if (still || glFailed || element === null) return undefined;
    const made = glPainter(element);
    if (made === null) {
      setGlFailed(true);
      return undefined;
    }
    painter.current = made;
    let frame = 0;
    // ⛔ TASK-679D: how many frames in a row nothing has sounded. The glints twinkle with the
    // level, so a silent column is one picture; once it has settled the loop ends here, and a
    // level, a control or a new column starts it again (`wake`, below).
    let quiet = 0;
    const draw = (now: number) => {
      const seen: Look = { ...lookNow.current, level: levelNow.current, time: now / 1000 };
      made.paint(
        scene(sectionNow.current, seen),
        seen,
        inkOf(false),
        element.width,
        element.height,
      );
      quiet = levelNow.current < SILENT_LEVEL ? quiet + 1 : 0;
      frame = quiet >= REST_AFTER_FRAMES ? 0 : requestFrame(draw);
    };
    wake.current = () => {
      quiet = 0;
      if (frame === 0) frame = requestFrame(draw);
    };
    frame = requestFrame(draw);
    return () => {
      wake.current = null;
      if (frame !== 0) cancelFrame(frame);
      made.dispose();
      painter.current = null;
    };
  }, [still, glFailed]);

  // ⛔ TASK-679D: what a resting picture wakes for — a level out of the device, a control of
  // the picture's that moved, a column that changed.
  useEffect(() => {
    wake.current?.();
  }, [level, section, look]);

  // ⛔ The still picture: drawn once for each change, never on a clock.
  useEffect(() => {
    const element = canvas.current;
    if ((!still && !glFailed) || element === null) return;
    const context = element.getContext('2d');
    if (context === null) return;
    const seen: Look = { ...look, level: STILL_LEVEL, time: 0 };
    paintStill(context, element.width, element.height, scene(section, seen), inkOf(ringed));
  }, [still, glFailed, section, look, ringed]);

  const picture = scene(section, { ...look, level: 0, time: 0 });
  const band = picture.bands.find(
    (each) => picture.drill >= each.top && picture.drill <= each.bottom,
  );
  const valueText =
    band === undefined
      ? t('grainLayers.drillNowhere', { percent: Math.round(drill) })
      : t('grainLayers.drillAt', { percent: Math.round(drill), layer: band.layer + 1 });

  const fromPointer = (event: PointerEvent<HTMLCanvasElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.height <= 0) return;
    onDrill(drillAt((event.clientY - box.top) / box.height, section));
  };

  return (
    <div className="wavelyne-grain-section" data-testid="grain-layers-section">
      <canvas
        ref={canvas}
        width={480}
        height={240}
        className="wavelyne-grain-section-canvas"
        role="slider"
        tabIndex={0}
        aria-label={t('grainLayers.section')}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(drill * 10) / 10}
        aria-valuetext={valueText}
        aria-describedby={still ? stillId : undefined}
        data-tip={t('grainLayers.sectionHint')}
        data-still={still ? 'true' : undefined}
        data-ring={still ? 'canvas' : undefined}
        data-ringed={ringed ? 'true' : undefined}
        data-testid="grain-layers-canvas"
        {...focus}
        onKeyDown={(event: KeyboardEvent<HTMLCanvasElement>) => {
          const next = keyed(event.key, drill);
          if (next === null) return;
          event.preventDefault();
          onDrill(clamp(next, 0, 100));
        }}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          dragging.current = true;
          event.currentTarget.setPointerCapture?.(event.pointerId);
          fromPointer(event);
        }}
        onPointerMove={(event) => {
          if (dragging.current) fromPointer(event);
        }}
        onPointerUp={() => {
          dragging.current = false;
        }}
        onPointerCancel={() => {
          dragging.current = false;
        }}
      />
      {still ? (
        <p id={stillId} className="wavelyne-grain-note">
          <LedWord state="off">{t('grainLayers.still')}</LedWord>
        </p>
      ) : null}
    </div>
  );
}
