//! Tests of the verification service: the Siteverify call, the environments and the keys.

mod common;

use std::net::IpAddr;

use laracrust_turnstile::{
    Challenge, Environment, SecretKey, SiteKey, Turnstile, TurnstileConfig, TurnstileError,
};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

const SITEVERIFY: &str = "challenges.cloudflare.com/turnstile/v0/siteverify";

#[laravel::test(app = common::create_production)]
async fn it_posts_the_token_secret_ip_and_idempotency_key(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));
    let turnstile = laravel::resolve::<Turnstile>().await?;
    let ip: IpAddr = "203.0.113.7".parse().unwrap();

    turnstile
        .challenge("the-token", Some(ip), Some("idem-1"))
        .await?;

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url() == "https://challenges.cloudflare.com/turnstile/v0/siteverify"
            && request.data()
                == json!({
                    "secret": common::SECRET_KEY,
                    "response": "the-token",
                    "remoteip": "203.0.113.7",
                    "idempotency_key": "idem-1",
                })
    });

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn it_leaves_out_empty_and_absent_fields(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));
    let turnstile = laravel::resolve::<Turnstile>().await?;

    turnstile.challenge("", None, None).await?;

    http.assert_sent(|request| request.data() == json!({ "secret": common::SECRET_KEY }));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn it_maps_the_answer_to_a_challenge(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({
            "success": true,
            "challenge_ts": "2022-02-28T15:14:30.096Z",
            "hostname": "example.com",
            "action": "login",
            "cdata": "user-42",
            "metadata": { "ephemeral_id": "x" },
        }),
    );
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let challenge = turnstile.challenge("token", None, None).await?;

    assert!(challenge.is_successful());
    assert_eq!(challenge.hostname.as_deref(), Some("example.com"));
    assert_eq!(
        challenge.solved_at.as_deref(),
        Some("2022-02-28T15:14:30.096Z")
    );
    assert!(challenge.is_action("login"));
    assert!(challenge.is_customer_data("user-*"));
    assert_eq!(challenge.metadata("ephemeral_id"), Some(&json!("x")));
    assert!(challenge.errors.is_empty());

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn frontend_errors_return_a_failed_challenge(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let challenge = turnstile.challenge("token", None, None).await?;

    assert!(challenge.is_not_successful());
    assert!(challenge.is_frontend_error());
    assert!(challenge.has_error(&["invalid-input-response"]));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn server_and_backend_errors_are_invalid_challenges(
    _app: Application,
) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    for code in [
        "internal-error",
        "bad-request",
        "timeout-or-duplicate",
        "timeout-or-duplicated",
    ] {
        let _http = client::fake().with(
            SITEVERIFY,
            json!({ "success": false, "error-codes": [code] }),
        );

        let error = turnstile.challenge("token", None, None).await.unwrap_err();

        let TurnstileError::InvalidChallenge(challenge) = &error else {
            panic!("expected an invalid challenge for {code}, got {error:?}");
        };
        assert_eq!(challenge.errors, [code]);
        assert_eq!(
            error.to_string(),
            format!("The Cloudflare Turnstile challenge could not be verified: {code}")
        );
    }

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn a_non_successful_status_fails_the_request(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(SITEVERIFY, 500);
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let error = turnstile.challenge("token", None, None).await.unwrap_err();

    assert!(matches!(error, TurnstileError::RequestFailed(_)));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn an_unreachable_cloudflare_fails_the_request(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(SITEVERIFY, client::failed_connection());
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let error = turnstile.challenge("token", None, None).await.unwrap_err();

    assert!(matches!(error, TurnstileError::RequestFailed(_)));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn an_unreadable_body_fails_the_request(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(SITEVERIFY, "not json");
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let error = turnstile.challenge("token", None, None).await.unwrap_err();

    assert!(matches!(error, TurnstileError::RequestFailed(_)));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn challenge_from_request_reads_the_configured_key(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/verify")
        .form([("cf-turnstile-response", "form-token")])
        .await
        .assert_see("success");

    http.assert_sent(|request| request.data()["response"] == "form-token");
}

#[laravel::test(app = common::create_production)]
async fn challenge_from_request_without_a_token_verifies_an_empty_one(app: Application) {
    let http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["missing-input-response"] }),
    );

    app.post("/verify").await.assert_see("failed");

    http.assert_sent(|request| request.data().get("response").is_none());
}

#[laravel::test(app = common::create)]
async fn the_environment_follows_the_application_when_unset(
    _app: Application,
) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.environment(), Environment::Testing);
    assert!(turnstile.is_enabled());
    assert!(!turnstile.is_disabled());

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn the_environment_can_be_production(_app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.environment(), Environment::Production);

    Ok(())
}

#[laravel::test(app = common::create_sandbox)]
async fn any_other_environment_is_a_sandbox(_app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.environment(), Environment::Sandbox);

    Ok(())
}

#[laravel::test(app = common::create_disabled)]
async fn false_disables_turnstile(_app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.environment(), Environment::Disabled);
    assert!(turnstile.is_disabled());

    Ok(())
}

