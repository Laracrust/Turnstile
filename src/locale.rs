//! Messages of the package in English and Spanish, selected by [`TurnstileConfig::locale`](crate::TurnstileConfig).

/// Language of the messages the package renders, such as the interstitial title.
///
/// The framework has translations, but this package does not use them yet: it ships the messages
/// of the PHP package's `lang/en` and `lang/es` files as a fixed table. Applications select the
/// language with `TurnstileConfig::locale`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Locale {
    /// English messages.
    #[default]
    En,
    /// Spanish messages.
    Es,
}

impl Locale {
    /// Returns the two-letter code of the language, such as `"es"`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }

    /// Returns the title of the interstitial page (`interstitial.title`).
    pub const fn interstitial_title(self) -> &'static str {
        match self {
            Self::En => "Checking for secure connection",
            Self::Es => "Comprobando la conexi\u{f3}n segura",
        }
    }

    /// Returns the text under the title of the interstitial page (`interstitial.description`).
    pub const fn interstitial_description(self) -> &'static str {
        match self {
            Self::En => "Your browser will be automatically redirected",
            Self::Es => "Su navegador ser\u{e1} redirigido autom\u{e1}ticamente",
        }
    }

    /// Returns the field error of a missing or failed challenge (`validation.invalid`).
    pub const fn invalid_message(self) -> &'static str {
        match self {
            Self::En => "The Cloudflare Turnstile challenge is invalid, absent, or has failed.",
            Self::Es => "El desaf\u{ed}o de Turnstile es inv\u{e1}lido, ausente o fall\u{f3}.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_default_language() {
        assert_eq!(Locale::default(), Locale::En);
    }

    #[test]
    fn each_language_has_its_own_messages() {
        assert_eq!(Locale::En.code(), "en");
        assert_eq!(Locale::Es.code(), "es");
        assert_eq!(
            Locale::En.interstitial_title(),
            "Checking for secure connection"
        );
        assert_eq!(
            Locale::Es.interstitial_title(),
            "Comprobando la conexi\u{f3}n segura"
        );
        assert_eq!(
            Locale::En.interstitial_description(),
            "Your browser will be automatically redirected"
        );
        assert_eq!(
            Locale::Es.interstitial_description(),
            "Su navegador ser\u{e1} redirigido autom\u{e1}ticamente"
        );
        assert_eq!(
            Locale::En.invalid_message(),
            "The Cloudflare Turnstile challenge is invalid, absent, or has failed."
        );
        assert_eq!(
            Locale::Es.invalid_message(),
            "El desaf\u{ed}o de Turnstile es inv\u{e1}lido, ausente o fall\u{f3}."
        );
    }
}
