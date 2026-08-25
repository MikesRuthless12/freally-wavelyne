/**
 * The front end's entry point.
 *
 * Order matters: the stylesheet and i18next both have to be in place before the
 * first render, or the first paint is unstyled and in the wrong language.
 */

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './styles/index.css';
import './i18n';
import App from './App';
import { applyTheme, useTheme } from './state/theme';

// The store's default is `system`; applying it here removes any stale
// `data-theme` a previous session left on the element.
applyTheme(useTheme.getState().choice);

const container = document.getElementById('root');
if (container === null) {
  throw new Error('index.html has no #root — the front end has nowhere to mount');
}

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
