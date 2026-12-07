import js from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';
import reactHooks from 'eslint-plugin-react-hooks';
import reactRefresh from 'eslint-plugin-react-refresh';

/**
 * ⚠ Type-aware linting is scoped to `**\/*.{ts,tsx}` deliberately.
 *
 * `recommendedTypeChecked` applied to every file makes ESLint try to type-check
 * `eslint.config.js` itself — which is not in `tsconfig.json`, cannot be, and
 * fails the whole run with an error about `await-thenable` that has nothing to
 * do with the code. The `.mjs` scripts get the same untyped treatment for the
 * same reason.
 */
export default tseslint.config(
  {
    ignores: [
      'dist',
      'node_modules',
      'target',
      'src-tauri/target',
      'playwright-report',
      'test-results',
      // ⚠ Scratch pages and their builds (`/scratch/` is git-ignored, never part of the tree):
      // the look's preview page built there (2026-11-16) and `npm run lint` read its minified
      // bundles as source, 722 errors that are nobody's code.
      'scratch',
      // ⛔ Claude Code's own folder: its skills, and the git worktrees a session makes there, each
      // a whole copy of the repository (2026-12-04: two of them took `npm run lint` past its 5 GB
      // heap). Nothing under it is this application's code, and Prettier ignores it too.
      '.claude/**',
      'src/assets/credits.generated.json',
      // ⛔ The Freally site kit, copied byte-identical from `Freally Bugs/site-kit`
      // and refused by its own manifest check if edited here: linted at home,
      // never in a site. And the catalogues it writes from `docs/i18n/*.json`.
      'docs/kit/**',
      'docs/i18n/**',
      // ⛔ The Freally cursor kit (TASK-339), the same: synced byte for byte from
      // `Freally Bugs/cursor-kit` and refused by `check-cursor-kit.mjs` if edited
      // here, so a lint fix in this copy could only ever break the gate.
      'src/cursor-kit/**',
      // ⛔ The Freally plot kit (TASK-679I), the same: synced byte for byte from
      // `Freally Bugs/plot-kit` and refused by `check-plot-kit.mjs` if edited here.
      'src/plot-kit/**',
      // `Freally Bugs/intro-kit`, synced here and never edited (the intro engine and this app's scene).
      'src/intro-kit/**',
      // `Freally Bugs/eula-kit`, synced here and never edited (the EULA form, TASK-679L).
      'src/eula-kit/**',
      // ⚠ Git-ignored session papers (`.gitignore` `/private/`), which exist on
      // one machine only. Prettier skips them by reading `.gitignore`, but a flat
      // config never does, so a local CDP script made the lint gate red there and
      // nowhere else.
      'private/**',
    ],
  },

  // ── TypeScript, with types ────────────────────────────────────────────
  {
    files: ['**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.recommendedTypeChecked],
    languageOptions: {
      ecmaVersion: 2022,
      globals: globals.browser,
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    plugins: {
      'react-hooks': reactHooks,
      'react-refresh': reactRefresh,
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      'react-refresh/only-export-components': ['warn', { allowConstantExport: true }],

      // ⛔ Build Philosophy §8 in code form. A hard-coded colour breaks the light
      // theme and the light theme is not optional, so a raw hex outside
      // `tokens.css` is an error rather than a style opinion. `tokens.css` is
      // where the hexes are supposed to live, and ESLint does not lint CSS.
      'no-restricted-syntax': [
        'error',
        {
          selector: 'Literal[value=/^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/]',
          message:
            'Hard-coded colour. Use a token: var(--color-…). Tokens live in src/styles/tokens.css.',
        },
      ],
      '@typescript-eslint/consistent-type-imports': 'error',
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
      ],
    },
  },

  // ── Tests: the hex rule would fire on every expected colour ───────────
  {
    files: ['**/*.{test,spec}.{ts,tsx}', 'e2e/**/*.ts'],
    rules: {
      'no-restricted-syntax': 'off',
    },
  },

  // ── Node-side: the gate scripts and the config files ──────────────────
  {
    // ⚠ `scripts/**/*.mjs` was here too and is fully covered by the pattern
    // below — a redundant glob reads like it is doing something.
    files: ['**/*.{js,mjs,cjs}'],
    extends: [js.configs.recommended, tseslint.configs.disableTypeChecked],
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: 'module',
      globals: globals.node,
    },
  },

  {
    // ⛔ **The AudioWorklet's globals** — TASK-098A's spike. `sampleRate`,
    // `currentTime`, `AudioWorkletProcessor` and `registerProcessor` exist only
    // inside a worklet's scope, which is neither the browser's nor Node's.
    //
    // ⚠ **Named rather than the file being ignored.** An ignored file is one
    // nobody lints; naming the four globals leaves every other rule in force,
    // which is what caught the unused constant next to it.
    files: ['web/spike/worklet.js'],
    languageOptions: {
      globals: {
        ...globals.browser,
        AudioWorkletProcessor: 'readonly',
        registerProcessor: 'readonly',
        sampleRate: 'readonly',
        currentTime: 'readonly',
        currentFrame: 'readonly',
      },
    },
  },

  {
    files: ['*.config.ts', 'e2e/**/*.ts'],
    languageOptions: {
      globals: globals.node,
    },
  },

  {
    // ⛔ **The fleet's cursor is never in a raw screenshot** (TASK-339, Freally
    // Flipcopy's rule): every one takes `{ style: NO_CURSOR }` (`e2e/support.ts`).
    // ⚠ Not cosmetic: `paintsSomethingNew` compares pixels before and after a
    // click, and the ring left where the click landed is pixels. Options with
    // no `style`, or no options at all, are refused.
    files: ['e2e/**/*.ts'],
    rules: {
      'no-restricted-syntax': [
        'error',
        {
          selector:
            "CallExpression[callee.property.name='screenshot']:not(:has(> ObjectExpression)), CallExpression[callee.property.name='screenshot'] > ObjectExpression:not(:has(> Property[key.name='style']))",
          message:
            "A raw screenshot hides the fleet's cursor: pass `{ style: NO_CURSOR }` (e2e/support.ts).",
        },
      ],
    },
  },

  {
    // ⛔⛔ **THE PROBES SHIP CODE INTO A BROWSER, AND IT WAS NEVER LINTED.**
    //
    // ▶ `scripts/probe-*.mjs` drive the SHIPPED application over CDP, and the
    // callbacks they hand to `Runtime.evaluate` run **inside the page** — so
    // `document` and `window` are exactly right there and read as undefined
    // under the Node block above.
    //
    // ⚠ **These were failing before this rule existed**, and nobody saw it: the
    // commit that added the probes (`31dda7d`) never had `ci:local` run over it,
    // which its own handoff says in its first item. `npm run lint` was red on
    // `main`'s branch tip for a day.
    //
    // ⛔ **Node globals stay.** A probe is a Node script that *contains*
    // browser code; taking `process` away to add `document` would trade one
    // wrong answer for another.
    files: ['scripts/probe-*.mjs'],
    languageOptions: {
      globals: { ...globals.node, ...globals.browser },
    },
  },

  {
    // ⛔⛔ **A TEST UNDER `scripts/` RUNS IN JSDOM, NOT IN BARE NODE** — TASK-137.
    //
    // ▶ `vitest.config.ts` sets `environment: 'jsdom'` for the whole suite,
    // `scripts/**` included. So a test there — `scripts/docs-site.test.mjs`
    // parses the built site's pages into a live document — legitimately has
    // both `document` and `process`.
    //
    // ⚠ **Named rather than ignored**, for the same reason as the two blocks
    // around it: an `ignores` entry would take every other rule off a test file,
    // and a test nobody lints is where an unused mock quietly accumulates.
    files: ['scripts/*.test.mjs'],
    languageOptions: {
      globals: { ...globals.node, ...globals.browser },
    },
  },

  {
    // ⛔⛔ **THE DOCS SITE RUNS IN A BROWSER, NOT IN NODE** — TASK-130.
    //
    // ▶ `docs/*.js` is what the site kit writes beside the pages —
    // `search-index.js`, a plain `window.` assignment. The `**/*.{js,mjs,cjs}`
    // block above assumes Node, so `window` would read as undefined.
    //
    // ⚠ **Named rather than ignored.** An `ignores` entry would switch off every
    // other rule too, on a file that is served to strangers.
    files: ['docs/*.js'],
    languageOptions: {
      globals: globals.browser,
      // ⚠ A plain script in a `<script src>`, not a module.
      sourceType: 'script',
    },
  },
);
