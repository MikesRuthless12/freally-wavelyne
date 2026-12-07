/**
 * ⛔⛔ **The drum machine's face** — TASK-380 (Freally Handscore's Drums tab,
 * FR-146, in Wavelyne's own UI kit).
 *
 * Under the machine's panel (its Root, Choke Fade, Level and each pad's Level
 * and Choke are the panel's knobs): **the kit**, **the sixteen pads** (the
 * bottom row pad 1 to 4, as a controller sits), **the selected pad's sound** —
 * its layers, how they take turns, its envelope, pitch, filter and pan — and
 * **the one-shots**: the kit's sounds and the eleven drum packs, each heard on
 * a click, a kit sound put on the selected pad (⤓) or layered there (+).
 *
 * ⛔ **Every change is the whole block, one undo step** (`drum_pads_set`); a
 * knob writes when it comes to rest, not on every move.
 *
 * ⛔⛔ **And the block written is the one the project HAS** — R5-1, M3's
 * closeout (2026-10-31). ▶ The block and the files were read when the face
 * opened and after its own gestures, and after nothing else; an undo of a pad
 * edit, then any knob, wrote the undone edit straight back, and a
 * collaborator's edit was written over the same way. ⚠ Both are read again
 * whenever the panel above is (`whenOpenPanelFollows`), a knob still resting
 * is drawn on the block that lands, and only the newest answer is drawn.
 *
 * ⚠ The packs' one-shots are files: they are heard here, and they reach a pad
 * with the producer's own files (`load_sample`, TASK-380D).
 */
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { BrowseListing } from '../../../bindings/BrowseListing';
import type { DeviceSampleSlot } from '../../../bindings/DeviceSampleSlot';
import type { DrumPad } from '../../../bindings/DrumPad';
import type { KitRow } from '../../../bindings/KitRow';
import type { SamplesAdded } from '../../../bindings/SamplesAdded';
import { callBackend, callBackendResult } from '../../../lib/backend';
import {
  GROUPS,
  KITS,
  MAX_LAYERS,
  auditionSound,
  flushPads,
  freshPad,
  groupOf,
  kitOf,
  loadKitSounds,
  loadPads,
  padGesture,
  padIn,
  putSound,
  resetPad,
  selectPad,
  setPads,
  setPadsSoon,
  showPads,
  useDrumPads,
  withLayer,
  withPad,
  withoutLayer,
  type PadsChange,
} from '../../../state/drumPads';
import { previewFile } from '../../../state/preview';
import { Knob } from '../../controls/Knob';
import { Selector } from '../../controls/Selector';
import { IconButton } from '../../kit/IconButton';
import { whenOpenPanelFollows } from '../openPanel';
import { picked } from '../samplers';
import { useDeviceSamples, type SlotsAnswer } from '../useDeviceSamples';

import './drums.css';

/** Proper names, the same in every language. */
const KIT_NAMES: Record<string, string> = {
  sub: 'Sub',
  floor: 'Floor',
  neon: 'Neon',
  wire: 'Wire',
};

/** The pads' rows, top row first: 13–16, 9–12, 5–8, 1–4. */
const ROWS = [12, 8, 4, 0];

/** ⛔ The file on each pad, from the backend's slots (TASK-380D). */
function fileMap(slots: readonly DeviceSampleSlot[]): ReadonlyMap<number, string> {
  return new Map(
    slots.flatMap((slot) => (slot.file === null ? [] : [[slot.slot, slot.file] as const])),
  );
}

export interface DrumMachineFaceProps {
  readonly track: string;
  readonly device: string;
  /** The machine's Root Note: the note pad 1 plays. */
  readonly root: number;
}

