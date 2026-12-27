//! The Turnstile Emulator, which issues and verifies tokens without contacting Cloudflare.
//!
//! With `TurnstileConfig::emulator` on, [`Script`](crate::Script) loads the emulator script from the
//! application, and [`Turnstile::challenge`](crate::Turnstile::challenge) verifies its tokens here.
//! It passes anyone who asks, so the application refuses to boot with it in production.

use std::str::FromStr;

use laravel::crypt::{self, DecryptError};
use laravel::time::{Timestamp, ToSpan};
use laravel::{cache, str};
use serde::de::IntoDeserializer;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::challenge::Challenge;

/// The prefix every emulated token starts with.
pub const PREFIX: &str = "EMU.";

/// Seconds an emulated token is valid, like Cloudflare's tokens.
pub const TTL_SECONDS: i64 = 300;

/// How the emulator resolves a challenge.
///
/// It parses from its lowercase name, such as `"pass"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, laravel::Enum)]
#[serde(rename_all = "lowercase")]
pub enum EmulatorOutcome {
    /// The widget solves itself and the token passes.
    #[default]
    Pass,
    /// The widget asks for a click, then the token passes.
    Interactive,
    /// The widget fails with the code `600010` and gets no token.
    Block,
    /// The widget solves itself and the token fails with `invalid-input-response`.
    Fail,
    /// The widget solves itself and the token fails with `timeout-or-duplicate`.
    Spent,
}

impl FromStr for EmulatorOutcome {
    type Err = serde::de::value::Error;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::deserialize(name.into_deserializer())
    }
}

/// What an emulated token carries, encrypted.
#[derive(Serialize, Deserialize)]
struct Payload {
    id: String,
    outcome: EmulatorOutcome,
    action: String,
    cdata: String,
    hostname: String,
    iat: i64,
}

/// Issues a token that [`verify`] resolves with the outcome and the challenge data.
///
/// The widget never asks for a [`Block`](EmulatorOutcome::Block) token, and one issued here passes.
///
/// # Errors
///
/// Fails when the application has no valid `APP_KEY`.
///
/// # Panics
///
/// Panics outside of the application.
pub fn issue(
    outcome: EmulatorOutcome,
    action: &str,
    cdata: &str,
    hostname: &str,
) -> laravel::Result<String> {
    let token = crypt::encrypt(Payload {
        id: str::uuid().to_string(),
        outcome,
        action: action.to_owned(),
        cdata: cdata.to_owned(),
        hostname: hostname.to_owned(),
        iat: laravel::now().timestamp().as_second(),
    })?;

    Ok(format!("{PREFIX}{token}"))
}

/// Verifies a token like Cloudflare Siteverify does, with the same error codes.
///
/// A token works once and for [`TTL_SECONDS`]; the default cache store remembers the used ones.
///
/// # Errors
///
/// Fails when the application has no valid `APP_KEY` or the cache cannot be written.
///
/// # Panics
///
/// Panics outside of the application.
pub async fn verify(token: &str) -> laravel::Result<Challenge> {
    if token.is_empty() {
        return Ok(failure("missing-input-response"));
    }

    let payload = match token.strip_prefix(PREFIX).map(crypt::decrypt::<Payload>) {
        Some(Ok(payload)) => payload,
        // Only a bad token is the visitor's fault; a missing `APP_KEY` must surface.
        Some(Err(error)) if !error.is::<DecryptError>() => return Err(error),
        _ => return Ok(failure("invalid-input-response")),
    };

    let is_expired = payload.iat < laravel::now().timestamp().as_second() - TTL_SECONDS;
    let key = format!("turnstile-emulator:{}", payload.id);

    // `add` stores the id only once, so a second verification finds the token spent.
    if is_expired || !cache::add(&key, true, TTL_SECONDS.seconds()).await? {
        return Ok(failure("timeout-or-duplicate"));
    }

    Ok(match payload.outcome {
        EmulatorOutcome::Fail => failure("invalid-input-response"),
        EmulatorOutcome::Spent => failure("timeout-or-duplicate"),
        EmulatorOutcome::Pass | EmulatorOutcome::Interactive | EmulatorOutcome::Block => {
            Challenge {
                success: true,
                hostname: Some(payload.hostname),
                action: Some(payload.action),
                cdata: Some(payload.cdata),
                metadata: json!({ "emulated": true }),
                errors: Vec::new(),
                solved_at: Timestamp::from_second(payload.iat)
                    .ok()
                    .map(|time| time.to_string()),
            }
        }
    })
}

/// Returns a failed challenge with one error code.
fn failure(code: &str) -> Challenge {
    Challenge {
        errors: vec![code.to_owned()],
        ..Challenge::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_parse_from_their_lowercase_name() {
        assert_eq!("pass".parse(), Ok(EmulatorOutcome::Pass));
        assert_eq!("interactive".parse(), Ok(EmulatorOutcome::Interactive));
        assert_eq!("block".parse(), Ok(EmulatorOutcome::Block));
        assert_eq!("fail".parse(), Ok(EmulatorOutcome::Fail));
        assert_eq!("spent".parse(), Ok(EmulatorOutcome::Spent));
        assert!("other".parse::<EmulatorOutcome>().is_err());
    }
}
