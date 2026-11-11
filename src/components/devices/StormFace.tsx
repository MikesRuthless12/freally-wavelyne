/**
 * ⛔⛔ **WAVELYNE STORM'S FACE: THE STORM MAP, ITS PRESETS AND ITS THREE LAYERS** — TASK-467–469.
 *
 * ▶ Under the panel's own controls (the Rain and Storm macros, the wind, the thunder, Quality and
 * Output, which are automated like any knob):
 *
 * - **The map**, top-down: the rain zones and the listener near (metres), the bolts far
 *   (kilometres), a segmented switch between them. A zone, a bolt's point or the listener is
 *   dragged, or moved by the arrow keys (Shift for further); each gesture is ONE edit, committed
 *   when it ends (`storm_set_map`), checked by the device's own reader.
 * - **A bolt drawn**: *Draw a bolt*, then a click for each point, then Enter; its branches are
 *   drawn by the device from its seed (*New branches* draws them anew).
 * - **The presets**: sixty-two, rain, thunder and full storms (`storm_apply_preset`, one undo step).
 * - **The render option** — the panel's one main key: the track's storm rendered as its rain, its
 *   thunder and its wind, three files (`storm_render_layers`).
 *
 * ⛔ THE LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`): a segmented switch, icon
 * caps, a selector window, one rendered key. ⛔ **WebKit's rules**: flat SVG, nothing in 3D and
 * nothing moving for ever; a focused item's ring is drawn by the map itself, and only when the
 * focus came from a key (told by the press, never `:focus-visible`).
 */

import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
} from 'react';
import { useTranslation } from 'react-i18next';

import type { ParamChanged } from '../../bindings/ParamChanged';
import type { SeamState } from '../../bindings/SeamState';
import type { StormMap } from '../../bindings/StormMap';
import type { StormPoint } from '../../bindings/StormPoint';
import type { StormPresetEntry } from '../../bindings/StormPresetEntry';
import type { StormSurface } from '../../bindings/StormSurface';
import type { StormView } from '../../bindings/StormView';

import { callBackend, callBackendResult } from '../../lib/backend';
import { pitchName } from '../../lib/notes';
import { landParamChanged } from '../../state/plugins';
import { absorb } from '../../state/seam';
import { clamp } from '../controls/gesture';
import { HardButton } from '../hardware/HardButton';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';
import { Group } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';
import { whenOpenPanelFollows } from './openPanel';

import './storm.css';

/** The most zones and bolts a storm holds (`devices::storm::map`). */
const MAX_ZONES = 8;
const MAX_BOLTS = 4;
const MAX_POINTS = 24;

/** The eight surfaces, in the device's order. */
const SURFACES: readonly StormSurface[] = [
  'leaf',
  'tinRoof',
  'puddle',
  'window',
  'umbrella',
  'woodDeck',
  'concrete',
  'pond',
];

type Scale = 'near' | 'far';

/** A preset's kind, as the backend names it, to its catalogue key. */
const KINDS: Record<string, string> = {
  Rain: 'rain',
  Thunder: 'thunder',
  'Full Storm': 'fullStorm',
};

/** ⛔ Each map's frame, in metres: half its width (the height is 1/1.6 of it). */
const FRAME: Record<Scale, number> = { near: 25, far: 12_000 };
/** How far an arrow moves an item, and with Shift, in metres. */
const STEP: Record<Scale, [number, number]> = { near: [0.5, 5], far: [100, 1_000] };

type Picked =
  | { readonly kind: 'zone'; readonly index: number }
  | { readonly kind: 'bolt'; readonly index: number; readonly point: number }
  | { readonly kind: 'listener' }
  | null;

interface Props {
  readonly track: string;
  readonly device: string;
  /** The panel's Split: the lowest weather key. */
  readonly split: number;
}

/** A metre on the map as the SVG draws it: north is up. */
function toView(scale: Scale, x: number, y: number): [number, number] {
  return scale === 'near' ? [x, -y] : [x / 1_000, -y / 1_000];
}

/** A path of the far map's points, as a polyline's `points`. */
function farPoints(points: readonly StormPoint[]): string {
  return points.map((point) => toView('far', point.x, point.y).join(',')).join(' ');
}

