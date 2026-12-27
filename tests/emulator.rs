//! Tests of the Turnstile Emulator: its tokens, its routes and its production guard.

mod common;

use laracrust_meta_testing::ProviderAssertions;
use laracrust_turnstile::{Challenge, EmulatorOutcome, Turnstile, TurnstileError, emulator};
use laravel::Application;
use laravel::http::Method;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const KEY: &str = "cf-turnstile-response";

/// Verifies a token with the service of the application.
async fn verify(token: &str) -> Result<Challenge, TurnstileError> {
    laravel::resolve::<Turnstile>()
        .await
        .unwrap()
        .challenge(token, None, None)
        .await
}

/// Verifies a token that must be spent or expired.
async fn assert_spent(token: &str) {
    match verify(token).await {
        Err(TurnstileError::InvalidChallenge(challenge)) => {
            assert_eq!(challenge.errors, ["timeout-or-duplicate"]);
        }
        other => panic!("the token was not spent: {other:?}"),
    }
}

/// Issues a token with challenge data.
fn issue(outcome: EmulatorOutcome) -> String {
    emulator::issue(outcome, "login", "data", "example.test").unwrap()
}

#[laravel::test(app = common::create_emulated)]
async fn a_passing_token_carries_the_challenge_data(_app: Application) {
    let challenge = verify(&issue(EmulatorOutcome::Pass)).await.unwrap();

    assert!(challenge.is_successful());
    assert_eq!(challenge.hostname.as_deref(), Some("example.test"));
    assert!(challenge.is_action("login"));
    assert!(challenge.is_customer_data("data"));
    assert_eq!(challenge.metadata("emulated"), Some(&json!(true)));
    assert!(challenge.errors.is_empty());
    assert!(challenge.solved_at.is_some());
}

#[laravel::test(app = common::create_emulated)]
async fn an_interactive_token_passes(_app: Application) {
    let challenge = verify(&issue(EmulatorOutcome::Interactive)).await.unwrap();

    assert!(challenge.is_successful());
}

#[laravel::test(app = common::create_emulated)]
async fn a_token_works_once(_app: Application) {
    let token = issue(EmulatorOutcome::Pass);

    assert!(verify(&token).await.unwrap().is_successful());
    assert_spent(&token).await;
}

#[laravel::test(app = common::create_emulated)]
async fn a_token_expires_after_five_minutes(app: Application) {
    let (kept, expired) = (issue(EmulatorOutcome::Pass), issue(EmulatorOutcome::Pass));

    app.travel(299.seconds());
    assert!(verify(&kept).await.unwrap().is_successful());

    app.travel(2.seconds());
    assert_spent(&expired).await;
}

#[laravel::test(app = common::create_emulated)]
async fn failing_outcomes_answer_like_cloudflare(_app: Application) {
    let challenge = verify(&issue(EmulatorOutcome::Fail)).await.unwrap();

    assert!(challenge.is_not_successful());
    assert_eq!(challenge.errors, ["invalid-input-response"]);
    assert_spent(&issue(EmulatorOutcome::Spent)).await;
}

#[laravel::test(app = common::create_emulated)]
async fn missing_foreign_and_tampered_tokens_fail(_app: Application) {
    let prefixed = format!("{}garbage", emulator::PREFIX);
    let encrypted = format!(
        "{}{}",
        emulator::PREFIX,
        laravel::crypt::encrypt("other data").unwrap()
    );

    for (token, error) in [
        ("", "missing-input-response"),
        ("XXXX.token", "invalid-input-response"),
        (&prefixed, "invalid-input-response"),
        (&encrypted, "invalid-input-response"),
    ] {
        let challenge = verify(token).await.unwrap();

        assert!(challenge.is_not_successful());
        assert_eq!(challenge.errors, [error]);
    }
}

#[laravel::test]
async fn a_missing_application_key_is_an_error_and_not_a_bad_token() {
    let token = common::create_emulated()
        .scope(async || issue(EmulatorOutcome::Pass))
        .await;
    let app = common::configure_emulated()
        .with_config(|config, _| config.app.key = None)
        .create();

    let result = app.scope(async || verify(&token).await).await;

    assert!(matches!(result, Err(TurnstileError::EmulatorFailed(_))));
}

#[laravel::test(app = common::create_emulated)]
async fn an_explicit_fake_beats_the_emulator(_app: Application) {
    laravel::resolve::<Turnstile>()
        .await
        .unwrap()
        .fake(Challenge {
            success: true,
            action: Some("faked".to_owned()),
            ..Challenge::default()
        });

    assert!(verify("not-a-token").await.unwrap().is_action("faked"));
}

