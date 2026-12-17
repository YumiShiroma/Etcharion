use crate::*;

pub(super) fn quiet_label(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    key: &str,
) {
    ui.label(
        egui::RichText::new(localizer.tr(key))
            .size(10.5)
            .color(quiet),
    );
}

pub(crate) fn units_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut ExportUnits,
) {
    quiet_label(ui, localizer, quiet, "export-units");
    ui.selectable_value(value, ExportUnits::Mm, localizer.tr("unit-mm"));
    ui.selectable_value(value, ExportUnits::Mil, localizer.tr("unit-mil"));
}

pub(crate) fn precision_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut GerberPrecision,
) {
    quiet_label(ui, localizer, quiet, "export-precision");
    ui.selectable_value(
        value,
        GerberPrecision::Four,
        localizer.tr("export-precision-4-4"),
    );
    ui.selectable_value(
        value,
        GerberPrecision::Five,
        localizer.tr("export-precision-4-5"),
    );
    ui.selectable_value(
        value,
        GerberPrecision::Six,
        localizer.tr("export-precision-4-6"),
    );
}

pub(crate) fn names_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut GerberNames,
) {
    quiet_label(ui, localizer, quiet, "export-names");
    ui.selectable_value(value, GerberNames::AsIs, localizer.tr("export-names-as-is"));
    ui.selectable_value(
        value,
        GerberNames::Protel,
        localizer.tr("export-names-protel"),
    );
    ui.selectable_value(
        value,
        GerberNames::Kicad,
        localizer.tr("export-names-kicad"),
    );
}

pub(super) fn zeros_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut DrillZeros,
) {
    quiet_label(ui, localizer, quiet, "export-zeros");
    ui.selectable_value(
        value,
        DrillZeros::Decimal,
        localizer.tr("export-zeros-decimal"),
    );
    ui.selectable_value(
        value,
        DrillZeros::Leading,
        localizer.tr("export-zeros-leading"),
    );
    ui.selectable_value(
        value,
        DrillZeros::Trailing,
        localizer.tr("export-zeros-trailing"),
    );
}

pub(super) fn format_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut DrillFormat,
) {
    quiet_label(ui, localizer, quiet, "export-drill-format");
    ui.selectable_value(
        value,
        DrillFormat::Auto,
        localizer.tr("export-drill-format-auto"),
    );
    ui.selectable_value(
        value,
        DrillFormat::TwoFour,
        localizer.tr("export-drill-format-2-4"),
    );
    ui.selectable_value(
        value,
        DrillFormat::ThreeThree,
        localizer.tr("export-drill-format-3-3"),
    );
}

pub(super) fn files_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut DrillFiles,
) {
    quiet_label(ui, localizer, quiet, "export-holes");
    ui.selectable_value(
        value,
        DrillFiles::Separate,
        localizer.tr("export-files-separate"),
    );
    ui.selectable_value(
        value,
        DrillFiles::Single,
        localizer.tr("export-files-single"),
    );
}

pub(super) fn slots_group(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    quiet: egui::Color32,
    value: &mut DrillSlots,
) {
    quiet_label(ui, localizer, quiet, "export-slots");
    ui.selectable_value(
        value,
        DrillSlots::Routed,
        localizer.tr("export-slots-routed"),
    );
    ui.selectable_value(value, DrillSlots::G85, localizer.tr("export-slots-g85"));
}
