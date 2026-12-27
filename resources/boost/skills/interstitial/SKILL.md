---
name: laracrust-turnstile-interstitial
description: "Use this skill when sending first-time visitors to a Cloudflare Turnstile interstitial page, remembering the solved challenge, or customizing that page in Laravel Rust."
---

## Add the interstitial

Register the page in the `web` group, then protect routes with `RequireInterstitial`:

```rust
use laracrust_turnstile::{RequireInterstitial, http::interstitial};

routing.web(|route| {
    interstitial::routes(route, "/turnstile/interstitial");

    route
        .middleware(RequireInterstitial::for_guests::<User>())
        .group(|route| {
            route.get("/downloads", downloads::index);
        });
});
```

- A visitor that solved the challenge continues. Others are redirected to the page, which verifies the token, remembers it in the session and returns them to the intended URL (stored for `GET` only).
- JSON clients get `400` with `redirect_url`. A failed verification redirects back with a field error, or answers `422` to JSON clients.
- `TurnstileConfig::interstitial_minutes` is `None` to remember forever, or the minutes to remember. `interstitial_session_key` names the session key.
- `RequireInterstitial` lets every request through while Turnstile is disabled.

## Customize the page

Override `resources/views/vendor/turnstile/interstitial.html`, or set `TurnstileConfig::interstitial_view`. The view receives `locale`, `title`, `description`, `key` and the HTML `widget` and `script`; print the HTML ones as they come, they are already safe. Titles are in English and Spanish, selected by `TurnstileConfig::locale`.
