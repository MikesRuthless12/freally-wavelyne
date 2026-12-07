/**
 * ⛔ **Phase M13's four faces drawn here** (TASK-654): Wavelyne Voice Changer, Reverb, Plate and
 * Room — each draws every one of its controls (the panel's grid stands aside, `ownControls.ts`).
 */

import type { ComponentType } from 'react';

import type { PanelParam } from '../../../bindings/PanelParam';

import { PlateFace, ReverbFace, RoomFace } from './SpaceFaces';
import { VoiceChangerFace } from './VoiceChangerFace';

import './m13b.css';

export interface M13bFaceProps {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/** The four, by device id. */
export const M13B_FACES: Readonly<Record<string, ComponentType<M13bFaceProps>>> = {
  voice_changer: VoiceChangerFace,
  reverb: ReverbFace,
  plate: PlateFace,
  room: RoomFace,
};
