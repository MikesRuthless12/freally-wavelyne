/**
 * ⛔⛔ **WAVELYNE CHORD TRIGGER'S FACE: ITS PADS, ITS KEYS, ITS SCAN AND THE USER'S CHORDS** —
 * TASK-448 (Freally Playmaker's plan, its FR-007 and FR-040–FR-046).
 *
 * ▶ Under the panel's own controls (the map, the shape, the inversion, latch, strum, the splits —
 * the knobs a producer turns and automates):
 *
 * - **The pads** (FR-040, FR-046): one large target per chord of the chord zone — the key's seven
 *   degrees, or twelve from the Root — and one per control-zone key (the five inversions, the
 *   latch, *let go of everything*). ⛔ **A pad is its key**: pressed, it plays that key through the
 *   on-screen keyboard's own door to the armed track (`note_play` / `note_release`, `midiin.rs`'
 *   `Keys`), so it reaches the device exactly as a key of the roll's board or the stage does —
 *   never a second way in. It sounds on the press and lets go on the release; with Latch on, a tap
 *   holds the chord (FR-043). ⚠ So a pad plays only while the device's track is armed, and says
 *   so, with the arm beside it.
 * - **The keys** (FR-041): the top row's **1 … 0, -, =** play the chord pads; the arrows move
 *   between the targets (one tab stop, the roving one), Enter or Space plays the one focused,
 *   Home and End go to the ends; the focused target is said, in the display and to a reader.
 * - **The scan** (FR-042): one switch or two step through the face's groups of targets and select
 *   (`scan.ts`, `useSwitchScan.ts`); a switch is a key or a MIDI note or controller.
 * - **The user's chords** (FR-007): the eight slots, each built by notes on a large grid, named,
 *   saved (ONE undo step, `chord_trigger_library_set`, only over the library the face read), and
 *   recalled — into the editor, and onto the Shape control to play it.
 *
 * ⛔ THE LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`): groups under engraved
 * labels split by rules, icon caps, a display strip; the pads are the face's own large keys.
 */

import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { ChordLibrary } from '../../../bindings/ChordLibrary';
import type { ChordTriggerView } from '../../../bindings/ChordTriggerView';
import type { NoteFaceAnswer } from '../../../bindings/NoteFaceAnswer';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { UserChord } from '../../../bindings/UserChord';
import { callBackend } from '../../../lib/backend';
import { pitchClassName } from '../../../lib/notes';
import { landParamChanged } from '../../../state/plugins';
import { useMixer } from '../../../state/seam';
import { setArmed } from '../../../state/transport';
import { LIVE_VELOCITY } from '../../../stage/liveKeys';
import { IconButton } from '../../kit/IconButton';
import { pageIsRtl } from '../../kit/layer';
import { Display, Group } from '../../kit/Panel';

import { ChordLibraryEditor } from './ChordLibraryEditor';
import { MAX_NOTES, NOTE_ROWS, noteName, SLOTS, toggled } from './library';
import { ScanSettingsGroup } from './ScanSettings';
import { scanMark, useScan, type ScanGroup } from './scan';
import { useSwitchScan } from './useSwitchScan';

import './chordtrigger.css';

/** ⛔ The keys that play the chord pads, in order — the top row, wherever its keys print. */
const PAD_KEYS: readonly string[] = [
  'Digit1',
  'Digit2',
  'Digit3',
  'Digit4',
  'Digit5',
  'Digit6',
  'Digit7',
  'Digit8',
  'Digit9',
  'Digit0',
  'Minus',
  'Equal',
];
/** What each prints, on the pad it plays. */
const PAD_KEY_LABELS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '='];

const EMPTY: UserChord = { name: '', intervals: [] };

