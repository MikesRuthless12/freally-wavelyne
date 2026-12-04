import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

import {
  type Browser,
  type CDPSession,
  type Locator,
  type Page,
  chromium,
  expect,
} from '@playwright/test';

import { TakeClock, frameIndices, jpegSize, peekFrames } from '../scripts/lib/showcase-take.mjs';

/**
 * ⛔ **The camera and the hand** (TASK-679B; the standing rule of 2026-10-05,
 * *EVERY FEATURE FILMED IN THE REAL APP*). Freally MIDI Master's
 * `showcase/director.ts`, ported: the real release window over CDP, a drawn
 * cursor, eased moves, typing at a person's pace, title cards and captions
 * drawn in the page, and the window's own frames cut into a looping WebM.
 * `scripts/showcase.mjs` starts the app, answers its first run, docks the
 * Explorer and the Editor into the main window and hands the page over in
 * `SHOWCASE_PAGE`.
 *
 * ⛔ **The hand is drawn into the page because a recording has no pointer.**
 * Playwright's mouse is CDP input, not the OS cursor: the owner's own mouse is
 * never moved, and nothing would show where a press lands. ▶ **Wavelyne's own
 * cursor is filmed where it shows** (the fleet cursor, `src/cursor-kit`): CDP's
 * mouse events reach it, so its ring follows the hand, and the drawn arrow
 * steps aside wherever the ring is on screen. It stands in only where the ring
 * hands over to a cursor the system draws (a resize edge, a text field, the
 * wavetable editor's crosshair), which no recording can see.
 *
 * ⛔ **Every drawn layer takes no pointer** (`pointer-events: none`): Wavelyne
 * Wavetable's modulation drop asks `document.elementFromPoint` what is under
 * the hand, and a layer that answered would swallow the drop.
 *
 * ▶ **What is Wavelyne's own here.** Several pages: the camera films whichever
 * page the hand is on (`Director.onto`), so Freally MIDI Master's window — a
 * page of its own debugger, never Wavelyne's — can be filmed inside the same
 * take, its frames fitted into the take's size. A pause (`Camera.pause`) cuts an
 * off-camera step out of the take. No root zoom to undo: Wavelyne scales with
 * `--ui-scale`, so boxes are true CSS pixels (the layer still follows a zoom if
 * one is ever set).
 */

/** The largest frame the screencast sends; a maximized window is scaled into it. */
const VIDEO = { width: 1920, height: 1080 } as const;
const FPS = 30;
/** Wavelyne's green, where the page's own token cannot be read. */
const ACCENT = 'rgb(121, 217, 32)';
/** The take's ground, for a frame of another size fitted inside it (`#0b0e0b`). */
const GROUND = '0x0b0e0b';

type Point = { x: number; y: number };

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

// ── the app ────────────────────────────────────────────────────────────────

/**
 * The release window's main page, as `scripts/showcase.mjs` left it: past the
 * first run, maximized, dark, the Explorer and the Editor docked in.
 */
