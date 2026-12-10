//! How Turnstile behaves in the running application.

/// How Turnstile behaves, resolved from `TurnstileConfig::env` or the application environment.
///
/// | Name | Behaviour |
/// | --- | --- |
/// | `production` | real keys and real calls to Cloudflare |
/// | `testing` | faked challenges, no calls |
/// | `false` | Turnstile disabled, challenges are faked and widgets are not rendered |
/// | anything else | the official Cloudflare test keys and real calls |
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// Real keys and real calls to Cloudflare.
    Production,
    /// Cloudflare's official test keys, with real calls to Cloudflare.
    Sandbox,
    /// Faked challenges, without any call.
    Testing,
    /// Turnstile is off.
    Disabled,
}

impl Environment {
    /// Resolves an environment name such as `"production"`, `"testing"` or `"local"`.
    ///
    /// `false` and `(false)` in any letter case disable Turnstile, like Laravel's `env()` reads
    /// them. Every unknown name is a [`Sandbox`](Self::Sandbox).
    pub fn from_name(name: &str) -> Self {
        let name = name.trim();

        match name {
            "production" => Self::Production,
            "testing" => Self::Testing,
            _ if name.eq_ignore_ascii_case("false") || name.eq_ignore_ascii_case("(false)") => {
                Self::Disabled
            }
            _ => Self::Sandbox,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_resolve_to_their_environment() {
        assert_eq!(
            Environment::from_name("production"),
            Environment::Production
        );
        assert_eq!(Environment::from_name("testing"), Environment::Testing);
        assert_eq!(Environment::from_name("false"), Environment::Disabled);
        assert_eq!(Environment::from_name("(FALSE)"), Environment::Disabled);
    }

    #[test]
    fn any_other_name_is_a_sandbox() {
        assert_eq!(Environment::from_name("local"), Environment::Sandbox);
        assert_eq!(Environment::from_name("Production"), Environment::Sandbox);
    }
}
