//! Package configuration, the Rust counterpart of the PHP `config/turnstile.php` file.

use laravel::config::Section;

use crate::emulator::EmulatorOutcome;
use crate::locale::Locale;

/// Settings of Cloudflare Turnstile.
///
/// [`TurnstileServiceProvider`](crate::TurnstileServiceProvider) reads this section from the
/// environment variables below. Applications override any field afterward in `with_config`:
///
/// ```no_run
/// use laracrust_turnstile::{Locale, TurnstileConfig};
/// use laravel::Application;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<TurnstileConfig>().locale = Locale::Es;
/// });
/// ```
#[derive(Debug, Clone, Section)]
pub struct TurnstileConfig {
    /// Environment name that drives Turnstile, such as `production`, `testing` or `false`.
    ///
    /// `None` mirrors the application environment. See [`Environment`](crate::Environment).
    #[env("TURNSTILE_ENV")]
    pub env: Option<String>,
    /// Replaces the Cloudflare script and verification with the local
    /// [emulator](crate::emulator), for staging and CI. The application does not boot with it in
    /// production, and it does nothing while Turnstile is disabled.
    #[env("TURNSTILE_EMULATOR", default = false)]
    pub emulator: bool,
    /// How the emulator resolves challenges when the page does not choose an outcome.
    #[env("TURNSTILE_EMULATOR_OUTCOME", default = EmulatorOutcome::Pass)]
    pub emulator_outcome: EmulatorOutcome,
    /// Site key of the widget. Outside production it may also name a test key, such as
    /// `InvisiblePassing`; empty uses the testing site key.
    #[env("TURNSTILE_SITE_KEY", default = "")]
    pub site_key: String,
    /// Secret key of the verification. Outside production it may also name a test key, such as
    /// `Fails`; empty uses the testing secret key.
    #[env("TURNSTILE_SECRET_KEY", default = "")]
    pub secret_key: String,
    /// Request field that holds the challenge token.
    #[section(default = "cf-turnstile-response".to_owned())]
    pub key: String,
    /// Seconds to wait for Cloudflare before the verification fails.
    #[section(default = 30)]
    pub timeout_seconds: u64,
    /// Language of the messages the package renders.
    #[section(default = Locale::En)]
    pub locale: Locale,
    /// Session key that remembers the interstitial challenge.
    #[section(default = "_turnstile.interstitial".to_owned())]
    pub interstitial_session_key: String,
    /// View of the interstitial page.
    #[section(default = "turnstile::interstitial".to_owned())]
    pub interstitial_view: String,
    /// Minutes the interstitial challenge is remembered; `None` remembers it forever.
    pub interstitial_minutes: Option<u32>,
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    #[test]
    fn defaults_match_the_php_configuration() {
        let config = TurnstileConfig::from_env(&Env::from_iter(Vec::<(&str, &str)>::new()));

        assert_eq!(config.env, None);
        assert!(!config.emulator);
        assert_eq!(config.emulator_outcome, EmulatorOutcome::Pass);
        assert_eq!(config.key, "cf-turnstile-response");
        assert_eq!(config.timeout_seconds, 30);
        assert_eq!(config.locale, Locale::En);
        assert_eq!(config.interstitial_session_key, "_turnstile.interstitial");
        assert_eq!(config.interstitial_view, "turnstile::interstitial");
        assert_eq!(config.interstitial_minutes, None);
    }

    #[test]
    fn credentials_come_from_the_environment() {
        let env = Env::from_iter([
            ("TURNSTILE_ENV", "false"),
            ("TURNSTILE_EMULATOR", "true"),
            ("TURNSTILE_EMULATOR_OUTCOME", "block"),
            ("TURNSTILE_SITE_KEY", "site"),
            ("TURNSTILE_SECRET_KEY", "secret"),
        ]);

        let config = TurnstileConfig::from_env(&env);

        assert_eq!(config.env.as_deref(), Some("false"));
        assert!(config.emulator);
        assert_eq!(config.emulator_outcome, EmulatorOutcome::Block);
        assert_eq!(config.site_key, "site");
        assert_eq!(config.secret_key, "secret");
    }
}
