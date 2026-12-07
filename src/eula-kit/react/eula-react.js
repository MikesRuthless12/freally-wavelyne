/**
 * ⛔⛔ THE FREALLY EULA FORM, as React components (the owner, 2026-11-17: every app's EULA form
 * looks like Freally File Manager's). Plain `createElement`, no JSX, so an app's build takes it as
 * it is. The look is css/eula.css; the agreement's blocks and the end come from core/eula.js.
 * ⛔ Synced into each app, never edited there (check-eula-kit.mjs).
 *
 * What stays the app's: where the text comes from, what Agree and Decline do (record it, quit or
 * leave the app inert), its words in its own locales, and its focus trap (`panelRef` and
 * `onKeyDown` are handed to the panel for it).
 */

import { createElement as h, useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';

import { atEnd, eulaBlocks } from '../core/eula.js';

/** A line's spans. */
function Spans({ parts }) {
  return parts.map((part, at) => {
    const key = String(at);
    if (part.kind === 'strong') return h('strong', { key }, part.text);
    if (part.kind === 'em') return h('em', { key }, part.text);
    if (part.kind === 'code') return h('code', { key }, part.text);
    return part.text;
  });
}

/** One block of the agreement. ⚠ Its headings sit under the form's own title: h2 and h3. */
function Block({ block }) {
  switch (block.kind) {
    case 'h1':
      return h('h2', null, h(Spans, { parts: block.parts }));
    case 'h2':
      return h('h3', null, h(Spans, { parts: block.parts }));
    case 'quote':
      return h('p', { className: 'eula-quote' }, h(Spans, { parts: block.parts }));
    case 'ul':
    case 'ol':
      return h(
        block.kind,
        block.kind === 'ol' && block.start !== 1 ? { start: block.start } : null,
        block.items.map((parts, at) => h('li', { key: String(at) }, h(Spans, { parts }))),
      );
    case 'rule':
      return h('hr', null);
    default:
      return h('p', null, h(Spans, { parts: block.parts }));
  }
}

/**
 * THE AGREEMENT IN ITS BOX: its Markdown drawn, keyboard-scrollable. `onEnd` is called once the
 * reader reaches the end (or at once, when there is nothing to scroll).
 */
export function EulaText({ text, label, onEnd }) {
  const box = useRef(null);
  const told = useRef(false);
  const blocks = useMemo(() => eulaBlocks(text), [text]);
  const check = useCallback(() => {
    if (told.current || !atEnd(box.current)) return;
    told.current = true;
    onEnd?.();
  }, [onEnd]);
  useEffect(() => {
    const frame = requestAnimationFrame(check);
    globalThis.addEventListener?.('resize', check);
    return () => {
      cancelAnimationFrame(frame);
      globalThis.removeEventListener?.('resize', check);
    };
  }, [check]);
  return h(
    'div',
    {
      ref: box,
      className: 'eula-text',
      role: 'region',
      'aria-label': label,
      tabIndex: 0,
      onScroll: check,
      'data-testid': 'eula-text',
    },
    blocks.map((block, at) => h(Block, { key: String(at), block })),
  );
}

/** The window's ground and the panel on it: the form's frame. */
function Frame({ titleId, panelRef, onKeyDown, testId, children }) {
  return h(
    'div',
    { className: 'eula-gate', 'data-testid': 'eula-gate' },
    h(
      'div',
      {
        ref: panelRef,
        className: 'eula-panel',
        role: 'dialog',
        'aria-modal': 'true',
        'aria-labelledby': titleId,
        tabIndex: -1,
        onKeyDown,
        'data-testid': testId,
      },
      children,
    ),
  );
}

/** The head: the title, and the agreement's version beside it. */
function Head({ titleId, words }) {
  return h(
    'div',
    { className: 'eula-head' },
    h('h1', { id: titleId, className: 'eula-title' }, words.title),
    words.version
      ? h('span', { className: 'eula-version', 'data-testid': 'eula-version' }, words.version)
      : null,
  );
}

/**
 * ⛔⛔ THE FORM. `review` reads the agreement again (from About): no hint, one Close, nothing to
 * accept. Otherwise I Agree is pressed only once the reader has reached the end.
 */
export function EulaForm({
  words,
  text,
  onAgree,
  onDecline,
  busy = false,
  error = null,
  review = false,
  onClose,
  panelRef,
  onKeyDown,
}) {
  const titleId = `eula-title-${useId().replace(/[^a-zA-Z0-9]/g, '')}`;
  const [read, setRead] = useState(false);
  const reached = useCallback(() => setRead(true), []);
  return h(
    Frame,
    { titleId, panelRef, onKeyDown, testId: 'eula' },
    h(Head, { titleId, words }),
    !review && words.intro ? h('p', { className: 'eula-intro' }, words.intro) : null,
    h(EulaText, { text, label: words.title, onEnd: reached }),
    error ? h('p', { className: 'eula-error', role: 'alert', 'data-testid': 'eula-error' }, error) : null,
    h(
      'div',
      { className: 'eula-foot' },
      review
        ? null
        : h(
            'span',
            { className: 'eula-hint', 'aria-live': 'polite', 'data-testid': 'eula-hint' },
            read ? words.thanks : words.scrollHint,
          ),
      h(
        'div',
        { className: 'eula-actions' },
        review
          ? h(
              'button',
              {
                type: 'button',
                className: 'eula-button',
                'data-kind': 'primary',
                onClick: onClose,
                'data-testid': 'eula-close',
              },
              words.close,
            )
          : [
              h(
                'button',
                {
                  key: 'decline',
                  type: 'button',
                  className: 'eula-button',
                  'data-kind': 'secondary',
                  onClick: onDecline,
                  'data-testid': 'eula-decline',
                },
                words.decline,
              ),
              h(
                'button',
                {
                  key: 'agree',
                  type: 'button',
                  className: 'eula-button',
                  'data-kind': 'primary',
                  disabled: !read || busy,
                  onClick: () => {
                    if (read && !busy) onAgree?.();
                  },
                  'data-testid': 'eula-agree',
                },
                words.agree,
              ),
            ],
      ),
    ),
  );
}

/**
 * A NOTICE IN THE FORM'S FRAME: a title, a line, and one button (an app that leaves itself inert
 * on Decline says so here, and offers the agreement again).
 */
export function EulaNotice({ title, body, action, onAction, panelRef, onKeyDown }) {
  const titleId = `eula-notice-${useId().replace(/[^a-zA-Z0-9]/g, '')}`;
  return h(
    Frame,
    { titleId, panelRef, onKeyDown, testId: 'eula-notice' },
    h('div', { className: 'eula-head' }, h('h1', { id: titleId, className: 'eula-title' }, title)),
    h('p', { className: 'eula-body' }, body),
    h(
      'div',
      { className: 'eula-foot' },
      h(
        'div',
        { className: 'eula-actions' },
        h(
          'button',
          {
            type: 'button',
            className: 'eula-button',
            'data-kind': 'primary',
            onClick: onAction,
            'data-testid': 'eula-notice-action',
          },
          action,
        ),
      ),
    ),
  );
}
