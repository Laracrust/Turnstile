//! The Turnstile service that verifies tokens against Cloudflare Siteverify.

use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use laravel::http::Request;
use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::{Map, Value};

use crate::challenge::Challenge;
use crate::config::TurnstileConfig;
use crate::emulator;
use crate::environment::Environment;
use crate::error::TurnstileError;
use crate::keys::{SecretKey, SiteKey};

/// The Cloudflare Turnstile Siteverify endpoint.
const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// Verifies Cloudflare Turnstile tokens and tells how Turnstile behaves in this application.
///
/// [`TurnstileServiceProvider`](crate::TurnstileServiceProvider) binds it as a singleton, so
/// resolve it with `laravel::resolve::<Turnstile>()` or `Inject<Turnstile>`.
///
/// Which environment is active decides what [`challenge`](Self::challenge) does:
/// production and sandbox call Cloudflare, while testing and disabled return a faked challenge.
/// With the [emulator] on, tokens are verified locally instead, unless Turnstile is disabled.
pub struct Turnstile {
    config: TurnstileConfig,
    application_environment: String,
    application_url: String,
    testing_site_key: Mutex<SiteKey>,
    testing_secret_key: Mutex<SecretKey>,
    faked_challenge: Mutex<Option<Challenge>>,
}

impl Turnstile {
    /// Creates the service from the configuration and the application's environment and URL.
    ///
    /// The environment name is used when `TurnstileConfig::env` is `None`. The URL gives the
    /// hostname of faked challenges.
    pub fn new(
        config: TurnstileConfig,
        application_environment: impl Into<String>,
        application_url: impl Into<String>,
    ) -> Self {
        Self {
            config,
            application_environment: application_environment.into(),
            application_url: application_url.into(),
            testing_site_key: Mutex::new(SiteKey::default()),
            testing_secret_key: Mutex::new(SecretKey::default()),
            faked_challenge: Mutex::new(None),
        }
    }

    /// Returns the configuration the service was created with.
    pub const fn config(&self) -> &TurnstileConfig {
        &self.config
    }

    /// Verifies a token and returns the challenge Cloudflare answers.
    ///
    /// `ip` and `idempotency_key` are sent only when given, and an empty token or secret is left
    /// out of the request like PHP does. The testing and disabled environments, and a challenge
    /// set with [`fake`](Self::fake), skip the call and return the faked challenge. The emulator
    /// verifies the token in every environment but production and disabled, unless a challenge was
    /// set with `fake`.
    ///
    /// # Errors
    ///
    /// Returns [`TurnstileError::InvalidChallenge`] when the challenge has a server error
    /// (`internal-error`) or a backend error (`bad-request`, `timeout-or-duplicate`), which a
    /// failed token alone does not cause. Returns [`TurnstileError::RequestFailed`] when
    /// Cloudflare is unreachable, answers a non-2xx status or answers an unreadable body. Returns
    /// [`TurnstileError::EmulatorFailed`] when the emulator has no valid `APP_KEY` or cache.
    pub async fn challenge(
        &self,
        token: &str,
        ip: Option<IpAddr>,
        idempotency_key: Option<&str>,
    ) -> Result<Challenge, TurnstileError> {
        let challenge = if self.should_fake() {
            self.faked_challenge()
        } else if self.is_emulator_enabled() {
            emulator::verify(token)
                .await
                .map_err(TurnstileError::EmulatorFailed)?
        } else {
            self.siteverify(token, ip, idempotency_key).await?
        };

        if challenge.is_server_error() || challenge.is_backend_error() {
            return Err(TurnstileError::InvalidChallenge(Box::new(challenge)));
        }

        Ok(challenge)
    }

    /// Verifies the token the request carries under the configured key, with the request's IP.
    ///
    /// The request input must be loaded already with `request.load_input()`. A missing token or
    /// unreadable input is verified as an empty token, so Cloudflare answers
    /// `missing-input-response`.
    ///
    /// # Errors
    ///
    /// Fails like [`challenge`](Self::challenge).
    pub async fn challenge_from_request(
        &self,
        request: &Request,
    ) -> Result<Challenge, TurnstileError> {
        let input = request.parse::<Map<String, Value>>().unwrap_or_default();
        let token = input
            .get(&self.config.key)
            .and_then(Value::as_str)
            .unwrap_or_default();

        self.challenge(token, Some(request.ip()), None).await
    }

    /// Returns how Turnstile behaves, from `TurnstileConfig::env` or the application environment.
    pub fn environment(&self) -> Environment {
        Environment::from_name(
            self.config
                .env
                .as_deref()
                .unwrap_or(&self.application_environment),
        )
    }

    /// Returns whether Turnstile works, which means the environment is not disabled.
    pub fn is_enabled(&self) -> bool {
        self.environment() != Environment::Disabled
    }

    /// Returns whether Turnstile is off.
    pub fn is_disabled(&self) -> bool {
        !self.is_enabled()
    }

    /// Returns whether the emulator replaces Cloudflare, which is never the case in production or
    /// while Turnstile is disabled.
    pub fn is_emulator_enabled(&self) -> bool {
        self.config.emulator
            && !matches!(
                self.environment(),
                Environment::Production | Environment::Disabled
            )
    }

