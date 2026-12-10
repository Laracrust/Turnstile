//! Route middleware that verifies Turnstile challenges.

use std::pin::Pin;

use laravel::auth::Authenticatable;
use laravel::http::{
    IntoResponse, Json, Method, Middleware, Next, Redirect, Request, Response, StatusCode,
};
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::http::interstitial::{self, INTENDED};
use crate::turnstile::Turnstile;

/// Answers whether a request has an authenticated user of one type.
type AuthenticatedCheck =
    for<'a> fn(&'a Request) -> Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;

/// Returns the check that looks for an authenticated user of type `U`.
///
/// Erasing `U` into a function pointer keeps the middleware free of a type parameter.
pub(crate) const fn authenticated_as<U: Authenticatable>() -> AuthenticatedCheck {
    |request| Box::pin(async move { Ok(request.user::<U>().await?.is_some()) })
}

/// Verifies the Turnstile challenge of a request before it reaches the handler, like PHP's
/// `turnstile` middleware.
///
/// The check passes, in this order, when Turnstile is disabled, when a user skipped with
/// [`for_guests`](Self::for_guests) is authenticated, when the token's challenge succeeds (and
/// matches [`action`](Self::action)), or when [`accept_failed`](Self::accept_failed) is set.
/// Otherwise the request fails with a field error on the token key. The verified [`Challenge`] is
/// available to the handler as an extractor argument or with [`Challenge::of`](crate::Challenge::of).
///
/// ```ignore
/// use laracrust_turnstile::VerifyTurnstile;
///
/// route
///     .middleware(VerifyTurnstile::for_guests::<User>().action("login"))
///     .group(|route| {
///         route.post("/login", login);
///     });
/// ```
pub struct VerifyTurnstile {
    /// Input key holding the token, or the configured key when `None`.
    input: Option<String>,
    /// Action the challenge must declare, if any.
    action: Option<String>,
    /// Whether a failed challenge still passes.
    accept_failed: bool,
    /// Check that skips verification for an authenticated user.
    skip_authenticated: Option<AuthenticatedCheck>,
}

impl VerifyTurnstile {
    /// Verifies every request.
    pub const fn new() -> Self {
        Self {
            input: None,
            action: None,
            accept_failed: false,
            skip_authenticated: None,
        }
    }

    /// Skips the check when a user of type `U` is authenticated.
    ///
    /// This replaces PHP's `auth` parameter; a package cannot name guards, so the user type
    /// selects them.
    pub const fn for_guests<U: Authenticatable>() -> Self {
        Self {
            input: None,
            action: None,
            accept_failed: false,
            skip_authenticated: Some(authenticated_as::<U>()),
        }
    }

    /// Reads the token from another input key, also used for the field error.
    #[must_use]
    pub fn input(mut self, key: impl Into<String>) -> Self {
        self.input = Some(key.into());
        self
    }

    /// Requires the challenge to declare this action.
    #[must_use]
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Lets a failed challenge pass.
    #[must_use]
    pub const fn accept_failed(mut self) -> Self {
        self.accept_failed = true;
        self
    }
}

impl Default for VerifyTurnstile {
    fn default() -> Self {
        Self::new()
    }
}

impl Middleware for VerifyTurnstile {
    /// Verifies the challenge, stores it in the request extensions and runs the next handler, or
    /// fails with a field error on the token key.
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let turnstile = laravel::resolve::<Turnstile>().await?;

        if turnstile.is_disabled() {
            return Ok(next.run(request).await);
        }

        if let Some(check) = self.skip_authenticated
            && check(&request).await?
        {
            return Ok(next.run(request).await);
        }

        request.load_input().await?;

        let key = self.input.as_deref().unwrap_or_else(|| turnstile.key());
        let input = request.parse::<Map<String, Value>>().unwrap_or_default();
        let token = input
            .get(key)
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty());

        let mut passed = false;

        if let Some(token) = token {
            let challenge = turnstile.challenge(token, Some(request.ip()), None).await?;

            passed = challenge.is_successful()
                && self
                    .action
                    .as_deref()
                    .is_none_or(|action| challenge.is_action(action));

            request.extensions_mut().insert(challenge);
        }

        if passed || self.accept_failed {
            return Ok(next.run(request).await);
        }

        let message = turnstile.config().locale.invalid_message();

        Err(InvalidInput::new().with(key, message).into())
    }
}

/// Sends visitors that have not solved a challenge to the interstitial page, like PHP's
/// `turnstile.interstitial` middleware.
///
/// A visitor passes when Turnstile is disabled, when the session remembers a solved challenge, or
/// when a user skipped with [`for_guests`](Self::for_guests) is authenticated. Other visitors have their URL stored as the
/// intended one and are redirected to [`interstitial::show`], which needs the routes of
/// [`interstitial::routes`]. JSON clients get `400` with a `redirect_url` instead.
///
/// ```ignore
/// use laracrust_turnstile::RequireInterstitial;
///
/// route
///     .middleware(RequireInterstitial::for_guests::<User>())
///     .group(|route| {
///         route.get("/downloads", downloads::index);
///     });
/// ```
pub struct RequireInterstitial {
    /// Check that skips the interstitial for an authenticated user.
    skip_authenticated: Option<AuthenticatedCheck>,
}

impl RequireInterstitial {
    /// Asks every visitor.
    pub const fn new() -> Self {
        Self {
            skip_authenticated: None,
        }
    }

    /// Skips the interstitial when a user of type `U` is authenticated.
    ///
    /// This replaces PHP's `auth` parameter; a package cannot name guards, so the user type
    /// selects them.
    pub const fn for_guests<U: Authenticatable>() -> Self {
        Self {
            skip_authenticated: Some(authenticated_as::<U>()),
        }
    }
}

impl Default for RequireInterstitial {
    fn default() -> Self {
        Self::new()
    }
}

impl Middleware for RequireInterstitial {
    /// Runs the next handler when Turnstile is disabled or the visitor is remembered or
    /// authenticated, and sends the rest to the interstitial page.
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let turnstile = laravel::resolve::<Turnstile>().await?;

        if turnstile.is_disabled() {
            return Ok(next.run(request).await);
        }

        if let Some(check) = self.skip_authenticated
            && check(&request).await?
        {
            return Ok(next.run(request).await);
        }

        if interstitial::is_remembered(&request, turnstile.config())? {
            return Ok(next.run(request).await);
        }

        let url = laravel::url::route(interstitial::show, ())?;

        if request.expects_json() {
            let body = json!({
                "success": false,
                "message": "Requires Turnstile Challenge.",
                "redirect_url": url,
            });

            return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
        }

        // shortcut: only `GET` URLs are stored, since the browser cannot return to a `POST`, upgrade
        // when the framework can replay requests.
        if request.method() == Method::GET {
            request.session()?.put(INTENDED, request.full_url());
        }

        Ok(Redirect::to(url).into_response())
    }
}