interface Props {
  readonly track: string;
  readonly device: string;
  /** The device's controls, as the panel holds them. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** One target of the play area: a chord pad or a control pad. */
interface Target {
  readonly id: string;
  readonly key: number | null;
  readonly label: string;
  /** Its big word (the chord's root), and the smaller line under it. */
  readonly top: string;
  readonly detail: string;
  /** The key of the top row that plays it, as it prints. */
  readonly printed?: string | undefined;
}

export function ChordTriggerFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const [view, setView] = useState<ChordTriggerView | null>(null);
  const [refused, setRefused] = useState(false);
  const [slot, setSlot] = useState(0);
  const [draft, setDraft] = useState<UserChord>(EMPTY);
  const [focus, setFocus] = useState(0);
  const [playing, setPlaying] = useState<string | null>(null);
  /** The keys the face holds down now, for their pads' look. */
  const [sounding, setSounding] = useState<readonly number[]>([]);
  const shown = useRef<ChordLibrary | null>(null);
  const loaded = useRef(false);
  const held = useRef(new Set<number>());
  const tapped = useRef(false);
  const targetRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const playArea = useRef<HTMLDivElement | null>(null);
  const armed = useMixer((store) =>
    store.strips.some((strip) => strip.trackId === track && strip.armed),
  );
  const large = useScan((store) => store.large);
  const revision = params.map((param) => param.value).join(',');
  const shapeAt = params.findIndex((param) => param.id === 'shape');
  const firstUser = (params[shapeAt]?.choices.length ?? SLOTS) - SLOTS;

  const read = useCallback(async (): Promise<ChordTriggerView | null> => {
    const answer =
      (await callBackend<ChordTriggerView | null>('chord_trigger_view', { track, device })) ?? null;
    shown.current = answer?.library ?? null;
    setView(answer);
    // ⚠ The editor opens on the first slot as it is saved, once.
    if (answer !== null && !loaded.current) {
      loaded.current = true;
      setDraft(answer.library.slots[0] ?? EMPTY);
    }
    return answer;
  }, [track, device]);

  useEffect(() => {
    void read();
  }, [read, revision]);

  // ⚠ A key the face holds is let go when the face goes — a pad never hangs a note.
  useEffect(() => {
    const keys = held.current;
    return () => {
      for (const key of keys) void callBackend('note_release', { note: key });
      keys.clear();
    };
  }, []);

  /** ⛔ A pad's key down or up, through the on-screen keyboard's door. */
  const sound = (key: number | null, down: boolean, label?: string): void => {
    if (key === null) return;
    if (down) {
      if (!armed || held.current.has(key)) return;
      held.current.add(key);
      setSounding([...held.current]);
      if (label !== undefined) setPlaying(label);
      void callBackend('note_play', { note: key, velocity: LIVE_VELOCITY });
    } else if (held.current.delete(key)) {
      setSounding([...held.current]);
      void callBackend('note_release', { note: key });
    }
  };

