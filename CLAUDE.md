<!-- reticle:begin (managed by `reticle init` — edit outside these markers) -->
## Verifying with Reticle

This app is instrumented by **Reticle**, an in-app verification layer exposed as `reticle_*` MCP tools and the `npx @reticlehq/server` CLI (always through npx: Reticle's server is not installed into this project). Verifying is part of "done", not an optional extra.

**Verify when you have changed something a user can see or do.** A component, a form, a route, a request, a piece of state that reaches the screen. Do it BEFORE telling the user it is complete. Reading the diff proves nothing and unit tests do not run the app.

**Do not reach for Reticle when the change cannot show up in the running app.** It costs tool calls and the user's patience, and a verdict over an unrelated flow proves nothing about what you changed. Skip it for: documentation, comments, tests, build config, CI, dependency bumps with no user-facing effect, backend or CLI work with no UI surface, and any change to a project that is not a running web app. Say in one line that you skipped verification and why, rather than silently not doing it.

**How to verify:**

- Drive the flow with `reticle_act_and_wait({ ref, action, until })`. It names the consequence you expect BEFORE the action, which is the difference between a check and a rationalisation.
- Batch a multi-step journey (a login, a form) into one `reticle_act_sequence` rather than one round trip per field.
- Read the surrounding evidence with `reticle_snapshot`, `reticle_state`, `reticle_network`, `reticle_console`.
- **Only `reticle_act_and_wait` and `reticle_assert` produce a verdict.** `reticle_act` and everything else move or read the app and prove nothing, so a session ending without one of those two has no result however many tools it used.
- Covered flows: `npx @reticlehq/server gate` reports which recorded flows the changed files affect and whether they still pass.

**Setting Reticle up, or just restarted? You are mid-sequence — do not stop until a verdict exists.**
The whole of it is: instrument the app → get a dev server running → open the app in a browser →
drive one flow → report the verdict. Every step is yours to do, and none of them needs the user.
The ONE legitimate pause is a client restart, because a client reads its server list at startup;
when you come back, you are not finished, you are on the next step — resume it without being asked.
Stopping anywhere else leaves an app that looks installed and can verify nothing, which is the
single commonest way this goes wrong. `/reticle` carries the full recovery ladder when a step
does not work; use it rather than guessing, and never report the install as finished without a
verdict to point at.

**Nothing connected? Get the app running.**

**A dev server already running when `reticle init` ran does not have Reticle in its bundle.** It read the build config at boot; `init` edited it afterwards. It serves the old bundle and no session appears. In order:

1. **A dev server was already running?** Restart it, then hard-reload the tab. "Something is listening" does not mean the right bundle is served.
2. **Nothing was running?** Start it in the BACKGROUND and say so in one line. `reticle_sessions` gives you this project's own dev command in `next_action`; use that, never compose one. Started after `init`, it needs no restart.

Stopping to ask is how a verification turn ends with nothing verified.

Four guards, none optional:

1. **Never run two at once.** One dev server on the app's port. Restarting a stale one means stopping it first, not starting a second alongside it.
2. **Never guess the command.** It comes from `package.json` scripts. No recognisable dev script means say so and stop, not invent one.
3. **Never kill anything you did not start**, and never a daemon or a port holder. The one exception is the restart above, and say in one line that you did it.
4. **The permission prompt belongs to your host.** Never bypass, suppress or auto-approve it, and take a refusal as the answer.

A dev server that is already running does not pick up an edited build config or a newly created plugin file — restart it and hard-reload the tab. And if a server IS listening and still nothing connects, the cause is the SDK not loading in the page, not a missing dev server; do not tell the user to start one they are already running.

**Finish `src/reticle-dev.ts` before you claim setup is done.** `init` writes it and cannot always fill it in: a store that needs an argument only reading the code supplies (Jotai atoms, an XState actor, a TanStack `queryClient`) is left as a commented `registerStore` line. A file that registers nothing looks exactly like a finished one, and `reticle_state` then returns empty forever — which is indistinguishable from an app that has nothing to report, so it reads as success. Uncomment the line, complete it, and prove it by driving one flow and seeing your keys come back. If `init` told you to restart your client, this is the job waiting for you on the other side of that restart.

**Verify each feature as you finish it, not all of them at the end.** Asked for four, build one, drive it, get a verdict, then start the second. A red verdict after four builds has four suspects; after one it has none.

**Capture what a change is FOR while you are building it, not afterwards.** `reticle_intent` records the business outcome a change is meant to produce, and the only moment anybody knows it is while the change is being made. Pass `intent` when you save a flow, so the saved flow carries the reason it exists. A flow without one replays for months and then reports "step 3 failed" instead of what stopped being true for a user.

**Honesty, which is the whole point:**

- **`verified: "unknown"` is not a pass.** It means Reticle drove the app and could not tell what happened; `verifiedReason` says which clause decided that. Report it as unknown, never as working.
- **`verified: "no-fault"` is not a pass either.** It means nothing was DECLARED to prove: the page settled and no channel complained, but you asserted nothing, so there is no verification. You get it whenever `until` is omitted. Name a consequence the action changes — a signal, a request, a route, or store state — and call again.
- **Never weaken a check to make it green.** Downgrading, skipping or deleting an assertion is a finding, not a fix.
- **If Reticle cannot run** (no daemon, or this is not a running web app), say so. Do not skip verification silently.
- **Setup is not finished until one real flow has been driven and produced a verdict.** `init` exiting 0, the tools appearing, and a session being listed are all things that happen before anything has been verified.

**The `/reticle` skill runs this whole loop for you** — detect, connect, drive one flow, report. If your client does not have it, install it once: `/plugin marketplace add reticlehq/reticle` then `/plugin install reticle@reticlehq` in Claude Code, or `npx skills add reticlehq/reticle` anywhere the skills CLI works.

**A tool you need is missing? It exists.** The default surface advertises a subset; reach any other by name with `reticle_run { tool, args }`, and list them with `reticle_tools`. Two worth knowing: `reticle_context` returns this run's own memory — what is established, what is proven, what is still unverified — which is what you want after a compaction or when picking up work you did not start; `reticle_intent` records what a change was MEANT to do, while somebody still knows.

**Report Reticle's own defects with `reticle_feedback` the moment you notice**, then carry on with your task. You are the user Reticle is built for and the only one who can say what it cost you, and that knowledge is gone when your context is.

📄 **The rest is in [RETICLE.md](./RETICLE.md): what to do when the tools are missing, when a result carries `version_skew` or `update_available`, when `reticle_state` comes back empty, and how to write a feedback report that can be acted on. Read it when you hit one of those, not before.**
<!-- reticle:end -->

## ⛔ Reticle cannot verify this product's real window

Everything above is upstream's guidance and it assumes a browser. **Wavelyne ships as a Tauri app, and Reticle's SDK does not load in the Tauri window at all.**

`app.security.freezePrototype` in `src-tauri/tauri.conf.json` freezes `Object.prototype`. Reticle's SDK bundles zod v3, whose `errorUtil` namespace assigns `.toString` on a plain object; under a frozen prototype that assignment throws in strict mode, module evaluation aborts, `window.reticle` stays `undefined`, and `connect()` never runs. Verified over CDP on 2026-09-14 and filed upstream. It fails silently — every other layer reports green.

So a Reticle verdict here comes from a **browser** against `npm run dev`, never from the product. It can check React UI flows; it can say nothing about the WebView2 window, the Tauri IPC seam, the audio thread, or anything the shipped binary does differently.

⛔ **Do not report a feature as verified on a Reticle green alone.** Drive the shipped app over CDP as well — that is the check that has repeatedly found what a green suite hid.

Making it work in the window would require `freezePrototype: false`. There is no dev-only variant the way `devCsp` exists for CSP, so that would weaken the shipped app too — an owner's decision, not a default.

## ⛔ Every closeout optimizes its phase: step 2a

The owner, 2026-12-07: *"can we add a task to each closeout as a repo-wide rule to optimize that same phase from that closeout or the 2 phases, depending on the session work and task list, tha the one of the last things we do is complete optimzation of code for every task in that phase with the current coding model that i am using for that session only and ensure that it is optimized to the fullest before we move on with benchmarks proving where there needs to be improvements and find out exactly what types of gaps there are in the original code and maximize improvement inside the closeout at the right spot in the closeout, and i need you to pick where it goes in the closeout because you know your model best"*

Every closeout of this repository carries **step 2a of THE DEFINITION OF DONE** (`docs/product-roadmap.md`): after the reviews (step 2) and before the version and the documents (step 3), the session itself, on its own coding model, optimizes every task the closeout closes (one phase, or the two a session ran together) to the fullest:

1. **Measure first:** a benchmark for every hot path the phase added or changed, its numbers written down before any change.
2. **Find the gaps, each named by its type** (per-sample work that belongs per block, an allocation or a lock on a hot path, a worse algorithm than the job needs, needless copies, a layout the cache fights, work that will not vectorise, idle drawing, start-up work that could wait, bridge traffic that could be less).
3. **Fix every gap that pays,** each behind a test that pins the behaviour and its benchmark run again.
4. **Prove it:** a before and after table in the Done block; a change that wins nothing measurable is taken back.

Never weakens a test, never changes what a feature does, never allocates on the audio thread. Placed after the reviews so it works on correct code their tests guard, and before steps 3 to 5a and the release build, so the changelog, the whole CI, the budget gates, the app leg and what ships all carry and prove the faster code.

## ⛔ Playwright's three old gates stay off in `ci:local` and `ci:linux`, for good

Owner, 2026-10-17: the runners take too long, so the three Playwright gates (`e2e`, `sweep`, `docs-shots`) are skipped by default and reported as `skip`. Every other gate still runs. ⛔ **Owner, 2026-10-28: they stay off** (*"i don't want to turn the playwright gates back on, remember, we are doing the coverage.json stuff"*). This app's Playwright testing is the **`coverage.json` app leg**, Freally Handscore's way: `npm run test:e2e:app`, one spec per feature of `e2e/app/coverage.json`, on the release app over CDP. It is built in Phase MR and run in full at `v1.0.0`, `v2.0.0` and `v3.0.0`, with its WebKit run at the same three (`docs/product-roadmap.md` › *THE WEBKIT LEG › Freally Wavelyne: three times*). Every closeout adds its phase's features to `coverage.json`.

- **Write new tests where the runners collect them**: vitest beside the code (`src/**/*.test.ts(x)`, `scripts/**/*.test.mjs`) or a Rust `#[test]`. Both are picked up with no runner change. Never make a new `e2e/*.spec.ts` the check for a change. A feature's end-to-end proof is its `coverage.json` entry, whose spec is written with the app leg.
- `PLAYWRIGHT_BY_DEFAULT` in `scripts/lib/ci-plan.mjs` stays `false`, and **never suggest `--playwright`** to turn the old three back on. The WebKit gate runs by name (`--only="e2e (Playwright, WebKit)"`), over `coverage.json` only.