export async function openApp(): Promise<{ browser: Browser; page: Page; director: Director }> {
  const endpoint = process.env.SHOWCASE_CDP;
  if (!endpoint)
    throw new Error('SHOWCASE_CDP is not set: run `npm run showcase`, which starts the app');
  const wanted = process.env.SHOWCASE_PAGE;
  const browser = await chromium.connectOverCDP(endpoint);
  let page: Page | null = null;
  const deadline = Date.now() + 30_000;
  while (!page && Date.now() < deadline) {
    const pages = browser.contexts().flatMap((context) => context.pages());
    page =
      pages.find((p) => p.url() === wanted) ??
      pages.find((p) => /^(https?|tauri):\/\//.test(p.url()) && !p.url().includes('splash')) ??
      null;
    if (!page) await sleep(500);
  }
  if (!page) throw new Error(`no WebView2 page served the app's main window (${wanted ?? '?'})`);
  await page.waitForLoadState('domcontentloaded');
  await expect(page.getByTestId('transport-play')).toBeVisible({ timeout: 60_000 });
  const director = new Director(page);
  await director.ready();
  return { browser, page, director };
}

/**
 * ⛔ **Freally MIDI Master's own window, inside Wavelyne**: the page its web
 * view serves on its own debugger (`SHOWCASE_PLUGIN_CDP`, MIDI Master's
 * `FMM_WEBVIEW_CDP_PORT`). Its editor must already be open (its card's Open).
 * ⛔ Never a silent fallback: if no page comes up, the tour stops and says so.
 */
export async function openPlugin(): Promise<{ browser: Browser; page: Page }> {
  const endpoint = process.env.SHOWCASE_PLUGIN_CDP;
  if (!endpoint) throw new Error('SHOWCASE_PLUGIN_CDP is not set: run `npm run showcase`');
  const deadline = Date.now() + 45_000;
  let browser: Browser | null = null;
  while (!browser && Date.now() < deadline) {
    browser = await chromium.connectOverCDP(endpoint).catch(() => null);
    if (!browser) await sleep(1000);
  }
  if (!browser) {
    throw new Error(
      `Freally MIDI Master's window answered no debugger on ${endpoint} within 45 s: its editor ` +
        'did not open, its web view came up blank, or its build has no `cdp` hook ' +
        '(FMM_WEBVIEW_CDP_PORT, nih-plug-webview). The take stops here rather than film around it.',
    );
  }
  let page: Page | null = null;
  while (!page && Date.now() < deadline) {
    page = browser.contexts().flatMap((context) => context.pages())[0] ?? null;
    if (!page) await sleep(500);
  }
  if (!page) throw new Error(`Freally MIDI Master's debugger on ${endpoint} served no page`);
  await page.waitForLoadState('domcontentloaded');
  return { browser, page };
}

// ── the hand ───────────────────────────────────────────────────────────────

/** Runs in the page: the arrow, the press ring and the key badge. */
function installCursor(accentFallback: string) {
  const id = 'showcase-cursor';
  if (document.getElementById(id)) return;
  const accent =
    getComputedStyle(document.documentElement).getPropertyValue('--color-primary').trim() ||
    accentFallback;
  const top = '2147483647';

  // Everything drawn goes in one layer that cancels any zoom on the root, so a
  // box at `left: x` is drawn at the window's own x (MIDI Master, 2026-10-12).
  const layer = document.createElement('div');
  layer.id = 'showcase-layer';
  Object.assign(layer.style, {
    position: 'fixed',
    left: '0',
    top: '0',
    width: '0',
    height: '0',
    pointerEvents: 'none',
    zIndex: top,
  });
  const unzoom = () => {
    const root = Number.parseFloat(getComputedStyle(document.documentElement).zoom) || 1;
    layer.style.zoom = String(1 / root);
  };
  unzoom();
  new MutationObserver(unzoom).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['style'],
  });
  document.body.appendChild(layer);

  // The app's own ring is the cursor wherever it shows; the drawn arrow only
  // where the ring hands over to a cursor the system draws.
  const aside = document.createElement('style');
  aside.textContent =
    'html:has(.freally-cursor[data-shown]:not([data-native])) #showcase-cursor { visibility: hidden; }';
  document.head.appendChild(aside);

  const cursor = document.createElement('div');
  cursor.id = id;
  Object.assign(cursor.style, {
    position: 'fixed',
    left: '0',
    top: '0',
    width: '28px',
    height: '28px',
    pointerEvents: 'none',
    zIndex: top,
    filter: 'drop-shadow(0 2px 3px rgba(0,0,0,0.55))',
    transformOrigin: '3px 2px',
    willChange: 'transform',
  });
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('width', '28');
  svg.setAttribute('height', '28');
  const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  path.setAttribute('d', 'M3 2 L3 19.6 L7.7 15.5 L10.7 22.2 L13.8 20.8 L10.9 14.3 L17.2 14.3 Z');
  path.setAttribute('fill', 'white');
  path.setAttribute('stroke', 'rgb(11, 14, 11)');
  path.setAttribute('stroke-width', '1.4');
  path.setAttribute('stroke-linejoin', 'round');
  svg.appendChild(path);
  cursor.appendChild(svg);
  layer.appendChild(cursor);

  let x = 0;
  let y = 0;
  const place = () => {
    cursor.style.transform = `translate(${x - 3}px, ${y - 2}px)`;
  };
  document.addEventListener(
    'mousemove',
    (event) => {
      x = event.clientX;
      y = event.clientY;
      place();
    },
    { capture: true, passive: true },
  );
  document.addEventListener(
    'mousedown',
    (event) => {
      const ring = document.createElement('div');
      Object.assign(ring.style, {
        position: 'fixed',
        left: `${event.clientX - 20}px`,
        top: `${event.clientY - 20}px`,
        width: '40px',
        height: '40px',
        borderRadius: '50%',
        border: `3px solid ${accent}`,
        boxShadow: `0 0 12px ${accent}`,
        pointerEvents: 'none',
        zIndex: top,
      });
      layer.appendChild(ring);
      void ring
        .animate(
          [
            { transform: 'scale(0.3)', opacity: 1 },
            { transform: 'scale(1.35)', opacity: 0 },
          ],
          { duration: 520, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' },
        )
        .finished.then(() => ring.remove());
      cursor.animate(
        [
          { transform: `translate(${x - 3}px, ${y - 2}px) scale(1)` },
          { transform: `translate(${x - 3}px, ${y - 2}px) scale(0.82)` },
          { transform: `translate(${x - 3}px, ${y - 2}px) scale(1)` },
        ],
        { duration: 220, easing: 'ease-out' },
      );
    },
    { capture: true, passive: true },
  );

  const badge = document.createElement('div');
  badge.id = `${id}-keys`;
  Object.assign(badge.style, {
    position: 'fixed',
    left: '50%',
    top: '42%',
    transform: 'translate(-50%, -50%)',
    padding: '10px 18px',
    borderRadius: '12px',
    background: 'rgba(9, 12, 9, 0.9)',
    border: `1px solid ${accent}`,
    boxShadow: '0 10px 30px rgba(0,0,0,0.5)',
    color: 'rgb(238, 244, 234)',
    font: '600 20px/1.2 "Inter Variable", Inter, "Segoe UI", system-ui, sans-serif',
    letterSpacing: '0.02em',
    pointerEvents: 'none',
    zIndex: top,
    opacity: '0',
  });
  layer.appendChild(badge);
}

