/**
 * The splash window's entry point.
 *
 * ⛔ **A whole separate window and a whole separate bundle.** It loads the
 * artwork, the stylesheet beside it, `Splash` and the fleet's cursor, and nothing
 * else — no i18next, no design tokens, no application. It is the first thing
 * decoded on a cold start and every kilobyte here is a kilobyte before the first
 * frame.
 *
 * ⚠ **Rust owns the deadline, not this page.** `Splash` calls `splash_finished`
 * when the jump ends, and `main.rs` force-closes the window on a timer anyway —
 * because a JavaScript error in here would otherwise leave the application's own
 * window hidden for ever, with no way to reach it.
 */

import { createRoot } from 'react-dom/client';

import { mountCursor } from '../cursor-kit/cursor.js';
import '../cursor-kit/cursor.css';
import './window.css';
import { Splash } from './Splash';

// ⛔⛔ **THE FLEET'S CURSOR, IN THIS WINDOW TOO** — `/code-review`, 2026-10-28.
// ▶ Only `main.tsx` mounted it, so the first window of every cold start showed
// the system's arrow: the one thing the owner's rule says never shows, *"not
// even for a frame"*. ⚠ Here, before the render, as the kit's README asks; the
// kit is synced from `Freally Bugs/cursor-kit` and never edited here.
//
// ⚠ **No `reducedMotion` handed in**, unlike `main.tsx`: this bundle never loads
// `state/motion`. `Splash.tsx` writes the producer's *Reduce* onto
// `html[data-motion]`, which is what the kit asks by default, beside the
// system's setting. `splash.cursor.test.ts` holds the order.
mountCursor();

const container = document.getElementById('splash-root');
if (container !== null) {
  createRoot(container).render(<Splash />);
}
