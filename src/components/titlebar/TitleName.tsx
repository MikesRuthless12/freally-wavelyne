/**
 * ⛔⛔ **THE NAME IN THE TITLE BAR, PLAIN TEXT** — TASK-1341 (the owner, 2026-12-04, a fleet
 * rule: *"keep the titlebar that changes color with the app and keep the name inside the
 * titlebar"*; *"Plain text"*; *"like Desktop apps"*). *Freally Wavelyne* in the app's font and
 * the theme's text colour, with the build beside it, muted, as the wordmark carried it. It
 * replaces the carved, extruded wordmark, which stood still from TASK-679O and is retired now.
 * `titleName.test.tsx` holds it.
 */

import { tagOf } from '../../lib/version';

/** The product name. ⚠ A brand, so it is not translated. */
const NAME = 'Freally Wavelyne';

export function TitleName({ version }: { readonly version: string }) {
  return (
    // ⚠ A brand and a build read left to right in every language: in Arabic the version would
    // otherwise land on the far side of the name.
    <span className="wavelyne-title-name" dir="ltr" data-testid="title-name">
      <span className="wavelyne-title-name__name">{NAME}</span>
      <span className="wavelyne-title-name__version">{tagOf(version)}</span>
    </span>
  );
}