  /** ⛔ The library written whole, on the library the face read — once more if it moved. */
  const write = async (change: (library: ChordLibrary) => ChordLibrary): Promise<void> => {
    let basedOn = shown.current;
    for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
      const library = change(basedOn);
      const answer = await callBackend<NoteFaceAnswer>('chord_trigger_library_set', {
        track,
        device,
        basedOn,
        library,
      });
      if (answer === undefined) {
        setRefused(true);
        await read();
        return;
      }
      if (!('moved' in answer)) {
        setRefused(false);
        landParamChanged(device, answer);
        await read();
        return;
      }
      basedOn = (await read())?.library ?? null;
    }
  };

  const library = view?.library.slots ?? Array.from({ length: SLOTS }, () => null);
  const slotName = (at: number): string => {
    const name = library[at]?.name ?? '';
    return name === '' ? t('chordTrigger.slot', { n: at + 1 }) : name;
  };

  // ── The targets ────────────────────────────────────────────────────────────
  const chords: Target[] = (view?.pads ?? []).map((pad, at) => {
    const root = pitchClassName(pad.root);
    const quality =
      pad.user !== null ? slotName(pad.user) : (pad.quality ?? t('chordTrigger.unnamed'));
    return {
      id: `chord-${String(at)}`,
      key: pad.key,
      label: t('chordTrigger.padName', { root, quality }),
      top: root,
      detail: quality,
      printed: PAD_KEY_LABELS[at],
    };
  });
  const controls: Target[] = (view?.controls ?? []).map((pad) => {
    const word = t(`chordTrigger.controls.${pad.action}`);
    return {
      id: `control-${pad.action}`,
      key: pad.key,
      label: word,
      top: '',
      detail: word,
    };
  });
  const targets = [...chords, ...controls];
  const usable = (target: Target | undefined): boolean =>
    target !== undefined && armed && target.key !== null;
  // ⚠ The roving tab stop is always on a pad that can be pressed, so Tab always reaches the pads.
  const near = Math.min(focus, Math.max(0, targets.length - 1));
  const at = usable(targets[near])
    ? near
    : Math.max(
        0,
        targets.findIndex((one) => usable(one)),
      );

  const focusTarget = (index: number): void => {
    setFocus(index);
    targetRefs.current[index]?.focus();
  };

  // ── The library editor's actions ──────────────────────────────────────────
  const pickSlot = (to: number): void => {
    setSlot(to);
    setDraft(library[to] ?? EMPTY);
  };
  const toggleNote = (semitones: number): void => {
    setDraft((was) => ({ ...was, intervals: toggled(was.intervals, semitones) }));
  };
  const save = (): void => {
    const chord: UserChord = { name: draft.name.trim(), intervals: draft.intervals };
    void write((was) => ({
      slots: was.slots.map((one, index) => (index === slot ? chord : one)),
    }));
  };
  const clear = (): void => {
    setDraft(EMPTY);
    void write((was) => ({
      slots: was.slots.map((one, index) => (index === slot ? null : one)),
    }));
  };
  const use = (): void => {
    if (shapeAt >= 0) onParam(shapeAt, firstUser + slot);
  };
  const saved = library[slot] ?? null;
  const canSave =
    draft.intervals.length > 0 &&
    (saved === null ||
      saved.name !== draft.name.trim() ||
      saved.intervals.join(',') !== draft.intervals.join(','));

  // ── The scan's groups, in the face's order ────────────────────────────────
  const padItems = (list: readonly Target[]) =>
    list.map((target) => ({
      id: target.id,
      label: target.label,
      disabled: !usable(target),
      activate: (down: boolean) => {
        sound(target.key, down, target.label);
      },
    }));
  const tap = (run: () => void) => (down: boolean) => {
    if (down) run();
  };
  const groups: ScanGroup[] = [
    { id: 'scan-chords', label: t('chordTrigger.chords'), items: padItems(chords) },
    { id: 'scan-controls', label: t('chordTrigger.controlKeys'), items: padItems(controls) },
    {
      id: 'scan-slots',
      label: t('chordTrigger.slots'),
      items: library.map((_, index) => ({
        id: `slot-${String(index)}`,
        label: slotName(index),
        activate: tap(() => {
          pickSlot(index);
        }),
      })),
    },
    ...NOTE_ROWS.map((row, index) => ({
      id: `scan-notes-${String(index)}`,
      label: t(`chordTrigger.rows.${String(index)}`),
      items: row.map((semitones) => ({
        id: `note-${String(semitones)}`,
        label: t('chordTrigger.note', { n: noteName(semitones) }),
        disabled: !draft.intervals.includes(semitones) && draft.intervals.length >= MAX_NOTES,
        activate: tap(() => {
          toggleNote(semitones);
        }),
      })),
    })),
    {
      id: 'scan-actions',
      label: t('chordTrigger.actions'),
      items: [
        {
          id: 'save',
          label: t('chordTrigger.save', { n: slot + 1 }),
          disabled: !canSave,
          activate: tap(save),
        },
        {
          id: 'use',
          label: t('chordTrigger.use', { n: slot + 1 }),
          disabled: saved === null,
          activate: tap(use),
        },
        {
          id: 'clear',
          label: t('chordTrigger.clear', { n: slot + 1 }),
          disabled: saved === null,
          activate: tap(clear),
        },
      ],
    },
  ];
  const scan = useSwitchScan(groups);

  // ── The play area's keys ──────────────────────────────────────────────────
  const indexOf = (element: EventTarget): number | null => {
    const index = targetRefs.current.findIndex((one) => one === element);
    return index < 0 ? null : index;
  };
  const step = (from: number, by: 1 | -1): number => {
    for (let moves = 1; moves <= targets.length; moves += 1) {
      const to = (((from + by * moves) % targets.length) + targets.length) % targets.length;
      if (usable(targets[to])) return to;
    }
    return from;
  };
  const onPlayKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (scan.onKeyDown(event)) return;
    const padAt = PAD_KEYS.indexOf(event.code);
    const pad = chords[padAt];
    if (pad !== undefined) {
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat && usable(pad)) {
        setFocus(padAt);
        sound(pad.key, true, pad.label);
      }
      return;
    }
    const from = indexOf(event.target);
    if (from === null) return;
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      event.stopPropagation();
      tapped.current = true;
      const target = targets[from];
      if (!event.repeat && target !== undefined) sound(target.key, true, target.label);
      return;
    }
    const rtl = pageIsRtl();
    let to: number | null = null;
    if (event.key === 'ArrowDown' || event.key === (rtl ? 'ArrowLeft' : 'ArrowRight')) {
      to = step(from, 1);
    } else if (event.key === 'ArrowUp' || event.key === (rtl ? 'ArrowRight' : 'ArrowLeft')) {
      to = step(from, -1);
    } else if (event.key === 'Home') {
      to = step(targets.length - 1, 1);
    } else if (event.key === 'End') {
      to = step(0, -1);
    }
    if (to === null) return;
    event.preventDefault();
    event.stopPropagation();
    focusTarget(to);
  };
  const onPlayKeyUp = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (scan.onKeyUp(event)) return;
    const pad = chords[PAD_KEYS.indexOf(event.code)];
    if (pad !== undefined) {
      event.preventDefault();
      event.stopPropagation();
      sound(pad.key, false);
      return;
    }
    const from = indexOf(event.target);
    if (from === null || (event.key !== 'Enter' && event.key !== ' ')) return;
    event.preventDefault();
    event.stopPropagation();
    sound(targets[from]?.key ?? null, false);
  };

  const reason = !armed ? t('chordTrigger.notArmed') : t('chordTrigger.outOfZone');
  const said =
    scan.lit !== null
      ? t(scan.lit.kind === 'back' ? 'chordTrigger.scanBack' : 'chordTrigger.scanning', {
          name: scan.lit.label,
        })
      : (targets[at]?.label ?? '');

  const drawTarget = (target: Target, index: number, kind: 'chord' | 'control') => {
    const disabled = !usable(target);
    return (
      <button
        key={target.id}
        ref={(element) => {
          targetRefs.current[index] = element;
        }}
        type="button"
        className="wavelyne-chordtrigger-pad"
        data-kind={kind}
        data-testid={`chord-trigger-${target.id}`}
        data-scan={scanMark(scan.lit, target.id, 'item')}
        data-held={target.key !== null && sounding.includes(target.key) ? 'true' : undefined}
        aria-label={target.label}
        aria-keyshortcuts={target.printed}
        data-tip={disabled ? `${target.label} — ${reason}` : target.label}
        data-tip-key={target.printed}
        disabled={disabled}
        tabIndex={index === at ? 0 : -1}
        onFocus={() => {
          setFocus(index);
        }}
        onPointerDown={(event) => {
          if (event.button !== 0 || disabled) return;
          tapped.current = true;
          event.currentTarget.setPointerCapture?.(event.pointerId);
          sound(target.key, true, target.label);
        }}
        onPointerUp={() => {
          sound(target.key, false);
        }}
        onPointerCancel={() => {
          sound(target.key, false);
        }}
        onLostPointerCapture={() => {
          sound(target.key, false);
        }}
        onClick={() => {
          // ⚠ A click no pointer or key made — a screen reader's — is a tap: down and up.
          if (tapped.current) {
            tapped.current = false;
            return;
          }
          sound(target.key, true, target.label);
          sound(target.key, false);
        }}
      >
        {target.top !== '' && <span className="wavelyne-chordtrigger-pad-root">{target.top}</span>}
        <span className="wavelyne-chordtrigger-pad-detail">{target.detail}</span>
        {target.printed !== undefined && (
          <span className="wavelyne-chordtrigger-pad-key" aria-hidden="true">
            {target.printed}
          </span>
        )}
      </button>
    );
  };

  return (
    <div
      className="wavelyne-chordtrigger-face"
      data-testid={`chord-trigger-face-${device}`}
      data-large={large ? 'true' : 'false'}
      onKeyDownCapture={scan.onLearnKeyDown}
      onKeyUpCapture={scan.onLearnKeyUp}
    >
      <Group label={t('chordTrigger.play')} testId="chord-trigger-play-group">
        {!armed && (
          <div className="wavelyne-chordtrigger-arm">
            <p className="wavelyne-chordtrigger-note" data-testid="chord-trigger-not-armed">
              {t('chordTrigger.notArmed')}
            </p>
            <IconButton
              glyph="mic"
              label={t('chordTrigger.arm')}
              testId="chord-trigger-arm"
              onClick={() => {
                void setArmed(track, true);
              }}
            />
          </div>
        )}
        <div
          ref={playArea}
          className="wavelyne-chordtrigger-play"
          data-testid="chord-trigger-play"
          tabIndex={-1}
          onKeyDown={onPlayKeyDown}
          onKeyUp={onPlayKeyUp}
        >
          <div
            role="group"
            aria-label={t('chordTrigger.chords')}
            className="wavelyne-chordtrigger-pads"
            data-scan={scanMark(scan.lit, 'scan-chords', 'group')}
          >
            {chords.map((target, index) => drawTarget(target, index, 'chord'))}
          </div>
          <div
            role="group"
            aria-label={t('chordTrigger.controlKeys')}
            className="wavelyne-chordtrigger-pads"
            data-kind="control"
            data-scan={scanMark(scan.lit, 'scan-controls', 'group')}
          >
            {controls.map((target, index) => drawTarget(target, chords.length + index, 'control'))}
          </div>
        </div>
        <Display
          label={t('chordTrigger.readout')}
          testId="chord-trigger-readout"
          readouts={[
            {
              label: t('chordTrigger.target'),
              value: said === '' ? '—' : said,
              testId: 'chord-trigger-said',
            },
            {
              label: t('chordTrigger.playing'),
              value: playing ?? '—',
              testId: 'chord-trigger-playing',
            },
          ]}
        />
        <p className="wavelyne-visually-hidden" role="status" aria-live="polite">
          {said}
        </p>
      </Group>

      <ScanSettingsGroup
        learning={scan.learning}
        onLearn={scan.learn}
        onMode={() => {
          scan.reset();
          playArea.current?.focus();
        }}
      />

      <ChordLibraryEditor
        slot={slot}
        slots={library}
        slotName={slotName}
        draft={draft}
        canSave={canSave}
        saved={saved !== null}
        lit={scan.lit}
        onSlot={pickSlot}
        onName={(name) => {
          setDraft((was) => ({ ...was, name }));
        }}
        onNote={toggleNote}
        onSave={save}
        onUse={use}
        onClear={clear}
      />
      {refused && (
        <p className="wavelyne-chordtrigger-note" role="status">
          {t('chordTrigger.refused')}
        </p>
      )}
    </div>
  );
}