export function DrumMachineFace({ track, device, root }: DrumMachineFaceProps) {
  const { t } = useTranslation('score');
  const pads = useDrumPads((state) => state.pads);
  const held = useDrumPads((state) => state.device);
  const selected = useDrumPads((state) => state.selected);
  const sounds = useDrumPads((state) => state.sounds);
  const refusal = useDrumPads((state) => state.refusal);
  const kit = kitOf(pads);
  const [packs, setPacks] = useState<readonly KitRow[]>([]);
  const [openPack, setOpenPack] = useState<BrowseListing | undefined>(undefined);
  /** ⛔ TASK-380D: the files on the pads, read and followed (R5-1, S5-3). */
  const samples = useDeviceSamples(track, device);
  /** The file on each pad, by pad. */
  const files = useMemo(() => fileMap(samples.slots), [samples.slots]);

  // ⛔ The block, read as the face opens and again whenever the project moves
  // under it (R5-1) — and a knob still resting written as it closes, never
  // dropped (S5-2, M3's closeout: a turn made just before closing was drawn
  // and never sent). ⚠ Opening is the one read that moves the face (F3P-3,
  // `showPads`); the follow and a gesture's re-read draw only while it shows
  // this machine.
  useEffect(() => {
    void showPads(track, device);
    const stopFollowing = whenOpenPanelFollows(() => loadPads(track, device));
    return () => {
      stopFollowing();
      void flushPads(device);
    };
  }, [track, device]);
  useEffect(() => {
    void loadKitSounds(kit);
  }, [kit]);
  useEffect(() => {
    void callBackend<{ kits: KitRow[] }>('browser_home', {}).then((home) =>
      setPacks(home?.kits ?? []),
    );
  }, []);

  /**
   * ⛔ TASK-380D — **a file onto the selected pad**: picked in the system's
   * own dialog (`device_samples_pick`) or a pack's one-shot
   * (`device_sample_load`, which the backend lets in only from the packs and
   * the producer's own folders). One undo step; the pads are read again, since
   * a shaped pad is pointed at its file in the same step.
   *
   * ⛔ **A knob still resting goes out FIRST** (R5-1). ▶ Its write was built on
   * the block from before the file, so sent after it — at rest — it took the
   * file off the pad again. ⚠ And one turned while the file is going on rests
   * until the pads are read again, then is written on the block with the file
   * (F2P-3, `padGesture`).
   */
  const onPad = async (ask: () => SlotsAnswer): Promise<void> => {
    await flushPads(device);
    await padGesture(device, async () => {
      await samples.answered(ask);
      await loadPads(track, device);
    });
  };

  const kitSounds = useMemo(() => sounds[kit] ?? [], [sounds, kit]);
  /** A kit sound's name, or its id where no language has one. */
  const soundName = (id: string): string => t(`score:drums.sound.${id}`, { defaultValue: id });
  /** What a pad is called: its first layer's sound or file, else its file, else its kit's. */
  const padName = (pad: number): string => {
    const first = padIn(pads, pad)?.layers[0]?.sample;
    if (first?.kind !== 'own') {
      const file = files.get(pad);
      if (file !== undefined) return file;
      if (first?.kind === 'slot') return t('drums.pad.sample');
    }
    const id =
      first?.kind === 'own'
        ? first.sound
        : kitSounds.find((sound) => sound.notes.includes(root + pad))?.id;
    return id === undefined ? String(root + pad) : soundName(id);
  };

  if (held !== device) return null;

  /**
   * ⛔ **A gesture, written now — as a CHANGE, never the block on the face**
   * (F4-1, M3's closeout round four). ▶ The block on the face was the one from
   * before an undo the face had not read yet, and writing it put the undone
   * edit back. ⚠ The change goes on the block the machine holds when it is
   * sent (`setPads`), after any knob still resting.
   */
  const write = (change: PadsChange): void => void setPads(track, device, change);
  const pad = padIn(pads, selected) ?? freshPad(selected);
  const selectedName = padName(selected);
  /** The selected pad changed: at once, or — a knob's move — when it rests. */
  const editPad = (edit: (pad: DrumPad) => DrumPad, soon = true): void => {
    const at = selected;
    const change: PadsChange = (block) => withPad(block, at, edit);
    if (soon) setPadsSoon(track, device, change);
    else write(change);
  };
  /**
   * One of layer `at`'s switches flipped, written at once.
   *
   * ⛔⛔ **What the click MEANT, caught as it is made** — R5C-4, M3's closeout
   * round five (2026-10-31). ▶ The change was *"the opposite of what is there,
   * on layer `at`"*, and a change is sent again on a block that moved (F4-1):
   * a switch clicked off across an undo the face had not read came back on,
   * and on a block a peer took a layer off it flipped another one. ⚠ So the
   * value is the one the click showed, on the layer the click was on
   * (`withLayer`: found by what it is, nothing when it is gone). Every gesture
   * on this face writes a value, never "the other one".
   */
  const flipLayer = (at: number, edit: 'reverse' | 'normalise'): void => {
    const shown = pad.layers[at];
    if (shown === undefined) return;
    const on = !shown.edits[edit];
    const where = selected;
    write((block) =>
      withLayer(block, where, at, shown, (layer) => ({
        ...layer,
        edits: { ...layer.edits, [edit]: on },
      })),
    );
  };
  const knob = (
    key: string,
    value: number,
    [min, max, initial]: readonly [number, number, number],
    format: (value: number) => string,
    edit: (pad: DrumPad, value: number) => DrumPad,
  ) => (
    <Knob
      key={key}
      label={t(`score:drums.pad.knob.${key}`)}
      value={value}
      min={min}
      max={max}
      defaultValue={initial}
      step={(max - min) / 400}
      format={format}
      size={36}
      testId={`drum-knob-${key}`}
      onChange={(next) => editPad((held) => edit(held, next))}
    />
  );
  const ms = (value: number): string => `${value.toFixed(value < 10 ? 1 : 0)} ms`;
  const st = (value: number): string => `${value.toFixed(1)} st`;
  const packsName = t('places.drumPacks', { ns: 'translation' });

  return (
    <section className="wavelyne-drums-machine" data-testid="drum-machine-face">
      <div className="wavelyne-drums-machine-head">
        <Selector
          label={t('drums.machine.kit')}
          value={kit}
          options={KITS.map((id) => ({ value: id, label: KIT_NAMES[id] ?? id }))}
          onChange={(next) => write((block) => ({ ...block, kit: next }))}
          testId="drum-kit"
        />
        {refusal !== undefined && (
          <p className="wavelyne-drums-machine-refusal" role="alert">
            {refusal}
          </p>
        )}
      </div>

      <div className="wavelyne-drums-machine-body">
        <div className="wavelyne-drums-pads" role="group" aria-label={t('pads.grid')}>
          {ROWS.map((first) =>
            [0, 1, 2, 3].map((column) => {
              const at = first + column;
              const shaped = padIn(pads, at) !== undefined;
              const name = padName(at);
              return (
                <button
                  key={at}
                  type="button"
                  className="wavelyne-drums-pad"
                  aria-pressed={selected === at}
                  data-shaped={shaped ? 'true' : undefined}
                  data-testid={`drum-pad-${at}`}
                  title={t('drums.pad.heading', { name, note: root + at })}
                  onClick={() => selectPad(at)}
                >
                  <span className="wavelyne-drums-pad-number">{at + 1}</span>
                  <span className="wavelyne-drums-pad-name">{name}</span>
                </button>
              );
            }),
          )}
        </div>

        <div className="wavelyne-drums-editor" data-testid="drum-pad-editor">
          <h4 className="wavelyne-drums-editor-title">
            {t('drums.pad.heading', { name: selectedName, note: root + selected })}
          </h4>
          <div className="wavelyne-drums-machine-row">
            <span className="wavelyne-drums-label">{t('drums.pad.layers')}</span>
            <button
              type="button"
              className="wavelyne-drums-toggle"
              aria-pressed={pad.roundRobin}
              data-testid="drum-round-robin"
              title={t('drums.pad.mode')}
              onClick={() => {
                // ⛔ R5C-4: the value the click shows, never "the other one".
                const on = !pad.roundRobin;
                editPad((held) => ({ ...held, roundRobin: on }), false);
              }}
            >
              {t('drums.pad.modes.roundRobin')}
            </button>
            {/* ⛔ THE LAYOUT PASS (TASK-437I): the face's keys are small named
                icons — reset, add samples, put, layer, remove a layer. */}
            <IconButton
              glyph="undo"
              size="sm"
              label={t('drums.pad.reset')}
              testId="drum-pad-reset"
              disabled={padIn(pads, selected) === undefined}
              onClick={() => write((block) => resetPad(block, selected))}
            />
          </div>
          {pad.layers.length === 0 ? (
            <p className="wavelyne-drums-note">{t('drums.pad.shaped')}: —</p>
          ) : (
            <ol className="wavelyne-drums-layers">
              {pad.layers.map((layer, at) => (
                <li key={at} className="wavelyne-drums-layer" data-testid={`drum-layer-${at}`}>
                  <span className="wavelyne-drums-layer-name">
                    {layer.sample.kind === 'own'
                      ? `${KIT_NAMES[layer.sample.kit] ?? layer.sample.kit} · ${soundName(
                          layer.sample.sound,
                        )}`
                      : t('drums.pad.sample')}
                  </span>
                  <button
                    type="button"
                    className="wavelyne-drums-toggle"
                    aria-pressed={layer.edits.reverse}
                    data-testid={`drum-layer-${at}-reverse`}
                    onClick={() => flipLayer(at, 'reverse')}
                  >
                    {t('drums.pad.reverse')}
                  </button>
                  <button
                    type="button"
                    className="wavelyne-drums-toggle"
                    aria-pressed={layer.edits.normalise}
                    data-testid={`drum-layer-${at}-normalise`}
                    onClick={() => flipLayer(at, 'normalise')}
                  >
                    {t('drums.pad.normalise')}
                  </button>
                  <IconButton
                    glyph="cancel"
                    size="sm"
                    label={t('drums.pad.removeLayer')}
                    testId={`drum-layer-${at}-remove`}
                    // ⛔ R5C-4: the layer drawn here, found by what it is.
                    onClick={() => write((block) => withoutLayer(block, selected, at, layer))}
                  />
                </li>
              ))}
            </ol>
          )}
          <div className="wavelyne-drums-knobs">
            {knob('tune', pad.tune, [-24, 24, 0], st, (held, v) => ({ ...held, tune: v }))}
            {knob('pitchAmount', pad.pitchAmount, [-24, 24, 0], st, (held, v) => ({
              ...held,
              pitchAmount: v,
            }))}
            {knob('pitchDecay', pad.pitchDecayMs, [1, 2000, 100], ms, (held, v) => ({
              ...held,
              pitchDecayMs: v,
            }))}
            {knob('attackMs', pad.amp.attackMs, [0, 2000, 0.5], ms, (held, v) => ({
              ...held,
              amp: { ...held.amp, attackMs: v },
            }))}
            {knob('holdMs', pad.amp.holdMs, [0, 2000, 0], ms, (held, v) => ({
              ...held,
              amp: { ...held.amp, holdMs: v },
            }))}
            {knob('decayMs', pad.amp.decayMs, [0, 4000, 0], ms, (held, v) => ({
              ...held,
              amp: { ...held.amp, decayMs: v },
            }))}
            {knob(
              'sustain',
              pad.amp.sustain,
              [0, 1, 1],
              (v) => `${Math.round(v * 100)} %`,
              (held, v) => ({ ...held, amp: { ...held.amp, sustain: v } }),
            )}
            {knob('releaseMs', pad.amp.releaseMs, [0, 10000, 4000], ms, (held, v) => ({
              ...held,
              amp: { ...held.amp, releaseMs: v },
            }))}
            {knob(
              'pan',
              pad.pan,
              [-1, 1, 0],
              (v) => `${Math.round(v * 100)}`,
              (held, v) => ({ ...held, pan: v }),
            )}
          </div>
          <div className="wavelyne-drums-knobs">
            <Selector
              label={t('drums.pad.filterKind')}
              value={pad.filter.kind}
              options={(['off', 'lowPass', 'highPass', 'bandPass'] as const).map((kind) => ({
                value: kind,
                label: t(`score:drums.pad.filters.${kind}`),
              }))}
              onChange={(kind) =>
                editPad((held) => ({ ...held, filter: { ...held.filter, kind } }), false)
              }
              testId="drum-filter-kind"
            />
            {knob(
              'cutoff',
              pad.filter.cutoffHz,
              [20, 20000, 20000],
              (v) => `${Math.round(v)} Hz`,
              (held, v) => ({ ...held, filter: { ...held.filter, cutoffHz: v } }),
            )}
            {knob(
              'resonance',
              pad.filter.resonance,
              [0, 1, 0],
              (v) => `${Math.round(v * 100)} %`,
              (held, v) => ({ ...held, filter: { ...held.filter, resonance: v } }),
            )}
            {knob(
              'envAmount',
              pad.filter.envAmount,
              [-6, 6, 0],
              (v) => `${v.toFixed(1)} oct`,
              (held, v) => ({ ...held, filter: { ...held.filter, envAmount: v } }),
            )}
            {knob('envDecay', pad.filter.envDecayMs, [1, 4000, 200], ms, (held, v) => ({
              ...held,
              filter: { ...held.filter, envDecayMs: v },
            }))}
          </div>
        </div>

        <section
          className="wavelyne-drums-oneshots"
          aria-label={t('drums.oneShots.title')}
          data-testid="drum-oneshots"
        >
          <h4 className="wavelyne-drums-editor-title">{t('drums.oneShots.title')}</h4>
          {/* ⛔ TASK-380D: the producer's own files, onto the selected pad. */}
          <IconButton
            glyph="importAudio"
            size="sm"
            label={t('drums.oneShots.add')}
            description={t('drums.oneShots.yours')}
            testId="drum-oneshots-add"
            onClick={() =>
              void onPad(() =>
                picked(
                  callBackendResult<SamplesAdded>('device_samples_pick', {
                    track,
                    device,
                    slot: selected,
                  }),
                ),
              )
            }
          />
          {samples.refusal !== undefined && (
            <p className="wavelyne-drums-machine-refusal" role="alert">
              {samples.refusal}
            </p>
          )}
          {GROUPS.map((group) => {
            const inGroup = kitSounds.filter((sound) => groupOf(sound.id) === group);
            if (inGroup.length === 0) return null;
            const groupName = t(`score:drums.oneShots.groups.${group}`);
            return (
              <div key={group} role="group" aria-label={groupName}>
                <h5 className="wavelyne-drums-group">{groupName}</h5>
                <ul className="wavelyne-drums-shots">
                  {inGroup.map((sound) => {
                    const name = soundName(sound.id);
                    const putLabel = t('drums.oneShots.put', { name, pad: selectedName });
                    const layerLabel = t('drums.oneShots.layer', { name, pad: selectedName });
                    return (
                      <li key={sound.id} className="wavelyne-drums-shot">
                        <button
                          type="button"
                          className="wavelyne-drums-shot-name"
                          data-testid={`drum-shot-${sound.id}`}
                          aria-label={t('drums.oneShots.audition', { name })}
                          onClick={() => void auditionSound(kit, sound.id)}
                        >
                          {name}
                        </button>
                        <IconButton
                          glyph="place"
                          size="sm"
                          label={putLabel}
                          testId={`drum-shot-${sound.id}-put`}
                          onClick={() =>
                            write((block) => putSound(block, selected, kit, sound.id, false))
                          }
                        />
                        <IconButton
                          glyph="add"
                          size="sm"
                          label={layerLabel}
                          testId={`drum-shot-${sound.id}-layer`}
                          disabled={pad.layers.length >= MAX_LAYERS}
                          onClick={() =>
                            write((block) => putSound(block, selected, kit, sound.id, true))
                          }
                        />
                      </li>
                    );
                  })}
                </ul>
              </div>
            );
          })}
          {packs.length > 0 && (
            <div role="group" aria-label={packsName}>
              <h5 className="wavelyne-drums-group">{packsName}</h5>
              <ul className="wavelyne-drums-shots">
                {packs.map((pack) => (
                  <li key={pack.id} className="wavelyne-drums-shot">
                    <button
                      type="button"
                      className="wavelyne-drums-toggle"
                      aria-pressed={openPack?.path === pack.path}
                      data-testid={`drum-pack-${pack.id}`}
                      onClick={() =>
                        openPack?.path === pack.path
                          ? setOpenPack(undefined)
                          : void callBackend<BrowseListing>('preview_browse', {
                              path: pack.path,
                            }).then((listing) => setOpenPack(listing ?? undefined))
                      }
                    >
                      {pack.name}
                    </button>
                  </li>
                ))}
              </ul>
              {openPack !== undefined && (
                <ul className="wavelyne-drums-shots" data-testid="drum-pack-shots">
                  {openPack.entries
                    .filter((entry) => entry.kind === 'audio')
                    .map((entry) => {
                      const putLabel = t('drums.oneShots.put', {
                        name: entry.name,
                        pad: selectedName,
                      });
                      return (
                        <li key={entry.path} className="wavelyne-drums-shot">
                          <button
                            type="button"
                            className="wavelyne-drums-shot-name"
                            aria-label={t('drums.oneShots.audition', { name: entry.name })}
                            onClick={() => void previewFile(entry.path, entry.name)}
                          >
                            {entry.name}
                          </button>
                          <IconButton
                            glyph="place"
                            size="sm"
                            label={putLabel}
                            testId={`drum-pack-shot-${entry.name}-put`}
                            onClick={() =>
                              void onPad(() =>
                                callBackendResult<DeviceSampleSlot[]>('device_sample_load', {
                                  track,
                                  device,
                                  slot: selected,
                                  path: entry.path,
                                }),
                              )
                            }
                          />
                        </li>
                      );
                    })}
                </ul>
              )}
            </div>
          )}
        </section>
      </div>
    </section>
  );
}