/** Runs in the page: show `label` in the key badge for `ms`. */
function flashKeys({ label, ms }: { label: string; ms: number }) {
  const badge = document.getElementById('showcase-cursor-keys');
  if (!badge) return;
  badge.textContent = label;
  badge.animate(
    [{ opacity: 0 }, { opacity: 1, offset: 0.12 }, { opacity: 1, offset: 0.82 }, { opacity: 0 }],
    { duration: ms, easing: 'ease-out' },
  );
}

/**
 * Runs in the page: the promos' caption across the foot of the frame and their
 * full-frame title card, built like the cursor.
 */
function installCaptions(accentFallback: string) {
  if (document.getElementById('showcase-caption')) return;
  const accent =
    getComputedStyle(document.documentElement).getPropertyValue('--color-primary').trim() ||
    accentFallback;
  const top = '2147483646';
  const font = '"Inter Variable", Inter, "Segoe UI", system-ui, sans-serif';

  const caption = document.createElement('div');
  caption.id = 'showcase-caption';
  Object.assign(caption.style, {
    position: 'fixed',
    left: '50%',
    bottom: '26px',
    transform: 'translateX(-50%)',
    maxWidth: '80%',
    padding: '14px 28px 16px',
    borderRadius: '14px',
    background: 'rgba(6, 9, 6, 0.92)',
    borderLeft: `4px solid ${accent}`,
    boxShadow: '0 14px 40px rgba(0,0,0,0.6)',
    color: 'rgb(241, 246, 238)',
    textAlign: 'center',
    pointerEvents: 'none',
    zIndex: top,
    opacity: '0',
  });
  const line = document.createElement('div');
  Object.assign(line.style, { font: `800 30px/1.15 ${font}`, letterSpacing: '0.01em' });
  const sub = document.createElement('div');
  Object.assign(sub.style, {
    font: `600 17px/1.3 ${font}`,
    color: accent,
    marginTop: '6px',
    letterSpacing: '0.04em',
    textTransform: 'uppercase',
  });
  caption.append(line, sub);
  const layer = document.getElementById('showcase-layer') ?? document.body;
  layer.appendChild(caption);

  const card = document.createElement('div');
  card.id = 'showcase-card';
  Object.assign(card.style, {
    position: 'fixed',
    inset: '0',
    display: 'flex',
    flexDirection: 'column',
    alignItems: 'center',
    justifyContent: 'center',
    gap: '18px',
    background: 'radial-gradient(ellipse at center, rgba(14,22,12,0.94) 0%, rgba(3,5,3,0.98) 70%)',
    pointerEvents: 'none',
    // ⚠ Over the hand: a title card is a cut away from the app.
    zIndex: '2147483647',
    opacity: '0',
  });
  const kicker = document.createElement('div');
  Object.assign(kicker.style, {
    font: `700 20px/1 ${font}`,
    color: accent,
    letterSpacing: '0.42em',
    textTransform: 'uppercase',
  });
  const title = document.createElement('div');
  Object.assign(title.style, {
    font: `900 76px/1.05 ${font}`,
    color: 'rgb(244, 248, 241)',
    letterSpacing: '-0.01em',
    textAlign: 'center',
    textShadow: `0 0 36px ${accent}`,
  });
  const rule = document.createElement('div');
  Object.assign(rule.style, {
    width: '120px',
    height: '4px',
    borderRadius: '2px',
    background: accent,
    boxShadow: `0 0 18px ${accent}`,
  });
  const tag = document.createElement('div');
  Object.assign(tag.style, {
    font: `600 26px/1.3 ${font}`,
    color: 'rgb(207, 216, 202)',
    textAlign: 'center',
  });
  card.append(kicker, title, rule, tag);
  layer.appendChild(card);
}

