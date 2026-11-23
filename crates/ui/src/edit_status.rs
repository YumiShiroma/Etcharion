//! The status line wording for an edit that failed.
//!
//! `EditError`'s `Display` text is English and meant for a log. A status line is
//! read by the operator in the interface language, so the error names a Fluent
//! key and the interface formats that message with the error's own arguments.

use etcharion_ops::EditError;

use crate::*;

impl Shell {
    /// The localised status-line text for a refused edit.
    pub(crate) fn edit_error_text(&self, error: &EditError) -> String {
        self.localizer.tr_args(error.key(), &error.args())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_i18n::Localizer;

    /// Every variant, so a new one cannot reach a status line in English.
    fn every_error() -> Vec<EditError> {
        vec![
            EditError::NoLayer(3),
            EditError::NoObject {
                layer: 2,
                object: 7,
            },
            EditError::EmptyLayerName,
            EditError::DuplicateLayerName,
            EditError::NoAperture { layer: 1, code: 14 },
            EditError::EmptyReference,
            EditError::DuplicateReference("R1".to_owned()),
            EditError::NotAFlash {
                layer: 4,
                object: 9,
            },
            EditError::InvalidVia,
            EditError::DrillCodeConflict { code: 5 },
            EditError::InvalidCut,
            EditError::NoPads,
            EditError::InvalidShape,
        ]
    }

    #[test]
    fn every_edit_error_has_a_localised_message() {
        for language in ["en", "ru"] {
            let localizer = Localizer::new(language).expect("the locale loads");
            for error in every_error() {
                let text = localizer.tr_args(error.key(), &error.args());
                assert!(
                    !text.contains('⟦'),
                    "{language} has no key {}: {text}",
                    error.key()
                );
                assert!(
                    !text.contains("$"),
                    "{language} left an argument unfilled in {}: {text}",
                    error.key()
                );
            }
        }
    }
}
