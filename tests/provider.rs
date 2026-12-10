//! Tests that the service provider registers everything the package needs.

mod common;

use laracrust_meta_testing::ProviderAssertions;
use laracrust_turnstile::{Turnstile, TurnstileConfig};
use laravel::Application;
use laravel::http::Method;

#[laravel::test(app = common::create)]
async fn registers_the_configuration_service_and_view(app: Application) {
    app.assert_has_provider("TurnstileServiceProvider");
    app.assert_has_config::<TurnstileConfig>();
    app.assert_has_service::<Turnstile>().await;
    app.assert_has_view("turnstile::interstitial").await;
}

#[laravel::test(app = common::create)]
async fn registers_the_interstitial_routes_when_the_application_asks(app: Application) {
    app.assert_has_route(Method::GET, "/turnstile/interstitial");
    app.assert_has_route(Method::POST, "/turnstile/interstitial");
}
