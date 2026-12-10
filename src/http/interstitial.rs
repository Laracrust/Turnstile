//! The interstitial page, where first-time visitors solve a challenge before they continue.
//!
//! Register the page once with [`routes`], then protect the routes with
//! [`RequireInterstitial`](crate::RequireInterstitial):
//!
//! ```ignore
//! use laracrust_turnstile::http::interstitial;
//!
//! routing.web(|route| interstitial::routes(route, "/turnstile/interstitial"));
//! ```

use laravel::container::Inject;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::routing::Router;
use laravel::validation::InvalidInput;
use laravel::view::{data, view};

use crate::config::TurnstileConfig;
use crate::error::TurnstileError;
use crate::turnstile::Turnstile;
use crate::view::{Script, Widget};

/// Session key the intended URL lives in, the same as the framework's.
pub(crate) const INTENDED: &str = "url.intended";

/// Renders the interstitial page, or sends the visitor on when the challenge is remembered.
///
/// # Errors
///
/// Fails when the route has no session or the view cannot render.
pub async fn show(turnstile: Inject<Turnstile>, request: Request) -> laravel::Result<Response> {
    let config = turnstile.config();

    if is_remembered(&request, config)? {
        return intended(&request);
    }

    let locale = config.locale;
    let widget = Widget::new()
        .attribute("data-action", "interstitial")
        .attribute("data-callback", "submitForm")
        .render(&turnstile);

    Ok(view(
        config.interstitial_view.clone(),
        data! {
            locale => locale.code(),
            title => locale.interstitial_title(),
            description => locale.interstitial_description(),
            key => config.key.as_str(),
        },
    )
    .with_html("widget", widget)
    .with_html("script", Script::new().render(&turnstile))
    .into_response())
}

/// Verifies the posted token, remembers the visitor and sends them to the intended URL.
///
/// The challenge is remembered forever, or for `interstitial_minutes`. A failed challenge goes back
/// to the page with a field error on the token key; JSON clients get `422` instead.
///
/// # Errors
///
/// Fails when the route has no session or Cloudflare cannot be reached.
pub async fn verify(
    turnstile: Inject<Turnstile>,
    mut request: Request,
) -> laravel::Result<Response> {
    let config = turnstile.config();

    if is_remembered(&request, config)? {
        return intended(&request);
    }

    request.load_input().await?;

    let passed = match turnstile.challenge_from_request(&request).await {
        Ok(challenge) => challenge.is_successful(),
        Err(TurnstileError::InvalidChallenge(_)) => false,
        Err(error) => return Err(error.into()),
    };

    if !passed {
        let errors = InvalidInput::new().with(&config.key, config.locale.invalid_message());

        if request.expects_json() {
            return Err(errors.into());
        }

        return Ok(Redirect::to(laravel::url::route(show, ())?)
            .with_errors(&errors)
            .into_response());
    }

    // `None` remembers the challenge for the whole session, like PHP's `true`.
    let remembered = config.interstitial_minutes.map_or_else(
        || serde_json::Value::Bool(true),
        |minutes| (laravel::now().timestamp().as_second() + i64::from(minutes) * 60).into(),
    );

    request
        .session()?
        .put(&config.interstitial_session_key, remembered);

    intended(&request)
}

/// Registers the page at `path`: `show` on `GET` and `verify` on `POST`.
///
/// Call it inside the `web` group, since the page needs the session and CSRF protection.
pub fn routes(route: &mut Router, path: &str) {
    route.get(path, show);
    route.post(path, verify);
}

/// Returns whether the visitor solved the challenge, forever or until a time that is still ahead.
pub(crate) fn is_remembered(request: &Request, config: &TurnstileConfig) -> laravel::Result<bool> {
    let remembered = request
        .session()?
        .get::<serde_json::Value>(&config.interstitial_session_key);

    Ok(match remembered {
        Some(serde_json::Value::Bool(forever)) => forever,
        Some(serde_json::Value::Number(until)) => {
            until.as_i64() > Some(laravel::now().timestamp().as_second())
        }
        _ => false,
    })
}

/// Redirects to the URL the visitor wanted, or to `/` when there is none.
fn intended(request: &Request) -> laravel::Result<Response> {
    let url = request
        .session()?
        .pull::<String>(INTENDED)
        .unwrap_or_else(|| "/".to_owned());

    Ok(Redirect::to(url).into_response())
}
