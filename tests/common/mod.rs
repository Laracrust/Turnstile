//! Shared test applications and handlers for the `laracrust-turnstile` suites.

#![allow(dead_code)]

use laracrust_turnstile::{Turnstile, TurnstileConfig, TurnstileServiceProvider};
use laravel::Application;
use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;

/// Secret key the production applications use.
pub const SECRET_KEY: &str = "real-secret-key";

/// Returns a test application builder with the provider and a route that verifies the token.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(TurnstileServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/verify", verify);
            });
        })
}

/// Verifies the request token, answering `success` or `failed`.
async fn verify(turnstile: Inject<Turnstile>, mut request: Request) -> laravel::Result<String> {
    request.load_input().await?;

    let challenge = turnstile.challenge_from_request(&request).await?;

    Ok(if challenge.is_successful() {
        "success"
    } else {
        "failed"
    }
    .to_owned())
}

/// Builds the default test application, which Turnstile treats as `testing`.
pub fn create() -> Application {
    configure().create()
}

/// Builds an application in production with real keys, so verifications call Cloudflare.
pub fn create_production() -> Application {
    configure_with(|config| {
        config.env = Some("production".to_owned());
        config.site_key = "real-site-key".to_owned();
        config.secret_key = SECRET_KEY.to_owned();
    })
}

/// Builds an application whose Turnstile environment is a sandbox, with the testing keys.
pub fn create_sandbox() -> Application {
    configure_with(|config| config.env = Some("local".to_owned()))
}

/// Builds an application with Turnstile disabled.
pub fn create_disabled() -> Application {
    configure_with(|config| config.env = Some("false".to_owned()))
}

/// Builds an application with the emulator on and a Spanish locale.
pub fn create_spanish_emulated() -> Application {
    configure_with(|config| {
        config.emulator = true;
        config.locale = laracrust_turnstile::Locale::Es;
    })
}

/// Builds an application after changing the Turnstile configuration.
fn configure_with(change: fn(&mut TurnstileConfig)) -> Application {
    configure()
        .with_config(move |config, _| change(config.section_mut::<TurnstileConfig>()))
        .create()
}