/** Runs in the page: `title` (and `sub` under it) across the foot for `ms`. */
function showCaption({ title, sub, ms }: { title: string; sub: string; ms: number }) {
  const caption = document.getElementById('showcase-caption');
  if (!caption) return;
  const [line, under] = Array.from(caption.children) as HTMLElement[];
  if (!line || !under) return;
  line.textContent = title;
  under.textContent = sub;
  under.style.display = sub ? 'block' : 'none';
  for (const running of caption.getAnimations()) running.cancel();
  caption.animate(
    [
      { opacity: 0, transform: 'translate(-50%, 18px)' },
      { opacity: 1, transform: 'translate(-50%, 0)', offset: 0.1 },
      { opacity: 1, transform: 'translate(-50%, 0)', offset: 0.9 },
      { opacity: 0, transform: 'translate(-50%, 8px)' },
    ],
    { duration: ms, easing: 'ease-out' },
  );
}

/** Runs in the page: the title card over the whole frame for `ms`. */
function showCard({
  kicker,
  title,
  tag,
  ms,
}: {
  kicker: string;
  title: string;
  tag: string;
  ms: number;
}) {
  const card = document.getElementById('showcase-card');
  if (!card) return;
  const [k, t, , g] = Array.from(card.children) as HTMLElement[];
  if (!k || !t || !g) return;
  k.textContent = kicker;
  t.textContent = title;
  g.textContent = tag;
  card.animate(
    [
      { opacity: 0, transform: 'scale(1.04)' },
      { opacity: 1, transform: 'scale(1)', offset: 0.14 },
      { opacity: 1, transform: 'scale(1)', offset: 0.86 },
      { opacity: 0, transform: 'scale(0.99)' },
    ],
    { duration: ms, easing: 'ease-out' },
  );
}

