# Turnstile

[![Latest Version on crates.io](https://img.shields.io/crates/v/laracrust-turnstile.svg)](https://crates.io/crates/laracrust-turnstile)
[![Documentation](https://docs.rs/laracrust-turnstile/badge.svg)](https://docs.rs/laracrust-turnstile)
[![Latest stable test run](https://github.com/Laracrust/Turnstile/workflows/Tests/badge.svg)](https://github.com/Laracrust/Turnstile/actions)
[![Codecov coverage](https://codecov.io/gh/Laracrust/Turnstile/graph/badge.svg)](https://codecov.io/gh/Laracrust/Turnstile)

Use Cloudflare Turnstile, the no-CAPTCHA, in your Laravel Rust application.

```rust
use laracrust_turnstile::VerifyTurnstile;

routing.web(|route| {
    route.middleware(VerifyTurnstile::new()).group(|route| {
        route.post("/comments", comments::store);
    });
});
```

## Keep this package free

[![](.github/assets/support.png)](https://github.com/sponsors/DarkGhostHunter)

Your support allows me to keep this package free, up-to-date and maintainable. Alternatively, you can **spread the word on social media**.

## Requirements

* Rust 1.99 or later (edition 2024)
* Laravel Rust 0.7 (`laravel-rust`)

## Installation

Fire up Cargo and require it into your project:

```bash
cargo add laracrust-turnstile
```

### Cargo features

| Feature | Default | Enables |
|---|---|---|
| `minijinja` | No | `laravel-rust/minijinja`, and the `turnstile_script()` and `turnstile_widget()` template functions |

```bash
cargo add laracrust-turnstile --features minijinja
```

### Set up

Register `TurnstileServiceProvider` when configuring your application. It registers the configuration, the `turnstile::` views and binds the `Turnstile` service as a singleton.

```rust
use laracrust_turnstile::TurnstileServiceProvider;
use laravel::Application;

Application::configure().with_providers(|providers| {
    providers.add(TurnstileServiceProvider);
});
```

## Configuration

The provider fills `TurnstileConfig` from the environment. Override any field in `with_config`:

```rust
use laracrust_turnstile::{Locale, TurnstileConfig};

Application::configure().with_config(|config, _| {
    let turnstile = config.section_mut::<TurnstileConfig>();

    turnstile.locale = Locale::Es;
    turnstile.interstitial_minutes = Some(30);
});
```

| Field | Environment variable | Default | Purpose |
|---|---|---|---|
| `env` | `TURNSTILE_ENV` | none (the application environment) | Decides how Turnstile behaves, see [Environments](#environments) |
| `emulator` | `TURNSTILE_EMULATOR` | `false` | Renders the mock script instead of the Cloudflare script |
| `site_key` | `TURNSTILE_SITE_KEY` | empty | Site key of the widget |
| `secret_key` | `TURNSTILE_SECRET_KEY` | empty | Secret key of the verification |
| `key` | | `cf-turnstile-response` | Request field that holds the token |
| `timeout_seconds` | | `30` | Seconds to wait for Cloudflare |
| `locale` | | `Locale::En` | Language of the messages (`En` or `Es`) |
| `interstitial_session_key` | | `_turnstile.interstitial` | Session key that remembers the interstitial |
| `interstitial_view` | | `turnstile::interstitial` | View of the interstitial page |
| `interstitial_minutes` | | `None` (forever) | Minutes the interstitial is remembered |

### Environments

`TurnstileConfig::env` wins; when it is `None`, the application environment decides.

| Environment name | `Environment` | Behaviour |
|---|---|---|
| `production` | `Production` | Real keys, real calls to Cloudflare |
| `testing` | `Testing` | Faked challenges, no calls to Cloudflare |
| `false` (or `(false)`, any letter case) | `Disabled` | Turnstile is off: checks pass, the script and widget render nothing, challenges are faked |
| anything else (`local`, `staging`...) | `Sandbox` | The official Cloudflare test keys, real calls to Cloudflare |

`Turnstile::environment()`, `is_enabled()`, `is_disabled()` and `is_emulator_enabled()` tell what is active.

### Testing keys

Outside production, an empty `site_key` or `secret_key` uses the Cloudflare testing keys, and a key set to a case name, in any letter case, uses that test key. Change the default test keys with `Turnstile::use_testing_site_key()` and `use_testing_secret_key()`.

| `SiteKey` | Key | Behaviour |
|---|---|---|
| `VisiblePassing` (default) | `1x00000000000000000000AA` | Visible, always passes |
| `VisibleBlocks` | `2x00000000000000000000AB` | Visible, always blocks |
| `InvisiblePassing` | `1x00000000000000000000BB` | Invisible, always passes |
| `InvisibleBlocks` | `2x00000000000000000000BB` | Invisible, always blocks |
| `ForceInteraction` | `3x00000000000000000000FF` | Always forces an interactive challenge |

| `SecretKey` | Key | Behaviour |
|---|---|---|
| `Passing` (default) | `1x0000000000000000000000000000000AA` | Every token passes |
| `Fails` | `2x0000000000000000000000000000000AA` | Every token fails |
| `Spent` | `3x0000000000000000000000000000000AA` | Every token answers as already spent |

## Verifying a token

Resolve the `Turnstile` service and call `challenge()` with the token, the optional client IP and an optional idempotency key. It posts to Cloudflare Siteverify and returns a `Challenge`.

```rust
use laracrust_turnstile::Turnstile;

let turnstile = laravel::resolve::<Turnstile>().await?;
let challenge = turnstile.challenge(&token, Some(request.ip()), None).await?;

if challenge.is_successful() {
    // ...
}
```

`challenge_from_request(&request)` takes the token from the configured key and the IP from the request. Load the input first with `request.load_input().await?`. A missing token is verified as an empty one.

A failed token is not an error: the `Challenge` has `success == false`. These are errors:

| Error | When |
|---|---|
| `TurnstileError::InvalidChallenge(Box<Challenge>)` | Cloudflare answers a server error (`internal-error`) or a backend error (`bad-request`, `timeout-or-duplicate`, `timeout-or-duplicated`) |
| `TurnstileError::RequestFailed(..)` | Cloudflare is unreachable, answers a non-2xx status or an unreadable body |
| `TurnstileError::MissingChallenge` | A handler asks for the verified `Challenge` and no middleware verified one |

### The challenge

| Method | Returns |
|---|---|
| `is_successful()`, `is_not_successful()` | Whether the token passed |
| `is_action(action)`, `is_not_action(action)` | Whether the widget declared exactly that action |
| `is_customer_data(pattern)`, `is_not_customer_data(pattern)` | Whether the `cdata` matches the pattern, where `*` is a wildcard (`"user-*"`) |
| `has_error(&[codes])`, `missing_error(&[codes])` | Whether Cloudflare returned any of the error codes |
| `is_frontend_error()` | Whether the secret or token was tampered with (`missing-input-secret`, `invalid-input-secret`, `missing-input-response`, `invalid-input-response`) |
| `is_backend_error()` | Whether the request is at fault (`bad-request`, `timeout-or-duplicate`, `timeout-or-duplicated`) |
| `is_server_error()` | Whether Cloudflare is at fault (`internal-error`) |
| `metadata(key)` | A metadata value, with `dot.notation` |
| `Challenge::of(&request)` | The challenge `VerifyTurnstile` verified for the request |

The public fields are `success`, `hostname`, `action`, `cdata`, `metadata`, `errors` and `solved_at`.

## Validation rule

`ValidTurnstile` checks the token of a form field. Name the field after the configured key with a serde rename:

```rust
use laracrust_turnstile::ValidTurnstile;

#[laravel::input]
pub struct Comment {
    #[serde(rename = "cf-turnstile-response", default)]
    #[validate(ValidTurnstile::new())]
    token: String,
}
```

A missing, empty or failed token is a field error with the message of the configured locale. `.accept_failed()` lets a failed challenge pass, and a missing token still fails. The rule passes without a call while Turnstile is disabled.

> [!WARNING]
>
> The rule sends no client IP to Cloudflare and cannot skip authenticated users: the framework gives rules no access to the request. Use `VerifyTurnstile` for those.

## Middleware

`VerifyTurnstile` verifies the token before the handler runs:

```rust
use laracrust_turnstile::VerifyTurnstile;

routing.web(|route| {
    route
        .middleware(VerifyTurnstile::for_guests::<User>().input("token").action("login"))
        .group(|route| {
            route.post("/login", login);
        });
});
```

| Builder | Effect |
|---|---|
| `VerifyTurnstile::new()` | Verifies every request |
| `VerifyTurnstile::for_guests::<U>()` | Skips the check when a user of type `U` is authenticated |
| `.input(key)` | Reads the token, and reports the error, on another key |
| `.action(name)` | The challenge must declare that action |
| `.accept_failed()` | A failed challenge passes |

The checks run in this order: Turnstile disabled, authenticated user, challenge success (and action), `accept_failed`. Otherwise the request fails with a field error on the token key. The verified `Challenge` is the extractor of the handler, or `Challenge::of(&request)`:

```rust
use laracrust_turnstile::Challenge;

async fn login(challenge: Challenge) -> String {
    challenge.hostname.unwrap_or_default()
}
```

The extractor fails with `TurnstileError::MissingChallenge` when no middleware verified a challenge, such as on a skipped request.

## Interstitial

The interstitial sends first-time visitors to a page that solves a challenge, remembers it in the session and returns them to the URL they wanted. Register the page once, in the `web` group, and protect the routes:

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

* A visitor that solved the challenge, forever or until `interstitial_minutes` pass, continues. Otherwise the intended URL is stored and they are redirected to the page. The intended URL is stored for `GET` requests only.
* JSON clients get `400` with `{"success": false, "message": "Requires Turnstile Challenge.", "redirect_url": ".."}`.
* A failed verification redirects back to the page with a field error on the token key. JSON clients get `422`.
* `RequireInterstitial::for_guests::<U>()` skips an authenticated user of type `U`.
* When Turnstile is disabled the middleware lets every request through.

To change the page, override `resources/views/vendor/turnstile/interstitial.html`, or set `interstitial_view`. The view receives `locale`, `title`, `description`, `key` and the pre-rendered HTML `widget` and `script`.

## Script and widget

`Script` renders the Cloudflare script tag, and `Widget` the `div` Cloudflare fills. Both take the `Turnstile` service and render nothing while Turnstile is disabled.

```rust
use laracrust_turnstile::{SiteKey, Script, Widget};

let turnstile = laravel::resolve::<Turnstile>().await?;

let script = Script::new().explicit().onload("start").preconnect().render(&turnstile);
let widget = Widget::new()
    .site_key(SiteKey::InvisiblePassing)
    .attribute("data-action", "login")
    .render(&turnstile);
```

| `Script` builder | Effect |
|---|---|
| `async_load(bool)`, `defer(bool)` | The `async` and `defer` attributes, both on by default |
| `explicit()` | Adds `render=explicit` |
| `onload(name)` | Names the function Cloudflare calls on load |
| `meta(name)` | Adds a `<meta>` tag named `name` with the site key |
| `preconnect()` | Adds a `<link rel="preconnect">` for Cloudflare |
| `attribute(name, value)` | Adds an attribute to the `<script>` tag, such as `nonce` |

| `Widget` builder | Effect |
|---|---|
| `site_key(key)` | A `SiteKey` or a name such as `invisible-blocks`; any other value uses the site key of the service |
| `attribute(name, value)` | Adds an attribute; `class` is appended to `cf-turnstile` and `data-sitekey` replaces the key |

With `emulator` on, the script renders the bundled mock of the Cloudflare API inline, for browser tests.

### Template functions

With the `minijinja` feature, the views can call them:

```html
{{ turnstile_script() }}
{{ turnstile_widget() }}
{{ turnstile_widget("invisible-passing") }}
```

They render the default `Script` and a `Widget` with an optional site key name. For more options, build the HTML in the handler and pass it to the view. They build a fresh `Turnstile` from the configuration, so keys and fakes set on the singleton are not seen by templates.

## Testing

Tests never need Cloudflare. In the `testing` environment (the default of `#[laravel::test]`) every verification passes. Fake a different challenge with `fake()`:

```rust
use laracrust_turnstile::{Challenge, Turnstile};

let turnstile = laravel::resolve::<Turnstile>().await?;

turnstile.fake(Challenge {
    success: false,
    action: Some("login".to_owned()),
    ..Challenge::default()
});
```

`fake()` returns that challenge every time, in every environment, without calling Cloudflare. To test the real call, set the environment to `production` and fake the HTTP client with `laravel::http::client::fake()`.

Test your own service provider with [`laracrust-meta-testing`](https://github.com/Laracrust/MetaTesting). This package does so in `tests/provider.rs`.

## Localization

The package does not use Laravel's translations yet. It ships its own messages (`interstitial.title`, `interstitial.description` and `validation.invalid`) in English and Spanish, and `TurnstileConfig::locale` selects the language. `Locale` also exposes them as `interstitial_title()`, `interstitial_description()` and `invalid_message()`.

## Differences from the PHP package

| PHP feature | Rust port | Reason |
|---|---|---|
| `Turnstile` facade | `laravel::resolve::<Turnstile>()` or `Inject<Turnstile>` | No facades |
| `success()` and `failed()` on the service | Omitted | README-only in PHP, never existed in code |
| `onPrecognitive()` and the `global` interstitial option | Omitted | README-only in PHP, never existed in code |
| Middleware aliases and the string form `turnstile:<input>,<guards>,..` | `VerifyTurnstile` and `RequireInterstitial` builders | No middleware alias strings exist in the framework |
| Several guards per check (`auth=a,b`) | `for_guests::<U>()` skips one authenticated user type | A package cannot name guards |
| `turnstile` rule with `accept-failed`, `auth` and client IP | `ValidTurnstile::new().accept_failed()`, without `for_guests` and without client IP | `Field::request` is private in laravel-rust 0.7.0, so the rule cannot reach the request. Use the middleware for IP and guests |
| `TurnstileRequest` form request | The `Challenge` extractor and `Challenge::of(&request)` | No form request classes |
| Verified challenge kept in the container until termination | Kept in the request extensions | No request-scoped container |
| `Turnstile::fake()` returns the challenge once, then `timeout-or-duplicate` | `fake(challenge)` returns the same challenge every time | Simpler; fake a challenge with the `timeout-or-duplicate` error to test a spent token |
| Extra helpers | `Challenge::is_frontend_error()`, `is_backend_error()`, `is_server_error()` and `Turnstile::config()` | Added for the middleware and handlers |
| `timeout-or-duplicated` error spelling | Both `timeout-or-duplicate` (Cloudflare) and `timeout-or-duplicated` (PHP) count | The PHP source misspells the Cloudflare code |
| `ForceInteraction` site key missing in one `match` arm | Accepted as a site key name everywhere | PHP forgets it in one place |
| `<x-turnstile::script />` and `<x-turnstile::widget />` Blade components | `Script::render(&Turnstile)` and `Widget::render(&Turnstile)`, and template functions | No Blade; renders take the service. `Script::meta(name)` always takes a name |
| Template functions share the container service | `turnstile_script()` and `turnstile_widget()` build a fresh `Turnstile` from the configuration | Template functions are synchronous and cannot resolve services |
| Interstitial middleware redirects even when Turnstile is disabled | Lets the request through | `false` disables Turnstile completely, and the page renders no widget, so the visitor could never pass |
| Intended URL stored for every method | Stored for `GET` only | The browser cannot return to a `POST` |
| Failed interstitial verification | Redirect with flashed errors; JSON clients get `422` | Framework validation error handling |
| `InterstitialController::register()` | `interstitial::routes(&mut Router, path)` | Routes are registered by the application |
| Livewire trait and Filament form field, with their views and `notification.*` messages | Omitted | No Rust port of Livewire or Filament |
| Browser test pages and the Vitest suite of the mock | Omitted; the mock script ships in `resources/js/turnstile-mock.js` | A Rust crate has no Node toolchain |
| Translation files and their publishing | Built-in English and Spanish table selected by `TurnstileConfig::locale` | Laravel's translations are not used yet |
| `vendor:publish` of views and config | Override views in `resources/views/vendor/turnstile/`; configure in `with_config` | No publishing |
| Per-call Guzzle options and HTTP/3 selection | `timeout_seconds` setting | The framework HTTP client is reqwest |

## Laravel Boost

This package ships a [Laravel Boost](https://laravel.com/docs/boost) guideline at `resources/boost/guidelines/core.md` and the skills `laracrust-turnstile-verify-challenge`, `laracrust-turnstile-protect-route` and `laracrust-turnstile-interstitial` under `resources/boost/skills/`, so AI agents know how to use the package.

## Security

If you discover any security-related issues, please email darkghosthunter@gmail.com instead of using the issue tracker.

# License

This specific package version is licensed under the terms of the [MIT License](LICENSE), at the time of publishing.

[Laravel](https://laravel.com) is a Trademark of [Taylor Otwell](https://github.com/TaylorOtwell/). Copyright © 2011–2026 Laravel LLC.
