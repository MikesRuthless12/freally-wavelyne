/**
 * ⛔ **The shared editor gesture layer** — TASK-054, FR-021.
 *
 * *"Written once and consumed by the piano roll, the drum grid, the automation
 * lane and the arrangement. A second implementation of any of these is a
 * defect."*
 *
 * ⚠ **That is the requirement, not the state of the tree.** Today the piano
 * roll is the only surface `PointerGesture` drives; the arrangement's `Timeline`
 * runs a pointer state machine of its own and takes only `afterMarquee` from
 * here, and the drum grid and the automation lane read a press their own way.
 * `commands` is the part every editor shares — both stores and the shortcut
 * dispatcher resolve an editor key through it.
 *
 * Three pieces, and the split is the point:
 *
 * | | what it owns |
 * |---|---|
 * | `pointer` | what a press, a drag and a release MEAN — marquee, move, copy, edge-resize |
 * | `selection` | what a click and a marquee do to a selection |
 * | `commands` | what an editor key asks for, once `lib/shortcuts` has resolved it |
 *
 * ⚠ **None of them knows about ticks, pitches, pixels or React.** A surface
 * hit-tests its own content and converts its own units; this decides what the
 * producer asked for. That is what lets one module serve a note grid and a
 * two-hour timeline without either of them bending to the other.
 */

export {
  kindOf,
  marqueeRect,
  overlaps,
  PointerGesture,
  NO_MODIFIERS,
  THRESHOLD_PX,
  type Grab,
  type GestureKind,
  type Modifiers,
  type Motion,
  type Point,
  type Rect,
} from './pointer';

export {
  afterClick,
  afterMarquee,
  clickIntent,
  targetsOf,
  toggle,
  type ClickIntent,
} from './selection';

export { commandFor, duplicateOffset, isEditorAction, type EditorCommand } from './commands';
