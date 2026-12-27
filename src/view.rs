//! Markup builders for the Cloudflare Turnstile script and widget.

use laravel::view::Html;

use crate::http::emulator::SCRIPT_PATH;
use crate::keys::SiteKey;
use crate::turnstile::Turnstile;

/// Location of the Cloudflare Turnstile script.
const SOURCE: &str = "https://challenges.cloudflare.com/turnstile/v0/api.js";

impl From<SiteKey> for String {
    /// Gives the case name of the key, which [`Widget::site_key`] resolves back to the test key.
    fn from(key: SiteKey) -> Self {
        key.name().to_owned()
    }
}

/// Renders the `<script>` tag that loads Turnstile, like PHP's `<x-turnstile::script />`.
///
/// ```
/// use laracrust_turnstile::view::Script;
///
/// let script = Script::new().explicit().onload("start").preconnect();
/// ```
///
/// Render it with [`render`](Self::render), or with the `turnstile_script()` template function
/// (feature `minijinja`).
#[derive(Debug, Clone)]
pub struct Script {
    explicit: bool,
    onload: Option<String>,
    async_load: bool,
    defer: bool,
    meta: Option<String>,
    preconnect: bool,
    attributes: Vec<(String, String)>,
}

impl Default for Script {
    fn default() -> Self {
        Self::new()
    }
}

impl Script {
    /// Creates a script that loads asynchronously and deferred, like the PHP defaults.
    pub const fn new() -> Self {
        Self {
            explicit: false,
            onload: None,
            async_load: true,
            defer: true,
            meta: None,
            preconnect: false,
            attributes: Vec::new(),
        }
    }

    /// Sets whether the script has the `async` attribute.
    #[must_use]
    pub const fn async_load(mut self, enabled: bool) -> Self {
        self.async_load = enabled;
        self
    }

    /// Sets whether the script has the `defer` attribute.
    #[must_use]
    pub const fn defer(mut self, enabled: bool) -> Self {
        self.defer = enabled;
        self
    }

    /// Loads the script with `render=explicit`, so widgets render from JavaScript.
    #[must_use]
    pub const fn explicit(mut self) -> Self {
        self.explicit = true;
        self
    }

    /// Names the JavaScript function Cloudflare calls once the script loads.
    #[must_use]
    pub fn onload(mut self, function: impl Into<String>) -> Self {
        self.onload = Some(function.into());
        self
    }

    /// Adds a `<meta>` tag with this name that holds the site key, such as `turnstile-sitekey`.
    #[must_use]
    pub fn meta(mut self, name: impl Into<String>) -> Self {
        self.meta = Some(name.into());
        self
    }

    /// Adds a `<link rel="preconnect">` tag for Cloudflare.
    #[must_use]
    pub const fn preconnect(mut self) -> Self {
        self.preconnect = true;
        self
    }

    /// Adds an attribute to the `<script>` tag, such as `nonce`.
    #[must_use]
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    /// Renders the tags.
    ///
    /// Returns nothing when Turnstile is disabled. When the emulator is on, the script loads from
    /// the application and nothing preconnects to Cloudflare.
    ///
    /// # Panics
    ///
    /// Panics outside of the application when the emulator is on, since it needs its URL.
    pub fn render(&self, turnstile: &Turnstile) -> Html {
        if turnstile.is_disabled() {
            return Html::raw("");
        }

        let is_emulated = turnstile.is_emulator_enabled();
        let source = if is_emulated {
            laravel::url::to(SCRIPT_PATH)
        } else {
            SOURCE.to_owned()
        };

        let mut parameters = Vec::new();

        if self.explicit {
            parameters.push("render=explicit".to_owned());
        }

        if let Some(onload) = &self.onload {
            parameters.push(format!("onload={}", percent_encode(onload)));
        }

        let query = if parameters.is_empty() {
            String::new()
        } else {
            format!("?{}", parameters.join("&"))
        };

        let mut tag = format!("<script src=\"{}{query}\"", escape(&source));

        for (name, value) in &self.attributes {
            tag.push_str(&format!(" {}=\"{}\"", escape(name), escape(value)));
        }

        if self.defer {
            tag.push_str(" defer");
        }

        if self.async_load {
            tag.push_str(" async");
        }

        tag.push_str("></script>");

        if self.preconnect && !is_emulated {
            tag.push_str("\n<link rel=\"preconnect\" href=\"https://challenges.cloudflare.com\">");
        }

        if let Some(name) = &self.meta {
            tag.push_str(&format!(
                "\n<meta name=\"{}\" content=\"{}\" />",
                escape(name),
                escape(&turnstile.site_key())
            ));
        }

        Html::raw(tag)
    }
}

