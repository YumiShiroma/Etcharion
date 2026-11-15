//! Localisation on top of Fluent.
//!
//! Every user-visible string lives in `locales/<lang>/*.ftl`. The UI never
//! contains a literal: it asks for a key. A missing key renders as a visible
//! `⟦key⟧` marker instead of an empty label, so it is caught on the first run
//! rather than in a bug report.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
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

    /// Formats a message whose plural form depends on `count`.
    ///
    /// The locale picks the form: Russian needs one, few and many, English only
    /// one and other. The resource supplies them; a missing key renders the same
    /// visible marker as [`Self::tr`].
    #[must_use]
    pub fn tr_count(&self, key: &str, count: i64) -> String {
        let Some(message) = self.bundle.get_message(key) else {
            return format!("⟦{key}⟧");
        };
        let Some(value) = message.value() else {
            return format!("⟦{key}⟧");
        };
        let mut args = FluentArgs::new();
        args.set("count", count);
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(value, Some(&args), &mut errors)
            .to_string()
    }

    /// The message `key`, with named arguments filled in.
    ///
    /// A message that names its numbers is the language's to word: "Replaced:
    /// { $count } of { $total }" cannot be assembled from two translated
    /// halves.
    pub fn tr_args(&self, key: &str, args: &[(&str, String)]) -> String {
        let Some(message) = self.bundle.get_message(key) else {
            return format!("⟦{key}⟧");
        };
        let Some(value) = message.value() else {
            return format!("⟦{key}⟧");
        };
        let mut fluent = FluentArgs::new();
        for (name, value) in args {
            fluent.set(*name, value.clone());
        }
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(value, Some(&fluent), &mut errors)
            .to_string()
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

    /// The message keys of a Fluent source, in file order of appearance.
    fn keys(source: &str) -> std::collections::BTreeSet<&str> {
        source
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
                    return None;
                }
                line.split_once('=').map(|(key, _)| key.trim())
            })
            .filter(|key| !key.is_empty() && !key.contains(char::is_whitespace))
            .collect()
    }

    #[test]
    fn every_locale_defines_the_same_keys() {
        let english = keys(EN);
        let russian = keys(RU);
        assert!(!english.is_empty() && !russian.is_empty());
        let missing_in_ru: Vec<_> = english.difference(&russian).collect();
        let missing_in_en: Vec<_> = russian.difference(&english).collect();
        assert!(
            missing_in_ru.is_empty(),
            "ru is missing {:?}",
            missing_in_ru
        );
        assert!(
            missing_in_en.is_empty(),
            "en is missing {:?}",
            missing_in_en
        );
        for locale in AVAILABLE {
            let localizer = Localizer::new(locale).unwrap();
            assert!(localizer.has("app-title"), "{locale} has no app-title");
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

    #[test]
    fn russian_picks_all_three_count_forms() {
        let localizer = Localizer::new("ru").unwrap();
        assert_eq!(localizer.tr_count("unit-layer", 1), "слой");
        assert_eq!(localizer.tr_count("unit-layer", 2), "слоя");
        assert_eq!(localizer.tr_count("unit-layer", 5), "слоёв");
        assert_eq!(localizer.tr_count("unit-layer", 21), "слой");
    }

    #[test]
    fn english_picks_one_or_other() {
        let localizer = Localizer::new("en").unwrap();
        assert_eq!(localizer.tr_count("unit-layer", 1), "layer");
        assert_eq!(localizer.tr_count("unit-layer", 2), "layers");
    }
}
