/**
 * The application.
 *
 * ⛔ **The window is borderless from TASK-016**, so everything a user sees —
 * including the titlebar and the − □ ✕ — is drawn here. There is no operating
 * system chrome to fall back on, so the titlebar has to outlive anything that
 * throws. ⛔ CRB17: everything below it is inside an `ErrorBoundary` of its
 * own, so a panel that fails to render leaves ✕, − and the drag region where
 * they were. The one in `main.tsx` is the last resort, for the titlebar itself.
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
import { ErrorBoundary } from './components/report/ErrorBoundary';
import { Eula } from './components/eula/Eula';
import { UpdateConsent } from './components/updates/UpdateConsent';
import { UpdatePrompt } from './components/updates/UpdatePrompt';
import { SessionCard } from './components/share/SessionCard';
import { Timelapse } from './components/share/Timelapse';
import { Settings } from './components/settings/Settings';
import { CutSweep } from './components/motion/Cut';
import { StatusBar } from './components/status/StatusBar';
import { Announcer } from './components/a11y/Announcer';
import { useStatusHints } from './components/status/hints';
import { Titlebar } from './components/titlebar/Titlebar';
import { RetroIndicator } from './components/retro/RetroIndicator';
import { RetroRecord } from './components/retro/RetroRecord';
import { useRetroBackground } from './retro/background';
import { useShortcuts } from './lib/useShortcuts';
import { closeAgreement, useAgreementOpen, useEulaAccepted } from './state/eula';
import { usePreferences } from './state/preferences';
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
  // detached panel's window — see `lib/useShortcuts.ts`. ⚠ It is not the only
  // `keydown` listener — a drag, the clip menu, the floating prompter,
  // push-to-talk and the on-screen keyboard each listen for their own keys —
  // but it is the only one that reads the chord table: two listeners that both
  // think they own a chord is how a key starts doing two things, or one thing
  // twice.
  //
  // ⛔⛔ **AND IT IS SILENT BEHIND THE TWO GATES, NOT JUST THE AGREEMENT.**
  //
  // ▶ `UpdateConsent` asks once, before anything opens a socket, and its
  // scrim covers the window exactly as the agreement's does. ⛔ A scrim stops
  // POINTER events and nothing else — so `Space` still started the transport,
  // `B` still chose the blade and `Mod`+`2` still swapped the centre, behind a
  // dialog that was supposed to be blocking the application. ⚠ Found by
  // `patterns.spec.ts`: its click sat retrying against the scrim for two and a
  // half minutes while its keyboard case sailed straight through.
  //
  // ⚠ **Both gates, one flag, because they are the same rule**: a modal the
  // producer has not answered yet owns the window.
  const asked = usePreferences((state) => state.updateCheckAsked);
  useShortcuts(accepted && asked);
  // ⛔ TASK-481–483: Retro Record's status, and its opt-in triggers — this window owns them.
  useRetroBackground(true);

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

      {/* ⛔⛔ CRB17: **everything below the titlebar is inside a boundary of
          its own.** A render throw here draws the report under the bar and
          leaves ✕ mounted and uncovered; before, the only boundary was outside
          `App` and a blank panel took the window's close button with it. */}
      <ErrorBoundary belowTitlebar="app">
        {/* ⛔⛔ **THE LAUNCH UPDATE OFFER, AND IT HAD NOWHERE TO BE DRAWN.**
          ▶ `checkAtLaunch()` has run from `main.tsx` since TASK-128 and sets
          the `found` phase -- but the only thing rendering that phase was the
          Settings panel, so an opted-in producer was offered an update that
          appeared nowhere unless they happened to open Settings and scroll to
          Updates. "A dialog nobody renders is a feature nobody can reach",
          two comments below, and this was that.
          ⚠ **Behind the agreement gate.** Nothing may sit over the EULA: a
          modal above the one screen whose whole point is that nothing works
          until it is answered. */}
        {/* ⛔⛔ **THE CONSENT QUESTION COMES FIRST, AND BEFORE ANY REQUEST.**
          ▶ Owner's decision 2026-09-16: ask once rather than defaulting the
          launch check on, so the About page's "no automatic connections of any
          kind" stays literally true. ⚠ Ordered above `UpdatePrompt` because a
          producer who has not been asked yet cannot have an offer to be shown --
          the check that would produce one is refused in Rust until they answer. */}
        {accepted && <UpdateConsent />}
        {accepted && <UpdatePrompt />}

        <Settings />
        {/* ⛔ The session card — TASK-121. Mounted here beside Settings, which is
          what makes the whole feature reachable at all. */}
        <SessionCard />
        {/* ⛔ The Session Timelapse — TASK-120. Mounted beside the card for the
          same reason: a dialog nobody renders is a feature nobody can reach,
          which is this project's signature defect. */}
        <Timelapse />
        {/* ⛔ Wavelyne Retro Record's panel — TASK-481. */}
        <RetroRecord />

        <AppFrame />

        {/* ⛔ **Outside `AppFrame`, and last.** The frame is `flex: 1` and takes
          everything above; this is `flex: none` at `--statusbar-height` and
          runs the full width of the window. Inside the frame it would be
          squeezed by a splitter drag and would stop short of both edges. */}
        <StatusBar />
        {/* ⛔ TASK-1343 (2): what changes, said to a screen reader. */}
        <Announcer />
      </ErrorBoundary>
      {/* ⛔⛔ **Retro Record's indicator, outside every boundary and above every layer** —
          TASK-482: while it captures or holds, it cannot be hidden. */}
      <RetroIndicator />
    </div>
  );
}
