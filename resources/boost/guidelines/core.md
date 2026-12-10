# Cloudflare Turnstile

- Use `laracrust_turnstile` to verify Cloudflare Turnstile tokens. Register `TurnstileServiceProvider` in `with_providers`; it adds the `TurnstileConfig` section, the `turnstile::` views and the `Turnstile` singleton. Enable the `minijinja` feature for the `turnstile_script()` and `turnstile_widget()` template functions.
- The environment decides behaviour: `production` uses real keys and calls Cloudflare, `testing` fakes challenges, `false` disables Turnstile, any other name uses Cloudflare's test keys with real calls. `TURNSTILE_ENV`, `TURNSTILE_EMULATOR`, `TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY` come from the environment; the rest is set in `with_config` through `config.section_mut::<TurnstileConfig>()`.
- Verify with `laravel::resolve::<Turnstile>()` and `challenge(token, ip, idempotency_key)`. A failed token gives a `Challenge` with `success == false`; only backend and server errors (spent token, `bad-request`, `internal-error`) are `TurnstileError::InvalidChallenge`.
- Prefer `VerifyTurnstile` on routes: it sends the client IP, checks `action`, and gives the handler the `Challenge` as an extractor. `ValidTurnstile` sends no IP and cannot skip authenticated users.
- Skipping authenticated users uses the user type: `VerifyTurnstile::for_guests::<User>()`, `RequireInterstitial::for_guests::<User>()`. A package cannot name guards.
- Register the interstitial page with `interstitial::routes(route, path)` inside the `web` group before using `RequireInterstitial`.
- Never fake challenges or use test keys in production. In tests use `Turnstile::fake(challenge)` or the `testing` environment; never call the real Cloudflare endpoint.
- Activate the `laracrust-turnstile-verify-challenge`, `laracrust-turnstile-protect-route` and `laracrust-turnstile-interstitial` skills when writing verification code, protecting routes or adding the interstitial page.
