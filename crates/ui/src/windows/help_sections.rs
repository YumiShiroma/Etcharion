//! The guide behind the Help window, chapter by chapter.
//!
//! `docs/help-guide.md` is the source: every claim here was checked against the
//! code in stage 0.0.813, and the labels, menu paths, numbers and status lines
//! are quoted from `crates/i18n/locales/ru/etcharion.ftl` or from the `format!`
//! that prints them. A topic is a list of named sections; a section carries a
//! body, optional numbered steps, an optional "how to know it worked" line,
//! definitions of the terms it introduces and at most one clip.
//!
//! The table is data, so the window draws it, the search indexes it and the
//! tests check it without a shell, a window or a GPU. Keys follow one shape:
//! `help-<topic>-<section>-title`, `-body`, `-body-2`, `-step-1`, `-check`,
//! `-term-1` and `-term-1-def`.

use crate::windows::help_clips::HelpClip;

/// One named part of a topic page.
pub(crate) struct Section {
    /// Heading, `help-<topic>-<section>-title`.
    pub(crate) title: &'static str,
    /// One or two body paragraphs, `-body` and `-body-2`.
    pub(crate) body: &'static [&'static str],
    /// Numbered steps, `-step-1` upwards.
    pub(crate) steps: &'static [&'static str],
    /// The "how to know it worked" line, `-check`.
    pub(crate) check: Option<&'static str>,
    /// Terms introduced here, as (word, definition).
    pub(crate) terms: &'static [(&'static str, &'static str)],
    /// The clip shown at the end of this section.
    pub(crate) clip: Option<HelpClip>,
}

/// Builds one section; the arguments are the four lists and the clip.
const fn s(
    title: &'static str,
    body: &'static [&'static str],
    steps: &'static [&'static str],
    check: Option<&'static str>,
    terms: &'static [(&'static str, &'static str)],
    clip: Option<HelpClip>,
) -> Section {
    Section {
        title,
        body,
        steps,
        check,
        terms,
        clip,
    }
}

/// The chapter "first steps": install, language, project or import, first look.
const START: &[Section] = &[
    s(
        "help-start-install-title",
        &["help-start-install-body"],
        &["help-start-install-step-1", "help-start-install-step-2"],
        None,
        &[],
        None,
    ),
    s(
        "help-start-language-title",
        &["help-start-language-body", "help-start-language-body-2"],
        &[],
        None,
        &[],
        None,
    ),
    s(
        "help-start-project-title",
        &["help-start-project-body"],
        &[
            "help-start-1",
            "help-start-project-step-1",
            "help-start-project-step-2",
        ],
        Some("help-start-project-check"),
        &[
            ("help-start-project-term-1", "help-start-project-term-1-def"),
            ("help-start-project-term-2", "help-start-project-term-2-def"),
        ],
        None,
    ),
    s(
        "help-start-scene-title",
        &["help-start-2"],
        &["help-start-3", "help-start-4"],
        None,
        &[],
        None,
    ),
];

/// The chapter "viewing": the shell, motion, the camera readout, units, datum, 3D.
const WINDOW: &[Section] = &[
    s(
        "help-window-shell-title",
        &["help-window-shell-body"],
        &[
            "help-window-1",
            "help-window-2",
            "help-window-3",
            "help-window-4",
        ],
        None,
        &[],
        None,
    ),
    s(
        "help-window-move-title",
        &["help-window-move-body"],
        &[
            "help-window-move-step-1",
            "help-window-move-step-2",
            "help-window-move-step-3",
        ],
        None,
        &[("help-window-move-term-1", "help-window-move-term-1-def")],
        Some(HelpClip::Zoom),
    ),
    s(
        "help-window-hud-title",
        &["help-window-hud-body"],
        &["help-window-hud-step-1"],
        None,
        &[("help-window-hud-term-1", "help-window-hud-term-1-def")],
        None,
    ),
    s(
        "help-window-units-title",
        &["help-window-units-body"],
        &["help-window-units-step-1"],
        None,
        &[("help-window-units-term-1", "help-window-units-term-1-def")],
        None,
    ),
    s(
        "help-window-datum-title",
        &["help-window-datum-body"],
        &["help-window-datum-step-1", "help-window-datum-step-2"],
        Some("help-window-check"),
        &[
            ("help-window-datum-term-1", "help-window-datum-term-1-def"),
            ("help-window-check-term-1", "help-window-check-term-1-def"),
        ],
        None,
    ),
    s(
        "help-window-three-d-title",
        &["help-window-three-d-body"],
        &[],
        None,
        &[],
        None,
    ),
];

