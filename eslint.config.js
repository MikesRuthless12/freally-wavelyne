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
      'src/assets/credits.generated.json',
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
);
