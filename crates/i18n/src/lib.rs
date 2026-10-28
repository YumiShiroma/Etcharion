//! Localisation on top of Fluent.
//!
//! Every user-visible string lives in `locales/<lang>/*.ftl`. The UI never
//! contains a literal: it asks for a key. A missing key renders as a visible
//! `⟦key⟧` marker instead of an empty label, so it is caught on the first run
//! rather than in a bug report.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use fluent_bundle::{FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

/// Locales compiled into the binary.
pub const AVAILABLE: &[&str] = &["en", "ru"];

const EN: &str = include_str!("../locales/en/etcharion.ftl");
const RU: &str = include_str!("../locales/ru/etcharion.ftl");

/// Failures while loading a locale.
#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    /// The requested locale is not a valid BCP-47 identifier.
    #[error("invalid locale identifier `{0}`")]
    InvalidLocale(String),
    /// The locale parses but this build has no resources for it.
    #[error("unsupported locale `{0}`; available: {1}")]
    UnsupportedLocale(String, String),
    /// A `.ftl` resource failed to parse or to be added to the bundle.
    #[error("invalid Fluent resource for `{locale}`: {details}")]
    InvalidResource {
        /// Locale whose resource is broken.
        locale: String,
        /// Fluent diagnostics, joined for a single-line message.
        details: String,
    },
}

/// A loaded locale bundle.
pub struct Localizer {
    language: LanguageIdentifier,
    bundle: FluentBundle<FluentResource>,
}

impl Localizer {
    /// Loads a locale by BCP-47 identifier.
    ///
    /// # Errors
    ///
    /// Returns [`I18nError`] when the identifier is invalid, unsupported, or its
    /// resource is malformed.
    pub fn new(locale: &str) -> Result<Self, I18nError> {
        let language: LanguageIdentifier = locale
            .parse()
            .map_err(|_| I18nError::InvalidLocale(locale.to_owned()))?;

        let source = match language.language.as_str() {
            "en" => EN,
            "ru" => RU,
            _ => {
                return Err(I18nError::UnsupportedLocale(
                    language.to_string(),
                    AVAILABLE.join(", "),
                ));
            }
        };

        let resource = FluentResource::try_new(source.to_owned()).map_err(|(_, errors)| {
            I18nError::InvalidResource {
                locale: language.to_string(),
                details: describe(&errors),
            }
        })?;

        let mut bundle = FluentBundle::new(vec![language.clone()]);
        bundle.set_use_isolating(false);
        bundle
            .add_resource(resource)
            .map_err(|errors| I18nError::InvalidResource {
                locale: language.to_string(),
                details: describe(&errors),
            })?;

        Ok(Self { language, bundle })
    }

    /// Returns the resolved language.
    #[must_use]
    pub fn language(&self) -> &LanguageIdentifier {
        &self.language
    }

    /// Reports whether the bundle defines `key`.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.bundle.get_message(key).is_some()
    }

    /// Formats `key`, or returns a visible `⟦key⟧` marker when it is missing.
    #[must_use]
    pub fn tr(&self, key: &str) -> String {
        let Some(message) = self.bundle.get_message(key) else {
            return format!("⟦{key}⟧");
        };
        let Some(value) = message.value() else {
            return format!("⟦{key}⟧");
        };
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(value, None, &mut errors)
            .to_string()
    }
}

fn describe<E: ToString>(errors: &[E]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_resources_load() {
        let localizer = Localizer::new("en").unwrap();
        assert_eq!(localizer.tr("app-title"), "Etcharion");
        assert_eq!(localizer.language().to_string(), "en");
    }

    #[test]
    fn russian_resources_load() {
        let localizer = Localizer::new("ru").unwrap();
        assert_eq!(localizer.tr("status-ready"), "Готово");
    }

    #[test]
    fn every_locale_defines_the_same_keys() {
        let reference = Localizer::new("en").unwrap();
        for locale in AVAILABLE {
            let localizer = Localizer::new(locale).unwrap();
            for key in ["app-title", "app-subtitle", "status-ready", "menu-file"] {
                assert!(localizer.has(key), "{locale} is missing `{key}`");
                assert!(reference.has(key), "en is missing `{key}`");
            }
        }
    }

    #[test]
    fn missing_keys_are_visible() {
        let localizer = Localizer::new("en").unwrap();
        assert_eq!(localizer.tr("no-such-key"), "⟦no-such-key⟧");
    }

    #[test]
    fn unsupported_locales_are_rejected() {
        assert!(matches!(
            Localizer::new("de"),
            Err(I18nError::UnsupportedLocale(..))
        ));
        assert!(matches!(
            Localizer::new("not a locale!!"),
            Err(I18nError::InvalidLocale(..))
        ));
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore = "manual measurement"]
    fn measure_tr_throughput() {
        let localizer = Localizer::new("en").unwrap();
        let keys = [
            "app-title",
            "status-ready",
            "menu-view",
            "action-fit",
            "panel-layers",
            "help-shortcuts",
        ];
        let start = Instant::now();
        let mut total = 0usize;
        for _ in 0..20_000 {
            for key in keys {
                total += localizer.tr(key).len();
            }
        }
        let elapsed = start.elapsed();
        println!(
            "tr: {} calls in {:.1} ms ({:.2} us each), {total} bytes",
            20_000 * keys.len(),
            elapsed.as_secs_f64() * 1_000.0,
            elapsed.as_secs_f64() * 1_000_000.0 / (20_000.0 * keys.len() as f64)
        );
    }
}