/// Renders the widget `<div>` that Cloudflare fills, like PHP's `<x-turnstile::widget />`.
///
/// ```
/// use laracrust_turnstile::{SiteKey, view::Widget};
///
/// let widget = Widget::new()
///     .site_key(SiteKey::InvisiblePassing)
///     .attribute("data-action", "login");
/// ```
///
/// Render it with [`render`](Self::render), or with the `turnstile_widget()` template function
/// (feature `minijinja`).
#[derive(Debug, Clone, Default)]
pub struct Widget {
    site_key: Option<String>,
    attributes: Vec<(String, String)>,
}

impl Widget {
    /// Creates a widget that uses the site key of the service.
    pub const fn new() -> Self {
        Self {
            site_key: None,
            attributes: Vec::new(),
        }
    }

    /// Uses a test site key by name (`VisiblePassing`, `invisible-blocks`, ...) or a [`SiteKey`].
    ///
    /// Any other value falls back to the site key of the service, like PHP.
    #[must_use]
    pub fn site_key(mut self, key: impl Into<String>) -> Self {
        self.site_key = Some(key.into());
        self
    }

    /// Adds an attribute to the `<div>`.
    ///
    /// A `class` is appended to `cf-turnstile`, and a `data-sitekey` replaces the site key.
    #[must_use]
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    /// Renders the `<div>`, or nothing when Turnstile is disabled.
    pub fn render(&self, turnstile: &Turnstile) -> Html {
        if turnstile.is_disabled() {
            return Html::raw("");
        }

        let mut site_key = self
            .site_key
            .as_deref()
            .and_then(|name| SiteKey::from_name(&studly(name)))
            .map_or_else(|| turnstile.site_key(), |key| key.as_str().to_owned());
        let mut classes = "cf-turnstile".to_owned();
        let mut others = String::new();

        for (name, value) in &self.attributes {
            match name.as_str() {
                "class" => {
                    classes.push(' ');
                    classes.push_str(&escape(value));
                }
                "data-sitekey" => site_key.clone_from(value),
                _ => others.push_str(&format!(" {}=\"{}\"", escape(name), escape(value))),
            }
        }

        Html::raw(format!(
            "<div class=\"{classes}\" data-sitekey=\"{}\"{others}></div>",
            escape(&site_key)
        ))
    }
}

/// Converts `invisible-blocks` or `invisible_blocks` to `InvisibleBlocks`, like PHP's `Str::studly`.
fn studly(name: &str) -> String {
    name.split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();

            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect()
}

/// Escapes text for HTML content and quoted attributes, since the framework does not export its own.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// Percent-encodes everything but unreserved characters, so a value cannot add query parameters.
fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studly_joins_words() {
        assert_eq!(studly("invisible-blocks"), "InvisibleBlocks");
        assert_eq!(studly("visible_passing"), "VisiblePassing");
        assert_eq!(studly("ForceInteraction"), "ForceInteraction");
    }

    #[test]
    fn percent_encoding_keeps_unreserved_characters() {
        assert_eq!(percent_encode("my.cb_1"), "my.cb_1");
        assert_eq!(percent_encode("a&b"), "a%26b");
    }
}
