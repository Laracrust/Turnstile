//! The answer of Cloudflare to a Turnstile token.

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::http::Request;
use laravel::str::Str;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::TurnstileError;

/// Errors that say the request, not Cloudflare, is at fault: a bad request or a spent token.
///
/// Cloudflare spells the second one `timeout-or-duplicate`; the PHP package spells it
/// `timeout-or-duplicated`. Both count.
const BACKEND_ERRORS: [&str; 3] = [
    "bad-request",
    "timeout-or-duplicate",
    "timeout-or-duplicated",
];

/// Errors that say the secret or the token was tampered with.
const FRONTEND_ERRORS: [&str; 4] = [
    "missing-input-secret",
    "invalid-input-secret",
    "missing-input-response",
    "invalid-input-response",
];

/// A Turnstile challenge as Cloudflare Siteverify answered it.
///
/// It deserializes from the Siteverify JSON body, so `error-codes` fills
/// [`errors`](Self::errors) and `challenge_ts` fills [`solved_at`](Self::solved_at). Absent fields
/// take their empty value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Challenge {
    /// Whether the token passed.
    pub success: bool,
    /// Hostname of the site where the challenge was solved.
    pub hostname: Option<String>,
    /// Action the widget declared, if any.
    pub action: Option<String>,
    /// Customer data the widget declared (`cdata`), if any.
    pub cdata: Option<String>,
    /// Extra data Cloudflare returns, such as the `ephemeral_id`.
    pub metadata: Value,
    /// Error codes Cloudflare returned (`error-codes`), such as `invalid-input-response`.
    #[serde(alias = "error-codes")]
    pub errors: Vec<String>,
    /// When the challenge was solved, as an ISO 8601 text (`challenge_ts`).
    #[serde(rename = "challenge_ts", alias = "solved_at")]
    pub solved_at: Option<String>,
}

impl Default for Challenge {
    /// Returns a failed challenge with no data, no errors and an empty metadata object.
    fn default() -> Self {
        Self {
            success: false,
            hostname: None,
            action: None,
            cdata: None,
            metadata: Value::Object(Map::new()),
            errors: Vec::new(),
            solved_at: None,
        }
    }
}

impl Challenge {
    /// Returns whether the token passed.
    pub const fn is_successful(&self) -> bool {
        self.success
    }

    /// Returns whether the token failed.
    pub const fn is_not_successful(&self) -> bool {
        !self.success
    }

    /// Returns whether the widget declared exactly this action.
    ///
    /// A challenge without action only matches the empty text, like PHP's empty default.
    pub fn is_action(&self, action: &str) -> bool {
        self.action.as_deref().unwrap_or_default() == action
    }

    /// Returns whether the widget declared a different action.
    pub fn is_not_action(&self, action: &str) -> bool {
        !self.is_action(action)
    }

    /// Returns whether the customer data matches the pattern, where `*` matches any characters.
    ///
    /// `"user-*"` matches `"user-42"`. A challenge without customer data only matches patterns
    /// that match the empty text, like `"*"`.
    pub fn is_customer_data(&self, pattern: &str) -> bool {
        self.cdata.as_deref().unwrap_or_default().resembles(pattern)
    }

    /// Returns whether the customer data does not match the pattern.
    pub fn is_not_customer_data(&self, pattern: &str) -> bool {
        !self.is_customer_data(pattern)
    }

    /// Returns whether Cloudflare returned any of the error codes.
    ///
    /// An empty list of codes matches nothing.
    pub fn has_error(&self, codes: &[&str]) -> bool {
        codes
            .iter()
            .any(|code| self.errors.iter().any(|error| error == code))
    }

    /// Returns whether Cloudflare returned none of the error codes.
    pub fn missing_error(&self, codes: &[&str]) -> bool {
        !self.has_error(codes)
    }

    /// Returns whether the secret or the token was tampered with.
    pub fn is_frontend_error(&self) -> bool {
        self.has_error(&FRONTEND_ERRORS)
    }

    /// Returns whether the request is at fault, such as a spent token.
    pub fn is_backend_error(&self) -> bool {
        self.has_error(&BACKEND_ERRORS)
    }

    /// Returns whether Cloudflare is at fault.
    pub fn is_server_error(&self) -> bool {
        self.has_error(&["internal-error"])
    }

    /// Returns the challenge that [`VerifyTurnstile`](crate::VerifyTurnstile) verified for this
    /// request, or `None` when no middleware did, or the request had no token.
    pub fn of(request: &Request) -> Option<&Self> {
        request.extension::<Self>()
    }

    /// Returns a metadata value by its key in `dot.notation`, such as `"ephemeral_id"`.
    ///
    /// A key that exists as it is wins over the nested path. Numbers walk into lists.
    pub fn metadata(&self, key: &str) -> Option<&Value> {
        if let Some(value) = self.metadata.get(key) {
            return Some(value);
        }

        key.split('.')
            .try_fold(&self.metadata, |value, segment| match value {
                Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
                other => other.get(segment),
            })
    }
}

