---
name: laracrust-turnstile-verify-challenge
description: "Use this skill when verifying a Cloudflare Turnstile token, checking a Challenge, adding the validation rule, or faking challenges in tests in Laravel Rust."
---

## Verify a token by hand

Resolve the `Turnstile` service. `challenge()` returns a `Challenge` for a failed token; it only fails for backend and server errors (a spent token, `bad-request`, `internal-error`) with `TurnstileError::InvalidChallenge`, and when Cloudflare cannot be reached with `TurnstileError::RequestFailed`.

```rust
use laracrust_turnstile::Turnstile;
use laravel::http::Request;

pub async fn store(mut request: Request) -> laravel::Result<String> {
    request.load_input().await?;

    let turnstile = laravel::resolve::<Turnstile>().await?;
    let challenge = turnstile.challenge_from_request(&request).await?;

    if challenge.is_not_successful() || challenge.is_not_action("comment") {
        return Ok("rejected".to_owned());
    }

    Ok("accepted".to_owned())
}
```

`challenge_from_request` reads the token from `TurnstileConfig::key` and sends the request IP. Use `challenge(token, ip, idempotency_key)` for a token from elsewhere.

Other checks: `is_customer_data("user-*")` (`*` is a wildcard), `has_error(&["invalid-input-response"])`, `metadata("ephemeral_id")`.

## Validate a form field

```rust
use laracrust_turnstile::ValidTurnstile;

#[laravel::input]
pub struct Comment {
    #[serde(rename = "cf-turnstile-response", default)]
    #[validate(ValidTurnstile::new())]
    token: String,
}
```

`ValidTurnstile::new().accept_failed()` lets a failed challenge pass. The rule sends no client IP and cannot skip authenticated users; use `VerifyTurnstile` for that.

## Test

The default test environment is `testing`: every verification passes. Use `turnstile.fake(Challenge { success: false, ..Challenge::default() })` to return another challenge every time. Never call the real Cloudflare endpoint in tests: set the environment to `production` and use `laravel::http::client::fake()`.
