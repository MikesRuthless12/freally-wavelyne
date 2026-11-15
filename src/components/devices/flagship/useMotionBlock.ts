/**
 * ⛔⛔ **THE MODULATION BLOCK, READ AND WRITTEN** — TASK-654: what Wavelyne Phaser's and Wavelyne
 * Filter's controls cannot hold (the rhythm's pattern, the sixteen steps, the drawn cycle), read
 * from the device (`motion_block_get`) and written back whole, **one undo step a gesture**
 * (`motion_block_set`), the siren's way:
 *
 * - **built on the block the face read** (`basedOn`): one the device answers *moved* — an undo or a
 *   peer landed first — is read again and the change made once more on it, never written over it;
 * - **read again whenever the project moves under it** (`whenOpenPanelFollows`): an undo, a redo,
 *   a peer's edit.
 *
 * ⚠ One per face, shared by its editors (`MotionEditor.tsx`).
 */

import { useCallback, useEffect, useRef, useState } from 'react';

import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';
import { whenOpenPanelFollows } from '../openPanel';

import type { MotionBlock } from './motion';

/** What `motion_block_set` answers: the panel as the write left it, or the quiet *moved*. */
type MotionAnswer = ParamChanged | { readonly moved: true };

/** A change to the block, or `null` for none. */
export type BlockChange = (block: MotionBlock) => MotionBlock | null;

export interface MotionBlockState {
  /** The block as the device holds it, or `null` before the first read (and with no engine). */
  readonly block: MotionBlock | null;
  /** ⛔ One undo step: the change, on the block the face read. */
  readonly write: (change: BlockChange) => Promise<void>;
  /** The backend's sentence for a refused write, or `null`. */
  readonly refused: string | null;
}

/** ⛔ **The block, read and written** — one per face, shared by its editors. */
export function useMotionBlock(track: string, device: string): MotionBlockState {
  const [block, setBlock] = useState<MotionBlock | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const shown = useRef<MotionBlock | null>(null);
  /** ⚠ Which read is the newest, so an older answer landing late never draws the older block. */
  const ticket = useRef(0);

  const read = useCallback(async (): Promise<MotionBlock | null> => {
    ticket.current += 1;
    const asked = ticket.current;
    const held =
      (await callBackend<MotionBlock | null>('motion_block_get', { track, device })) ?? null;
    if (asked === ticket.current) {
      shown.current = held;
      setBlock(held);
    }
    return held;
  }, [track, device]);

  useEffect(() => {
    void read();
    return whenOpenPanelFollows(async () => {
      await read();
    });
  }, [read]);

  const write = useCallback(
    async (change: BlockChange): Promise<void> => {
      let basedOn = shown.current;
      for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
        const next = change(basedOn);
        if (next === null) return;
        // ⚠ The write takes a ticket too, so a read asked before it is dropped rather than drawn.
        ticket.current += 1;
        shown.current = next;
        setBlock(next);
        const { value: answer, error } = await callBackendResult<MotionAnswer>('motion_block_set', {
          track,
          device,
          basedOn,
          block: next,
        });
        if (answer === undefined) {
          setRefused(error ?? null);
          await read();
          return;
        }
        if (!('moved' in answer)) {
          setRefused(null);
          landParamChanged(device, answer);
          return;
        }
        basedOn = await read();
      }
    },
    [track, device, read],
  );

  return { block, write, refused };
}
