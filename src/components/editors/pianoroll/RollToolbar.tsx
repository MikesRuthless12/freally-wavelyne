/**
 * ⛔⛔ **THE PIANO ROLL'S TOOLBAR — ONE ROW OF SMALL ICONS** — THE LAYOUT PASS,
 * TASK-437D and TASK-437G (the owner, 2026-11-04, on the installed 0.12.0: *"the
 * editor needs to look a heck of a lot better, it's piano roll is too small"*;
 * *"it should be more like FL Studio's where you just have a small icon for
 * "Quantize", "Humanize", etc. not a bunch of long buttons"*; his answer:
 * *everything in the editor*), in his picked direction
 * (`design-system/freally-wavelyne/pages/editor.md`).
 *
 * In order, its groups split by rules:
 * 1. **the clip's name**;
 * 2. **the tools** — Select · Draw · Paint · Erase · Mute · Slice, a segmented switch
 *    (TASK-437E: they choose only what a plain left-drag on empty grid does; the pencil's
 *    shortcut still flips Draw and Select), **Snap**, a dropdown, and what a click draws —
 *    **the stamp** and **the colour** (TASK-437R);
 * 3. **the menus** — Edit, Properties, Zoom (TASK-437R/437T);
 * 4. **the note actions** — Quantize, Humanize, Legato, Reverse, To the scale,
 *    Invert, Flam, Glue — and the ones that open their choices — Stretch, Arpeggiate,
 *    Strum, Chop, Chord, More tools;
 * 5. **the switches** — Repeat, Lock to key, Follow, Fold to scale, Velocity, Velocity
 *    range, Chance — icon toggles with an LED pip (gray, white under the
 *    pointer, green on);
 * 6. **the scale** (root and kind), **ghost notes**, **add a lane** and the way
 *    into the **drum grid**.
 *
 * ⛔ No long key is left in the editor, and the editor keeps no main key: the
 * roll gets the room. Every control is named, its tooltip its name and its
 * shortcut. Nothing that was here before is lost.
 */

import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import {
  CHORD_SHAPES,
  NOTE_COLOURS,
  colourSelection,
  copySelection,
  cutSelection,
  edit as editNote,
  openCcLane,
  chosenStep,
  pasteNotes,
  quantizeGrid,
  rotateNotes,
  runNoteTool,
  runRollCommand,
  runTransform,
  selectWhere,
  setChanceLane,
  setColour,
  setDeviationLane,
  setFineLane,
  setFolded,
  setGhostOf,
  setPanLane,
  setSnap,
  setStamp,
  setTool,
  setVelocityLane,
  snapStep,
  toggleMute,
  useEditor,
  zoomTicks,
  zoomToNotes,
  // ⛔ TASK-437T
  addRollMarker,
  chosenAre,
  deleteSpace,
  groupSelection,
  insertSpace,
  openProperties,
  selectTimeOfChosen,
  setModXLane,
  setModYLane,
  setReleaseLane,
  setTimeSelection,
  toggleFlag,
  trimNotes,
  ungroupSelection,
  type ChordShape,
  type RollSnap,
  type RollTool,
} from '../../../state/editor';

import type { EditorGhostChoice } from '../../../bindings/EditorGhostChoice';
import type { EditorView } from '../../../bindings/EditorView';

import { PITCH_NAMES, SCALE_KEYS, SCALE_KINDS, pitchName } from '../../../lib/notes';
import { formatChord, useChords, type ShortcutId } from '../../../lib/shortcuts';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { IconMenu, type MenuItem } from '../../kit/IconMenu';
import { VRule } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Glyph } from '../../glyphs/Glyph';
import type { GlyphName } from '../../glyphs/geometry';
import { useWornTheme } from '../../../state/theme';
import { setFollowPlayhead, useArrangement, useFollowPlayhead } from '../../../state/arrangement';
import { ccName } from './ccName';
import { noteColour } from './colours';

