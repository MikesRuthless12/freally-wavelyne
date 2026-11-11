/**
 * ⛔⛔ **PHONE — THE MIX ON YOUR PHONE FROM A QR CODE** — TASK-437, FR-131
 * (owner, 2026-11-04). Direction C (`design-system/freally-wavelyne/MASTER.md`).
 *
 * - **One main key**, *Send to my phone* — the rendered key, `primary`; disabled
 *   while the song renders, with the reason under it (TASK-430A: disabled
 *   means disabled).
 * - **The QR**, drawn here from Rust's own modules (`phone::Qr`) as an inline
 *   SVG: ⛔ dark on white with a four-module quiet zone **in both themes** — a
 *   camera reads dark on light, whatever the app's theme is.
 * - **The address as selectable text**, a copy icon beside it; an **LED with a
 *   word** for the state; a **stop** icon; **the parts** the phone will see.
 *
 * ⛔ **It says nothing of generating** (TASK-437N): the phone asking the
 * bundled MIDI Master is carried until a command door into the hosted plugin
 * exists, and a control that promised it would be a button that does nothing.
 *
 * ⚠ Rust is reached through `phone/api.ts` alone; what is being served is
 * `phone/state.ts`'s, so the section shows the same thing when the panel is
 * closed and opened again mid-render.
 */

import { useEffect, useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import type { Qr } from '../../bindings/Qr';
import { checkPhone, sendToPhone, stopSending, usePhone } from '../../phone/state';
import { useExportOptions } from '../../state/exporting';
import { useCopyText } from '../controls/useCopyText';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { LedWord } from '../kit/Panel';

import './phone.css';

/** ⛔ The quiet zone a scanner needs round a code, in modules (ISO/IEC 18004). */
const QUIET = 4;

/** ⚠ Whole pixels a module, so no module is drawn a pixel wider than its neighbour. */
const MODULE_PX = 4;

/** ⚠ How often a QR on screen asks whether its sidecar is still serving. */
const CHECK_MS = 3_000;

/**
 * ⛔ The dark modules as one path, a run per row (`M x y h n v1 h-n z`), offset
 * by the quiet zone. One element however large the code, which a module per
 * `<rect>` is not.
 */
function qrPath(qr: Qr): string {
  const runs: string[] = [];
  for (let row = 0; row < qr.width; row += 1) {
    let column = 0;
    while (column < qr.width) {
      if (qr.dark[row * qr.width + column] !== true) {
        column += 1;
        continue;
      }
      const start = column;
      while (column < qr.width && qr.dark[row * qr.width + column] === true) column += 1;
      const run = column - start;
      runs.push(`M${start + QUIET} ${row + QUIET}h${run}v1h-${run}z`);
    }
  }
  return runs.join('');
}

function QrCode({ qr, label }: { readonly qr: Qr; readonly label: string }) {
  const side = qr.width + QUIET * 2;
  const path = useMemo(() => qrPath(qr), [qr]);
  return (
    <svg
      className="wavelyne-phone-qr"
      viewBox={`0 0 ${side} ${side}`}
      width={side * MODULE_PX}
      height={side * MODULE_PX}
      role="img"
      aria-label={label}
      shapeRendering="crispEdges"
      data-testid="phone-qr"
    >
      <rect className="wavelyne-phone-qr-light" width={side} height={side} />
      <path className="wavelyne-phone-qr-dark" d={path} />
    </svg>
  );
}

export function PhoneSection() {
  const { t } = useTranslation();
  const phase = usePhone((state) => state.phase);
  const pairing = usePhone((state) => state.pairing);
  const refusal = usePhone((state) => state.refusal);
  const bouncing = useExportOptions((state) => state.bouncing);
  const { copied, copy } = useCopyText();
  const rendering = phase === 'rendering';
  const ready = phase === 'ready' && pairing !== null;

  // ⛔ What Rust is serving, as the section opens…
  useEffect(() => {
    void checkPhone('learn');
  }, []);
  // ⛔ …and while a QR is on screen, so a pairing five bad tokens ended shows
  // as *Stopped*. ⚠ This ask can only end a pairing, never show one.
  useEffect(() => {
    if (!ready) return undefined;
    const every = window.setInterval(() => {
      void checkPhone('still');
    }, CHECK_MS);
    return () => {
      window.clearInterval(every);
    };
  }, [ready]);

  const led = rendering ? 'warn' : ready ? 'on' : 'off';
  const word = rendering ? t('phone.rendering') : ready ? t('phone.ready') : t('phone.stopped');

  return (
    <section className="wavelyne-phone" aria-labelledby="phone-title" data-testid="phone">
      <div className="wavelyne-phone-head">
        <h3 id="phone-title" className="wavelyne-phone-title">
          {t('phone.title')}
        </h3>
        <LedWord state={led} testId="phone-led">
          {word}
        </LedWord>
        {ready ? (
          <IconButton
            label={t('phone.stop')}
            glyph="stop"
            testId="phone-stop"
            onClick={() => {
              void stopSending();
            }}
          />
        ) : null}
      </div>
      <p className="wavelyne-phone-note">{t('phone.intro')}</p>

      <div className="wavelyne-phone-key">
        <HardButton
          primary
          disabled={rendering}
          aria-describedby={rendering ? 'phone-why' : undefined}
          data-testid="phone-send"
          onClick={() => {
            void sendToPhone();
          }}
        >
          {t('phone.send')}
        </HardButton>
        {rendering ? (
          <p id="phone-why" className="wavelyne-phone-note" data-testid="phone-why" role="status">
            {t('phone.renderingWhy')}
            {bouncing !== null
              ? ` ${t('phone.progress', { file: bouncing.file, files: bouncing.files })}`
              : ''}
          </p>
        ) : null}
      </div>

      {refusal !== null ? (
        <p className="wavelyne-phone-problem" role="alert" data-testid="phone-problem">
          {refusal}
        </p>
      ) : null}

      {ready ? (
        <div className="wavelyne-phone-pairing">
          <QrCode qr={pairing.qr} label={t('phone.qr')} />
          <div className="wavelyne-phone-details">
            <span className="wavelyne-kit-eng">{t('phone.address')}</span>
            <div className="wavelyne-phone-address">
              <output className="wavelyne-phone-url" data-testid="phone-url">
                {pairing.url}
              </output>
              <IconButton
                label={copied ? t('phone.copied') : t('phone.copy')}
                glyph="copy"
                testId="phone-copy"
                onClick={() => {
                  copy(pairing.url);
                }}
              />
            </div>
            <p className="wavelyne-phone-note">{t('phone.secret')}</p>
            <span className="wavelyne-kit-eng">{t('phone.parts')}</span>
            <ul className="wavelyne-phone-parts" data-testid="phone-parts">
              {pairing.parts.map((name, at) => (
                <li key={`${String(at)}-${name}`} className="wavelyne-phone-part">
                  {at === 0 ? t('phone.mix', { name }) : name}
                </li>
              ))}
            </ul>
            <p className="wavelyne-phone-note">{t('phone.offline')}</p>
          </div>
        </div>
      ) : null}
    </section>
  );
}