const easeInOut = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

/**
 * The hand that moves through a tour. Every gesture is paced for a person
 * watching: moves glide on a slight arc and take longer the further they go, a
 * press lands, pauses, then presses, and text is typed a key at a time.
 */
export class Director {
  private at: Point = { x: 0, y: 0 };
  private camera: Camera | null = null;
  /** Where the hand was on each page it has been on. */
  private readonly places = new Map<Page, Point>();

  constructor(public page: Page) {}

  async ready(): Promise<void> {
    const { width, height } = await this.page.evaluate(() => ({
      width: innerWidth,
      height: innerHeight,
    }));
    this.at = this.places.get(this.page) ?? { x: width * 0.6, y: height * 0.55 };
    await this.page.evaluate(installCursor, ACCENT);
    await this.page.evaluate(installCaptions, ACCENT);
    await this.page.mouse.move(this.at.x, this.at.y);
  }

  /** The camera that follows the hand from page to page ({@link onto}). */
  films(camera: Camera): void {
    this.camera = camera;
  }

  /**
   * ⛔ **The hand moves to another page** — another window — and the camera
   * with it: Freally MIDI Master's own window, and back.
   */
  async onto(page: Page): Promise<void> {
    if (page === this.page) return;
    this.places.set(this.page, this.at);
    this.page = page;
    await this.ready();
    await this.camera?.follow(page);
  }

  /** Where a locator's centre is, on screen. */
  async centre(target: Locator): Promise<Point> {
    await target.scrollIntoViewIfNeeded();
    const box = await target.boundingBox();
    if (!box) throw new Error(`nothing to point at: ${target.toString()}`);
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }

  /** Glide to `target`: an eased path with a slight bow, like a hand. */
  async moveTo(target: Locator | Point, ms?: number): Promise<void> {
    const to = 'x' in target ? target : await this.centre(target);
    const from = this.at;
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const distance = Math.hypot(dx, dy);
    if (distance < 1) return;
    const duration = ms ?? Math.min(1100, Math.max(380, 260 + distance * 0.6));
    const bow = Math.min(60, distance * 0.08);
    const nx = -dy / distance;
    const ny = dx / distance;
    const start = Date.now();
    for (;;) {
      const t = Math.min(1, (Date.now() - start) / duration);
      const e = easeInOut(t);
      const arc = Math.sin(Math.PI * e) * bow;
      await this.page.mouse.move(from.x + dx * e + nx * arc, from.y + dy * e + ny * arc);
      if (t >= 1) break;
      await sleep(10);
    }
    this.at = to;
  }

  /** Point, settle, press — held for `hold` ms, as a played key is. */
  async click(target: Locator | Point, hold = 90): Promise<void> {
    await this.moveTo(target);
    await sleep(160);
    await this.page.mouse.down();
    await sleep(hold);
    await this.page.mouse.up();
    await sleep(320);
  }

  /**
   * Choose `value` in a native `<select>`, saying so in the badge.
   *
   * ⚠ **Never clicked open**: WebView2 draws a native select's list in a window
   * of its own, which the screencast cannot see (Settings ▸ Appearance's theme
   * is one). The hand points at it and the value is set as the keyboard would.
   */
  async choose(select: Locator, value: string, label: string): Promise<void> {
    await this.moveTo(select);
    await sleep(250);
    await this.page.evaluate(flashKeys, { label, ms: 1500 });
    await select.selectOption(value);
    await sleep(1100);
  }

