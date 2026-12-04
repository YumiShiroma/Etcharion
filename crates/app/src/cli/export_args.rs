//! The flags `export` accepts and the options they set.

use std::path::PathBuf;

/// The formats `export --format` writes, one writer each.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    Gerber,
    Odb,
    Ipc,
    NcDrill,
    Dxf,
}

pub(crate) struct ExportSettings {
    pub(crate) path: PathBuf,
    pub(crate) output: PathBuf,
    pub(crate) format: Format,
    pub(crate) options: etcharion_ui::ExportOptions,
}

fn parse_format(value: &str) -> Option<Format> {
    match value {
        "gerber" => Some(Format::Gerber),
        "odb" | "odbpp" => Some(Format::Odb),
        "ipc2581" | "ipc" => Some(Format::Ipc),
        "ncdrill" => Some(Format::NcDrill),
        "dxf" => Some(Format::Dxf),
        _ => None,
    }
}

/// The value of a flag, advancing past it, or the exit code for a missing one.
fn next_value<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, i32> {
    let Some(value) = args.get(*index + 1) else {
        eprintln!("{flag} needs a value");
        return Err(2);
    };
    *index += 2;
    Ok(value)
}

pub(crate) fn parse_export_args(args: &[String]) -> Result<ExportSettings, i32> {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut format = String::from("gerber");
    let mut options = etcharion_ui::ExportOptions::default();
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                output = Some(PathBuf::from(next_value(args, &mut index, "-o")?));
            }
            "--format" => format = next_value(args, &mut index, "--format")?.to_owned(),
            "--units" => {
                let units = parse_units(next_value(args, &mut index, "--units")?)?;
                options.gerber_units = units;
                options.drill_units = units;
            }
            "--dxf-units" => {
                options.dxf_units = parse_units(next_value(args, &mut index, "--dxf-units")?)?;
            }
            "--gerber-names" => {
                options.gerber_names = match next_value(args, &mut index, "--gerber-names")? {
                    "as-is" | "asis" => etcharion_ui::GerberNames::AsIs,
                    "protel" => etcharion_ui::GerberNames::Protel,
                    "kicad" => etcharion_ui::GerberNames::Kicad,
                    _ => {
                        eprintln!("--gerber-names: use as-is, protel or kicad");
                        return Err(2);
                    }
                };
            }
            "--gerber-precision" => {
                options.gerber_precision = match next_value(args, &mut index, "--gerber-precision")?
                {
                    "4:4" => etcharion_ui::GerberPrecision::Four,
                    "4:5" => etcharion_ui::GerberPrecision::Five,
                    "4:6" => etcharion_ui::GerberPrecision::Six,
                    _ => {
                        eprintln!("--gerber-precision: use 4:4, 4:5 or 4:6");
                        return Err(2);
                    }
                };
            }
            "--no-x2-attributes" => {
                options.x2_attributes = false;
                index += 1;
            }
            "--drill-zeros" => {
                options.drill_zeros = match next_value(args, &mut index, "--drill-zeros")? {
                    "decimal" => etcharion_ui::DrillZeros::Decimal,
                    "leading" => etcharion_ui::DrillZeros::Leading,
                    "trailing" => etcharion_ui::DrillZeros::Trailing,
                    _ => {
                        eprintln!("--drill-zeros: use decimal, leading or trailing");
                        return Err(2);
                    }
                };
            }
            "--drill-format" => {
                options.drill_format = match next_value(args, &mut index, "--drill-format")? {
                    "auto" => etcharion_ui::DrillFormat::Auto,
                    "2:4" => etcharion_ui::DrillFormat::TwoFour,
                    "3:3" => etcharion_ui::DrillFormat::ThreeThree,
                    _ => {
                        eprintln!("--drill-format: use auto, 2:4 or 3:3");
                        return Err(2);
                    }
                };
            }
            "--drill-files" => {
                options.drill_files = match next_value(args, &mut index, "--drill-files")? {
                    "separate" => etcharion_ui::DrillFiles::Separate,
                    "single" => etcharion_ui::DrillFiles::Single,
                    _ => {
                        eprintln!("--drill-files: use separate or single");
                        return Err(2);
                    }
                };
            }
            "--drill-slots" => {
                options.drill_slots = match next_value(args, &mut index, "--drill-slots")? {
                    "routed" => etcharion_ui::DrillSlots::Routed,
                    "g85" => etcharion_ui::DrillSlots::G85,
                    _ => {
                        eprintln!("--drill-slots: use routed or g85");
                        return Err(2);
                    }
                };
            }
            other if other.starts_with("--") => {
                eprintln!("export: unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let (Some(path), Some(output)) = (path, output) else {
        eprintln!("export needs a source path and -o <dir>");
        return Err(2);
    };
    let Some(format) = parse_format(&format) else {
        eprintln!("export: unknown format `{format}`; use gerber, odb, ipc2581, ncdrill or dxf");
        return Err(2);
    };
    Ok(ExportSettings {
        path,
        output,
        format,
        options,
    })
}

fn parse_units(value: &str) -> Result<etcharion_ui::ExportUnits, i32> {
    match value {
        "mm" => Ok(etcharion_ui::ExportUnits::Mm),
        "mil" => Ok(etcharion_ui::ExportUnits::Mil),
        _ => {
            eprintln!("units: use mm or mil");
            Err(2)
        }
    }
}

#[cfg(test)]
mod export_flag_tests {
    use super::{Format, parse_export_args};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn the_export_flags_reach_the_options() {
        let settings = parse_export_args(&args(&[
            "board.etchio",
            "-o",
            "out",
            "--units",
            "mil",
            "--gerber-names",
            "protel",
            "--gerber-precision",
            "4:4",
            "--no-x2-attributes",
            "--drill-zeros",
            "leading",
            "--drill-files",
            "single",
            "--drill-format",
            "2:4",
            "--drill-slots",
            "g85",
            "--dxf-units",
            "mil",
        ]))
        .expect("the flags parse");
        assert!(matches!(settings.format, Format::Gerber));
        assert_eq!(
            settings.options.gerber_units,
            etcharion_ui::ExportUnits::Mil
        );
        assert_eq!(settings.options.drill_units, etcharion_ui::ExportUnits::Mil);
        assert_eq!(settings.options.dxf_units, etcharion_ui::ExportUnits::Mil);
        assert_eq!(
            settings.options.gerber_names,
            etcharion_ui::GerberNames::Protel
        );
        assert_eq!(
            settings.options.gerber_precision,
            etcharion_ui::GerberPrecision::Four
        );
        assert!(!settings.options.x2_attributes);
        assert_eq!(
            settings.options.drill_zeros,
            etcharion_ui::DrillZeros::Leading
        );
        assert_eq!(
            settings.options.drill_files,
            etcharion_ui::DrillFiles::Single
        );
        assert_eq!(
            settings.options.drill_format,
            etcharion_ui::DrillFormat::TwoFour
        );
        assert_eq!(settings.options.drill_slots, etcharion_ui::DrillSlots::G85);
    }

    #[test]
    fn a_wrong_unit_and_an_unknown_option_are_refused() {
        assert_eq!(
            parse_export_args(&args(&["board", "-o", "out", "--units", "inch"])).err(),
            Some(2)
        );
        assert_eq!(
            parse_export_args(&args(&["board", "-o", "out", "--nonsense"])).err(),
            Some(2)
        );
    }
}
