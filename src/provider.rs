//! Laravel Rust service provider wiring the configuration and the [`Turnstile`] service.

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::config::TurnstileConfig;
use crate::turnstile::Turnstile;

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

    /// Binds [`Turnstile`] with the final configuration and the application's environment and URL.
    fn register(&self, app: &mut Registrar) {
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