  /** Point at something and rest there, so a viewer can find it. */
  async point(target: Locator | Point, rest = 700): Promise<void> {
    await this.moveTo(target);
    await sleep(rest);
  }

  /** Type into whatever has focus, a key at a time, at a person's uneven pace. */
  async type(text: string): Promise<void> {
    for (const ch of text) {
      await this.page.keyboard.type(ch);
      await sleep(60 + Math.random() * 70);
    }
  }

  /** Press a shortcut and show it in the badge (`label` defaults to the keys). */
  async press(keys: string, label = keys.replace(/\+/g, ' + ')): Promise<void> {
    await this.page.evaluate(flashKeys, { label, ms: 1400 });
    await sleep(250);
    await this.page.keyboard.press(keys);
    await sleep(900);
  }

  /** A caption across the foot for `ms`; the hand carries on under it. */
  async caption(title: string, sub = '', ms = 2800): Promise<void> {
    await this.page.evaluate(showCaption, { title, sub, ms });
  }

  /** A full-frame title card, held for `ms` before the hand moves again. */
  async card(kicker: string, title: string, tag: string, ms: number): Promise<void> {
    await this.page.evaluate(showCard, { kicker, title, tag, ms });
    await sleep(ms);
  }

  /** Press on `target`, move by (`dx`, `dy`) at a hand's pace, let go: a knob turned. */
  async drag(target: Locator | Point, dx: number, dy: number, ms = 900): Promise<void> {
    await this.moveTo(target);
    const from = this.at;
    await this.trace([from, { x: from.x + dx, y: from.y + dy }], ms);
  }

  /**
   * ⛔ **Press, follow `points` at a hand's pace, let go**: a curve sketched, a
   * table drawn, a source dragged onto a knob. The press is at the first point
   * (the hand glides there first) and the release at the last.
   */
  async trace(points: readonly Point[], ms = 1200): Promise<void> {
    const [first] = points;
    if (!first) return;
    await this.moveTo(first);
    await sleep(160);
    await this.page.mouse.down();
    // the path's length, so the hand's pace is even along it
    const legs = points.slice(1).map((to, i) => {
      const from = points[i] ?? first;
      return { from, to, length: Math.hypot(to.x - from.x, to.y - from.y) };
    });
    const total = legs.reduce((sum, leg) => sum + leg.length, 0) || 1;
    const start = Date.now();
    for (;;) {
      const t = Math.min(1, (Date.now() - start) / ms);
      let along = easeInOut(t) * total;
      let leg = legs[legs.length - 1];
      for (const each of legs) {
        if (along <= each.length) {
          leg = each;
          break;
        }
        along -= each.length;
      }
      if (leg) {
        const k = leg.length === 0 ? 1 : Math.min(1, along / leg.length);
        await this.page.mouse.move(
          leg.from.x + (leg.to.x - leg.from.x) * k,
          leg.from.y + (leg.to.y - leg.from.y) * k,
        );
      }
      if (t >= 1) break;
      await sleep(16);
    }
    const last = points[points.length - 1] ?? first;
    await this.page.mouse.move(last.x, last.y);
    this.at = last;
    await sleep(120);
    await this.page.mouse.up();
    await sleep(300);
  }

  async hold(ms: number): Promise<void> {
    await sleep(ms);
  }
}

// ── the camera ─────────────────────────────────────────────────────────────

type Frame = { jpeg: Buffer; at: number };

/**
 * The windows' own frames, as the compositor paints them (CDP
 * `Page.startScreencast`), cut into a constant-rate WebM.
 *
 * ⚠ **A screencast sends a frame only when something changed**, so each frame
 * is held until the next one's time — a still screen is still in the video for
 * exactly as long as it was on screen (`frameIndices`).
 */
export class Camera {
  private frames: Frame[] = [];
  private session: CDPSession | null = null;
  private lastWall = 0;
  private posterAt: number | null = null;
  private readonly marks: Record<string, number> = {};
  private readonly clock = new TakeClock();

