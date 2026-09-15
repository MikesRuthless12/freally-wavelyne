/**
 * The application.
 *
 * ⛔ **The window is borderless from TASK-016**, so everything a user sees —
 * including the titlebar and the − □ ✕ — is drawn here. There is no operating
 * system chrome to fall back on: an exception thrown above this component
 * leaves a window that cannot be closed or moved, which is why `ErrorBoundary`
 * (TASK-024B) sits outside it in `main.tsx` rather than inside.
 *
 * ⛔ **Three rows, and the middle one takes everything left over.** The
 * titlebar and the status strip are fixed-height chrome; `AppFrame` is
 * `flex: 1`. That is what makes the strip at the bottom worth having at all —
 * it is 22 px where the footer it replaced was around 60, and every pixel of
 * the difference went to the arrangement, which is the thing a producer
 * actually works in.
 *
 * ⚠ **There is no theme control and no language control on this screen**, by
 * owner's decision on 2026-08-25. Both live in Settings, where every other
 * preference already lived — the pair in the footer were a *second* set of the
 * same controls, and the language one had already caused the bug where a
 * picker that forgot the choice on relaunch sat beside one that remembered it.
 */

import { AppFrame } from './components/layout/AppFrame';
import { Eula } from './components/eula/Eula';
import { SessionCard } from './components/share/SessionCard';
import { Timelapse } from './components/share/Timelapse';
import { Settings } from './components/settings/Settings';
import { CutSweep } from './components/motion/Cut';
import { StatusBar } from './components/status/StatusBar';
import { useStatusHints } from './components/status/hints';
import { Titlebar } from './components/titlebar/Titlebar';
import { useShortcuts } from './lib/useShortcuts';
import { closeAgreement, useAgreementOpen, useEulaAccepted } from './state/eula';
import { useThemeSweep } from './state/theme';

export default function App() {
  const sweep = useThemeSweep();

  // ⛔ **One listener for the whole application**, attached here because this
  // is the only component that is mounted for the entire session. See
  // `components/status/hints.ts` for why it is delegated rather than a pair of
  // props on every control.
  useStatusHints();

  // ⛔ § F-27: **nothing works until the user chooses Agree.** The frame renders
  // behind the gate — there is nothing in it yet and hiding it would only make
  // the first frame after acceptance a flash of layout — but the gate's scrim
  // covers the window and the shortcut dispatcher below refuses to act.
  const accepted = useEulaAccepted();
  const readingAgreement = useAgreementOpen();

  // ⛔ **One dispatcher, reading the one table**, and it is shared with a
  // detached panel's window — see `lib/useShortcuts.ts`. Nothing else in the
  // product attaches a `keydown` listener: two listeners that both think they
  // own a chord is how a key starts doing two things, or one thing twice.
  useShortcuts(accepted);

  return (
    <div className="flex h-full flex-col">
      {/* ⛔ The theme swap rides the cut — § F-22's third use of it. The sweep
          sits above everything and passes input straight through; under
          `prefers-reduced-motion` it renders nothing at all and the theme simply
          changes. */}
      {sweep !== null && <CutSweep direction={sweep} />}

      {/* ⚠ § F-21: on a first run the splash completes and hands off to the
          agreement, not to the arrangement. */}
      {!accepted && <Eula />}
      {accepted && readingAgreement && <Eula review onClose={closeAgreement} />}

      <Titlebar />

      <Settings />
      {/* ⛔ The session card — TASK-121. Mounted here beside Settings, which is
          what makes the whole feature reachable at all. */}
      <SessionCard />
      {/* ⛔ The Session Timelapse — TASK-120. Mounted beside the card for the
          same reason: a dialog nobody renders is a feature nobody can reach,
          which is this project's signature defect. */}
      <Timelapse />

      <AppFrame />

      {/* ⛔ **Outside `AppFrame`, and last.** The frame is `flex: 1` and takes
          everything above; this is `flex: none` at `--statusbar-height` and
          runs the full width of the window. Inside the frame it would be
          squeezed by a splitter drag and would stop short of both edges. */}
      <StatusBar />
    </div>
  );
}
