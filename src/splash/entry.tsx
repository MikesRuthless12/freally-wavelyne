/**
 * The splash window's entry point.
 *
 * ⛔ **A whole separate window and a whole separate bundle.** It loads the
 * artwork, the stylesheet beside it and `Splash`, and nothing else — no i18next,
 * no design tokens, no application. It is the first thing decoded on a cold
 * start and every kilobyte here is a kilobyte before the first frame.
 *
 * ⚠ **Rust owns the deadline, not this page.** `Splash` calls `splash_finished`
 * when the jump ends, and `main.rs` force-closes the window on a timer anyway —
 * because a JavaScript error in here would otherwise leave the application's own
 * window hidden for ever, with no way to reach it.
 */

import { createRoot } from 'react-dom/client';

import './window.css';
import { Splash } from './Splash';

const container = document.getElementById('splash-root');
if (container !== null) {
  createRoot(container).render(<Splash />);
}