  constructor(private page: Page) {}

  async roll(): Promise<void> {
    this.session = await this.page.context().newCDPSession(this.page);
    const session = this.session;
    session.on('Page.screencastFrame', (frame) => {
      void session.send('Page.screencastFrameAck', { sessionId: frame.sessionId }).catch(() => {});
      if (session !== this.session) return;
      const at = this.clock.frame(frame.metadata.timestamp ?? Date.now() / 1000);
      if (at === null) return;
      this.frames.push({ jpeg: Buffer.from(frame.data, 'base64'), at });
      this.lastWall = Date.now() / 1000;
    });
    await session.send('Page.startScreencast', {
      format: 'jpeg',
      quality: 92,
      maxWidth: VIDEO.width,
      maxHeight: VIDEO.height,
      everyNthFrame: 1,
    });
  }

  /** Stop filming the page in hand; frames from it no longer count. */
  private async stopRolling(): Promise<void> {
    const session = this.session;
    this.session = null;
    if (!session) return;
    await session.send('Page.stopScreencast').catch(() => {});
    await session.detach().catch(() => {});
  }

  /** ⛔ Film another page from now on — the window the hand went to. */
  async follow(page: Page): Promise<void> {
    if (page === this.page && this.session) return;
    await this.stopRolling();
    this.page = page;
    await this.roll();
  }

  /** ⛔ Cut what follows out of the take, until {@link resume}: an off-camera step. */
  pause(): void {
    this.clock.pause(Date.now() / 1000);
  }

  /** Film again; the screencast is restarted, so the first frame is the page as it is now. */
  async resume(): Promise<void> {
    this.clock.resume(Date.now() / 1000);
    await this.stopRolling();
    await this.roll();
  }

  /**
   * This moment, in seconds from the take's first frame, written to
   * `<name>.json` beside it: a promo's beat drops on `drop`, its end card is `end`.
   */
  mark(name: string): void {
    this.marks[name] = this.clock.mark(Date.now() / 1000, name);
  }

  /** The frame on screen now becomes the video's poster (default: the last). */
  poster(): void {
    this.posterAt = this.frames.length - 1;
  }

  /** Stop, and write `<name>.webm` and `<name>.jpg` to `SHOWCASE_OUT`. */
  async cut(name: string): Promise<string> {
    if (!this.session) throw new Error('the camera never rolled');
    const stopWall = Date.now() / 1000;
    await this.stopRolling();
    const frames = this.frames;
    const first = frames[0];
    const last = frames[frames.length - 1];
    if (!first || !last) throw new Error(`${name}: the screencast sent no frames`);
    const out = process.env.SHOWCASE_OUT ?? join(process.cwd(), 'target', 'showcase', 'videos');
    mkdirSync(out, { recursive: true });
    const end = last.at + (this.clock.pausedAt === null ? stopWall - this.lastWall : 0);
    const times = frames.map((frame) => frame.at);
    // `SHOWCASE_PEEK=1`: a frame every two seconds beside the video, to check a
    // take (where the hand landed) without playing it.
    if (process.env.SHOWCASE_PEEK) {
      const peek = join(out, `${name}-peek`);
      mkdirSync(peek, { recursive: true });
      for (const { second, index } of peekFrames(times, end)) {
        const frame = frames[index];
        if (frame) writeFileSync(join(peek, `${String(second).padStart(3, '0')}s.jpg`), frame.jpeg);
      }
    }
    const poster = frames[this.posterAt ?? frames.length - 1] ?? last;
    writeFileSync(join(out, `${name}.jpg`), poster.jpeg);
    const file = join(out, `${name}.webm`);
    await encode(frames, frameIndices(times, end, FPS), file);
    if (Object.keys(this.marks).length > 0) {
      writeFileSync(
        join(out, `${name}.json`),
        `${JSON.stringify({ seconds: end - first.at, marks: this.marks }, null, 2)}\n`,
      );
    }
    return file;
  }
}

