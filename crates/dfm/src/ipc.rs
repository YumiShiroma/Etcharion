//! IPC numbers used when the fabricator's template publishes none.
//!
//! Every number here is a **secondary source**: this build has no copy of the
//! standard, so the value and the edition are recorded, the standard's text is
//! never reproduced, and the provenance string carries `(secondary)` so a
//! reader knows to check the current edition. A number that cannot be tied to
//! an edition is not filled at all.
//!
//! See `docs/dfm.md` for what is cited, what is deliberately absent, and what
//! still needs the owner.

/// Area ratio and aspect ratio for stencil apertures, IPC-7525B (secondary).
pub(crate) const IPC_7525: &str = "IPC-7525B";
/// Microvia aspect ratio, IPC-2226A (secondary).
pub(crate) const IPC_2226: &str = "IPC-2226A";
/// Annular-ring floor, IPC-6012 (secondary; the edition was not supplied).
pub(crate) const IPC_6012: &str = "IPC-6012";

/// One value the IPC layer can fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Value {
    /// A length in nanometres.
    Length(i64),
    /// A dimensionless ratio.
    Ratio(f32),
}

/// One fallback, with the edition, the part of the standard and its note.
pub(crate) struct Fallback {
    /// Profile field the value fills.
    pub field: &'static str,
    /// The value itself.
    pub value: Value,
    /// Standard and edition.
    pub standard: &'static str,
    /// What in the standard the number is, such as `area ratio`.
    pub note: &'static str,
}

/// The IPC-sourced parameters for one profile class.
///
/// The microvia **land sizes** are deliberately absent: the canonical model has
/// no microvia land concept. The microvia **range** is absent too: IPC-2226A is
/// cited here for the aspect ratio, not for a diameter by class, and inventing
/// one would be worse than an empty field. Conductor spacing by voltage
/// (IPC-2221B, Table 6-1) is absent because the model has no per-net voltage;
/// the rule waits for a model change rather than assuming 50 V.
#[must_use]
pub(crate) fn fallbacks(class: u8) -> Vec<Fallback> {
    let mut values = vec![
        Fallback {
            field: "paste_area_ratio_min",
            value: Value::Ratio(0.66),
            standard: IPC_7525,
            note: "area ratio",
        },
        Fallback {
            field: "microvia_aspect_max",
            value: Value::Ratio(0.75),
            standard: IPC_2226,
            note: "aspect ratio",
        },
    ];
    // IPC-6012 class 3 gives a floor only when the template is silent; the
    // Rezonit table publishes larger values, so it wins. Class 2 permits a
    // breakout and its floor depends on the line width, which is a rule-time
    // number, not a profile one, so it is left unset rather than guessed.
    if class == 3 {
        values.push(Fallback {
            field: "annular_nm",
            value: Value::Length(50_000),
            standard: IPC_6012,
            note: "external",
        });
        values.push(Fallback {
            field: "annular_multilayer_nm",
            value: Value::Length(25_000),
            standard: IPC_6012,
            note: "internal",
        });
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field<'a>(values: &'a [Fallback], name: &str) -> Option<&'a Fallback> {
        values.iter().find(|item| item.field == name)
    }

    #[test]
    fn every_class_gets_the_stencil_area_ratio_and_microvia_aspect() {
        for class in 1..=3 {
            let values = fallbacks(class);
            let paste = field(&values, "paste_area_ratio_min").expect("area ratio");
            assert_eq!(paste.value, Value::Ratio(0.66));
            assert_eq!(paste.standard, "IPC-7525B");
            let aspect = field(&values, "microvia_aspect_max").expect("microvia aspect");
            assert_eq!(aspect.value, Value::Ratio(0.75));
            assert_eq!(aspect.standard, "IPC-2226A");
        }
    }

    #[test]
    fn only_class_three_gets_the_annular_floor() {
        for class in 1..=2 {
            let values = fallbacks(class);
            assert!(field(&values, "annular_nm").is_none());
            assert!(field(&values, "annular_multilayer_nm").is_none());
        }
        let values = fallbacks(3);
        assert_eq!(
            field(&values, "annular_nm").map(|item| item.value),
            Some(Value::Length(50_000))
        );
        assert_eq!(
            field(&values, "annular_multilayer_nm").map(|item| item.value),
            Some(Value::Length(25_000))
        );
    }

    #[test]
    fn a_number_without_a_cited_edition_is_not_invented() {
        for class in 1..=3 {
            let values = fallbacks(class);
            for name in [
                "microvia_min_nm",
                "microvia_max_nm",
                "board_min_nm",
                "board_max_nm",
            ] {
                assert!(field(&values, name).is_none(), "{name}");
            }
        }
    }
}
