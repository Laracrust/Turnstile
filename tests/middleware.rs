//! Tests of the `VerifyTurnstile` middleware and the challenge extractor.

mod common;

use laracrust_turnstile::Turnstile;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

const SITEVERIFY: &str = "challenges.cloudflare.com/turnstile/v0/siteverify";
const KEY: &str = "cf-turnstile-response";
const ENGLISH: &str = "The Cloudflare Turnstile challenge is invalid, absent, or has failed.";

#[laravel::test(app = common::create_production)]
async fn it_passes_and_hands_the_challenge_to_the_handler(app: Application) {
    let http = client::fake().with(
        SITEVERIFY,
        json!({ "success": true, "hostname": "example.com" }),
    );

    app.post("/protected")
        .json(json!({ KEY: "good-token" }))
        .await
        .assert_ok()
        .assert_see("example.com");

    http.assert_sent(|request| {
        request.data()["response"] == "good-token" && request.data().get("remoteip").is_some()
    });
}

#[laravel::test(app = common::create_production)]
async fn a_missing_token_is_a_field_error(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/protected")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, ENGLISH)]);

    http.assert_nothing_sent();
}

#[laravel::test(app = common::create_spanish_production)]
async fn the_field_error_follows_the_locale(app: Application) {
    app.post("/protected")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, "El desaf\u{ed}o de Turnstile es inv\u{e1}lido")]);
}

#[laravel::test(app = common::create_production)]
async fn a_failed_challenge_is_rejected(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/protected")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, ENGLISH)]);
}

#[laravel::test(app = common::create_production)]
async fn accept_failed_lets_requests_through(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/lenient")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_see("challenge");

    app.post("/lenient")
        .json(json!({}))
        .await
        .assert_see("no challenge");
}

#[laravel::test(app = common::create_production)]
async fn a_custom_input_key_holds_the_token_and_names_the_error(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/custom-input")
        .json(json!({ "token": "custom-token" }))
        .await
        .assert_ok();
    http.assert_sent(|request| request.data()["response"] == "custom-token");

    app.post("/custom-input")
        .json(json!({ KEY: "ignored" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("token", ENGLISH)]);
}

#[laravel::test(app = common::create_production)]
async fn the_action_must_match(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": true, "action": "login" }));

    app.post("/action")
        .json(json!({ KEY: "token" }))
        .await
        .assert_ok();

    let _http = client::fake().with(SITEVERIFY, json!({ "success": true, "action": "register" }));

    app.post("/action")
        .json(json!({ KEY: "token" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create_production)]
async fn a_spent_token_reaches_the_error_handler(app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["bad-request"] }),
    );

    let response = app.post("/protected").json(json!({ KEY: "spent" })).await;

    assert_ne!(response.status().as_u16(), 200);
    assert_ne!(response.status().as_u16(), 422);
}

#[laravel::test(app = common::create_production)]
async fn for_guests_skips_authenticated_users_and_checks_guests(app: Application) {
    let user = common::user().await.unwrap();
    let http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/guests")
        .acting_as(&user)
        .await
        .assert_see("reached");
    http.assert_nothing_sent();

    app.post("/guests")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create_disabled)]
async fn a_disabled_turnstile_skips_the_middleware(app: Application) {
    let http = client::fake();

    app.post("/guests").await.assert_see("reached");
    app.post("/protected")
        .json(json!({}))
        .await
        .assert_status(500);
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn the_testing_environment_passes_with_a_token_and_the_fake_can_fail_it(app: Application) {
    app.post("/protected")
        .json(json!({ KEY: "any" }))
        .await
        .assert_ok();

    laravel::resolve::<Turnstile>()
        .await
        .unwrap()
        .fake(laracrust_turnstile::Challenge::default());

    app.post("/protected")
        .json(json!({ KEY: "any" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create)]
async fn the_extractor_fails_without_a_verified_challenge(app: Application) {
    app.post("/unverified").await.assert_status(500);
}
