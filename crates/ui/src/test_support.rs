//! Helpers the interface tests share.
//!
//! A test that only reads the English interface strings wants the locale and
//! nothing else; building it here keeps the locale code and its failure
//! message in one place. Tests that compare two languages still build their
//! own, because what they check is the difference.

use etcharion_i18n::Localizer;

/// The English locale.
pub(crate) fn english() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}
