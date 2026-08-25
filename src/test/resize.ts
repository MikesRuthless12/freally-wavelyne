/**
 * A `ResizeObserver` for jsdom, which has neither one nor any layout to feed
 * it.
 *
 * ⚠ **Fireable on purpose.** A stub that only exists to stop
 * "ResizeObserver is not defined" lets a component mount and then makes every
 * assertion about resizing vacuous — the observer never fires, so the code
 * under test never runs and the test goes green having exercised nothing. TRAP
 * 1: a test that has never been red has never been tested.
 *
 * So this one records its callbacks and `fireResize` invokes them with a width
 * the test chose. What it cannot do is prove a real browser lays anything out
 * that way; that is `resize.spec.ts`'s job, in Chromium, at eight widths.
 */

interface Registration {
  readonly callback: ResizeObserverCallback;
  readonly observer: ResizeObserver;
  readonly elements: Set<Element>;
}

const registrations = new Set<Registration>();

/** The `ResizeObserver` the test environment installs. */
export class TestResizeObserver implements ResizeObserver {
  private readonly registration: Registration;

  constructor(callback: ResizeObserverCallback) {
    this.registration = { callback, observer: this, elements: new Set() };
    registrations.add(this.registration);
  }

  observe(target: Element): void {
    this.registration.elements.add(target);
  }

  unobserve(target: Element): void {
    this.registration.elements.delete(target);
  }

  disconnect(): void {
    this.registration.elements.clear();
    registrations.delete(this.registration);
  }
}

/**
 * Tells every observer watching `element` that it is now `width` wide.
 *
 * ⚠ Only `contentRect.width` and `.height` are filled in. Everything else on a
 * `ResizeObserverEntry` — the border-box and device-pixel arrays — is left
 * absent rather than faked, so a component that starts depending on one fails
 * loudly here instead of quietly agreeing with a number this file invented.
 */
export function fireResize(element: Element, width: number, height = 600): void {
  const entry = {
    target: element,
    contentRect: { width, height, top: 0, left: 0, right: width, bottom: height, x: 0, y: 0 },
  } as unknown as ResizeObserverEntry;

  for (const registration of registrations) {
    if (!registration.elements.has(element)) continue;
    registration.callback([entry], registration.observer);
  }
}

/** Forgets every observer. Called between tests so one file cannot leak into the next. */
export function resetResizeObservers(): void {
  registrations.clear();
}
