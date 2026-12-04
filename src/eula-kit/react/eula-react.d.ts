/**
 * The Freally EULA kit's React layer, typed. See `eula-react.js` for what each piece draws.
 * ⛔ Synced, never edited (`check-eula-kit.mjs`).
 */

import type { KeyboardEventHandler, ReactElement, Ref } from 'react';

import type { EulaWords } from '../core/eula.js';

export function EulaText(props: {
  /** The agreement, Markdown (the app's `EULA.md`). */
  readonly text: string;
  /** What a reader is told the box is. */
  readonly label: string;
  /** Called once, when the reader reaches the end (or at once, with nothing to scroll). */
  readonly onEnd?: (() => void) | undefined;
}): ReactElement;

export function EulaForm(props: {
  readonly words: EulaWords;
  /** The agreement, Markdown (the app's `EULA.md`). */
  readonly text: string;
  readonly onAgree?: (() => void) | undefined;
  readonly onDecline?: (() => void) | undefined;
  /** Agree is held while the app records it. */
  readonly busy?: boolean | undefined;
  /** What went wrong recording it, said, or nothing. */
  readonly error?: string | null | undefined;
  /** The agreement read again: one Close, nothing to accept. */
  readonly review?: boolean | undefined;
  readonly onClose?: (() => void) | undefined;
  /** The panel (the dialog), for the app's focus trap. */
  readonly panelRef?: Ref<HTMLDivElement> | undefined;
  readonly onKeyDown?: KeyboardEventHandler<HTMLDivElement> | undefined;
}): ReactElement;

export function EulaNotice(props: {
  readonly title: string;
  readonly body: string;
  /** Its one button's word. */
  readonly action: string;
  readonly onAction?: (() => void) | undefined;
  readonly panelRef?: Ref<HTMLDivElement> | undefined;
  readonly onKeyDown?: KeyboardEventHandler<HTMLDivElement> | undefined;
}): ReactElement;