/// The chapter "layers": rows, painting order, stackup, the parts overlay, the filter.
const CAM: &[Section] = &[
    s(
        "help-cam-rows-title",
        &["help-cam-rows-body"],
        &[
            "help-cam-1",
            "help-cam-2",
            "help-cam-rows-step-1",
            "help-cam-rows-step-2",
        ],
        None,
        &[],
        Some(HelpClip::Layers),
    ),
    s(
        "help-cam-order-title",
        &["help-cam-order-body"],
        &[],
        None,
        &[],
        None,
    ),
    s(
        "help-cam-stack-title",
        &["help-cam-stack-body"],
        &[],
        None,
        &[("help-cam-stack-term-1", "help-cam-stack-term-1-def")],
        None,
    ),
    s(
        "help-cam-overlay-title",
        &["help-cam-overlay-body"],
        &["help-cam-overlay-step-1"],
        None,
        &[],
        None,
    ),
    s(
        "help-cam-filter-title",
        &["help-cam-filter-body"],
        &["help-cam-3", "help-cam-4"],
        Some("help-cam-check"),
        &[],
        None,
    ),
];

/// The chapters "selection and info" and "measure".
const SELECT: &[Section] = &[
    s(
        "help-select-pick-title",
        &["help-select-pick-body"],
        &[
            "help-select-pick-step-1",
            "help-select-pick-step-2",
            "help-select-pick-step-3",
        ],
        None,
        &[],
        Some(HelpClip::Select),
    ),
    s(
        "help-select-info-title",
        &["help-select-info-body"],
        &["help-select-info-step-1"],
        Some("help-select-check"),
        &[],
        None,
    ),
    s(
        "help-select-terms-title",
        &["help-select-terms-body", "help-select-terms-body-2"],
        &[],
        None,
        &[
            ("help-select-terms-term-1", "help-select-terms-term-1-def"),
            ("help-select-terms-term-2", "help-select-terms-term-2-def"),
            ("help-select-terms-term-3", "help-select-terms-term-3-def"),
            ("help-select-terms-term-4", "help-select-terms-term-4-def"),
        ],
        None,
    ),
    s(
        "help-select-measure-title",
        &["help-select-measure-body"],
        &[
            "help-select-measure-step-1",
            "help-select-measure-step-2",
            "help-select-measure-step-3",
            "help-select-measure-step-4",
        ],
        Some("help-select-measure-check"),
        &[],
        Some(HelpClip::Measure),
    ),
];

/// The chapters "editing", "drawing and trim" and "parts".
const EDIT: &[Section] = &[
    s(
        "help-edit-rule-title",
        &["help-edit-rule-body"],
        &["help-edit-1", "help-edit-rule-step-1"],
        None,
        &[],
        None,
    ),
    s(
        "help-edit-transform-title",
        &["help-edit-transform-body"],
        &[
            "help-edit-transform-step-1",
            "help-edit-transform-step-2",
            "help-edit-transform-step-3",
            "help-edit-transform-step-4",
            "help-edit-transform-step-5",
        ],
        None,
        &[],
        Some(HelpClip::Move),
    ),
    s(
        "help-edit-repair-title",
        &["help-edit-repair-body"],
        &["help-edit-2", "help-edit-3", "help-edit-4", "help-edit-5"],
        Some("help-edit-check"),
        &[],
        None,
    ),
    s(
        "help-edit-draw-title",
        &["help-edit-draw-body"],
        &[
            "help-edit-draw-step-1",
            "help-edit-draw-step-2",
            "help-edit-draw-step-3",
            "help-edit-draw-step-4",
            "help-edit-draw-step-5",
            "help-edit-draw-step-6",
            "help-edit-draw-step-7",
        ],
        None,
        &[
            ("help-edit-draw-term-1", "help-edit-draw-term-1-def"),
            ("help-edit-draw-term-2", "help-edit-draw-term-2-def"),
        ],
        Some(HelpClip::Trace),
    ),
    s(
        "help-edit-trim-title",
        &["help-edit-trim-body"],
        &[
            "help-edit-trim-step-1",
            "help-edit-trim-step-2",
            "help-edit-trim-step-3",
        ],
        None,
        &[],
        Some(HelpClip::Trim),
    ),
    s(
        "help-edit-parts-title",
        &["help-edit-parts-body"],
        &[
            "help-edit-parts-step-1",
            "help-edit-parts-step-2",
            "help-edit-parts-step-3",
            "help-edit-parts-step-4",
            "help-edit-parts-step-5",
            "help-edit-parts-step-6",
        ],
        Some("help-edit-parts-check"),
        &[("help-edit-parts-term-1", "help-edit-parts-term-1-def")],
        Some(HelpClip::QuickPart),
    ),
];