/** ⚠ One frozen empty array (a fresh literal in a selector re-renders every read). */
const EMPTY_CHOICES: readonly EditorGhostChoice[] = [];

/** ⛔ B5-1: `none` and `rack` are modes; anything else is a clip id. */
const GHOST_MODES = ['none', 'rack'] as const;

/** The tools, in the order they are shown, each with its glyph. */
const TOOLS: readonly { tool: RollTool; glyph: GlyphName }[] = [
  { tool: 'select', glyph: 'select' },
  { tool: 'draw', glyph: 'pencil' },
  // ⛔ TASK-437R: FL Studio's paint, mute and slice tools, by function — the arrangement's
  // own paint roller, muted speaker and blade, so one drawing means one thing across both.
  { tool: 'paint', glyph: 'paint' },
  { tool: 'erase', glyph: 'erase' },
  { tool: 'mute', glyph: 'muteClip' },
  { tool: 'slice', glyph: 'blade' },
];

/** ⛔ TASK-437R: Limit's ranges — two octaves each, from C1 up (by pitch). */
const LIMITS = [24, 36, 48, 60, 72] as const;

/** ⛔ TASK-437R: the lengths a note may be scaled to (staccato, portato, held). */
const LENGTHS = [25, 50, 75, 150] as const;

/** ⛔ TASK-437R: the levels the velocities may be scaled to. */
const LEVELS = [50, 80, 125, 150] as const;

/** What a gesture can snap to. */
const SNAPS: readonly RollSnap[] = [
  'bar',
  'half',
  'quarter',
  'eighth',
  'sixteenth',
  'triplet',
  // ⛔ TASK-437T: FL Studio's finer snaps, and its two magnets.
  'thirtysecond',
  'sixthBeat',
  'sixthStep',
  'events',
  'markers',
  'off',
];

/** ⛔ TASK-437T: the snaps the shared table (`lib/bars.ts`) names — their words are its own. */
const SHARED_SNAPS: ReadonlySet<RollSnap> = new Set(['thirtysecond', 'sixthStep']);

/**
 * ⛔ TASK-437R/437T: **the note's own lanes** *Add a lane* shows or hides — its pan and fine
 * pitch, its release velocity and its two mods — each with the store flag it flips.
 */
const NOTE_LANES = [
  { id: 'pan', shown: 'panLane', set: setPanLane, word: 'PanLane' },
  { id: 'fine', shown: 'fineLane', set: setFineLane, word: 'FineLane' },
  { id: 'release', shown: 'releaseLane', set: setReleaseLane, word: 'ReleaseLane' },
  { id: 'mod-x', shown: 'modXLane', set: setModXLane, word: 'ModXLane' },
  { id: 'mod-y', shown: 'modYLane', set: setModYLane, word: 'ModYLane' },
] as const;

/** The controllers *Add a lane* offers — the ones a producer reaches for. */
const COMMON_CC = [1, 2, 4, 5, 7, 10, 11, 71, 74, 91, 93] as const;

/** The note actions with an icon, their glyphs and their shortcuts' ids. */
const TRANSFORMS = [
  { id: 'quantize', glyph: 'quantize', chord: 'editor.quantize' },
  { id: 'humanize', glyph: 'humanize', chord: 'editor.humanize' },
  { id: 'legato', glyph: 'legato', chord: 'editor.legato' },
  { id: 'reverse', glyph: 'reverse', chord: 'editor.reverseNotes' },
  { id: 'toScale', glyph: 'toScale', chord: 'editor.toScale' },
  { id: 'invert', glyph: 'invert', chord: null },
] as const;

/** ⛔ B5-4: the note tools' step sizes, as fractions of a beat (named by `editor.snaps`). */
const TOOL_STEPS = [
  { key: 'quarter', beats: 1 },
  { key: 'eighth', beats: 0.5 },
  { key: 'sixteenth', beats: 0.25 },
] as const;

