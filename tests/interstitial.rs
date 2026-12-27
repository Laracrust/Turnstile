//! Tests of the `RequireInterstitial` middleware and the interstitial page.

mod common;

use laracrust_turnstile::Challenge;
use laracrust_turnstile::Turnstile;
use laravel::testing::prelude::*;
use serde_json::json;

const KEY: &str = "cf-turnstile-response";

/// Visits the protected page, then solves the challenge, returning the cookies of the session.
async fn solve(app: &Application) -> laravel::testing::TestResponse {
    let visit = app.get("/downloads").await;

    app.post("/turnstile/interstitial")
        .form([(KEY, "good-token")])
        .with_cookies_from(&visit)
        .await
}

#[laravel::test(app = common::create)]
async fn a_first_time_visitor_is_sent_to_the_page_and_back(app: Application) {
    let visit = app.get("/downloads").await;

    visit.assert_redirect_to("http://localhost/turnstile/interstitial");

    let solved = app
        .post("/turnstile/interstitial")
        .form([(KEY, "good-token")])
        .with_cookies_from(&visit)
        .await;

    solved.assert_redirect_to("http://localhost/downloads");

    app.get("/downloads")
        .with_cookies_from(&solved)
        .await
        .assert_ok()
        .assert_see("downloads");
}

#[laravel::test(app = common::create_disabled)]
async fn a_first_time_visitor_passes_when_turnstile_is_disabled(app: Application) {
    app.get("/downloads")
        .await
        .assert_ok()
        .assert_see("downloads");
}

#[laravel::test(app = common::create)]
async fn json_requests_get_a_bad_request_with_the_page_url(app: Application) {
    app.get("/downloads")
        .header("accept", "application/json")
        .await
        .assert_status(400)
        .assert_json(json!({
            "success": false,
            "message": "Requires Turnstile Challenge.",
            "redirect_url": "http://localhost/turnstile/interstitial",
        }));
}

#[laravel::test(app = common::create)]
async fn the_page_shows_the_widget_and_the_english_title(app: Application) {
    app.get("/turnstile/interstitial")
        .await
        .assert_ok()
        .assert_see("Checking for secure connection")
        .assert_see("Your browser will be automatically redirected")
        .assert_see("class=\"cf-turnstile\"")
        .assert_see("data-action=\"interstitial\"")
        .assert_see("data-callback=\"submitForm\"")
        .assert_see("challenges.cloudflare.com/turnstile/v0/api.js")
        .assert_dont_see("The challenge is invalid");
}

#[laravel::test(app = common::create_spanish_production)]
async fn the_page_follows_the_locale(app: Application) {
    app.get("/turnstile/interstitial")
        .await
        .assert_ok()
        .assert_see("Comprobando la conexi\u{f3}n segura")
        .assert_see("lang=\"es\"");
}

#[laravel::test(app = common::create_spanish_emulated)]
async fn the_page_loads_the_emulator(app: Application) {
    app.get("/turnstile/interstitial")
        .await
        .assert_ok()
        .assert_see("src=\"http://localhost/turnstile-emulator/api.js\"")
        .assert_dont_see("challenges.cloudflare.com");
}

#[laravel::test(app = common::create_disabled)]
async fn a_disabled_page_renders_no_widget(app: Application) {
    app.get("/turnstile/interstitial")
        .await
        .assert_ok()
        .assert_dont_see("cf-turnstile");
}

#[laravel::test(app = common::create)]
async fn a_failed_verification_shows_the_error(app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();
    turnstile.fake(Challenge {
        success: false,
        ..Challenge::default()
    });

    let visit = app.get("/downloads").await;
    let failed = app
        .post("/turnstile/interstitial")
        .form([(KEY, "bad-token")])
        .with_cookies_from(&visit)
        .await;

    failed.assert_redirect_to("http://localhost/turnstile/interstitial");

    app.get("/turnstile/interstitial")
        .with_cookies_from(&failed)
        .await
        .assert_see("The Cloudflare Turnstile challenge is invalid");

    app.get("/downloads")
        .with_cookies_from(&failed)
        .await
        .assert_redirect_to("http://localhost/turnstile/interstitial");
}

#[laravel::test(app = common::create)]
async fn a_failed_json_verification_is_unprocessable(app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();
    turnstile.fake(Challenge::default());

    app.post("/turnstile/interstitial")
        .json(json!({ KEY: "bad-token" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = common::create)]
async fn a_remembered_visitor_skips_the_page(app: Application) {
    let solved = solve(&app).await;

    app.get("/turnstile/interstitial")
        .with_cookies_from(&solved)
        .await
        .assert_redirect_to("/");

    app.post("/turnstile/interstitial")
        .form([(KEY, "good-token")])
        .with_cookies_from(&solved)
        .await
        .assert_redirect_to("/");
}

#[laravel::test(app = common::create_remembering_for_minutes)]
async fn the_challenge_is_remembered_for_the_configured_minutes(app: Application) {
    let solved = solve(&app).await;

    app.get("/downloads")
        .with_cookies_from(&solved)
        .await
        .assert_ok();

    app.travel(9.minutes());

    app.get("/downloads")
        .with_cookies_from(&solved)
        .await
        .assert_ok();

    app.travel(2.minutes());

    app.get("/downloads")
        .with_cookies_from(&solved)
        .await
        .assert_redirect_to("http://localhost/turnstile/interstitial");
}

#[laravel::test(app = common::create)]
async fn guests_only_are_asked_when_the_middleware_skips_users(app: Application) {
    let user = common::user().await.unwrap();

    app.get("/guests-downloads")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("downloads");

    app.get("/guests-downloads")
        .await
        .assert_redirect_to("http://localhost/turnstile/interstitial");
}