    /// Returns the request field that holds the token.
    pub fn key(&self) -> &str {
        &self.config.key
    }

    /// Returns the site key the widget uses.
    ///
    /// In production it is the configured key. In any other environment an empty key gives the
    /// testing site key, and a [`SiteKey`] name in any letter case gives that test key.
    pub fn site_key(&self) -> String {
        let key = &self.config.site_key;

        if self.environment() == Environment::Production {
            return key.clone();
        }

        if key.is_empty() {
            return lock(&self.testing_site_key).as_str().to_owned();
        }

        SiteKey::from_name(key).map_or_else(|| key.clone(), |named| named.as_str().to_owned())
    }

    /// Sets the test site key used when no site key is configured outside production.
    pub fn use_testing_site_key(&self, key: SiteKey) {
        *lock(&self.testing_site_key) = key;
    }

    /// Sets the test secret key used when no secret key is configured outside production.
    pub fn use_testing_secret_key(&self, key: SecretKey) {
        *lock(&self.testing_secret_key) = key;
    }

    /// Sets the challenge that faked verifications return.
    ///
    /// Once set, [`challenge`](Self::challenge) returns it in every environment, without calling
    /// Cloudflare. Setting another one replaces it.
    pub fn fake(&self, challenge: Challenge) {
        *lock(&self.faked_challenge) = Some(challenge);
    }

    /// Returns the secret key for Siteverify, resolved like [`site_key`](Self::site_key).
    fn secret_key(&self) -> String {
        let key = &self.config.secret_key;

        if self.environment() == Environment::Production {
            return key.clone();
        }

        if key.is_empty() {
            return lock(&self.testing_secret_key).as_str().to_owned();
        }

        SecretKey::from_name(key).map_or_else(|| key.clone(), |named| named.as_str().to_owned())
    }

    /// Returns whether the verification is faked, which is the case for a challenge set with
    /// [`fake`](Self::fake), for the disabled environment and, without the emulator, for testing.
    fn should_fake(&self) -> bool {
        lock(&self.faked_challenge).is_some()
            || (!self.is_emulator_enabled()
                && matches!(
                    self.environment(),
                    Environment::Testing | Environment::Disabled
                ))
    }

    /// Returns the faked challenge, or a successful one solved a second ago on the app's host.
    fn faked_challenge(&self) -> Challenge {
        lock(&self.faked_challenge)
            .clone()
            .unwrap_or_else(|| Challenge {
                success: true,
                hostname: Some(self.hostname()),
                solved_at: Some(
                    laravel::now()
                        .timestamp()
                        .checked_sub(1.second())
                        .unwrap_or_default()
                        .to_string(),
                ),
                ..Challenge::default()
            })
    }

    /// Returns the host of the application URL, or `localhost` when it has none.
    fn hostname(&self) -> String {
        let without_scheme = self
            .application_url
            .rsplit("://")
            .next()
            .unwrap_or_default();
        let authority = without_scheme
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        // An IPv6 host keeps its brackets, so only a trailing `:port` is cut.
        let host = match host.rfind(':') {
            Some(colon) if !host[colon..].contains(']') => &host[..colon],
            _ => host,
        };

        if host.is_empty() {
            "localhost".to_owned()
        } else {
            host.to_owned()
        }
    }

    /// Posts the token to Siteverify and reads the answer as a challenge.
    async fn siteverify(
        &self,
        token: &str,
        ip: Option<IpAddr>,
        idempotency_key: Option<&str>,
    ) -> Result<Challenge, TurnstileError> {
        let mut body = Map::new();
        let secret_key = self.secret_key();

        for (field, value) in [
            ("secret", Some(secret_key.as_str())),
            ("response", Some(token)),
            ("idempotency_key", idempotency_key),
        ] {
            if let Some(value) = value.filter(|value| !value.is_empty()) {
                body.insert(field.to_owned(), Value::from(value));
            }
        }

        if let Some(ip) = ip {
            body.insert("remoteip".to_owned(), Value::from(ip.to_string()));
        }

        let response = client::post(SITEVERIFY_URL)
            .accept_json()
            .json(body)
            .timeout(Duration::from_secs(self.config.timeout_seconds))
            .ensure_successful()
            .await?;

        Ok(response.json()?)
    }
}

/// Locks a mutex, ignoring poison because the guarded values stay valid after a panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turnstile(environment: &str, url: &str) -> Turnstile {
        Turnstile::new(
            TurnstileConfig::from_env(&laravel::config::Env::from_iter(Vec::<(&str, &str)>::new())),
            environment,
            url,
        )
    }

    #[test]
    fn hostname_is_the_host_of_the_application_url() {
        assert_eq!(
            turnstile("local", "https://app.example.com:8000/path?q=1").hostname(),
            "app.example.com"
        );
        assert_eq!(
            turnstile("local", "http://user:pass@example.com").hostname(),
            "example.com"
        );
        assert_eq!(turnstile("local", "http://[::1]:8000").hostname(), "[::1]");
        assert_eq!(turnstile("local", "example.com").hostname(), "example.com");
        assert_eq!(turnstile("local", "").hostname(), "localhost");
    }
}