/// The chapter "apertures and the library".
const APERTURES: &[Section] = &[
    s(
        "help-apertures-editor-title",
        &["help-apertures-editor-body"],
        &[
            "help-apertures-1",
            "help-apertures-editor-step-1",
            "help-apertures-editor-step-2",
        ],
        None,
        &[],
        Some(HelpClip::Aperture),
    ),
    s(
        "help-apertures-library-title",
        &["help-apertures-library-body"],
        &["help-apertures-2", "help-apertures-library-step-1"],
        None,
        &[],
        None,
    ),
    s(
        "help-apertures-import-title",
        &["help-apertures-import-body"],
        &["help-apertures-3", "help-apertures-4"],
        None,
        &[],
        None,
    ),
    s(
        "help-apertures-apply-title",
        &["help-apertures-apply-body"],
        &["help-apertures-apply-step-1"],
        Some("help-apertures-check"),
        &[],
        None,
    ),
];

/// The chapter "panelisation".
const PANEL: &[Section] = &[
    s(
        "help-panel-array-title",
        &["help-panel-array-body"],
        &["help-panel-array-step-1", "help-panel-array-step-2"],
        None,
        &[],
        None,
    ),
    s(
        "help-panel-features-title",
        &["help-panel-features-body"],
        &["help-panel-features-step-1", "help-panel-features-step-2"],
        None,
        &[],
        Some(HelpClip::Panel),
    ),
    s(
        "help-panel-fiducials-title",
        &["help-panel-fiducials-body"],
        &["help-panel-fiducials-step-1", "help-panel-fiducials-step-2"],
        None,
        &[],
        None,
    ),
    s(
        "help-panel-build-title",
        &["help-panel-build-body", "help-panel-build-body-2"],
        &["help-panel-build-step-1", "help-panel-build-step-2"],
        Some("help-panel-check"),
        &[
            ("help-panel-build-term-1", "help-panel-build-term-1-def"),
            ("help-panel-term-2", "help-panel-term-2-def"),
            ("help-panel-term-3", "help-panel-term-3-def"),
            ("help-panel-term-4", "help-panel-term-4-def"),
        ],
        None,
    ),
    s(
        "help-panel-tabs-title",
        &["help-panel-tabs-body"],
        &["help-panel-tabs-step-1"],
        None,
        &[],
        None,
    ),
];

/// The chapter "stencil".
const STENCIL: &[Section] = &[
    s(
        "help-stencil-generate-title",
        &["help-stencil-generate-body"],
        &[
            "help-stencil-1",
            "help-stencil-2",
            "help-stencil-generate-step-1",
        ],
        None,
        &[],
        Some(HelpClip::StencilPaste),
    ),
    s(
        "help-stencil-edit-title",
        &["help-stencil-edit-body"],
        &["help-stencil-3", "help-stencil-4"],
        None,
        &[],
        Some(HelpClip::StencilAperture),
    ),
    s(
        "help-stencil-recipes-title",
        &["help-stencil-recipes-body"],
        &["help-stencil-5"],
        Some("help-stencil-check"),
        &[],
        None,
    ),
    s(
        "help-stencil-job-title",
        &["help-stencil-job-body", "help-stencil-job-body-2"],
        &[
            "help-stencil-job-step-1",
            "help-stencil-job-step-2",
            "help-stencil-job-step-3",
        ],
        None,
        &[],
        None,
    ),
];