#[laravel::test(app = common::create_sandbox)]
async fn the_sandbox_calls_cloudflare_with_the_testing_secret_key(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));
    let turnstile = laravel::resolve::<Turnstile>().await?;

    turnstile.challenge("token", None, None).await?;
    turnstile.use_testing_secret_key(SecretKey::Fails);
    turnstile.challenge("token", None, None).await?;

    http.assert_sent(|request| request.data()["secret"] == SecretKey::Passing.as_str());
    http.assert_sent(|request| request.data()["secret"] == SecretKey::Fails.as_str());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_testing_environment_fakes_a_successful_challenge(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake();
    let turnstile = laravel::resolve::<Turnstile>().await?;

    let challenge = turnstile.challenge("anything", None, None).await?;

    assert!(challenge.is_successful());
    assert!(challenge.hostname.is_some());
    assert!(challenge.solved_at.is_some());
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = common::create_disabled)]
async fn a_disabled_turnstile_fakes_the_challenge_too(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert!(turnstile.challenge("", None, None).await?.is_successful());
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_faked_challenge_replaces_the_default_one(_app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;
    let faked = Challenge {
        success: false,
        action: Some("login".to_owned()),
        errors: vec!["invalid-input-response".to_owned()],
        ..Challenge::default()
    };

    turnstile.fake(faked.clone());

    assert_eq!(turnstile.challenge("token", None, None).await?, faked);

    let other = Challenge {
        success: true,
        ..Challenge::default()
    };
    turnstile.fake(other.clone());

    assert_eq!(turnstile.challenge("token", None, None).await?, other);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_faked_challenge_with_a_backend_error_is_invalid(
    _app: Application,
) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;
    turnstile.fake(Challenge {
        errors: vec!["timeout-or-duplicate".to_owned()],
        ..Challenge::default()
    });

    let error = turnstile.challenge("token", None, None).await.unwrap_err();

    assert!(matches!(error, TurnstileError::InvalidChallenge(_)));

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn a_faked_challenge_skips_the_call_even_in_production(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake();
    let turnstile = laravel::resolve::<Turnstile>().await?;
    turnstile.fake(Challenge {
        success: true,
        ..Challenge::default()
    });

    assert!(
        turnstile
            .challenge("token", None, None)
            .await?
            .is_successful()
    );
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = common::create_production)]
async fn production_uses_the_configured_site_key_as_is(_app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.site_key(), "real-site-key");

    Ok(())
}

#[laravel::test(app = common::create_sandbox)]
async fn outside_production_an_empty_site_key_uses_the_testing_one(
    _app: Application,
) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.site_key(), SiteKey::VisiblePassing.as_str());

    turnstile.use_testing_site_key(SiteKey::InvisibleBlocks);

    assert_eq!(turnstile.site_key(), SiteKey::InvisibleBlocks.as_str());

    Ok(())
}

#[laravel::test]
async fn test_key_names_resolve_in_any_letter_case() -> laravel::Result<()> {
    let cases = [
        ("VisiblePassing", SiteKey::VisiblePassing),
        ("visibleblocks", SiteKey::VisibleBlocks),
        ("INVISIBLEPASSING", SiteKey::InvisiblePassing),
        ("InvisibleBlocks", SiteKey::InvisibleBlocks),
        ("forceinteraction", SiteKey::ForceInteraction),
    ];

    for (name, key) in cases {
        let app = common::configure()
            .with_config(move |config, _| {
                let turnstile = config.section_mut::<TurnstileConfig>();
                turnstile.env = Some("local".to_owned());
                turnstile.site_key = name.to_owned();
            })
            .create();

        let site_key = app
            .scope(async || {
                Ok::<_, laravel::Error>(laravel::resolve::<Turnstile>().await?.site_key())
            })
            .await?;

        assert_eq!(site_key, key.as_str());
    }

    Ok(())
}

#[laravel::test]
async fn secret_key_names_resolve_in_any_letter_case_and_unknown_keys_stay() -> laravel::Result<()>
{
    for (name, expected) in [
        ("PASSING", SecretKey::Passing.as_str()),
        ("fails", SecretKey::Fails.as_str()),
        ("Spent", SecretKey::Spent.as_str()),
        ("custom-secret", "custom-secret"),
    ] {
        let app = common::configure()
            .with_config(move |config, _| {
                let turnstile = config.section_mut::<TurnstileConfig>();
                turnstile.env = Some("local".to_owned());
                turnstile.secret_key = name.to_owned();
            })
            .create();

        let secret = app
            .scope(async || {
                let http = client::fake().with(SITEVERIFY, json!({ "success": true }));
                let turnstile = laravel::resolve::<Turnstile>().await?;
                turnstile.challenge("token", None, None).await?;

                Ok::<_, laravel::Error>(http.sent()[0].data()["secret"].clone())
            })
            .await?;

        assert_eq!(secret, expected);
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_service_exposes_the_key_and_the_emulator_flag(
    _app: Application,
) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;

    assert_eq!(turnstile.key(), "cf-turnstile-response");
    assert!(!turnstile.is_emulator_enabled());
    assert_eq!(turnstile.config().timeout_seconds, 30);

    Ok(())
}

#[laravel::test(app = common::create_spanish_emulated)]
async fn the_emulator_flag_follows_the_configuration(_app: Application) -> laravel::Result<()> {
    assert!(laravel::resolve::<Turnstile>().await?.is_emulator_enabled());

    Ok(())
}
