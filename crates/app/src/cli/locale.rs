//! Choosing the interface language before the window exists.
//!
//! The interface used to start in English whatever the machine was set to, so
//! a Russian desktop opened an English window and the guide quoted labels the
//! operator had to hunt for. The order is now explicit: `ETCHARION_LANG` wins,
//! then the system locale (`LC_ALL`, `LC_MESSAGES`, `LANG`), then English.
//!
//! Only the language part of a locale is used: `ru_RU.UTF-8` and `ru-RU` are
//! both `ru`. A locale the program has no translation for falls back to `en`
//! rather than failing, because a window in English is better than no window.

use etcharion_i18n::AVAILABLE;

/// The interface language this launch should offer.
///
/// The stored preference in the layout file still wins over this: it is read
/// later and only seeds the language when the layout does not name one.
pub(crate) fn offered_language() -> String {
    choose(&|name| std::env::var(name).ok())
}

/// The same decision with the environment passed in, so it is a test.
pub(crate) fn choose(lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let non_empty = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
    if let Some(requested) = non_empty("ETCHARION_LANG") {
        // The override names a language, not a promise: an unknown value must
        // still open a window, the same as an unknown system locale.
        return language_of(Some(&requested));
    }
    let system = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| non_empty(name));
    language_of(system.as_deref())
}

/// `ru_RU.UTF-8` → `ru`, `C` or an unknown language → `en`.
pub(crate) fn language_of(locale: Option<&str>) -> String {
    let Some(locale) = locale else {
        return "en".to_owned();
    };
    let base = locale
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .split(['_', '-'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if AVAILABLE.contains(&base.as_str()) {
        base
    } else {
        "en".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&'static str, &'static str)]) -> String {
        choose(&|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_environment_variable_wins_over_the_system_locale() {
        assert_eq!(
            env(&[("ETCHARION_LANG", "en"), ("LANG", "ru_RU.UTF-8")]),
            "en"
        );
        assert_eq!(env(&[("ETCHARION_LANG", "ru"), ("LC_ALL", "C")]), "ru");
    }

    #[test]
    fn a_russian_desktop_starts_in_russian() {
        assert_eq!(env(&[("LANG", "ru_RU.UTF-8")]), "ru");
        assert_eq!(
            env(&[("LC_ALL", "ru_RU.UTF-8"), ("LANG", "en_US.UTF-8")]),
            "ru"
        );
        assert_eq!(env(&[("LC_MESSAGES", "ru_RU.UTF-8")]), "ru");
    }

    #[test]
    fn an_english_or_unknown_locale_starts_in_english() {
        assert_eq!(env(&[("LANG", "en_US.UTF-8")]), "en");
        assert_eq!(env(&[("LANG", "C")]), "en");
        assert_eq!(env(&[("LANG", "POSIX")]), "en");
        assert_eq!(env(&[("LANG", "de_DE.UTF-8")]), "en");
        assert_eq!(env(&[("ETCHARION_LANG", "de")]), "en");
        assert_eq!(env(&[("ETCHARION_LANG", "eng")]), "en");
        assert_eq!(env(&[]), "en");
    }

    #[test]
    fn an_empty_value_is_ignored_rather_than_obeyed() {
        assert_eq!(
            env(&[("ETCHARION_LANG", ""), ("LANG", "ru_RU.UTF-8")]),
            "ru"
        );
        assert_eq!(env(&[("LC_ALL", "  "), ("LANG", "ru_RU.UTF-8")]), "ru");
    }

    #[test]
    fn the_language_part_alone_is_used() {
        assert_eq!(language_of(Some("ru")), "ru");
        assert_eq!(language_of(Some("ru-RU")), "ru");
        assert_eq!(language_of(Some("ru_RU@euro")), "ru");
        assert_eq!(language_of(Some("RU_ru.UTF-8")), "ru");
    }
}