/// The chapter "DFM".
const DFM: &[Section] = &[
    s(
        "help-dfm-profile-title",
        &["help-dfm-profile-body", "help-dfm-profile-body-2"],
        &["help-dfm-1", "help-dfm-profile-step-1"],
        None,
        &[("help-dfm-profile-term-1", "help-dfm-profile-term-1-def")],
        Some(HelpClip::DfmFilter),
    ),
    s(
        "help-dfm-run-title",
        &["help-dfm-run-body"],
        &[
            "help-dfm-run-step-1",
            "help-dfm-2",
            "help-dfm-run-step-2",
            "help-dfm-run-step-3",
            "help-dfm-3",
            "help-dfm-4",
        ],
        Some("help-dfm-check"),
        &[],
        Some(HelpClip::Dfm),
    ),
];

/// The chapter "reports".
const REPORTS: &[Section] = &[
    s(
        "help-reports-tabs-title",
        &["help-reports-tabs-body"],
        &["help-reports-1", "help-reports-2"],
        None,
        &[],
        None,
    ),
    s(
        "help-reports-save-title",
        &["help-reports-save-body"],
        &["help-reports-save-step-1"],
        None,
        &[],
        None,
    ),
    s(
        "help-reports-test-points-title",
        &["help-reports-test-points-body"],
        &[],
        Some("help-reports-check"),
        &[],
        None,
    ),
];

/// The chapter "export".
const FILES: &[Section] = &[
    s(
        "help-files-export-title",
        &["help-files-export-body"],
        &[
            "help-files-export-step-1",
            "help-files-export-step-2",
            "help-files-export-step-3",
            "help-files-export-step-4",
        ],
        None,
        &[],
        Some(HelpClip::Export),
    ),
    s(
        "help-files-save-title",
        &["help-files-save-body"],
        &["help-files-1"],
        None,
        &[],
        None,
    ),
    s(
        "help-files-print-title",
        &["help-files-print-body"],
        &["help-files-4"],
        None,
        &[],
        None,
    ),
    s(
        "help-files-film-title",
        &["help-files-film-body"],
        &[],
        None,
        &[],
        None,
    ),
    s(
        "help-files-coordinates-title",
        &["help-files-coordinates-body"],
        &[],
        Some("help-files-check"),
        &[],
        None,
    ),
];

/// The page for the space origin, the other origins and snapping.
const ORIGINS: &[Section] = &[
    s(
        "help-origins-space-title",
        &["help-origins-space-body"],
        &["help-origins-1", "help-origins-2", "help-origins-3"],
        None,
        &[],
        Some(HelpClip::DatumStencil),
    ),
    s(
        "help-origins-snap-title",
        &["help-origins-snap-body"],
        &["help-origins-4"],
        None,
        &[("help-origins-snap-term-1", "help-origins-snap-term-1-def")],
        None,
    ),
];

/// The chapters "keys" and "settings" share one topic each.
const PREFERENCES: &[Section] = &[
    s(
        "help-preferences-open-title",
        &["help-preferences-open-body"],
        &["help-preferences-1", "help-preferences-open-step-1"],
        None,
        &[],
        Some(HelpClip::RibbonDrag),
    ),
    s(
        "help-preferences-saved-title",
        &[
            "help-preferences-saved-body",
            "help-preferences-saved-body-2",
        ],
        &[
            "help-preferences-2",
            "help-preferences-saved-step-1",
            "help-preferences-saved-step-2",
        ],
        Some("help-preferences-check"),
        &[],
        Some(HelpClip::PreferencesApply),
    ),
];