/// Extracts the verified challenge in a handler, failing with
/// [`TurnstileError::MissingChallenge`] when the request has none.
impl<S: Send + Sync> FromRequestParts<S> for Challenge {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or_else(|| TurnstileError::MissingChallenge.into())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn challenge_with(errors: &[&str]) -> Challenge {
        Challenge {
            errors: errors.iter().map(|error| (*error).to_owned()).collect(),
            ..Challenge::default()
        }
    }

    #[test]
    fn success_checks_read_the_flag() {
        let passed = Challenge {
            success: true,
            ..Challenge::default()
        };

        assert!(passed.is_successful());
        assert!(!passed.is_not_successful());
        assert!(Challenge::default().is_not_successful());
    }

    #[test]
    fn action_must_match_exactly() {
        let challenge = Challenge {
            action: Some("login".to_owned()),
            ..Challenge::default()
        };

        assert!(challenge.is_action("login"));
        assert!(challenge.is_not_action("logout"));
        assert!(!challenge.is_action("Login"));
        assert!(Challenge::default().is_action(""));
    }

    #[test]
    fn customer_data_accepts_wildcards() {
        let challenge = Challenge {
            cdata: Some("user-42".to_owned()),
            ..Challenge::default()
        };

        assert!(challenge.is_customer_data("user-42"));
        assert!(challenge.is_customer_data("user-*"));
        assert!(challenge.is_customer_data("*-42"));
        assert!(challenge.is_not_customer_data("admin-*"));
        assert!(Challenge::default().is_customer_data("*"));
        assert!(Challenge::default().is_not_customer_data("user-*"));
    }

    #[test]
    fn errors_are_found_by_code() {
        let challenge = challenge_with(&["bad-request", "invalid-input-secret"]);

        assert!(challenge.has_error(&["internal-error", "bad-request"]));
        assert!(challenge.missing_error(&["internal-error"]));
        assert!(!challenge.has_error(&[]));
    }

    #[test]
    fn error_groups_follow_php() {
        assert!(challenge_with(&["missing-input-secret"]).is_frontend_error());
        assert!(challenge_with(&["invalid-input-secret"]).is_frontend_error());
        assert!(challenge_with(&["missing-input-response"]).is_frontend_error());
        assert!(challenge_with(&["invalid-input-response"]).is_frontend_error());
        assert!(challenge_with(&["bad-request"]).is_backend_error());
        assert!(challenge_with(&["timeout-or-duplicate"]).is_backend_error());
        assert!(challenge_with(&["timeout-or-duplicated"]).is_backend_error());
        assert!(challenge_with(&["internal-error"]).is_server_error());
        assert!(!challenge_with(&["invalid-input-response"]).is_backend_error());
        assert!(!challenge_with(&["bad-request"]).is_server_error());
        assert!(!challenge_with(&["internal-error"]).is_frontend_error());
    }

    #[test]
    fn metadata_is_read_with_dot_notation() {
        let challenge = Challenge {
            metadata: json!({ "ephemeral_id": "x", "nested": { "list": [10, 20] }, "a.b": 1 }),
            ..Challenge::default()
        };

        assert_eq!(challenge.metadata("ephemeral_id"), Some(&json!("x")));
        assert_eq!(challenge.metadata("nested.list.1"), Some(&json!(20)));
        assert_eq!(challenge.metadata("a.b"), Some(&json!(1)));
        assert_eq!(challenge.metadata("nested.missing"), None);
        assert_eq!(challenge.metadata("nested.list.x"), None);
        assert_eq!(challenge.metadata("missing"), None);
    }

    #[test]
    fn it_deserializes_the_siteverify_body() {
        let challenge: Challenge = serde_json::from_value(json!({
            "success": false,
            "challenge_ts": "2022-02-28T15:14:30.096Z",
            "hostname": "example.com",
            "error-codes": ["invalid-input-response"],
            "action": "login",
            "cdata": "abc",
            "metadata": { "ephemeral_id": "x" },
        }))
        .unwrap();

        assert!(challenge.is_not_successful());
        assert_eq!(challenge.hostname.as_deref(), Some("example.com"));
        assert_eq!(
            challenge.solved_at.as_deref(),
            Some("2022-02-28T15:14:30.096Z")
        );
        assert_eq!(challenge.errors, ["invalid-input-response"]);
        assert!(challenge.is_action("login"));
        assert!(challenge.is_customer_data("abc"));
    }

    #[test]
    fn an_empty_body_is_a_failed_challenge() {
        let challenge: Challenge = serde_json::from_value(json!({})).unwrap();

        assert_eq!(challenge, Challenge::default());
    }
}
