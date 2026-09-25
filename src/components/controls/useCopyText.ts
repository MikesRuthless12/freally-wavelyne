/**
 * ⛔ **Copy a string to the clipboard, and say whether it landed.**
 *
 * ▶ The room code and the crash report each wrote their own copy of this, with
 * the same `copied` flag and the same refusal handling. One definition means a
 * copy button cannot claim success in one place and not another.
 *
 * ⚠ **A refusal clears the flag rather than reporting an error.** Clipboard
 * access can be refused — a webview that was not granted it — and the text is
 * always on screen and selectable beside the button, so it is a reason to select
 * it by hand, not a failure a producer needs to read. Saying nothing at all
 * would be worse: a lingering *Copied* would leave them believing they had it.
 */

import { useCallback, useState } from 'react';

export function useCopyText(): {
  readonly copied: boolean;
  readonly copy: (text: string) => void;
} {
  const [copied, setCopied] = useState(false);
  const copy = useCallback((text: string) => {
    void navigator.clipboard
      .writeText(text)
      .then(() => {
        setCopied(true);
      })
      .catch(() => {
        setCopied(false);
      });
  }, []);
  return { copied, copy };
}
