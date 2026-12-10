---
name: laracrust-turnstile-protect-route
description: "Use this skill when protecting routes with Cloudflare Turnstile middleware, checking an action, skipping logged-in users, or rendering the widget and script in Laravel Rust."
---

## Protect a route

```rust
use laracrust_turnstile::VerifyTurnstile;

routing.web(|route| {
    route
        .middleware(VerifyTurnstile::for_guests::<User>().action("login"))
        .group(|route| {
            route.post("/login", login);
        });
});
```

- `VerifyTurnstile::new()` verifies everyone; `for_guests::<U>()` skips a user of type `U` that is authenticated.
- `.input(key)` reads the token from another field, `.action(name)` requires the widget action, `.accept_failed()` lets a failed challenge pass.
- A missing or failed challenge is a field error on the token key, with the message of `TurnstileConfig::locale`. Turnstile disabled skips the check.

Read the verified challenge in the handler:

```rust
use laracrust_turnstile::Challenge;

async fn login(challenge: Challenge) -> String {
    challenge.hostname.unwrap_or_default()
}
```

It fails with `TurnstileError::MissingChallenge` when the request skipped verification; use `Challenge::of(&request)` for an `Option`.

## Render the widget

```rust
use laracrust_turnstile::{Script, SiteKey, Widget};

let turnstile = laravel::resolve::<Turnstile>().await?;

let script = Script::new().render(&turnstile);
let widget = Widget::new()
    .site_key(SiteKey::InvisiblePassing)
    .attribute("data-action", "login")
    .render(&turnstile);
```

Pass them to the view with `.with_html(..)`, or enable the `minijinja` feature and write `{{ turnstile_script() }}` and `{{ turnstile_widget() }}` in the template. Both render nothing while Turnstile is disabled. Put the `action` the middleware checks in `data-action`.