/// The chapter "keys": the generated reference and the main bindings.
const KEYS: &[Section] = &[
    s(
        "help-keys-reference-title",
        &["help-keys-reference-body"],
        &["help-keys-1", "help-keys-2", "help-keys-3", "help-keys-4"],
        None,
        &[],
        None,
    ),
    s(
        "help-keys-table-title",
        &["help-keys-table-body"],
        &[],
        None,
        &[
            ("help-keys-term-1", "help-keys-term-1-def"),
            ("help-keys-term-2", "help-keys-term-2-def"),
            ("help-keys-term-3", "help-keys-term-3-def"),
            ("help-keys-term-4", "help-keys-term-4-def"),
            ("help-keys-term-5", "help-keys-term-5-def"),
            ("help-keys-term-6", "help-keys-term-6-def"),
            ("help-keys-term-7", "help-keys-term-7-def"),
            ("help-keys-term-8", "help-keys-term-8-def"),
            ("help-keys-term-9", "help-keys-term-9-def"),
            ("help-keys-term-10", "help-keys-term-10-def"),
            ("help-keys-term-11", "help-keys-term-11-def"),
            ("help-keys-term-12", "help-keys-term-12-def"),
            ("help-keys-term-13", "help-keys-term-13-def"),
            ("help-keys-term-14", "help-keys-term-14-def"),
            ("help-keys-term-15", "help-keys-term-15-def"),
        ],
        None,
    ),
];

/// The known gaps this build carries.
const LIMITS: &[Section] = &[
    s(
        "help-limits-gaps-title",
        &["help-limits-gaps-body"],
        &[
            "help-limits-1",
            "help-limits-2",
            "help-limits-3",
            "help-limits-4",
        ],
        None,
        &[],
        None,
    ),
    s(
        "help-limits-help-title",
        &["help-limits-help-body"],
        &[],
        None,
        &[],
        None,
    ),
];

/// The chapter "if something went wrong".
const TROUBLE: &[Section] = &[
    s(
        "help-trouble-symptoms-title",
        &["help-trouble-symptoms-body"],
        &[],
        None,
        &[
            ("help-trouble-term-1", "help-trouble-term-1-def"),
            ("help-trouble-term-2", "help-trouble-term-2-def"),
            ("help-trouble-term-3", "help-trouble-term-3-def"),
            ("help-trouble-term-4", "help-trouble-term-4-def"),
            ("help-trouble-term-5", "help-trouble-term-5-def"),
            ("help-trouble-term-6", "help-trouble-term-6-def"),
            ("help-trouble-term-7", "help-trouble-term-7-def"),
            ("help-trouble-term-8", "help-trouble-term-8-def"),
            ("help-trouble-term-9", "help-trouble-term-9-def"),
            ("help-trouble-term-10", "help-trouble-term-10-def"),
            ("help-trouble-term-11", "help-trouble-term-11-def"),
        ],
        None,
    ),
    s(
        "help-trouble-status-title",
        &["help-trouble-status-body", "help-trouble-status-body-2"],
        &[],
        None,
        &[],
        None,
    ),
];

/// Every section of one topic, in reading order.
pub(crate) fn sections(topic: crate::windows::help::HelpTopic) -> &'static [Section] {
    use crate::windows::help::HelpTopic;
    match topic {
        HelpTopic::Start => START,
        HelpTopic::Window => WINDOW,
        HelpTopic::Cam => CAM,
        HelpTopic::Select => SELECT,
        HelpTopic::Edit => EDIT,
        HelpTopic::Apertures => APERTURES,
        HelpTopic::Panel => PANEL,
        HelpTopic::Stencil => STENCIL,
        HelpTopic::Dfm => DFM,
        HelpTopic::Reports => REPORTS,
        HelpTopic::Files => FILES,
        HelpTopic::Origins => ORIGINS,
        HelpTopic::Prefs => PREFERENCES,
        HelpTopic::Keys => KEYS,
        HelpTopic::Limits => LIMITS,
        HelpTopic::Trouble => TROUBLE,
    }
}

/// The clip of every section, in topic and reading order.
///
/// Every [`HelpClip`] has exactly one home; the test in `help_clips/tests.rs`
/// compares this against `HelpClip::ALL`.
#[cfg(test)]
pub(crate) fn clips() -> Vec<HelpClip> {
    use crate::windows::help::HelpTopic;
    HelpTopic::ALL
        .into_iter()
        .flat_map(|topic| sections(topic).iter().filter_map(|section| section.clip))
        .collect()
}
