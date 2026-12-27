//! Routes of the Turnstile Emulator: its script, and the tokens the script asks for.
//!
//! [`TurnstileServiceProvider`](crate::TurnstileServiceProvider) registers them only when the
//! emulator is on.

use laravel::container::Inject;
use laravel::http::{IntoResponse, Json, Response, header};
use laravel::routing::Router;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::emulator::{self, EmulatorOutcome};
use crate::turnstile::Turnstile;

/// Path of the emulator script.
pub(crate) const SCRIPT_PATH: &str = "/turnstile-emulator/api.js";

/// Path that issues emulated tokens.
const TOKEN_PATH: &str = "/turnstile-emulator/token";

/// The emulator script, which mirrors Cloudflare's `window.turnstile`.
const SCRIPT: &str = include_str!("../../resources/js/turnstile-emulator.js");

/// Widget data a token is issued for.
#[laravel::input]
#[validate(anyone)]
pub struct TokenRequest {
    #[allow(dead_code, reason = "Only its presence is checked")]
    #[validate(required)]
    sitekey: String,
    #[validate(max_length(32), regex(r"\A[A-Za-z0-9_-]*\z"))]
    action: Option<String>,
    #[validate(max_length(255))]
    cdata: Option<String>,
    #[validate(required, one_of([
        EmulatorOutcome::Pass,
        EmulatorOutcome::Interactive,
        EmulatorOutcome::Fail,
        EmulatorOutcome::Spent,
    ]))]
    outcome: EmulatorOutcome,
}

/// Returns the emulator script after its configuration: the default outcome and the token URL.
pub async fn script(turnstile: Inject<Turnstile>) -> Response {
    let config = json!({
        "outcome": turnstile.config().emulator_outcome,
        "tokenUrl": laravel::url::to(TOKEN_PATH),
    });

    (
        [(header::CONTENT_TYPE, "application/javascript")],
        format!("window.TurnstileEmulatorConfig = {config};\n{SCRIPT}"),
    )
        .into_response()
}

/// Issues a token with the outcome the widget asks for, on the host of the request.
///
/// # Errors
///
/// Fails when the application has no valid `APP_KEY`.
pub async fn token(input: ValidRequest<TokenRequest>) -> laravel::Result<Response> {
    let token = emulator::issue(
        input.outcome,
        input.action.as_deref().unwrap_or_default(),
        input.cdata.as_deref().unwrap_or_default(),
        &input.request().host(),
    )?;

    Ok(Json(json!({ "token": token })).into_response())
}

/// Registers the script and the token routes, without a group since the script sends no CSRF token.
pub(crate) fn routes(route: &mut Router) {
    route.get(SCRIPT_PATH, script);
    route.post(TOKEN_PATH, token);
}
