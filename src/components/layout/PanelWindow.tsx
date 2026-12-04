/**
 * ⛔ **One region, in a window of its own** — TASK-063A, FR-008.
 *
 * *"Multi-window — editors, mixer and room detachable to a second display."*
 * A P1 requirement since before Phase 1, which had no task until the owner
 * asked for it on 2026-08-26.
 *
 * ⛔ **THIS IS THE SAME REGION, NOT A COPY OF IT.** The header and the contents
 * both come from the tables `AppFrame` draws from — `regionMeta` for the name
 * and the glyph, `contentFor` for what is inside. A second implementation would be
 * a mixer that is the real mixer in one window and a stale near-copy in the
 * other, which is the worst possible failure for a feature whose entire point
 * is that the detached panel *is* the panel.
 *
 * ⛔ **A titlebar of its own, because the window has no decorations.** Every
 * Wavelyne window is borderless — see `Titlebar` — so a detached panel that drew
 * no bar would be a rectangle that cannot be moved and cannot be closed. This
 * is the small version: drag anywhere, a button that puts the region back where
 * it came from — and, for a panel with a titlebar toggle, a ✕ that hides the
 * window and leaves the panel living there (TASK-398B).
 *
 * ⚠ **No EULA gate here, and that is not an omission.** § F-27's *"nothing
 * works until Agree"* is enforced at the one place a panel can be opened from —
 * the button inside the main window, which does not exist until the frame does.
 * A second gate would be a second copy of the rule.
 *
 * ⚠ **No transport bar and no panel buttons.** They belong to the application,
 * and a second set of them in every detached window is § F-34's *"the button IS
 * the state"* broken five ways at once.
 */

import { useTranslation } from 'react-i18next';

import { ErrorBoundary } from '../report/ErrorBoundary';
import { StatusBar } from '../status/StatusBar';
import { useStatusHints } from '../status/hints';
import { startWindowDrag } from '../titlebar/windowDrag';
import { closePanelWindow, dockPanel, regionMeta } from '../../state/layout';
import { isPoppable, type DetachableId } from '../../state/preferences';
import { useEulaAccepted } from '../../state/eula';
import { useShortcuts } from '../../lib/useShortcuts';
import { RetroIndicator } from '../retro/RetroIndicator';
import { useRetroBackground } from '../../retro/background';

import { Region } from './Region';
import { contentFor } from './regionContent';

export function PanelWindow({ region }: { region: DetachableId }) {
  const { t } = useTranslation();
  // ⚠ **`regionMeta`, not `PANELS`.** The arrangement is detachable and is
  // deliberately not a panel, so a lookup in the titlebar's list would leave its
  // own window with no name and no glyph. See `ARRANGEMENT_REGION`.
  const panel = regionMeta(region);

  // ⛔ **The status bar answers here too**, and it is delegated exactly as it is
  // in the main window. See `components/status/hints.ts`.
  useStatusHints();

  // ⛔ **Every chord works in this window as well** — a detached piano roll
  // whose `Mod+U` did nothing would be an editor with half its gestures
  // missing. ⚠ The gate is read rather than assumed: the preference is loaded
  // in this webview like any other.
  //
  // ⚠ `false` is *"this window does not own the application chrome"*: the
  // panel row and Settings stay with the main window, because they write
  // per-machine preferences only one window draws. See `useShortcuts`.
  useShortcuts(useEulaAccepted(), false);
  // ⛔ TASK-482: Retro Record's indicator is drawn here too — a panel window must never cover it.
  useRetroBackground(false);

  // ⛔ **There is no `panel === undefined` branch any more, and its absence is
  // the point.** It used to be here, answering a `regionMeta` that could return
  // nothing — which meant a region added to `DETACHABLE_IDS` without a name
  // opened a window that drew an empty rectangle and said nothing. `regionMeta`
  // is now total over `DetachableId`, so `tsc` refuses the omission instead.
  const title = t(panel.labelKey);

  return (
    <div
      className="wavelyne-panel-window flex h-full flex-col"
      data-testid="panel-window"
      data-panel={region}
    >
      {/* ⛔ B-17: shown, never a button here — this window draws no Retro panel to open. */}
      <RetroIndicator opens={false} />
      <header
        data-testid="panel-titlebar"
        data-hint={t('panels.attachHint')}
        className="wavelyne-drag-region wavelyne-panel-titlebar"
        onMouseDown={startWindowDrag}
      >
        <span className="wavelyne-panel-title">{title}</span>
        <span className="flex-1" aria-hidden="true" />
        {/* ⛔ **Dock it back into the main window** — and since TASK-398B that is
            its remembered home, shown there (`dockPanel`). */}
        <button
          type="button"
          className="wavelyne-region-detach"
          data-testid="panel-attach"
          title={t('panels.attach')}
          aria-label={t('panels.attach')}
          onClick={() => {
            dockPanel(region);
          }}
        >
          ⇲
        </button>
        {/* ⛔⛔ **THE WINDOW'S OWN CLOSE: IT HIDES, AND THE PANEL STAYS A WINDOW**
            — TASK-398B (owner, 2026-11-02: *"the window's own close hides it
            again"*). Its titlebar toggle opens it again where it was left.
            ⚠ Only for a panel with a toggle: the arrangement and the prompter
            have none, so a ✕ that hid one would leave nothing in the main
            window to bring it back — their way home is the dock beside it. */}
        {isPoppable(region) && (
          <button
            type="button"
            className="wavelyne-region-detach"
            data-testid="panel-close"
            title={t('panels.close')}
            aria-label={t('panels.close')}
            data-hint={t('panels.closeHint')}
            onClick={() => {
              closePanelWindow(region);
            }}
          >
            ✕
          </button>
        )}
      </header>

      {/* ⛔ CRB17: **below the bar, inside a boundary of its own**, so a panel
          that throws leaves the bar — the only way to move this window or put
          the region back — mounted and uncovered. */}
      <ErrorBoundary belowTitlebar="panel">
        {/* ⚠ **No `detach` prop.** A window that is already detached cannot
          detach further, and a button that did nothing would be worse than no
          button. The way back is the one in the bar above. */}
        <Region
          glyph={panel.glyph}
          title={title}
          hint={t(panel.hintKey)}
          testId={`region-${region}`}
        >
          {contentFor(region)}
        </Region>

        {/* ⛔ **The status bar comes too, and it answers about THIS window.** It
          reads `data-region` and `data-hint` with `closest` from whatever the
          pointer is over, and in a detached window the region is everything
          the pointer can be over — so the answers are about the panel a
          producer is actually looking at. A window with no strip would be the
          one place in the product where pointing at a control tells you
          nothing. */}
        <StatusBar />
      </ErrorBoundary>
    </div>
  );
}
