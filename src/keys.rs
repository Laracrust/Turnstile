//! Cloudflare's official Turnstile test keys.

/// Official Cloudflare site keys for testing the widget, which never touch a real account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SiteKey {
    /// Visible widget that always passes.
    #[default]
    VisiblePassing,
    /// Visible widget that always blocks.
    VisibleBlocks,
    /// Invisible widget that always passes.
    InvisiblePassing,
    /// Invisible widget that always blocks.
    InvisibleBlocks,
    /// Widget that always forces an interactive challenge.
    ForceInteraction,
}

impl SiteKey {
    const ALL: [Self; 5] = [
        Self::VisiblePassing,
        Self::VisibleBlocks,
        Self::InvisiblePassing,
        Self::InvisibleBlocks,
        Self::ForceInteraction,
    ];

    /// Returns the key Cloudflare publishes for testing, such as `1x00000000000000000000AA`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VisiblePassing => "1x00000000000000000000AA",
            Self::VisibleBlocks => "2x00000000000000000000AB",
            Self::InvisiblePassing => "1x00000000000000000000BB",
            Self::InvisibleBlocks => "2x00000000000000000000BB",
            Self::ForceInteraction => "3x00000000000000000000FF",
        }
    }

    /// Returns the case name, such as `"VisiblePassing"`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::VisiblePassing => "VisiblePassing",
            Self::VisibleBlocks => "VisibleBlocks",
            Self::InvisiblePassing => "InvisiblePassing",
            Self::InvisibleBlocks => "InvisibleBlocks",
            Self::ForceInteraction => "ForceInteraction",
        }
    }

    /// Finds the key by its case name in any letter case, so `"invisibleblocks"` matches.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|key| key.name().eq_ignore_ascii_case(name))
    }
}

/// Official Cloudflare secret keys for testing the verification, which never touch a real account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SecretKey {
    /// Every token passes.
    #[default]
    Passing,
    /// Every token fails.
    Fails,
    /// Every token answers as already spent.
    Spent,
}

impl SecretKey {
    const ALL: [Self; 3] = [Self::Passing, Self::Fails, Self::Spent];

    /// Returns the key Cloudflare publishes for testing, such as `1x0000000000000000000000000000000AA`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Passing => "1x0000000000000000000000000000000AA",
            Self::Fails => "2x0000000000000000000000000000000AA",
            Self::Spent => "3x0000000000000000000000000000000AA",
        }
    }

    /// Returns the case name, such as `"Passing"`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Passing => "Passing",
            Self::Fails => "Fails",
            Self::Spent => "Spent",
        }
    }

    /// Finds the key by its case name in any letter case, so `"FAILS"` matches.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|key| key.name().eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_keys_hold_the_cloudflare_test_values() {
        assert_eq!(SiteKey::VisiblePassing.as_str(), "1x00000000000000000000AA");
        assert_eq!(SiteKey::VisibleBlocks.as_str(), "2x00000000000000000000AB");
        assert_eq!(
            SiteKey::InvisiblePassing.as_str(),
            "1x00000000000000000000BB"
        );
        assert_eq!(
            SiteKey::InvisibleBlocks.as_str(),
            "2x00000000000000000000BB"
        );
        assert_eq!(
            SiteKey::ForceInteraction.as_str(),
            "3x00000000000000000000FF"
        );
    }

    #[test]
    fn secret_keys_hold_the_cloudflare_test_values() {
        assert_eq!(
            SecretKey::Passing.as_str(),
            "1x0000000000000000000000000000000AA"
        );
        assert_eq!(
            SecretKey::Fails.as_str(),
            "2x0000000000000000000000000000000AA"
        );
        assert_eq!(
            SecretKey::Spent.as_str(),
            "3x0000000000000000000000000000000AA"
        );
    }

    #[test]
    fn keys_are_found_by_name_in_any_letter_case() {
        assert_eq!(
            SiteKey::from_name("forceINTERACTION"),
            Some(SiteKey::ForceInteraction)
        );
        assert_eq!(SiteKey::from_name("1x00000000000000000000AA"), None);
        assert_eq!(SecretKey::from_name("spent"), Some(SecretKey::Spent));
        assert_eq!(SecretKey::from_name("other"), None);
    }
}
