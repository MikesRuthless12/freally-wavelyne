/**
 * ⛔⛔ **THE NAME IN THE TITLE BAR, PLAIN TEXT** — TASK-1341 (the owner, 2026-12-04, a fleet rule:
 * *"i need to ensure that i just have the titlebar from now on … keep the titlebar that changes
 * color with the app and keep the name inside the titlebar"*; asked how the name should look:
 * *"Plain text"*; *"like Desktop apps"*). The bar follows the theme (`titlebar.theme.test.tsx`)
 * and carries *Freally Wavelyne* as text in the app's font and the theme's colours, still, with
 * the build beside it. The carved, extruded wordmark is retired: no copy of the name stacked in
 * depth, no glow, nothing that could turn.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import '../../i18n';

import { Titlebar } from './Titlebar';

const SHELL = readFileSync(join(process.cwd(), 'src', 'styles', 'shell.css'), 'utf8');

describe('⛔ the name in the title bar', () => {
  it('⛔⛔ is plain text: the name once, with the build beside it', () => {
    render(<Titlebar />);
    const name = screen.getByTestId('title-name');
    expect(name.closest('header')).not.toBeNull();
    expect(name.querySelector('.wavelyne-title-name__name')?.textContent).toBe('Freally Wavelyne');
    expect(name.querySelector('.wavelyne-title-name__version')?.textContent).toMatch(/^v\d+\.\d+/);
    // ⚠ Text, not a picture: a screen reader reads it as it is, so it needs no `role="img"`.
    expect(name).not.toHaveAttribute('role');
    // ⛔ Once: the extrusion was ten stacked copies of the name.
    expect(name.textContent?.match(/Freally Wavelyne/g)).toHaveLength(1);
  });

  it('⛔⛔ and the window holds no wordmark anywhere', () => {
    const { container } = render(<Titlebar />);
    expect(screen.queryByTestId('spinning-wordmark')).toBeNull();
    expect(container.querySelector('[class*="wordmark"]')).toBeNull();
    expect(SHELL).not.toMatch(/\.wavelyne-wordmark/);
  });

  it('⛔ stands still: no transform, perspective, animation or glow on the name', () => {
    const rules = [...SHELL.matchAll(/\.wavelyne-title-name[^{]*\{([^}]*)\}/g)].map(
      (rule) => rule[1] ?? '',
    );
    expect(rules.length).toBeGreaterThan(0);
    for (const body of rules) {
      expect(body).not.toMatch(/\b(transform|perspective|animation|text-shadow|filter)\s*:/);
    }
  });
});
