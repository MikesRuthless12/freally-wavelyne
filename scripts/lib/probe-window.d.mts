/**
 * ⛔ **Types for the part of `probe-window.mjs` the showcase tours share**
 * (`showcase/steps.ts`, TASK-679B): where a producer presses a track's header
 * to select it, written once for the probes and the filmed hand alike.
 * ⚠ Hand-written and minimal, the rule `files.d.mts` keeps: only what
 * TypeScript imports.
 */

type Box = { x: number; y: number; width: number; height: number };

/**
 * Where on a track header a press selects the track — the empty stretch of its
 * name line, clear of the name, the keys and the splitter — relative to the
 * header's own box, or `null` where it has no ground to press.
 */
export function headerGround(boxes: {
  header: Box | null;
  line: Box | null;
  fill: Box | null;
}): { x: number; y: number } | null;
