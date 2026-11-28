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

use crate::profile::ConductorCondition;

/// Area ratio and aspect ratio for stencil apertures, IPC-7525B (secondary).
pub(crate) const IPC_7525: &str = "IPC-7525B";
/// Microvia aspect ratio, IPC-2226A (secondary).
pub(crate) const IPC_2226: &str = "IPC-2226A";
/// Annular-ring floor, IPC-6012 (secondary; the edition was not supplied).
pub(crate) const IPC_6012: &str = "IPC-6012";
/// Press-out dielectric floor, IPC-6012F, September/October 2023 (secondary).
///
/// The 0.065 mm (2.56 mil) floor replaced 0.090 mm (3.54 mil) for drawings
/// first released after 2024-01-01. This build has no licensed copy; the value
/// is recorded from a secondary source and must be checked against the current
/// edition. No table or standard text is reproduced.
pub(crate) const IPC_6012F: &str = "IPC-6012F";
/// Conductor spacing by voltage, IPC-2221B, Table 6-1 (secondary).
///
/// Values retrieved 2026-11-28 from a consistent secondary source (INDiPCB and
/// the calculator summaries that repeat the same rows); this build has no copy
/// of the standard. Check every number against the current edition before
/// relying on it. The constants below are the only value data kept, and no
/// standard text is reproduced.
pub(crate) const IPC_2221: &str = "IPC-2221B Table 6-1 (secondary)";

/// Minimum conductor spacing for a peak voltage and a coating condition.
///
/// The table's rows are 0–15, 16–30, 31–50, 51–100, 101–150, 151–170, 171–250,
/// 251–300 and 301–500 V, then `+mm/V` added to the 500 V row. The values are
/// in nanometres. A voltage of zero or less is "not considered" and returns
/// zero, which the profile treats as unset.
#[must_use]
pub(crate) fn spacing_limit_nm(voltage_v: f64, condition: ConductorCondition) -> i64 {
    if !voltage_v.is_finite() || voltage_v <= 0.0 {
        return 0;
    }
    // B1, B2 and B4 columns of each row, in nanometres. Above 500 V the
    // coefficient is added to the 301–500 V row.
    const ROWS: [(f64, [i64; 3]); 9] = [
        (15.0, [50_000, 100_000, 50_000]),
        (30.0, [50_000, 100_000, 50_000]),
        (50.0, [100_000, 600_000, 130_000]),
        (100.0, [100_000, 600_000, 130_000]),
        (150.0, [200_000, 600_000, 400_000]),
        (170.0, [200_000, 1_250_000, 400_000]),
        (250.0, [200_000, 1_250_000, 400_000]),
        (300.0, [200_000, 1_250_000, 400_000]),
        (500.0, [250_000, 2_500_000, 800_000]),
    ];
    let column = match condition {
        ConductorCondition::B1 => 0,
        ConductorCondition::B2 => 1,
        ConductorCondition::B4 => 2,
    };
    let base = ROWS
        .iter()
        .find(|(ceiling, _)| voltage_v <= *ceiling)
        .map_or(ROWS[ROWS.len() - 1].1[column], |(_, row)| row[column]);
    if voltage_v <= 500.0 {
        return base;
    }
    let per_volt = match condition {
        ConductorCondition::B1 => 0.0025,
        ConductorCondition::B2 => 0.005,
        ConductorCondition::B4 => 0.00305,
    };
    base + ((voltage_v - 500.0) * per_volt * 1_000_000.0).round() as i64
}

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
/// (IPC-2221B, Table 6-1) is not filled from a profile field: one board-wide
/// voltage is applied by the spacing rule through [`spacing_limit_nm`], because
/// the model has no per-net voltage to make a per-pair limit honest.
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
    // IPC-6012F gives class 2 and 3 a 0.065 mm press-out dielectric floor; a
    // class-1 drawing has no default and stays unchecked. The older 0.090 mm
    // is not derived here: the user raises the field for a pre-2024 drawing.
    if matches!(class, 2 | 3) {
        values.push(Fallback {
            field: "dielectric_min_nm",
            value: Value::Length(65_000),
            standard: IPC_6012F,
            note: "dielectric thickness",
        });
    }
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

    #[test]
    fn the_spacing_table_reads_the_named_column() {
        assert_eq!(spacing_limit_nm(0.0, ConductorCondition::B4), 0);
        assert_eq!(spacing_limit_nm(48.0, ConductorCondition::B1), 100_000);
        assert_eq!(spacing_limit_nm(48.0, ConductorCondition::B2), 600_000);
        assert_eq!(spacing_limit_nm(48.0, ConductorCondition::B4), 130_000);
        assert_eq!(spacing_limit_nm(325.0, ConductorCondition::B2), 2_500_000);
        assert_eq!(spacing_limit_nm(1000.0, ConductorCondition::B2), 5_000_000);
        // 0.80 mm at 500 V plus 0.00305 mm/V for the next 500 V.
        assert_eq!(spacing_limit_nm(1000.0, ConductorCondition::B4), 2_325_000);
    }

    #[test]
    fn the_bands_above_five_hundred_add_to_the_five_hundred_row() {
        assert_eq!(spacing_limit_nm(500.0, ConductorCondition::B1), 250_000);
        assert_eq!(spacing_limit_nm(501.0, ConductorCondition::B1), 252_500);
        assert_eq!(spacing_limit_nm(600.0, ConductorCondition::B2), 3_000_000);
    }
}
