//! Cloudflare Turnstile, the no-CAPTCHA, for Laravel Rust applications.
//!
//! Register [`TurnstileServiceProvider`], then verify tokens with the [`Turnstile`] service.
//!
//! ```no_run
//! use laracrust_turnstile::{Turnstile, TurnstileServiceProvider};
//! use laravel::Application;
//!
//! Application::configure().with_providers(|providers| {
//!     providers.add(TurnstileServiceProvider);
//! });
//!
//! # async fn verify(token: &str) -> laravel::Result<()> {
//! let turnstile = laravel::resolve::<Turnstile>().await?;
//! let challenge = turnstile.challenge(token, None, None).await?;
//!
//! assert!(challenge.is_successful());
//! # Ok(())
//! # }
//! ```

pub mod challenge;
pub mod config;
pub mod emulator;
pub mod environment;
pub mod error;
pub mod http;
pub mod keys;
pub mod locale;
pub mod provider;
pub mod rule;
pub mod turnstile;
pub mod view;

pub use challenge::Challenge;
pub use config::TurnstileConfig;
pub use emulator::EmulatorOutcome;
pub use environment::Environment;
pub use error::TurnstileError;
pub use http::{RequireInterstitial, VerifyTurnstile};
pub use keys::{SecretKey, SiteKey};
pub use locale::Locale;
pub use provider::TurnstileServiceProvider;
pub use rule::ValidTurnstile;
pub use turnstile::Turnstile;
pub use view::{Script, Widget};