/** ⛔ A map's frame as the SVG draws it — `[x, y, width, height]`, the ground and the view. */
function frameOf(scale: Scale): [number, number, number, number] {
  const unit = scale === 'near' ? 1 : 1_000;
  const [width, height] = [(2 * FRAME[scale]) / unit, (2 * FRAME[scale]) / 1.6 / unit];
  return [-width / 2, -height / 2, width, height];
}

export function StormFace({ track, device, split }: Props) {
  const { t } = useTranslation();
  const [map, setMap] = useState<StormMap | null>(null);
  const [branches, setBranches] = useState<readonly (readonly (readonly StormPoint[])[])[]>([]);
  const [scale, setScale] = useState<Scale>('near');
  const [picked, setPicked] = useState<Picked>(null);
  const [drawing, setDrawing] = useState<StormPoint[] | null>(null);
  const [presets, setPresets] = useState<readonly StormPresetEntry[]>([]);
  const [preset, setPreset] = useState('');
  const [said, setSaid] = useState<string | null>(null);
  const [byKeys, setByKeys] = useState(false);
  const [focused, setFocused] = useState<string | null>(null);
  const svg = useRef<SVGSVGElement | null>(null);
  const drag = useRef<{ from: StormPoint; start: StormMap; item: Picked; moved: boolean } | null>(
    null,
  );
  const hint = useId();
  const keyed = useRef<StormMap | null>(null);
  /** ⚠ Which read is the newest, so an older answer landing late never draws the older map — and
   * none asked before the face's own edit draws over it (`commit` takes one too). */
  const ticket = useRef(0);

  const refresh = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const view = await callBackend<StormView>('storm_view', { track, device });
    if (view === undefined || asked !== ticket.current) return;
    setMap(view.map);
    setBranches(view.branches);
  }, [track, device]);

  // ⛔⛔ R5-1 (488.2): read as the face opens AND whenever the project moves under it — an undo,
  // a redo, a peer's edit (`whenOpenPanelFollows`). ▶ It was read after its own edits alone, and
  // every gesture writes the WHOLE map: an undone zone stayed drawn and the next nudge of any
  // zone wrote it straight back.
  useEffect(() => {
    void refresh();
    return whenOpenPanelFollows(refresh);
  }, [refresh]);
  useEffect(() => {
    void callBackend<StormPresetEntry[]>('storm_presets').then((list) => {
      setPresets(list ?? []);
    });
  }, []);

  /** ⛔ One edit: the whole map, as the device will read it. */
  const commit = async (next: StormMap) => {
    // ⛔ VC-3 (488.2): the edit takes a ticket too, so every read asked before it (the last edit's
    // own, a follow) is dropped; the one asked below draws what the storm holds after it. ▶ Such a
    // read landed after the edit and drew the map from before it, and the next gesture wrote that
    // WHOLE map back.
    ticket.current += 1;
    setMap(next);
    const seam = await callBackend<SeamState>('storm_set_map', { track, device, map: next });
    if (seam === undefined) setSaid(t('storm.mapRefused'));
    else absorb(seam);
    void refresh();
  };

  /** ⛔ An edit of the map as it stands: `change` works on a copy, which is committed — unless it
   * answers `false`, for a change with nothing to change. */
  const edit = (change: (next: StormMap) => unknown) => {
    if (map === null) return;
    const next = structuredClone(map);
    if (change(next) === false) return;
    void commit(next);
  };

  /** Where a pointer is on the map, in metres. */
  const pointAt = (clientX: number, clientY: number): StormPoint | null => {
    const box = svg.current?.getBoundingClientRect();
    if (box === undefined || box.width <= 0 || box.height <= 0) return null;
    const half = FRAME[scale];
    const x = ((clientX - box.left) / box.width) * 2 * half - half;
    const y = -(((clientY - box.top) / box.height) * 2 * (half / 1.6) - half / 1.6);
    return { x, y };
  };

  /** `base` with the picked item moved by `dx`, `dy` metres, kept inside the frame. */
  const moved = (base: StormMap, item: Picked, dx: number, dy: number): StormMap => {
    const half = FRAME[scale];
    const fit = (x: number, y: number): [number, number] => [
      clamp(x, -half, half),
      clamp(y, -half / 1.6, half / 1.6),
    ];
    const next = structuredClone(base);
    if (item === null) return next;
    if (item.kind === 'zone') {
      const zone = next.zones[item.index];
      if (zone !== undefined) [zone.x, zone.y] = fit(zone.x + dx, zone.y + dy);
    } else if (item.kind === 'listener') {
      [next.listener.x, next.listener.y] = fit(next.listener.x + dx, next.listener.y + dy);
    } else {
      const point = next.bolts[item.index]?.points[item.point];
      if (point !== undefined) [point.x, point.y] = fit(point.x + dx, point.y + dy);
    }
    return next;
  };

  const onItemDown = (event: PointerEvent, item: Picked) => {
    if (map === null || drawing !== null || event.button !== 0) return;
    event.stopPropagation();
    setByKeys(false);
    setPicked(item);
    const from = pointAt(event.clientX, event.clientY);
    if (from === null) return;
    drag.current = { from, start: map, item, moved: false };
    svg.current?.setPointerCapture?.(event.pointerId);
  };

  const onMapDown = (event: PointerEvent) => {
    setByKeys(false);
    if (drawing === null || event.button !== 0) return;
    const at = pointAt(event.clientX, event.clientY);
    if (at === null || drawing.length >= MAX_POINTS) return;
    setDrawing([...drawing, at]);
  };

  const onMapMove = (event: PointerEvent) => {
    const held = drag.current;
    if (held === null) return;
    const at = pointAt(event.clientX, event.clientY);
    if (at === null) return;
    held.moved = true;
    setMap(moved(held.start, held.item, at.x - held.from.x, at.y - held.from.y));
  };

  const onMapUp = (event: PointerEvent) => {
    const held = drag.current;
    drag.current = null;
    if (held === null || !held.moved) return;
    const at = pointAt(event.clientX, event.clientY);
    const next =
      at === null ? map : moved(held.start, held.item, at.x - held.from.x, at.y - held.from.y);
    if (next !== null) void commit(next);
  };

  /** ⛔ The drawn bolt, finished: two points or more become a bolt, one edit. */
  const finishDrawing = () => {
    const points = drawing;
    setDrawing(null);
    if (points === null || points.length < 2) return;
    edit((next) => {
      next.bolts.push({ points, energy: 1, seed: 13 + next.bolts.length * 7 });
      setPicked({ kind: 'bolt', index: next.bolts.length - 1, point: 0 });
    });
  };

  const onMapKey = (event: KeyboardEvent) => {
    setByKeys(true);
    if (drawing === null) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      finishDrawing();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      setDrawing(null);
    }
  };

  /** Arrow keys move the item; the edit is made when they are let go. */
  const onItemKey = (event: KeyboardEvent, item: Picked) => {
    setByKeys(true);
    if (map === null) return;
    const [small, large] = STEP[scale];
    const step = event.shiftKey ? large : small;
    const delta: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    const by = delta[event.key];
    if (by !== undefined) {
      event.preventDefault();
      event.stopPropagation();
      setPicked(item);
      const base = keyed.current ?? map;
      const next = moved(base, item, by[0], by[1]);
      keyed.current = next;
      setMap(next);
      return;
    }
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      setPicked(item);
    }
  };

  const onItemKeyUp = (event: KeyboardEvent) => {
    if (!event.key.startsWith('Arrow')) return;
    const next = keyed.current;
    keyed.current = null;
    if (next !== null) void commit(next);
  };

  const zones = map?.zones ?? [];
  const bolts = map?.bolts ?? [];
  const zonePicked = picked?.kind === 'zone' ? picked.index : null;
  const boltPicked = picked?.kind === 'bolt' ? picked.index : null;
  const pickedZone = zonePicked === null ? undefined : zones[zonePicked];

  const addZone = () => {
    if (zones.length >= MAX_ZONES) return;
    edit((next) => {
      const turn = (next.zones.length * 2.39996) % (2 * Math.PI);
      next.zones.push({
        x: Math.round(6 * Math.sin(turn) * 10) / 10,
        y: Math.round(6 * Math.cos(turn) * 10) / 10,
        radius: 2,
        surface: 'concrete',
        gainDb: 0,
      });
      setPicked({ kind: 'zone', index: next.zones.length - 1 });
    });
  };

  const removeZone = () => {
    if (zonePicked === null) return;
    edit((next) => {
      next.zones.splice(zonePicked, 1);
      setPicked(null);
    });
  };

  const setSurface = (surface: StormSurface) => {
    if (zonePicked === null) return;
    edit((next) => {
      const zone = next.zones[zonePicked];
      if (zone === undefined) return false;
      zone.surface = surface;
    });
  };

  const addBolt = () => {
    if (bolts.length >= MAX_BOLTS) return;
    edit((next) => {
      const turn = 0.7 + next.bolts.length * 1.6;
      const [x, y] = [3_000 * Math.sin(turn), 3_000 * Math.cos(turn)];
      next.bolts.push({
        points: [
          { x: Math.round(x), y: Math.round(y) },
          { x: Math.round(x + 350), y: Math.round(y - 400) },
          { x: Math.round(x + 150), y: Math.round(y - 750) },
          { x: Math.round(x + 500), y: Math.round(y - 1_150) },
        ],
        energy: 1,
        seed: 17 + next.bolts.length * 7,
      });
      setPicked({ kind: 'bolt', index: next.bolts.length - 1, point: 0 });
    });
  };

  const newBranches = () => {
    if (boltPicked === null) return;
    edit((next) => {
      const bolt = next.bolts[boltPicked];
      if (bolt === undefined) return false;
      bolt.seed = (bolt.seed * 1_103 + 12_345) % 1_000_003;
    });
  };

  const removeBolt = () => {
    if (boltPicked === null) return;
    edit((next) => {
      next.bolts.splice(boltPicked, 1);
      setPicked(null);
    });
  };

  const applyPreset = async (value: string) => {
    setPreset(value);
    const changed = await callBackend<ParamChanged>('storm_apply_preset', {
      track,
      device,
      index: Number(value),
    });
    if (changed === undefined) {
      setSaid(t('storm.presetRefused'));
      return;
    }
    landParamChanged(device, changed);
    void refresh();
  };

  const renderLayers = async () => {
    const answer = await callBackendResult<string[] | null>('storm_render_layers', {
      track,
      device,
    });
    if (answer.error !== undefined) {
      setSaid(t('storm.renderRefused', { why: answer.error }));
      return;
    }
    if (answer.value === null || answer.value === undefined) return;
    setSaid(t('storm.rendered', { files: answer.value.length }));
  };

  const frame = frameOf(scale);
  const dot = scale === 'near' ? 0.7 : 0.22;
  const ring = (id: string, x: number, y: number, r: number) =>
    byKeys && focused === id ? (
      <circle
        className="wavelyne-storm-focus"
        cx={x}
        cy={y}
        r={r}
        vectorEffect="non-scaling-stroke"
      />
    ) : null;
  const focusProps = (id: string) => ({
    onFocus: () => {
      setFocused(id);
    },
    onBlur: () => {
      setFocused((now) => (now === id ? null : now));
    },
  });
  const [lx, ly] = toView(scale, map?.listener.x ?? 0, map?.listener.y ?? 0);

  const presetOptions = [
    { value: '', label: t('storm.choosePreset'), disabled: true },
    ...presets.map((entry) => ({
      value: String(entry.index),
      label: entry.name,
      detail: t(`storm.kinds.${KINDS[entry.kind] ?? 'fullStorm'}`),
    })),
  ];

  return (
    <div className="wavelyne-storm-face" data-testid={`storm-face-${device}`}>
      <div className="wavelyne-storm-bar">
        <Segmented<Scale>
          label={t('storm.view')}
          value={scale}
          testId="storm-scale"
          hint={t('storm.viewHint')}
          options={[
            { value: 'near', label: t('storm.near') },
            { value: 'far', label: t('storm.far') },
          ]}
          onChange={(next) => {
            setScale(next);
            setPicked(null);
            setDrawing(null);
          }}
        />
        {scale === 'near' ? (
          <Group label={t('storm.zones')}>
            <IconButton
              glyph="add"
              label={t('storm.addZone')}
              testId="storm-add-zone"
              disabled={map === null || zones.length >= MAX_ZONES}
              disabledReason={t('storm.zonesFull')}
              onClick={addZone}
            />
            <IconButton
              glyph="trash"
              label={t('storm.removeZone')}
              testId="storm-remove-zone"
              disabled={zonePicked === null}
              disabledReason={t('storm.pickZone')}
              onClick={removeZone}
            />
            <Dropdown<StormSurface>
              label={t('storm.surface')}
              value={pickedZone?.surface ?? 'concrete'}
              testId="storm-surface"
              disabled={pickedZone === undefined}
              disabledReason={t('storm.pickZone')}
              options={SURFACES.map((surface) => ({
                value: surface,
                label: t(`storm.surfaces.${surface}`),
              }))}
              onChange={setSurface}
            />
          </Group>
        ) : (
          <Group label={t('storm.bolts')}>
            <IconToggle
              glyph="bolt"
              label={t('storm.drawBolt')}
              testId="storm-draw-bolt"
              on={drawing !== null}
              disabled={map === null || (drawing === null && bolts.length >= MAX_BOLTS)}
              disabledReason={t('storm.boltsFull')}
              onChange={(on) => {
                if (on) {
                  setPicked(null);
                  setDrawing([]);
                } else finishDrawing();
              }}
            />
            <IconButton
              glyph="add"
              label={t('storm.addBolt')}
              testId="storm-add-bolt"
              disabled={map === null || bolts.length >= MAX_BOLTS || drawing !== null}
              disabledReason={t('storm.boltsFull')}
              onClick={addBolt}
            />
            <IconButton
              glyph="reroll"
              label={t('storm.newBranches')}
              testId="storm-new-branches"
              disabled={boltPicked === null}
              disabledReason={t('storm.pickBolt')}
              onClick={newBranches}
            />
            <IconButton
              glyph="trash"
              label={t('storm.removeBolt')}
              testId="storm-remove-bolt"
              disabled={boltPicked === null}
              disabledReason={t('storm.pickBolt')}
              onClick={removeBolt}
            />
          </Group>
        )}
        <Dropdown
          label={t('storm.presets')}
          value={preset}
          testId="storm-presets"
          width="16em"
          options={presetOptions}
          onChange={(value) => {
            void applyPreset(value);
          }}
        />
      </div>
      <svg
        ref={svg}
        className="wavelyne-storm-map"
        data-scale={scale}
        data-drawing={drawing !== null}
        viewBox={frame.join(' ')}
        preserveAspectRatio="xMidYMid meet"
        role="group"
        aria-label={t('storm.map')}
        tabIndex={0}
        data-testid="storm-map"
        onPointerDown={onMapDown}
        onPointerMove={onMapMove}
        onPointerUp={onMapUp}
        onKeyDown={onMapKey}
      >
        <rect
          className="wavelyne-storm-ground"
          x={frame[0]}
          y={frame[1]}
          width={frame[2]}
          height={frame[3]}
        />
        {scale === 'far'
          ? [1, 3, 6].map((km) => (
              <circle
                key={km}
                className="wavelyne-storm-reach"
                cx={lx}
                cy={ly}
                r={km}
                vectorEffect="non-scaling-stroke"
              />
            ))
          : null}
        {scale === 'near'
          ? zones.map((zone, index) => {
              const [x, y] = toView('near', zone.x, zone.y);
              const id = `zone-${index}`;
              return (
                <g
                  key={id}
                  className="wavelyne-storm-zone"
                  data-surface={zone.surface}
                  data-picked={zonePicked === index}
                  role="button"
                  tabIndex={0}
                  aria-pressed={zonePicked === index}
                  aria-label={t('storm.zone', {
                    surface: t(`storm.surfaces.${zone.surface}`),
                    n: index + 1,
                  })}
                  aria-describedby={hint}
                  data-testid={`storm-zone-${index}`}
                  onPointerDown={(event) => {
                    onItemDown(event, { kind: 'zone', index });
                  }}
                  onClick={() => {
                    setPicked({ kind: 'zone', index });
                  }}
                  onKeyDown={(event) => {
                    onItemKey(event, { kind: 'zone', index });
                  }}
                  onKeyUp={onItemKeyUp}
                  {...focusProps(id)}
                >
                  <circle cx={x} cy={y} r={zone.radius} vectorEffect="non-scaling-stroke" />
                  <text x={x} y={y} className="wavelyne-storm-label" textAnchor="middle">
                    {t(`storm.surfaces.${zone.surface}`)}
                  </text>
                  {ring(id, x, y, zone.radius + 0.6)}
                </g>
              );
            })
          : bolts.map((bolt, index) => {
              const id = `bolt-${index}`;
              return (
                <g
                  key={id}
                  className="wavelyne-storm-bolt"
                  data-picked={boltPicked === index}
                  data-testid={`storm-bolt-${index}`}
                >
                  <g className="wavelyne-storm-branches" data-testid={`storm-branches-${index}`}>
                    {(branches[index] ?? []).map((path, at) => (
                      <polyline
                        key={at}
                        points={farPoints(path)}
                        vectorEffect="non-scaling-stroke"
                      />
                    ))}
                  </g>
                  <polyline
                    className="wavelyne-storm-trunk"
                    points={farPoints(bolt.points)}
                    vectorEffect="non-scaling-stroke"
                  />
                  {bolt.points.map((point, at) => {
                    const [x, y] = toView('far', point.x, point.y);
                    const pid = `point-${index}-${at}`;
                    return (
                      <g
                        key={pid}
                        className="wavelyne-storm-point"
                        role="button"
                        tabIndex={0}
                        aria-label={t('storm.point', { bolt: index + 1, n: at + 1 })}
                        aria-describedby={hint}
                        data-testid={`storm-point-${index}-${at}`}
                        aria-pressed={boltPicked === index}
                        onPointerDown={(event) => {
                          onItemDown(event, { kind: 'bolt', index, point: at });
                        }}
                        onClick={() => {
                          setPicked({ kind: 'bolt', index, point: at });
                        }}
                        onKeyDown={(event) => {
                          onItemKey(event, { kind: 'bolt', index, point: at });
                        }}
                        onKeyUp={onItemKeyUp}
                        {...focusProps(pid)}
                      >
                        <rect x={x - dot / 2} y={y - dot / 2} width={dot} height={dot} />
                        {ring(pid, x, y, dot)}
                      </g>
                    );
                  })}
                </g>
              );
            })}
        {drawing !== null && drawing.length > 0 ? (
          <polyline
            className="wavelyne-storm-drawing"
            points={farPoints(drawing)}
            vectorEffect="non-scaling-stroke"
            data-testid="storm-drawing"
          />
        ) : null}
        <g
          className="wavelyne-storm-listener"
          data-testid="storm-listener"
          /* ⚠ The listener moves on the near map alone: kilometres off, a metre is nothing. */
          {...(scale === 'near'
            ? {
                role: 'button',
                tabIndex: 0,
                'aria-label': t('storm.listener'),
                'aria-describedby': hint,
                onPointerDown: (event: PointerEvent) => {
                  onItemDown(event, { kind: 'listener' });
                },
                onKeyDown: (event: KeyboardEvent) => {
                  onItemKey(event, { kind: 'listener' });
                },
                onKeyUp: onItemKeyUp,
                ...focusProps('listener'),
              }
            : { 'aria-hidden': true })}
        >
          <circle cx={lx} cy={ly} r={dot} vectorEffect="non-scaling-stroke" />
          <circle
            className="wavelyne-storm-ears"
            cx={lx}
            cy={ly}
            r={dot * 2}
            vectorEffect="non-scaling-stroke"
          />
          {ring('listener', lx, ly, dot * 2.8)}
        </g>
      </svg>
      <span id={hint} className="wavelyne-visually-hidden">
        {t('storm.moveHint')}
      </span>
      {drawing !== null ? (
        <p className="wavelyne-storm-note" data-testid="storm-drawing-note">
          {t('storm.drawing')}
        </p>
      ) : null}
      <p className="wavelyne-storm-note" data-testid="storm-played">
        {t('storm.played', { split: pitchName(split) })}
      </p>
      {said !== null ? (
        <p className="wavelyne-storm-note" role="status" data-testid="storm-said">
          {said}
        </p>
      ) : null}
      <div className="wavelyne-storm-main">
        <HardButton
          primary
          data-testid="storm-render"
          onClick={() => {
            void renderLayers();
          }}
        >
          {t('storm.render')}
        </HardButton>
      </div>
    </div>
  );
}
