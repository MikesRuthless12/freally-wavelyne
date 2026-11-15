/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S FACE** — Phase M14, TASK-674: *"An original layout (never the
 * reference's tabs, colours or wavetable view); the fleet knob; both themes; the 3-D wavetable
 * view drawn our way."* Built straight from the design system (direction C, Hardware Modern,
 * `design-system/freally-wavelyne/MASTER.md`), the owner's pick, 2026-11-14.
 *
 * - **A rail of sections down the start side** (`layout.ts`): Sources, Shape, Motion, Sequence,
 *   Tuning, Effects, Global — one open at a time, each its controls in groups split by rules,
 *   the main ones large and first.
 * - **A display strip at the head**: what the synth is doing now — the voices sounding, the
 *   newest note, the output's peak — measured off the audio thread, nothing while it is quiet.
 * - **The dock at the foot** (`ModDock`): the macros and the modulation sources, in sight from
 *   every section, to drag onto any knob the matrix can move.
 *
 * ⛔ **It draws every one of the synth's controls itself** (`ownControls.ts`: the panel's grid
 * stands aside), each through the one door the panel's knobs use (`onParam`); every picture is a
 * measurement (the table's own samples, the engine's own envelopes, LFOs and filter curves, the
 * newest voice's glance), and a picture whose data has not arrived draws nothing.
 */

import { useCallback, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';
import type { PanelParam } from '../../../bindings/PanelParam';
import { pitchName } from '../../../lib/notes';
import { useLiveFace } from '../../../state/faces';
import { Display } from '../../kit/Panel';
import { Tabs } from '../../kit/Tabs';
import { FaceProvider } from './controls';
import { useById, type FaceState, type Routed } from './face';
import { EffectsSection } from './EffectsRack';
import { GLOBAL_BLOCKS, SECTIONS, type Section } from './layout';
import { useLive, useWavetableLivePoll } from './live';
import { ModDock, DROP_AMOUNT } from './ModDock';
import { MotionSection } from './Motion';
import { useCatalogue, usePatch } from './patch';
import { useCurves } from './reads';
import { SequenceSection } from './Sequence';
import { ShapeSection } from './Shape';
import { Blocks, SourcesSection } from './Sources';
import { TuningSection } from './TuningLayers';

import './wavetable.css';

interface Props {
  readonly track: string;
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the synth's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** A level as the strip says it. */
function dbOf(linear: number | undefined): string {
  if (linear === undefined || linear <= 1e-6) return '−∞';
  return `${(20 * Math.log10(linear)).toFixed(1)} dB`;
}

/** ⛔ What the synth is doing now, in a display strip. */
function LiveStrip({ device }: { readonly device: string }) {
  const { t } = useTranslation();
  const voices = useLive(device, (live) => live.voices);
  const note = useLive(device, (live) => live.note ?? undefined);
  const face = useLiveFace(device, 0);
  const peak = face?.latest?.levelOut;
  return (
    <Display
      label={t('wavetable.live.label')}
      testId="wt-live"
      readouts={[
        {
          label: t('wavetable.live.voices'),
          value: voices === undefined ? '—' : String(voices),
          testId: 'wt-live-voices',
        },
        {
          label: t('wavetable.live.note'),
          value: note === undefined ? '—' : pitchName(note),
          testId: 'wt-live-note',
        },
        { label: t('wavetable.live.out'), value: dbOf(peak), testId: 'wt-live-out' },
      ]}
    />
  );
}

/** A section's name on the rail. */
function useSectionName(): (section: Section) => string {
  const { t } = useTranslation();
  return (section) => {
    switch (section) {
      case 'sources':
        return t('wavetable.sections.sources');
      case 'shape':
        return t('wavetable.sections.shape');
      case 'motion':
        return t('wavetable.sections.motion');
      case 'sequence':
        return t('wavetable.sections.sequence');
      case 'tuning':
        return t('wavetable.sections.tuning');
      case 'effects':
        return t('wavetable.sections.effects');
      default:
        return t('wavetable.sections.global');
    }
  };
}

/** ⛔⛔ **The face.** */
export function WavetableFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  useWavetableLivePoll(device);
  const byId = useById(params);
  const { patch, refusal, edit, ask } = usePatch(track, device);
  const catalogue = useCatalogue();
  const [section, setSection] = useState<Section>('sources');
  const [pending, setPending] = useState<number | null>(null);
  const sectionName = useSectionName();

  const routes = useMemo(() => {
    const out = new Map<number, Routed[]>();
    (patch?.matrix ?? []).forEach((slot, index) => {
      const held = out.get(slot.destination) ?? [];
      held.push({ slot, index });
      out.set(slot.destination, held);
    });
    return out;
  }, [patch]);
  const onDepth = useCallback(
    (index: number, slot: MatrixSlotView) => void edit({ op: 'setSlot', index, slot }),
    [edit],
  );
  const sources = useMemo(
    () => new Map((catalogue?.sources ?? []).map((source) => [source.id, source] as const)),
    [catalogue],
  );
  const destinations = useMemo(() => new Set(catalogue?.destinations ?? []), [catalogue]);
  const face: FaceState = useMemo(
    () => ({ track, device, byId, onParam, routes, onDepth, sources, destinations }),
    [track, device, byId, onParam, routes, onDepth, sources, destinations],
  );
  // ⚠ The shapes are read again when a control or a drawing moves: an LFO's, a tracker's, a
  // Curve Map's, a multi-segment envelope's.
  const revision = useMemo(
    () =>
      `${params.map((param) => param.value).join(',')}|${JSON.stringify([
        patch?.drawn,
        patch?.trackers,
        patch?.warpCurves,
        patch?.msegs,
      ])}`,
    [params, patch],
  );
  const curves = useCurves(track, device, revision);
  const panelId = `wt-section-${device}`;

  return (
    <FaceProvider value={face}>
      <div className="wavelyne-wt-face" data-testid="face-wavetable" data-device={device}>
        <header className="wavelyne-wt-head">
          <LiveStrip device={device} />
        </header>
        <div className="wavelyne-wt-body">
          <Tabs
            label={t('wavetable.sections.label')}
            orientation="vertical"
            value={section}
            onChange={setSection}
            testId="wt-sections"
            tabs={SECTIONS.map((value) => ({
              value,
              label: sectionName(value),
              panelId,
              id: `${panelId}-${value}`,
            }))}
          />
          <div
            id={panelId}
            role="tabpanel"
            className="wavelyne-wt-section"
            aria-label={sectionName(section)}
            data-testid={`wt-section-${section}`}
          >
            {section === 'sources' && (
              <SourcesSection
                curves={curves}
                patch={patch}
                catalogue={catalogue}
                edit={edit}
                ask={ask}
              />
            )}
            {section === 'shape' && <ShapeSection curves={curves} />}
            {section === 'motion' && (
              <MotionSection
                curves={curves}
                patch={patch}
                sources={catalogue?.sources ?? []}
                edit={edit}
                pending={pending}
                onPendingDone={() => setPending(null)}
              />
            )}
            {section === 'sequence' && <SequenceSection patch={patch} edit={edit} />}
            {section === 'tuning' && <TuningSection patch={patch} edit={edit} ask={ask} />}
            {section === 'effects' && (
              <EffectsSection patch={patch} catalogue={catalogue} edit={edit} />
            )}
            {section === 'global' && <Blocks blocks={GLOBAL_BLOCKS} testId="wt-global" />}
          </div>
        </div>
        {refusal !== null && (
          <p className="wavelyne-field-warning" role="alert" data-testid="wt-refusal">
            {refusal}
          </p>
        )}
        <ModDock
          sources={catalogue?.sources ?? []}
          onAssign={(source, destination) =>
            void edit({ op: 'assign', source, destination, amount: DROP_AMOUNT })
          }
          onPick={(source) => {
            setPending(source);
            setSection('motion');
          }}
        />
      </div>
    </FaceProvider>
  );
}
