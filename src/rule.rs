//! The [`ValidTurnstile`] validation rule, which checks a Turnstile token in a form field.

use laravel::validation::{Field, InputValue, RuleError, ValidationRule};

use crate::turnstile::Turnstile;

/// Requires the field to hold a Turnstile token that Cloudflare accepts, like PHP's `turnstile`
/// rule.
///
/// The rule is implicit: a missing or empty token fails with the locale message of
/// `TurnstileConfig::locale`, and no `required` rule is needed. It passes without a call to
/// Cloudflare while Turnstile is disabled. Name the field after `TurnstileConfig::key` with a serde
/// rename:
///
/// ```ignore
/// use laracrust_turnstile::ValidTurnstile;
///
/// #[laravel::input]
/// pub struct Comment {
///     #[serde(rename = "cf-turnstile-response", default)]
///     #[validate(ValidTurnstile::new())]
///     token: String,
/// }
/// ```
///
/// A failed challenge is an invalid field; a spent token or a Cloudflare error is a
/// [`TurnstileError::InvalidChallenge`](crate::TurnstileError) that reaches the error handler.
///
/// The rule cannot send the client IP to Cloudflare or skip authenticated users, because the
/// framework gives rules no access to the request. Use [`VerifyTurnstile`](crate::VerifyTurnstile)
/// for those.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidTurnstile {
    /// Whether a failed challenge still passes.
    accept_failed: bool,
}

impl ValidTurnstile {
    /// Passes only a successful challenge.
    pub const fn new() -> Self {
        Self {
            accept_failed: false,
        }
    }

    /// Lets a failed challenge pass, like PHP's `accept-failed` parameter.
    ///
    /// A missing token still fails.
    #[must_use]
    pub const fn accept_failed(mut self) -> Self {
        self.accept_failed = true;
        self
    }
}

impl ValidationRule for ValidTurnstile {
    /// Rejects the field unless it holds a token whose challenge succeeds.
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let turnstile = laravel::resolve::<Turnstile>().await?;

        if turnstile.is_disabled() {
            return Ok(());
        }

        let invalid = turnstile.config().locale.invalid_message();
        let Some(token) = field
            .value
            .and_then(InputValue::as_str)
            .filter(|token| !token.is_empty())
        else {
            return Err(field.reject(invalid));
        };

        let challenge = turnstile.challenge(token, None, None).await?;

        if challenge.is_successful() || self.accept_failed {
            Ok(())
        } else {
            Err(field.reject(invalid))
        }
    }

    /// Runs on missing and empty values, so an absent token fails.
    fn implicit(&self) -> bool {
        true
    }
}
