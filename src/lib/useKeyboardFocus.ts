/**
 * ⛔⛔ **Whether the focus an element holds is the keyboard's — told by the press** (TASK-385; the
 * fleet's WebKit rule, Freally Flipcopy's soft keys). A focus that a pointer's press on the
 * element brought is the press's; any other is the keyboard's. ⛔ **Never `:focus-visible` asked
 * in the focus handler**: WebKit has not set it yet when the focus event runs, so a handler asking
 * it is told no and a Tab never rings.
 *
 * ⚠ The press is forgotten as its gesture ends (its click, or a cancel) and as the focus reads it,
 * so a press that brought no focus — on the element already focused, or prevented — never takes
 * the next Tab's ring away. ⚠ Captured, so a handler that stops the press (the stage's
 * `liveKeys.ts`) still tells it. ⚠ Only the element's own focus counts, never one bubbling up
 * from inside it.
 *
 * Spread the handlers on the element: `const [keyboard, handlers] = useKeyboardFocus();` — the
 * stage (`stage/StageView.tsx`) and Grain Layers' cross-section (`devices/grainlayers/
 * CrossSection.tsx`) draw their own ring while `keyboard` is true.
 */

import { useRef, useState, type FocusEvent, type PointerEvent } from 'react';

export function useKeyboardFocus() {
  const pressed = useRef(false);
  const [keyboard, setKeyboard] = useState(false);
  const forget = () => {
    pressed.current = false;
  };
  const handlers = {
    onPointerDownCapture: (event: PointerEvent<HTMLElement>) => {
      pressed.current = document.activeElement !== event.currentTarget;
    },
    onClickCapture: forget,
    onPointerCancelCapture: forget,
    onFocus: (event: FocusEvent<HTMLElement>) => {
      if (event.target !== event.currentTarget) return;
      setKeyboard(!pressed.current);
      forget();
    },
    onBlur: (event: FocusEvent<HTMLElement>) => {
      if (event.target === event.currentTarget) setKeyboard(false);
    },
  };
  return [keyboard, handlers] as const;
}
