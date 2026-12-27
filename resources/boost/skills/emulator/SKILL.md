---
name: laracrust-turnstile-emulator
description: "Use this skill when passing or failing Cloudflare Turnstile challenges on demand with the Turnstile Emulator in Laravel Rust: Playwright or other browser tests against a Turnstile form, CI or staging without contacting Cloudflare, or forcing a block, fail, spent or interactive challenge."
---

## Turnstile Emulator

The emulator serves its own `api.js` with the `window.turnstile` API, and verifies its tokens inside the application. Views that use `Script`, `Widget`, `turnstile_script()` or `turnstile_widget()`, and the interstitial page, need no change. A hardcoded Cloudflare script URL bypasses it. For HTTP tests without a browser use `Turnstile::fake(challenge)` instead.

## Enable

```dotenv
TURNSTILE_EMULATOR=true
TURNSTILE_EMULATOR_OUTCOME=pass
```

Or in `with_config`, through `config.section_mut::<TurnstileConfig>()`: `emulator = true` and `emulator_outcome = EmulatorOutcome::Pass`. Any other outcome name in the environment is an invalid variable.

## Safety limits

- Anyone who reaches the application can pass it. It is no bot protection: keep it to local, CI and access-restricted staging.
- With a `production` Turnstile environment the application fails to boot with `TurnstileError::EmulatorInProduction`. A staging application with `APP_ENV=production` sets `TURNSTILE_ENV=staging`, and only if it is truly not production.
- It needs `APP_KEY` (tokens are encrypted) and a working cache (single use), shared when there are several processes. The `memory` store only reaches one process. Tokens last 5 minutes.
- The provider registers `/turnstile-emulator/api.js` and `/turnstile-emulator/token` only when the emulator is on.
- `TURNSTILE_ENV=false` turns the emulator off too: no widget, no routes, and every challenge passes.

## Outcomes

| Outcome | Widget | Verification |
| --- | --- | --- |
| `pass` | Solves itself | Success |
| `interactive` | Checkbox to click | Success |
| `block` | Error `600010`, no token | Nothing to verify |
| `fail` | Solves itself | `Challenge` with `success == false` and `invalid-input-response` |
| `spent` | Solves itself | `TurnstileError::InvalidChallenge` with `timeout-or-duplicate` |

## Change the outcome

Highest precedence first.

1. JavaScript, per widget (id, element or selector; the default is the first one):

```js
turnstile.emulator.solve();
turnstile.emulator.block(undefined, '600010');
turnstile.emulator.expire();
turnstile.emulator.state();   // idle, pending, interactive, solved, expired, error
turnstile.emulator.widgets(); // [{ id, state, token }]
```

`turnstile.reset()` drops a `solve()` or `block()` override.

2. Cookie `turnstile-emulator`: visit any page that loads the script with `?turnstile-emulator=fail`, or call `turnstile.emulator.outcome('fail')`. It stays until cleared with an empty query value or `outcome(null)`.

3. Testing site keys: `VisibleBlocks` and `InvisibleBlocks` block, `ForceInteraction` is interactive. Set `TURNSTILE_SITE_KEY=ForceInteraction` or `Widget::new().site_key(SiteKey::VisibleBlocks)`.

4. `TurnstileConfig::emulator_outcome`.

## Playwright

Every widget container exposes `data-turnstile-emulator-state`. Wait on it instead of sleeping.

```js
await page.goto('/login?turnstile-emulator=pass');
await page.waitForSelector('[data-turnstile-emulator-state="solved"]');
await page.click('button[type="submit"]');
```

For `interactive`, click `[role=checkbox]` first. For `block`, wait for the `error` state; with the default `retry: auto` it goes back to `pending` after 8 seconds.

## Rust tests

Issue a real emulated token when a test needs one without a browser, inside an application with the emulator on:

```rust
use laracrust_turnstile::{EmulatorOutcome, emulator};

let token = emulator::issue(EmulatorOutcome::Pass, "login", "", "localhost")?;

app.post("/login")
    .form([("cf-turnstile-response", token)])
    .await
    .assert_ok();
```

Issue only `Pass`, `Fail` or `Spent`; a `Block` token verifies as a success. `Turnstile::fake()` overrides the emulator.

## Gotchas

- The emulator replaces the automatic fake of the `testing` environment: with it on, arbitrary token strings fail.
- Action names must match `[A-Za-z0-9_-]`, up to 32 characters, and the site key cannot be empty, or the widget errors with `300030`.
