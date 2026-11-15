/**
 * ⛔ **Phase M13's six faces, by device** — TASK-654: Wavelyne Tape, Clipper, Chorus, Phaser,
 * Flanger and Filter. Each draws every one of its device's controls (`OWN_CONTROLS` lists them),
 * turning each through the panel's one door (`onParam`).
 */

import type { ComponentType } from 'react';

import type { PanelParam } from '../../../bindings/PanelParam';

import { ChorusFace } from './ChorusFace';
import { ClipperFace } from './ClipperFace';
import { FilterFace } from './FilterFace';
import { FlangerFace } from './FlangerFace';
import { PhaserFace } from './PhaserFace';
import { TapeFace } from './TapeFace';

import './flagship.css';

/** What each of the six takes. */
export interface FlagshipFaceProps {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/** ⛔ The six faces, by the device's type id. */
export const FLAGSHIP_FACES: Readonly<Record<string, ComponentType<FlagshipFaceProps>>> = {
  tape: TapeFace,
  clipper: ClipperFace,
  chorus: ChorusFace,
  phaser: PhaserFace,
  flanger: FlangerFace,
  filter: FilterFace,
};
