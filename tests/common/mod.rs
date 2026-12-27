//! Shared test applications and handlers for the `laracrust-turnstile` suites.

#![allow(dead_code)]

use laracrust_turnstile::{
    Challenge, RequireInterstitial, Turnstile, TurnstileConfig, TurnstileServiceProvider,
    ValidTurnstile, VerifyTurnstile, http::interstitial,
};
use laravel::Application;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::http::Request;
use laravel::model::{self, create, model};
use laravel::time::Timestamp;
use laravel::validation::Valid;

/// Secret key the production applications use.
pub const SECRET_KEY: &str = "real-secret-key";

/// The application's user.
#[model]
#[derive(Authenticatable)]
pub struct User {
    /// Autoincrement key.
    pub id: i64,
    /// Display name.
    pub name: String,
    /// Login email.
    pub email: String,
    /// Bcrypt hash of the password.
    #[serde(skip)]
    pub password: PasswordHash,
    /// Remember-me token.
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// When the row was created.
    pub created_at: Option<Timestamp>,
    /// When the row was last updated.
    pub updated_at: Option<Timestamp>,
}

/// Input whose token the rule checks.
#[laravel::input]
#[validate(anyone)]
pub struct Comment {
    #[serde(rename = "cf-turnstile-response", default)]
    #[validate(ValidTurnstile::new())]
    token: String,
}

/// Input whose token the rule checks, accepting failed challenges.
#[laravel::input]
#[validate(anyone)]
pub struct LenientComment {
    #[serde(rename = "cf-turnstile-response", default)]
    #[validate(ValidTurnstile::new().accept_failed())]
    token: String,
}

/// Answers `valid` once `Comment` validates.
async fn comment(Valid(_): Valid<Comment>) -> &'static str {
    "valid"
}

/// Answers `valid` once `LenientComment` validates.
async fn lenient_comment(Valid(_): Valid<LenientComment>) -> &'static str {
    "valid"
}

/// Answers the hostname of the challenge the middleware verified.
async fn protected(challenge: Challenge) -> String {
    challenge.hostname.unwrap_or_default()
}

/// Answers whether a challenge is available to the handler without the extractor.
async fn maybe_challenge(request: Request) -> &'static str {
    if Challenge::of(&request).is_some() {
        "challenge"
    } else {
        "no challenge"
    }
}

/// Answers `downloads`, for the routes behind the interstitial.
async fn downloads() -> &'static str {
    "downloads"
}

/// Renders the fixture view that calls the template functions.
async fn functions() -> laravel::view::View {
    laravel::view::view("fixtures::functions", laravel::view::data! {})
}

/// Answers `reached`, for routes that need no challenge.
async fn reached() -> &'static str {
    "reached"
}

/// Returns a test application builder with the provider, in-memory SQLite, the session guard and
/// the routes that use the rule and the middleware.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", "sqlite::memory:"),
            ("DB_MAX_CONNECTIONS", "1"),
        ])
        .refresh_database()
        .with_providers(|providers| {
            providers.add(TurnstileServiceProvider);
        })
        .with_views(|views, _| {
            views.namespace("fixtures", "tests/fixtures/views");
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                interstitial::routes(route, "/turnstile/interstitial");
                route.middleware(RequireInterstitial::new()).group(|route| {
                    route.get("/downloads", downloads);
                });
                route
                    .middleware(RequireInterstitial::for_guests::<User>())
                    .group(|route| {
                        route.get("/guests-downloads", downloads);
                    });
                route.get("/functions", functions);
                route.post("/verify", verify);
                route.post("/unverified", protected);
                route.post("/comment", comment);
                route.post("/lenient-comment", lenient_comment);
                route.middleware(VerifyTurnstile::new()).group(|route| {
                    route.post("/protected", protected);
                });
                route
                    .middleware(VerifyTurnstile::new().input("token"))
                    .group(|route| {
                        route.post("/custom-input", protected);
                    });
                route
                    .middleware(VerifyTurnstile::new().action("login"))
                    .group(|route| {
                        route.post("/action", protected);
                    });
                route
                    .middleware(VerifyTurnstile::new().accept_failed())
                    .group(|route| {
                        route.post("/lenient", maybe_challenge);
                    });
                route
                    .middleware(VerifyTurnstile::for_guests::<User>())
                    .group(|route| {
                        route.post("/guests", reached);
                    });
            });
        })
}

/// Creates the `users` table and a user.
pub async fn user() -> laravel::Result<User> {
    laravel::db::default_connection()?
        .schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.string("password");
            table.remember_token();
            table.timestamps();
        })
        .await?;

    create!(User {
        name: "John Doe",
        email: "john@doe.com",
        password: "secret-password",
    })
    .await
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

/// Builds a production application with real keys and a Spanish locale.
pub fn create_spanish_production() -> Application {
    configure_with(|config| {
        config.env = Some("production".to_owned());
        config.secret_key = SECRET_KEY.to_owned();
        config.locale = laracrust_turnstile::Locale::Es;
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

/// Returns a staging application builder with the emulator on, blocking by default.
pub fn configure_emulated() -> ApplicationBuilder {
    configure().with_envs([
        ("TURNSTILE_ENV", "staging"),
        ("TURNSTILE_EMULATOR", "true"),
        ("TURNSTILE_EMULATOR_OUTCOME", "block"),
    ])
}

/// Builds a staging application with the emulator on, blocking by default.
pub fn create_emulated() -> Application {
    configure_emulated().create()
}

/// Builds a testing application with the emulator on and a Spanish locale.
pub fn create_spanish_emulated() -> Application {
    configure_with(|config| {
        config.emulator = true;
        config.locale = laracrust_turnstile::Locale::Es;
    })
}

/// Builds an application with the emulator on and Turnstile disabled.
pub fn create_disabled_emulated() -> Application {
    configure_with(|config| {
        config.env = Some("false".to_owned());
        config.emulator = true;
    })
}

/// Builds an application that remembers the interstitial challenge for ten minutes.
pub fn create_remembering_for_minutes() -> Application {
    configure_with(|config| config.interstitial_minutes = Some(10))
}

/// Builds an application after changing the Turnstile configuration.
fn configure_with(change: fn(&mut TurnstileConfig)) -> Application {
    configure()
        .with_config(move |config, _| change(config.section_mut::<TurnstileConfig>()))
        .create()
}
