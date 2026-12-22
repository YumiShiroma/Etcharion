//! Floating windows: palette, help, workspaces and editors.
//!
//! One file per window. They share `Shell`, but nothing else; keeping them
//! together made a thousand-line file that was edited for every dialog.

mod about;
mod align;
mod aperture_editor;
mod aperture_import;
mod aperture_library;
mod aperture_load;
mod aperture_params;
mod aperture_preview;
mod aperture_state;
mod connect;
mod cut;
mod export;
mod export_paths;
mod measure;
mod net;
mod print;
mod profile;
mod quick;
mod recipe_editor;
mod recognition;
mod recovery;
mod report;
mod reports;
mod reports_sort;
mod save;
mod stencil_aperture;
mod stencil_aperture_source;
mod stencil_opening;
mod stencil_pads;
mod stencil_paste;
mod stencil_shape;
mod stencil_widgets;
mod symbol_editor;
mod text;
mod unlock;
mod via;
pub(crate) use about::AboutUi;
pub(crate) use align::AlignUi;
pub(crate) use connect::ConnectUi;
pub(crate) use cut::TrimObjectUi;
pub(crate) use dfm::{DfmFilter, DfmUi, rule_chip, severity_buttons};
pub(crate) use export::ExportUi;
pub(crate) use export::options::{names_group, precision_group, units_group};
pub(crate) use frames::FrameUi;
pub(crate) use help::{HelpTopic, HelpUi};
pub(crate) use measure::{MeasureUi, available as measure_available};
pub(crate) use net::NetUi;
pub(crate) use print::PrintUi;
pub(crate) use profile::{
    LimitCounts, LimitRow, LimitSource, ProfileUi, level_label, limit_counts, limit_rows,
};
pub(crate) use quick::{QuickUi, next_free_reference, reference_available};
pub(crate) use recognition::RecognitionUi;
pub(crate) use report::ReportUi;
pub(crate) use reports::ReportsUi;
pub(crate) use stencil_paste::StencilPasteUi;
pub(crate) use text::TextUi;
pub(crate) use via::ViaUi;
mod oversize;
mod parts;
pub(crate) use aperture_library::shape_summary;
pub(crate) use aperture_state::ApertureState;
pub(crate) use oversize::OversizeUi;
mod datum;
mod dfm;
mod film;
mod footprint_editor;
mod frames;
mod frames_art;
mod frames_view;
mod help;
mod help_blocks;
mod help_clips;
mod help_reference;
mod help_topics;
mod help_type;
mod help_video;
mod help_view;
mod palette;
mod shortcuts;
pub(crate) mod stable_window;
mod stackup;
mod stackup_preview;
pub(crate) use stackup::StackupView;
pub(crate) use unlock::UnlockPrompt;
pub(crate) mod topic_window;
mod workspaces;

#[cfg(test)]
mod tests {
    /// The dialogs whose Apply is not a DFM waiver.
    ///
    /// They used the waiver's key because the general one was easy to miss, and
    /// now all read it through the one plain footer.
    #[test]
    fn the_four_dialogs_apply_with_the_general_key() {
        assert!(
            include_str!("widgets.rs").contains("fn plain_dialog_footer"),
            "the plain footer is the only source of the Apply key"
        );
        assert!(
            include_str!("widgets.rs").contains("\"action-apply\""),
            "the plain footer applies with the general key"
        );
        for (name, source) in [
            ("connect", include_str!("windows/connect.rs")),
            ("cut", include_str!("windows/cut.rs")),
            ("net", include_str!("windows/net.rs")),
            ("via", include_str!("windows/via.rs")),
        ] {
            assert!(
                source.contains("plain_dialog_footer"),
                "{name} uses the shared plain footer"
            );
            assert!(
                !source.contains("dfm-waive-apply"),
                "{name} is not the DFM waiver"
            );
        }
    }

    /// The two keys have to say the same thing, or the swap changes a word.
    #[test]
    fn the_general_apply_key_says_what_the_waiver_key_says() {
        for locale in etcharion_i18n::AVAILABLE {
            let localizer = etcharion_i18n::Localizer::new(locale).expect("the locale loads");
            let general = localizer.tr("action-apply");
            assert!(!general.contains('⟦'), "{locale} has the general key");
            assert_eq!(general, localizer.tr("dfm-waive-apply"), "in {locale}");
        }
    }
}