#[laravel::test(app = common::create_spanish_emulated)]
async fn the_emulator_beats_the_fakes_of_the_testing_environment(_app: Application) {
    let challenge = verify("not-a-token").await.unwrap();

    assert_eq!(challenge.errors, ["invalid-input-response"]);
}

#[laravel::test(app = common::create_disabled_emulated)]
async fn disabling_turnstile_beats_the_emulator(app: Application) {
    assert!(verify("not-a-token").await.unwrap().is_successful());

    app.get("/turnstile-emulator/api.js")
        .await
        .assert_not_found();
    app.post("/turnstile-emulator/token")
        .json(json!({}))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_application_refuses_to_boot_with_the_emulator_in_production() {
    let error = common::configure()
        .with_envs([
            ("TURNSTILE_ENV", "production"),
            ("TURNSTILE_EMULATOR", "true"),
        ])
        .create()
        .boot()
        .await
        .expect_err("the emulator must not boot in production")
        .to_string();

    assert!(error.contains("The Turnstile Emulator cannot be enabled in production."));
}

#[test]
fn the_service_never_emulates_in_production() {
    let config = laracrust_turnstile::TurnstileConfig::from_env(&laravel::config::Env::from_iter(
        [("TURNSTILE_EMULATOR", "true")],
    ));

    assert!(Turnstile::new(config.clone(), "staging", "").is_emulator_enabled());
    assert!(!Turnstile::new(config, "production", "").is_emulator_enabled());
}

#[laravel::test(app = common::create_emulated)]
async fn the_script_route_serves_the_emulator_after_its_configuration(app: Application) {
    app.assert_has_route(Method::GET, "/turnstile-emulator/api.js");

    let response = app.get("/turnstile-emulator/api.js").await;

    response
        .assert_ok()
        .assert_header("content-type", "application/javascript");

    let body = response.text();
    let (configuration, script) = body.split_once('\n').unwrap();
    let configuration: Value = configuration
        .strip_prefix("window.TurnstileEmulatorConfig = ")
        .and_then(|json| serde_json::from_str(json.strip_suffix(';')?).ok())
        .unwrap();

    assert_eq!(
        configuration,
        json!({ "outcome": "block", "tokenUrl": "http://localhost/turnstile-emulator/token" })
    );
    assert!(script.contains("window.turnstile = {"));
}

#[laravel::test(app = common::create_emulated)]
async fn an_issued_token_passes_the_middleware_with_its_action_and_host(app: Application) {
    let response = app
        .post("/turnstile-emulator/token")
        .json(json!({ "sitekey": "abc", "action": "login", "cdata": "", "outcome": "pass" }))
        .await;
    let body: Value = serde_json::from_str(&response.assert_ok().text()).unwrap();
    let token = body["token"].as_str().unwrap();

    assert!(token.starts_with(emulator::PREFIX));

    app.post("/action")
        .json(json!({ KEY: token }))
        .await
        .assert_ok()
        .assert_see("localhost");
}

#[laravel::test(app = common::create_emulated)]
async fn a_failing_token_is_rejected_by_the_middleware(app: Application) {
    app.post("/protected")
        .json(json!({ KEY: issue(EmulatorOutcome::Fail) }))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create_emulated)]
async fn the_token_route_rejects_invalid_widget_data(app: Application) {
    for body in [
        json!({ "sitekey": "abc", "outcome": "block" }),
        json!({ "sitekey": "abc", "outcome": "other" }),
        json!({ "sitekey": "abc" }),
        json!({ "outcome": "pass" }),
        json!({ "sitekey": "abc", "outcome": "pass", "action": "bad action!" }),
        json!({ "sitekey": "abc", "outcome": "pass", "action": "a".repeat(33) }),
        json!({ "sitekey": "abc", "outcome": "pass", "cdata": "a".repeat(256) }),
    ] {
        app.post("/turnstile-emulator/token")
            .json(body)
            .await
            .assert_status(422);
    }
}

#[laravel::test(app = common::create)]
async fn the_routes_are_absent_without_the_emulator(app: Application) {
    app.get("/turnstile-emulator/api.js")
        .await
        .assert_not_found();
    app.post("/turnstile-emulator/token")
        .json(json!({}))
        .await
        .assert_not_found();
}
