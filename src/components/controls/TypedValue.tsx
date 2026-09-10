/**
 * The typed-value editor a right-click opens on a knob or a fader.
 *
 * ⛔ **Not `window.prompt`.** A native prompt is a modal dialog that blocks the
 * whole webview — it stops the render loop, and in a DAW it would stop the
 * user's ability to press *stop* while it is up. It is also unstyleable,
 * untranslatable, and on some platforms it is simply ignored.
 *
 * ⚠ **A number typed into a control is untrusted input like any other.**
 * `"1e400"` parses to `Infinity`, `"0x20"` parses to 32 in some readings and
 * NaN in others, and an empty string parses to 0 — which on a gain control is
 * silence and on a frequency control is a filter that does nothing. Nothing is
 * committed unless it is finite, and the caller clamps it to the range.
 */

import { useEffect, useRef, useState } from 'react';

import { parseTyped } from './gesture';

export function TypedValue({
  label,
  value,
  onCommit,
  onCancel,
}: {
  label: string;
  value: number;
  onCommit: (value: number) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState(() => String(Math.round(value * 1000) / 1000));
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    // ⚠ Selected, not merely focused: the point of typing a value is to replace
    // the one that is there, and making the user clear it first is a small
    // insult repeated hundreds of times a session.
    field.current?.select();
  }, []);

  const commit = () => {
    const parsed = parseTyped(text);
    if (parsed === null) {
      onCancel();
      return;
    }
    onCommit(parsed);
  };

  return (
    <input
      ref={field}
      type="text"
      inputMode="decimal"
      aria-label={label}
      value={text}
      className="wavelyne-typed-value"
      onChange={(event) => {
        setText(event.target.value);
      }}
      onKeyDown={(event) => {
        // ⛔ `stopPropagation`: the application's shortcut dispatcher is on
        // `window`, and although `isTyping` already spares text fields, a
        // control that swallows its own keys cannot be wrong about it later.
        event.stopPropagation();
        if (event.key === 'Enter') commit();
        if (event.key === 'Escape') onCancel();
      }}
      // ⚠ Committing on blur rather than cancelling: a user who types a value
      // and clicks away meant the value. Cancelling would silently discard it.
      onBlur={commit}
    />
  );
}
