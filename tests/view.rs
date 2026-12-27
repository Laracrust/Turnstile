//! Tests of the `Script` and `Widget` builders and the template functions.

mod common;

use laracrust_turnstile::{Script, Widget};
use laracrust_turnstile::{SiteKey, Turnstile};
use laravel::testing::prelude::*;

#[laravel::test(app = common::create_production)]
async fn the_script_loads_cloudflare_deferred_and_async(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();

    assert_eq!(
        Script::new().render(&turnstile).as_str(),
        "<script src=\"https://challenges.cloudflare.com/turnstile/v0/api.js\" defer async></script>"
    );
}

#[laravel::test(app = common::create_production)]
async fn the_script_options_change_the_tag(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();

    let html = Script::new()
        .explicit()
        .onload("start&go")
        .async_load(false)
        .defer(false)
        .preconnect()
        .meta("turnstile-sitekey")
        .attribute("nonce", "a\"b")
        .render(&turnstile);

    assert_eq!(
        html.as_str(),
        "<script src=\"https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=start%26go\" nonce=\"a&quot;b\"></script>\n\
         <link rel=\"preconnect\" href=\"https://challenges.cloudflare.com\">\n\
         <meta name=\"turnstile-sitekey\" content=\"real-site-key\" />"
    );
}

#[laravel::test(app = common::create_emulated)]
async fn the_emulator_script_loads_from_the_application_without_preconnect(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();
    let html = Script::new()
        .explicit()
        .onload("start")
        .preconnect()
        .meta("turnstile-sitekey")
        .render(&turnstile);

    assert_eq!(
        html.as_str(),
        "<script src=\"http://localhost/turnstile-emulator/api.js?render=explicit&onload=start\" defer async></script>\n\
         <meta name=\"turnstile-sitekey\" content=\"1x00000000000000000000AA\" />"
    );
}

#[cfg(feature = "minijinja")]
#[laravel::test(app = common::create_emulated)]
async fn the_template_function_loads_the_emulator_script(app: Application) {
    app.get("/functions")
        .await
        .assert_ok()
        .assert_see_html("src=\"http://localhost/turnstile-emulator/api.js\"");
}

#[laravel::test(app = common::create_disabled)]
async fn nothing_is_rendered_when_disabled(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();

    assert_eq!(Script::new().render(&turnstile).as_str(), "");
    assert_eq!(Widget::new().render(&turnstile).as_str(), "");
}

#[laravel::test(app = common::create_production)]
async fn the_widget_uses_the_site_key_of_the_service(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();

    assert_eq!(
        Widget::new().render(&turnstile).as_str(),
        "<div class=\"cf-turnstile\" data-sitekey=\"real-site-key\"></div>"
    );
}

#[laravel::test(app = common::create_production)]
async fn the_widget_resolves_a_site_key_by_name_and_merges_attributes(_app: Application) {
    let turnstile = laravel::resolve::<Turnstile>().await.unwrap();

    assert_eq!(
        Widget::new()
            .site_key("invisible-blocks")
            .attribute("class", "mt-2")
            .attribute("data-action", "login")
            .render(&turnstile)
            .as_str(),
        "<div class=\"cf-turnstile mt-2\" data-sitekey=\"2x00000000000000000000BB\" data-action=\"login\"></div>"
    );
    assert!(
        Widget::new()
            .site_key(SiteKey::ForceInteraction)
            .render(&turnstile)
            .as_str()
            .contains("3x00000000000000000000FF")
    );
    assert!(
        Widget::new()
            .site_key("unknown")
            .attribute("data-sitekey", "custom")
            .render(&turnstile)
            .as_str()
            .contains("data-sitekey=\"custom\"")
    );
    assert!(
        Widget::new()
            .site_key("unknown")
            .render(&turnstile)
            .as_str()
            .contains("real-site-key")
    );
}

#[cfg(feature = "minijinja")]
#[laravel::test(app = common::create_production)]
async fn the_template_functions_render_the_same_markup(app: Application) -> laravel::Result<()> {
    let turnstile = laravel::resolve::<Turnstile>().await?;
    let response = app.get("/functions").await;

    response
        .assert_ok()
        .assert_see_html(Script::new().render(&turnstile).as_str())
        .assert_see_html(Widget::new().render(&turnstile).as_str())
        .assert_see_html(
            Widget::new()
                .site_key("visible-blocks")
                .render(&turnstile)
                .as_str(),
        );

    Ok(())
}
