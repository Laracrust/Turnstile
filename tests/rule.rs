//! Tests of the `ValidTurnstile` validation rule.

mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

const SITEVERIFY: &str = "challenges.cloudflare.com/turnstile/v0/siteverify";
const KEY: &str = "cf-turnstile-response";
const ENGLISH: &str = "The Cloudflare Turnstile challenge is invalid, absent, or has failed.";

#[laravel::test(app = common::create_production)]
async fn it_passes_with_a_valid_challenge(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/comment")
        .json(json!({ KEY: "good-token" }))
        .await
        .assert_ok()
        .assert_see("valid");

    http.assert_sent(|request| request.data()["response"] == "good-token");
}

#[laravel::test(app = common::create_production)]
async fn a_missing_token_is_a_field_error_without_calling_cloudflare(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/comment")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, ENGLISH)]);

    app.post("/comment")
        .json(json!({ KEY: "" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, ENGLISH)]);

    http.assert_nothing_sent();
}

#[laravel::test(app = common::create_spanish_production)]
async fn the_field_error_follows_the_locale(app: Application) {
    app.post("/comment")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, "El desaf\u{ed}o de Turnstile es inv\u{e1}lido")]);
}

#[laravel::test(app = common::create_production)]
async fn a_failed_challenge_is_rejected(app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );

    app.post("/comment")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(KEY, ENGLISH)]);
}

#[laravel::test(app = common::create_production)]
async fn accept_failed_lets_a_failed_challenge_through(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/lenient-comment")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_ok()
        .assert_see("valid");

    app.post("/lenient-comment")
        .json(json!({}))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create_production)]
async fn a_spent_token_reaches_the_error_handler(app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["timeout-or-duplicate"] }),
    );

    let response = app.post("/comment").json(json!({ KEY: "spent" })).await;

    assert_ne!(response.status().as_u16(), 200);
    assert_ne!(response.status().as_u16(), 422);
}

#[laravel::test(app = common::create_disabled)]
async fn a_disabled_turnstile_skips_the_rule(app: Application) {
    let http = client::fake();

    app.post("/comment")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_see("valid");

    http.assert_nothing_sent();
}
