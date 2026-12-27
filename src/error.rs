//! Errors raised while verifying Cloudflare Turnstile challenges.

use crate::challenge::Challenge;

/// Errors of the Turnstile verification.
#[derive(Debug, thiserror::Error)]
pub enum TurnstileError {
    /// Cloudflare answered a server error or a backend error, such as a spent token.
    ///
    /// Carries the offending [`Challenge`], like PHP's `InvalidChallengeException`.
    #[error("The Cloudflare Turnstile challenge could not be verified: {}", .0.errors.join(", "))]
    InvalidChallenge(Box<Challenge>),

    /// The call to the Siteverify endpoint failed or answered a non-2xx status.
    #[error("The Cloudflare Turnstile request failed: {0}")]
    RequestFailed(#[from] laravel::http::client::Error),

    /// The emulator could not verify the token, because `APP_KEY` or the cache does not work.
    #[error("The Turnstile Emulator failed: {0}")]
    EmulatorFailed(laravel::Error),

    /// The emulator is on while the Turnstile environment is production.
    #[error("The Turnstile Emulator cannot be enabled in production.")]
    EmulatorInProduction,

    /// The request has no verified challenge, because no middleware verified one.
    #[error("No Cloudflare Turnstile challenge was verified for this request.")]
    MissingChallenge,
}
