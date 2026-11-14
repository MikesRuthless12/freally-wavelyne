/**
 * ⛔⛔ **THE WAVETABLE EDITOR'S SEAM, FROM THE FACE'S SIDE** — TASK-674 (TASK-663's commands):
 * a freehand stroke written over its frame at the editor's frame size; each process's command
 * carrying what it takes, in the shape the engine reads (`commands_cross_the_seam_as_json`).
 */
import { describe, expect, it } from 'vitest';

import { FRAME, strokeOver, type EditorCommand } from './editorCommands';
import { processOf } from './TableEditor';

describe('a freehand stroke', () => {
  it('is the frame at the editor’s size where the stroke did not reach', () => {
    const flat = Array.from({ length: 512 }, () => 0.25);
    const drawn = strokeOver(flat, []);
    expect(drawn).toHaveLength(FRAME);
    expect(drawn.every((v) => Math.abs(v - 0.25) < 1e-9)).toBe(true);
  });

  it('writes its line over the span it crossed, held to ±1', () => {
    const flat = Array.from({ length: 512 }, () => 0);
    const drawn = strokeOver(flat, [
      [0.25, -2],
      [0.5, 1],
    ]);
    const at = (x: number) => drawn[Math.round(x * (FRAME - 1))] ?? NaN;
    expect(at(0.25)).toBe(-1);
    expect(at(0.5)).toBe(1);
    expect(at(0.375)).toBeCloseTo(0, 1);
    expect(at(0.75)).toBe(0);
    expect(at(0.1)).toBe(0);
  });

  it('draws a stroke made right to left as well as left to right', () => {
    const flat = Array.from({ length: 64 }, () => 0);
    const drawn = strokeOver(flat, [
      [0.8, 1],
      [0.6, -1],
    ]);
    expect(drawn[Math.round(0.8 * (FRAME - 1))]).toBe(1);
    expect(drawn[Math.round(0.6 * (FRAME - 1))]).toBe(-1);
  });
});

describe('a process', () => {
  it('carries what it takes, whole and in range', () => {
    expect(processOf('normaliseEach', 5)).toEqual({ kind: 'normaliseEach' });
    expect(processOf('fadeEdges', 10)).toEqual({ kind: 'fadeEdges', width: 0.1 });
    expect(processOf('lowPass', 32.4)).toEqual({ kind: 'lowPass', keep: 32 });
    expect(processOf('reduceRate', 0)).toEqual({ kind: 'reduceRate', factor: 1 });
    expect(processOf('copySpectrum', 1)).toEqual({ kind: 'copySpectrum', from: 0 });
    expect(processOf('blurFrames', 0)).toEqual({ kind: 'blurFrames', radius: 1 });
  });

  it('crosses the seam as the engine reads it', () => {
    const command: EditorCommand = {
      op: 'process',
      process: processOf('lowPass', 12),
    };
    // ⚠ The engine's own test reads exactly this (`commands_cross_the_seam_as_json`).
    expect(JSON.stringify(command)).toBe('{"op":"process","process":{"kind":"lowPass","keep":12}}');
    const formula: EditorCommand = { op: 'formula', text: 'sin(2*pi*x)', frame: 3 };
    expect(JSON.parse(JSON.stringify(formula))).toEqual({
      op: 'formula',
      text: 'sin(2*pi*x)',
      frame: 3,
    });
  });
});
