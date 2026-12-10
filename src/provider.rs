//! Laravel Rust service provider wiring the configuration and the [`Turnstile`] service.

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
#[cfg(feature = "minijinja")]
use laravel::view::minijinja::Value;

use crate::config::TurnstileConfig;
use crate::turnstile::Turnstile;
#[cfg(feature = "minijinja")]
use crate::view::{Script, Widget};

/// Registers [`TurnstileConfig`] and binds [`Turnstile`] as a singleton.
///
/// ```no_run
/// use laracrust_turnstile::TurnstileServiceProvider;
/// use laravel::Application;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(TurnstileServiceProvider);
/// });
/// ```
pub struct TurnstileServiceProvider;

impl ServiceProvider for TurnstileServiceProvider {
    /// Populates [`TurnstileConfig`] from the `TURNSTILE_*` environment variables.
    ///
    /// Applications override any field afterward with `config.section_mut::<TurnstileConfig>()`.
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(TurnstileConfig::from_env(env));
    }

    /// Binds [`Turnstile`] with the final configuration and the application's environment and URL,
    /// embeds the views under `turnstile::` and, with the `minijinja` feature, adds the
    /// `turnstile_script()` and `turnstile_widget()` template functions.
    fn register(&self, app: &mut Registrar) {
        app.views()
            .namespace("turnstile", laravel::embed!("resources/views"));

        #[cfg(feature = "minijinja")]
        app.views().minijinja(|environment| {
            environment.add_function("turnstile_script", || {
                Value::from_safe_string(Script::new().render(&current_service()).into_string())
            });
            environment.add_function("turnstile_widget", |site_key: Option<String>| {
                let widget = site_key.into_iter().fold(Widget::new(), Widget::site_key);

                Value::from_safe_string(widget.render(&current_service()).into_string())
            });
        });

        app.singleton(async |app| {
            let config = app.config();

            Ok(Turnstile::new(
                config.section::<TurnstileConfig>().clone(),
                config.app.env.as_str(),
                config.app.url.as_str(),
            ))
        });
    }
}

/// Builds a service from the current configuration for the template functions, which cannot
/// resolve the singleton since they are synchronous.
///
/// shortcut: testing keys and challenges set on the singleton are not seen by templates, upgrade
/// when template functions can resolve services.
#[cfg(feature = "minijinja")]
fn current_service() -> Turnstile {
    let config = laravel::config();

    Turnstile::new(
        config.section::<TurnstileConfig>().clone(),
        config.app.env.as_str(),
        config.app.url.as_str(),
    )
}
