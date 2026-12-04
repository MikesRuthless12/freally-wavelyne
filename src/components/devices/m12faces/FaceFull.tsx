/**
 * ⛔ **A face the engine had no room for says so** (`state/faces`' `full`, the generic picture's
 * own note) — rather than a still picture that looks live. ⚠ Nothing while the face is live, or
 * while the bank had room.
 */

import { useTranslation } from 'react-i18next';

import { useFaces, type LiveFace } from '../../../state/faces';

export function FaceFull({ live }: { readonly live: LiveFace | undefined }) {
  const { t } = useTranslation();
  const full = useFaces((state) => state.full);
  if (live !== undefined || !full) return null;
  return (
    <p className="wavelyne-face-note" data-testid="face-full">
      {t('devices.faces.full')}
    </p>
  );
}
