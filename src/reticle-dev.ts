// Dev-only. Imported automatically by @reticlehq/vite-plugin, so you do not need to import it.
// Self-guards on import.meta.env.DEV, so it is a no-op in a production build.
import { registerCapabilities, registerStore } from '@reticlehq/react';

import { useRoom } from './state/room';
import { usePerf } from './state/perf';
import { useProject } from './state/seam';
import { useTransport } from './state/transport';
import { useUpdates } from './state/updates';

if (import.meta.env.DEV) {
  // ⛔ **Reticle cannot find these on its own, by design.** Its auto-discovery walks the fiber tree
  // for stores handed to React through a provider. Every store in `src/state/` is a module-scope
  // Zustand singleton, which nothing in the tree points at — so without the lines below,
  // `reticle_state` reads empty forever while every other part of the install reports green.
  //
  // ⚠ Pass the STORE, not `() => store.getState()`. The store form wires `subscribe` as well, so a
  // mutation emits a state diff; the getter form is read-only and produces empty diffs in silence.
  //
  // Four of thirty, chosen to match the testids below rather than to be complete: the project state
  // the whole app hangs off, and the three flows that have testids to drive. Add a store here when a
  // flow you actually replay needs it.
  registerStore('project', useProject);
  registerStore('transport', useTransport);
  registerStore('room', useRoom);
  registerStore('updates', useUpdates);
  // TASK-638's performance meter: `detail` is whether its ▾ popover is open (the per-track timing armed).
  registerStore('perf', usePerf);

  registerCapabilities({
    testids: [
      'app-frame',
      'perf-meter',
      'perf-open',
      'transport',
      'room-panel',
      'room-make',
      'room-join',
      'settings',
      'updates-check',
      'updates-at-launch',
      'splash-figure',
    ],
    signals: [], // names you pass to reticle.signal()
    stores: ['project', 'transport', 'room', 'updates', 'perf'],
  });
}