/**
 * ⛔ B5-5: the chords the stamp offers, semitones above the note clicked. ⚠ TASK-437R: from
 * the one table the click-stamp draws from too (`CHORD_SHAPES`).
 */
const CHORDS = (Object.keys(CHORD_SHAPES) as ChordShape[]).map((key) => ({
  key,
  intervals: CHORD_SHAPES[key],
}));

/** The stretch factors. ⚠ Halves and doubles, both ways. */
const STRETCHES = [0.25, 0.5, 0.75, 1.5, 2, 4] as const;

export function RollToolbar({ view, across }: { view: EditorView; across: number }) {
  const { t } = useTranslation();
  const bound = useChords();
  // ⚠ Shown as the producer reads it (Ctrl+U, ⌘U) — the binding is 'Mod+U'. Formatted as
  // read: the toolbar shows a dozen of the table's chords, not all of them.
  const chord = (id: ShortcutId): string => formatChord(bound[id]);
  const tool = useEditor((state) => state.tool);
  const snap = useEditor((state) => state.snap);
  const folded = useEditor((state) => state.folded);
  const velocityLane = useEditor((state) => state.velocityLane);
  const chanceLane = useEditor((state) => state.chanceLane);
  const deviationLane = useEditor((state) => state.deviationLane);
  const notesChosen = useEditor((state) => state.selection.length);
  const ghostOf = useEditor((state) => state.ghostOf);
  const ghostChoices = useEditor((state) => state.view?.ghostChoices ?? EMPTY_CHOICES);
  // ⛔ TASK-437R: the colour, the stamp and the clipboard.
  const colour = useEditor((state) => state.colour);
  const stamp = useEditor((state) => state.stamp);
  const copied = useEditor((state) => state.clipboard.length);
  // ⛔ TASK-437R/437T: which of the note's own lanes show — one flag apiece, one array.
  const shownLanes = useEditor(useShallow((state) => NOTE_LANES.map((lane) => state[lane.shown])));
  // ⛔ TASK-437T: the time selection, and following (the arrangement's own).
  const timeSelection = useEditor((state) => state.timeSelection);
  const following = useFollowPlayhead((state) => state.following);
  const markerCount = useArrangement((state) => state.view?.markers.length ?? 0);
  // ⚠ Subscribed to the choice itself (not its count), so the menu's words follow it.
  useEditor((state) => state.selection);
  const sliding = chosenAre('slide');
  const gliding = chosenAre('portamento');
  const spanless = timeSelection === null;
  const theme = useWornTheme();
  const step = (beats: number): number => Math.max(1, Math.round(view.ppq * beats));
  /** ⚠ A sixty-fourth either way — a negative spread strums downwards. */
  const strum = Math.round(view.ppq / 16);

  // ⛔⛔ TASK-437R — FL Studio's piano roll's menus, by function, as icons that open them.
  const editItems: MenuItem[] = [
    {
      id: 'cut',
      label: t('editor.editMenu.cut'),
      shortcut: chord('editor.cut'),
      disabled: notesChosen === 0,
      onSelect: () => void cutSelection(),
    },
    {
      id: 'copy',
      label: t('editor.editMenu.copy'),
      shortcut: chord('editor.copy'),
      onSelect: () => void copySelection(),
    },
    {
      id: 'paste',
      label: t('editor.editMenu.paste'),
      shortcut: chord('editor.paste'),
      disabled: copied === 0,
      onSelect: () => void pasteNotes(),
    },
    {
      id: 'mute',
      label: t('editor.editMenu.mute'),
      disabled: notesChosen === 0,
      onSelect: () => void toggleMute(),
    },
    {
      id: 'rotate-left',
      label: t('editor.editMenu.rotateLeft'),
      onSelect: () => void rotateNotes(-1),
    },
    {
      id: 'rotate-right',
      label: t('editor.editMenu.rotateRight'),
      onSelect: () => void rotateNotes(1),
    },
    {
      id: 'select-all',
      label: t('editor.editMenu.selectAll'),
      shortcut: chord('editor.selectAll'),
      onSelect: () => void runRollCommand({ kind: 'selectAll' }),
    },
    {
      id: 'invert',
      label: t('editor.editMenu.invert'),
      onSelect: () => {
        selectWhere('invert');
      },
    },
    {
      id: 'muted',
      label: t('editor.editMenu.muted'),
      onSelect: () => {
        selectWhere('muted');
      },
    },
    {
      id: 'offbeat',
      label: t('editor.editMenu.offbeat'),
      onSelect: () => {
        selectWhere('offbeat');
      },
    },
    // ⛔⛔ TASK-437T — the rest of FL Studio's piano roll's edit menu, by function.
    {
      id: 'properties',
      label: t('editor.editMenu.properties'),
      disabled: notesChosen === 0,
      onSelect: () => {
        openProperties();
      },
    },
    {
      id: 'group',
      label: t('editor.editMenu.group'),
      disabled: notesChosen < 2,
      onSelect: () => void groupSelection(),
    },
    {
      id: 'ungroup',
      label: t('editor.editMenu.ungroup'),
      disabled: notesChosen === 0,
      onSelect: () => void ungroupSelection(),
    },
    {
      id: 'slide',
      label: t(sliding ? 'editor.editMenu.unslide' : 'editor.editMenu.slide'),
      disabled: notesChosen === 0,
      onSelect: () => void toggleFlag('slide'),
    },
    {
      id: 'portamento',
      label: t(gliding ? 'editor.editMenu.unportamento' : 'editor.editMenu.portamento'),
      disabled: notesChosen === 0,
      onSelect: () => void toggleFlag('portamento'),
    },
    {
      id: 'time-of-chosen',
      label: t('editor.editMenu.timeOfChosen'),
      disabled: notesChosen === 0,
      onSelect: () => {
        selectTimeOfChosen();
      },
    },
    {
      id: 'insert-space',
      label: t('editor.editMenu.insertSpace'),
      disabled: spanless,
      onSelect: () => void insertSpace(),
    },
    {
      id: 'slice-insert',
      label: t('editor.editMenu.sliceInsert'),
      disabled: spanless,
      onSelect: () => void insertSpace(true),
    },
    {
      id: 'delete-space',
      label: t('editor.editMenu.deleteSpace'),
      disabled: spanless,
      onSelect: () => void deleteSpace(),
    },
    {
      id: 'trim',
      label: t('editor.editMenu.trim'),
      disabled: spanless,
      onSelect: () => void trimNotes(),
    },
    {
      id: 'clear-time',
      label: t('editor.editMenu.clearTime'),
      disabled: spanless,
      onSelect: () => {
        setTimeSelection(null);
      },
    },
    {
      id: 'marker',
      label: t('editor.editMenu.marker'),
      // ⚠ A rack part is on no timeline.
      disabled: spanless || view.clip === null,
      onSelect: () =>
        void addRollMarker(
          timeSelection?.from ?? 0,
          t('arrangement.markerName', { number: markerCount + 1 }),
        ),
    },
  ];
  const zoomItems: MenuItem[] = [
    {
      id: 'in',
      label: t('editor.zooms.in'),
      onSelect: () => {
        zoomTicks(1.25);
      },
    },
    {
      id: 'out',
      label: t('editor.zooms.out'),
      onSelect: () => {
        zoomTicks(0.8);
      },
    },
    {
      id: 'fit',
      label: t('editor.zooms.fit'),
      disabled: view.notes.length === 0,
      onSelect: () => {
        zoomToNotes('all');
      },
    },
    {
      id: 'selection',
      label: t('editor.zooms.selection'),
      disabled: notesChosen === 0,
      onSelect: () => {
        zoomToNotes('selection');
      },
    },
  ];
  const moreItems: MenuItem[] = [
    // ⛔ The quantizer's dial at the two a producer reaches for: halfway there, and swung.
    // ⛔ C10 (488.2): on the grid the roll draws (`quantizeGrid`), a sixteenth with the snap off.
    {
      id: 'quantize-half',
      label: t('editor.more.quantizeHalf'),
      onSelect: () =>
        void runNoteTool({
          do: 'quantize',
          ...quantizeGrid(snapStep()),
          strength: 0.5,
          swing: 0,
        }),
    },
    {
      id: 'quantize-swing',
      label: t('editor.more.quantizeSwing'),
      onSelect: () =>
        void runNoteTool({ do: 'quantize', ...quantizeGrid(snapStep()), strength: 1, swing: 0.5 }),
    },
    ...LENGTHS.map((percent) => ({
      id: `lengths-${String(percent)}`,
      label: t('editor.more.lengths', { percent }),
      onSelect: () => void runNoteTool({ do: 'scaleLengths', percent }),
    })),
    {
      id: 'ends',
      label: t('editor.more.ends'),
      onSelect: () => void runNoteTool({ do: 'quantizeEnds', ...quantizeGrid(snapStep()) }),
    },
    {
      id: 'one-step',
      label: t('editor.more.oneStep'),
      // ⛔ VC-4 (488.2): the step where the notes are — the bar snap's bar is the metre's.
      onSelect: () => void runNoteTool({ do: 'fixLengths', ticks: chosenStep() }),
    },
    ...LEVELS.map((percent) => ({
      id: `levels-${String(percent)}`,
      label: t('editor.more.levels', { percent }),
      onSelect: () => void runNoteTool({ do: 'scaleVelocities', percent, offset: 0 }),
    })),
    ...LIMITS.map((low) => ({
      id: `limit-${String(low)}`,
      label: t('editor.more.limit', { low: pitchName(low), high: pitchName(low + 23) }),
      onSelect: () => void runNoteTool({ do: 'limit', low, high: low + 23 }),
    })),
  ];
  const colourName = (at: number): string => t('editor.colourNumber', { number: at + 1 });
  const colourItems: MenuItem[] = [
    { id: 'give', label: t('editor.colours.give'), onSelect: () => void colourSelection() },
    {
      id: 'choose',
      label: t('editor.colours.choose'),
      onSelect: () => {
        selectWhere('colour');
      },
    },
    ...Array.from({ length: NOTE_COLOURS }, (_, at) => ({
      id: String(at),
      label: colourName(at),
      onSelect: () => {
        setColour(at);
      },
    })),
  ];
  const stampItems: MenuItem[] = [
    {
      id: 'off',
      label: t('editor.stamps.off'),
      onSelect: () => {
        setStamp(null);
      },
    },
    ...CHORDS.map((shape) => ({
      id: shape.key,
      label: t(`editor.chords.${shape.key}`),
      onSelect: () => {
        setStamp(shape.key);
      },
    })),
  ];

  return (
    // ⛔ `data-fluid-row` — the no-gutter gate sweeps every row carrying it.
    <div
      data-fluid-row
      className="wavelyne-roll-tools"
      role="toolbar"
      aria-label={t('editor.tool')}
    >
      <span className="wavelyne-roll-name" data-testid="editor-name">
        {view.name}
      </span>
      <VRule />

      <Segmented
        label={t('editor.tool')}
        value={tool}
        testId="roll-tool"
        onChange={setTool}
        // ⛔ The pencil pressed again turns drawing off, landing on Select (owner,
        // 2026-08-29: *"enabled allows me to draw … disabled allows me to click to select"*).
        onReselect={(each) => {
          if (each === 'draw') setTool('select');
        }}
        options={TOOLS.map(({ tool: each, glyph }) => ({
          value: each,
          label: t(`editor.tools.${each}`),
          glyph,
          // ⚠ The pencil's shortcut flips Draw and Select (owner, 2026-08-29).
          ...(each === 'draw' ? { shortcut: chord('editor.pencil') } : {}),
        }))}
      />
      <Dropdown
        label={t('editor.snap')}
        hideLabel
        value={snap}
        width="8.5em"
        testId="roll-snap"
        options={SNAPS.map((each) => ({
          value: each,
          label: t(SHARED_SNAPS.has(each) ? `snap.${each}` : `editor.snaps.${each}`),
        }))}
        onChange={setSnap}
      />
      {/* ⛔ TASK-437R: what a click draws — the stamp's chord, in the chosen colour. Each
          names its choice; the colour's icon wears it. */}
      <IconMenu
        size="sm"
        glyph="stamp"
        label={t('editor.stamp', {
          chord: stamp === null ? t('editor.stamps.off') : t(`editor.chords.${stamp}`),
        })}
        testId="roll-stamp"
        items={stampItems}
      />
      <IconMenu
        size="sm"
        icon={
          <span
            className="wavelyne-roll-colour"
            data-colour={colour}
            aria-hidden="true"
            style={{ color: noteColour(colour, theme) ?? undefined }}
          >
            <Glyph name="colour" size={16} />
          </span>
        }
        label={colourName(colour)}
        testId="roll-colour"
        items={colourItems}
      />
      <VRule />
      <IconMenu
        size="sm"
        glyph="rollEdit"
        label={t('editor.edit')}
        testId="roll-edit"
        items={editItems}
      />
      {/* ⛔ TASK-437T: every number of the chosen notes, typed. */}
      <IconButton
        size="sm"
        glyph="noteProps"
        label={t('editor.properties')}
        disabled={notesChosen === 0}
        disabledReason={t('editor.propertiesWhy')}
        testId="roll-properties"
        onClick={() => {
          openProperties();
        }}
      />
      <IconMenu
        size="sm"
        glyph="zoomFit"
        label={t('editor.zoom')}
        testId="roll-zoom"
        items={zoomItems}
      />
      <VRule />

      {/* ⛔ The note actions — TASK-056, FR-021: each ONE press and ONE press of
          undo; an empty selection means the whole pattern. */}
      <div className="wavelyne-kit-group" role="group" aria-label={t('editor.transform')}>
        {TRANSFORMS.map((each) => (
          <IconButton
            key={each.id}
            size="sm"
            glyph={each.glyph}
            label={t(`editor.transforms.${each.id}`)}
            {...(each.chord === null ? {} : { shortcut: chord(each.chord) })}
            testId={`roll-transform-${each.id}`}
            onClick={() => {
              void runTransform(each.id);
            }}
          />
        ))}
        {/* ⛔ Flam and glue — B5-4, B5-6: a thirty-second before; a gap of nothing. */}
        <IconButton
          size="sm"
          glyph="flam"
          label={t('editor.tools.flam')}
          testId="roll-flam"
          onClick={() => {
            void runNoteTool({ do: 'flam', before: step(1 / 8) });
          }}
        />
        <IconButton
          size="sm"
          glyph="glue"
          label={t('editor.tools.glue')}
          description={t('editor.tools.glueWhy')}
          testId="roll-glue"
          onClick={() => {
            void runNoteTool({ do: 'glue', gap: 0 });
          }}
        />
        {/* ⛔ The tools that take an argument open their choices (B5-4–B5-6). */}
        <IconMenu
          size="sm"
          glyph="stretch"
          label={t('editor.transforms.stretch')}
          testId="roll-stretch"
          items={STRETCHES.map((factor) => ({
            id: String(factor),
            label: `${String(factor)}×`,
            onSelect: () => {
              void runTransform('stretch', factor);
            },
          }))}
        />
        <IconMenu
          size="sm"
          glyph="arpeggiate"
          label={t('editor.tools.arpeggiate')}
          testId="roll-arpeggiate"
          items={TOOL_STEPS.map((each) => ({
            id: each.key,
            label: t(`editor.snaps.${each.key}`),
            onSelect: () => {
              void runNoteTool({ do: 'arpeggiate', step: step(each.beats) });
            },
          }))}
        />
        <IconMenu
          size="sm"
          glyph="strum"
          label={t('editor.tools.strum')}
          testId="roll-strum"
          items={[
            {
              id: 'up',
              label: t('editor.strumUp'),
              onSelect: () => {
                void runNoteTool({ do: 'strum', spread: strum });
              },
            },
            {
              // ⚠ A negative spread strums downwards.
              id: 'down',
              label: t('editor.strumDown'),
              onSelect: () => {
                void runNoteTool({ do: 'strum', spread: -strum });
              },
            },
          ]}
        />
        <IconMenu
          size="sm"
          glyph="chop"
          label={t('editor.tools.chop')}
          testId="roll-chop"
          items={TOOL_STEPS.map((each) => ({
            id: each.key,
            label: t(`editor.snaps.${each.key}`),
            onSelect: () => {
              void runNoteTool({ do: 'chop', piece: step(each.beats) });
            },
          }))}
        />
        <IconMenu
          size="sm"
          glyph="chord"
          label={t('editor.tools.chord')}
          testId="roll-chord"
          items={CHORDS.map((shape) => ({
            id: shape.key,
            label: t(`editor.chords.${shape.key}`),
            onSelect: () => {
              void runNoteTool({ do: 'chord', intervals: [...shape.intervals] });
            },
          }))}
        />
        {/* ⛔ TASK-437R: the rest of FL Studio's tools menu — articulation (lengths), ends
            to the grid, one step long, levels, Limit. Each one edit. */}
        <IconMenu
          size="sm"
          glyph="noteTools"
          label={t('editor.moreTools')}
          testId="roll-more"
          items={moreItems}
        />
      </div>
      {/* ⛔ B5-8 — what the actions will touch, said only when it is true. */}
      {across > 1 && notesChosen === 0 && (
        <span className="wavelyne-roll-name" data-testid="roll-across" role="status">
          {t('editor.acrossClips', { count: across })}
        </span>
      )}
      <VRule />

      {/* ⛔ The switches: icon toggles — gray, white under the pointer, green on. */}
      <div className="wavelyne-kit-group" role="group" aria-label={t('editor.scale')}>
        {/* ⛔ TASK-387B: a Pattern Rack row's part has no clip to repeat. */}
        {view.clip !== null && (
          <IconToggle
            size="sm"
            glyph="repeat"
            label={t('editor.repeat')}
            on={view.looping}
            testId="roll-loop"
            onChange={(on) => {
              if (view.clip !== null) void editNote({ do: 'setRepeat', clip: view.clip, on });
            }}
          />
        )}
        {/* ⛔⛔ SCALE LOCK — B5-9: the button only DRAWS the state; every note that
            enters the model asks `Project::in_key`. */}
        <IconToggle
          size="sm"
          glyph="scaleLock"
          label={t('editor.scaleLock')}
          description={t('editor.scaleLockWhy')}
          on={view.scaleLock}
          testId="roll-scale-lock"
          onChange={(on) => {
            void editNote({ do: 'setScaleLock', on });
          }}
        />
        {/* ⛔ TASK-437T: the roll follows the playhead — the arrangement's own Follow, shared. */}
        <IconToggle
          size="sm"
          glyph="follow"
          label={t('editor.follow')}
          on={following}
          testId="roll-follow"
          onChange={setFollowPlayhead}
        />
        <IconToggle
          size="sm"
          glyph="fold"
          label={t('editor.fold')}
          shortcut={chord('editor.fold')}
          on={folded}
          testId="roll-fold"
          onChange={setFolded}
        />
        <IconToggle
          size="sm"
          glyph="velocity"
          label={t('editor.velocity')}
          shortcut={chord('editor.velocityLane')}
          on={velocityLane}
          testId="roll-velocity"
          onChange={setVelocityLane}
        />
        {/* ⛔ B5-2, B5-3: per-note velocity deviation and chance, each off by default. */}
        <IconToggle
          size="sm"
          glyph="deviation"
          label={t('editor.deviation')}
          shortcut={chord('editor.deviationLane')}
          on={deviationLane}
          testId="roll-deviation"
          onChange={setDeviationLane}
        />
        <IconToggle
          size="sm"
          glyph="chance"
          label={t('editor.chance')}
          shortcut={chord('editor.chanceLane')}
          on={chanceLane}
          testId="roll-chance"
          onChange={setChanceLane}
        />
      </div>
      <VRule />

      {/* ⛔ The scale writes through to the PROJECT — FR-021. */}
      <Dropdown
        label={t('editor.scale')}
        hideLabel
        value={String(view.scale.root)}
        width="4.5em"
        testId="roll-scale-root"
        options={PITCH_NAMES.map((name, at) => ({ value: String(at), label: name }))}
        onChange={(root) => {
          void editNote({ do: 'setScale', root: Number(root), kind: view.scale.kind });
        }}
      />
      <Dropdown
        label={t('editor.scaleKind')}
        hideLabel
        value={view.scale.kind}
        width="9em"
        testId="roll-scale-kind"
        options={SCALE_KINDS.map((kind) => ({ value: kind, label: t(SCALE_KEYS[kind]) }))}
        onChange={(kind) => {
          void editNote({ do: 'setScale', root: view.scale.root, kind });
        }}
      />
      {/* ⛔⛔ GHOST NOTES — B5-1: one control for both modes; `setGhostOf` re-reads. */}
      <Dropdown
        label={t('editor.ghosts')}
        hideLabel
        value={ghostOf.of === 'clip' ? ghostOf.clip : ghostOf.of}
        width="10em"
        testId="roll-ghosts"
        options={[
          ...GHOST_MODES.map((mode) => ({ value: mode, label: t(`editor.ghostModes.${mode}`) })),
          ...ghostChoices.map((choice) => ({
            value: choice.clip,
            label: t('editor.ghostClip', { clip: choice.name, track: choice.trackName }),
          })),
        ]}
        onChange={(picked) => {
          void setGhostOf(
            picked === 'none'
              ? { of: 'none' }
              : picked === 'rack'
                ? { of: 'rack' }
                : { of: 'clip', clip: picked },
          );
        }}
      />
      {/* ⛔ CC lanes — FR-021: the menu only OPENS one; a lane the pattern holds
          always shows. */}
      <IconMenu
        size="sm"
        glyph="addLane"
        label={t('editor.addCcLane')}
        testId="roll-cc-picker"
        items={[
          // ⛔ TASK-437R/437T: the note's own lanes, shown or hidden from here.
          ...NOTE_LANES.map((lane, at) => {
            const shown = shownLanes[at] === true;
            return {
              id: lane.id,
              label: t(shown ? `editor.hide${lane.word}` : `editor.show${lane.word}`),
              onSelect: () => {
                lane.set(!shown);
              },
            };
          }),
          ...COMMON_CC.map((controller) => ({
            id: String(controller),
            label: ccName(t, controller),
            onSelect: () => {
              openCcLane(controller);
            },
          })),
        ]}
      />
      {/* ⛔ The way INTO the drum grid — TASK-057: it writes to the TRACK. */}
      <IconButton
        size="sm"
        glyph="drumGrid"
        label={t('editor.drumKit')}
        testId="roll-as-drums"
        onClick={() => {
          void editNote({ do: 'setDrumKit', track: view.track, on: true });
        }}
      />
      <span className="wavelyne-region-fill" aria-hidden="true" />
    </div>
  );
}
