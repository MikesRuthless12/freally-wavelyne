/**
 * ⛔ **THE LABEL A MENU ITEM CARRIES WHEN IT NAMES A GESTURE.**
 *
 * ⚠ **Extracted from `FileMenu.tsx` on 2026-09-09**, when Undo and Redo moved to
 * the Edit menu and two components needed it. It is a hook in a component file
 * otherwise, which `react-refresh` refuses — and this repository fixes that by
 * extraction rather than by silencing the rule. See `megabytes.ts`, `hueOf.ts`.
 */
import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';

/**
 * The gesture an undo would reverse, in the producer's language.
 *
 * ⚠ Rust sends a **key**, not a sentence. It has no locale, and eighteen
 * catalogues live on this side of the seam.
 */
export function useGesture(): (key: string | null | undefined, fallback: string) => string {
  const { t } = useTranslation();
  return useCallback(
    (key, fallback) => {
      // ⛔ **A separate key when there is no gesture, not an empty one.**
      // `project.undo` is a *sentence about a gesture* — `"Undo {{gesture}}"` in
      // English, `"Отменить: {{gesture}}"` in Russian, `"{{gesture}} を元に戻す"` in
      // Japanese. Rendering it with nothing to name leaves a dangling colon, a
      // stranded object particle, or a lowercase fragment, in fourteen of the
      // eighteen catalogues.
      //
      // ⚠ Interpolating an empty string and collapsing whitespace was tried
      // first and is not enough: it removes the space and never the
      // punctuation, so Russian read `"Отменить:"` and Japanese `"を元に戻す"`.
      // ⛔ The label a menu item carries when it names nothing is its own
      // string in every language, and eighteen translations is the price.
      if (key === null || key === undefined) return t(`${fallback}Plain`);
      return t(fallback, { gesture: t(key) });
    },
    [t],
  );
}
