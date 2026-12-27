//! Laravel Rust service provider wiring the configuration and the [`Turnstile`] service.

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
#[cfg(feature = "minijinja")]
use laravel::view::minijinja::Value;

use crate::config::TurnstileConfig;
use crate::environment::Environment;
use crate::error::TurnstileError;
use crate::http::emulator;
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
    /// `turnstile_script()` and `turnstile_widget()` template functions. Adds the emulator routes
    /// only when the emulator is on.
    fn register(&self, app: &mut Registrar) {
        app.views()
            .namespace("turnstile", laravel::embed!("resources/views"));

        #[cfg(feature = "minijinja")]
        app.views().minijinja(|environment| {
            environment.add_function("turnstile_script", || {
                let turnstile = service(&laravel::config());

                Value::from_safe_string(Script::new().render(&turnstile).into_string())
            });
            environment.add_function("turnstile_widget", |site_key: Option<String>| {
                let widget = site_key.into_iter().fold(Widget::new(), Widget::site_key);

                Value::from_safe_string(widget.render(&service(&laravel::config())).into_string())
            });
        });

        if service(app.config()).is_emulator_enabled() {
            app.routing().routes(emulator::routes);
        }

        app.singleton(async |app| Ok(service(app.config())));
    }

    /// Refuses to boot with the emulator on in production, where it would let every bot pass.
    ///
    /// # Errors
    ///
    /// Returns [`TurnstileError::EmulatorInProduction`] in that case.
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let turnstile = service(app.config());

        if turnstile.config().emulator && turnstile.environment() == Environment::Production {
            return Err(TurnstileError::EmulatorInProduction.into());
        }

        Ok(())
    }
}

/// Builds a service from the configuration, for the singleton and for the callers that cannot
/// resolve it.
///
/// shortcut: testing keys and challenges set on the singleton are not seen by templates, upgrade
/// when template functions can resolve services.
fn service(config: &Config) -> Turnstile {
    Turnstile::new(
        config.section::<TurnstileConfig>().clone(),
        config.app.env.as_str(),
        config.app.url.as_str(),
    )
}