/**
 * Playwright's own ffmpeg (mjpeg in, VP8 WebM out), from its browser cache.
 *
 * ⚠ **The revision OUR Playwright names, not the newest there.** The cache is
 * shared by every repo's Playwright, and a sibling's `ffmpeg-1013` encodes VP9
 * only: every take died "Encoder not found" (MIDI Master, 2026-10-12).
 */
function ffmpegPath(): string {
  if (process.env.SHOWCASE_FFMPEG) return process.env.SHOWCASE_FFMPEG;
  const cache =
    process.env.PLAYWRIGHT_BROWSERS_PATH ??
    join(process.env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local'), 'ms-playwright');
  const pinned = join(process.cwd(), 'node_modules', 'playwright-core', 'browsers.json');
  const ours = existsSync(pinned)
    ? (
        JSON.parse(readFileSync(pinned, 'utf8')) as {
          browsers: { name: string; revision: string }[];
        }
      ).browsers.find((browser) => browser.name === 'ffmpeg')?.revision
    : undefined;
  const found = existsSync(cache)
    ? readdirSync(cache)
        .filter((name) => name.startsWith('ffmpeg-'))
        .sort((a, b) => Number(a === `ffmpeg-${ours}`) - Number(b === `ffmpeg-${ours}`))
        .map((name) => join(cache, name, 'ffmpeg-win64.exe'))
        .filter((path) => existsSync(path))
    : [];
  const path = found.at(-1);
  if (!path)
    throw new Error('no ffmpeg: run `npx playwright install ffmpeg`, or set SHOWCASE_FFMPEG');
  return path;
}

/**
 * The frames, one per tick (`shown`), into a VP8 WebM the size of the first
 * frame. ⚠ A frame of another size — another window — is fitted inside it on
 * the take's ground, so the encoder's size never changes mid-take.
 */
async function encode(frames: Frame[], shown: number[], file: string): Promise<void> {
  const head = frames[0] ? jpegSize(frames[0].jpeg) : null;
  // ⚠ Even sides, which 4:2:0 needs: a maximized window is whatever size it is.
  const width = 2 * Math.floor((head?.width ?? VIDEO.width) / 2);
  const height = 2 * Math.floor((head?.height ?? VIDEO.height) / 2);
  const ffmpeg = spawn(
    ffmpegPath(),
    [
      '-loglevel',
      'error',
      '-y',
      '-f',
      'image2pipe',
      '-c:v',
      'mjpeg',
      '-framerate',
      String(FPS),
      '-i',
      'pipe:0',
      '-an',
      '-vf',
      `scale=${width}:${height}:force_original_aspect_ratio=decrease,` +
        `pad=${width}:${height}:(ow-iw)/2:(oh-ih)/2:color=${GROUND}`,
      '-c:v',
      'libvpx',
      '-pix_fmt',
      'yuv420p',
      // ⚠ A user interface is flat colour and sharp text: VP8 holds it at a
      // modest rate, and every video is on a site that ships all of them.
      '-b:v',
      '2500k',
      '-crf',
      '10',
      '-qmin',
      '0',
      '-qmax',
      '40',
      '-deadline',
      'good',
      '-cpu-used',
      '1',
      '-g',
      String(FPS * 2),
      file,
    ],
    { stdio: ['pipe', 'inherit', 'inherit'] },
  );
  const done = new Promise<void>((resolve, reject) => {
    ffmpeg.on('error', reject);
    ffmpeg.on('close', (code) =>
      code === 0 ? resolve() : reject(new Error(`ffmpeg exited ${code}`)),
    );
  });
  for (const index of shown) {
    const frame = frames[index];
    if (!frame) continue;
    if (!ffmpeg.stdin.write(frame.jpeg)) {
      await new Promise((resolve) => ffmpeg.stdin.once('drain', resolve));
    }
  }
  ffmpeg.stdin.end();
  await done;
}
