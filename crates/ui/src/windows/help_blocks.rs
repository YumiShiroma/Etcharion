//! The guide behind the Help window, page by page and block by block.
//!
//! `docs/help-guide.md` is the source: every claim here was checked against the
//! code, and the labels, menu paths, numbers and status lines are quoted from
//! `crates/i18n/locales/ru/etcharion.ftl` or from the `format!` that prints
//! them. A page is two to four thematic blocks, each with a lead paragraph and
//! two to five numbered steps; a block carries the clips of the gestures it
//! describes, one clip per gesture under its own step. A concept that needs a
//! single line rather than a step lives in the page's glossary as a term and
//! its meaning.
//!
//! The table is data, so the window draws it, the search indexes it and the
//! tests check it without a shell, a window or a GPU. Keys follow one shape:
//! `help-<topic>-<block>-title`, `-lead`, `-step-1`, and one pair per glossary
//! row, `-term-1` and `-term-1-def`.

use crate::windows::help_clips::HelpClip;

/// Glossary rows only a development build carries.
///
/// The camera HUD is a developer's instrument: a release build has no switch for
/// it, so the guide written for that build must not describe one either.
pub(crate) const DEV_TERMS: &[&str] = &["help-window-hud-term-1"];

/// Whether a glossary row belongs in the build the guide is drawn in.
pub(crate) fn term_in_build(term: &str) -> bool {
    crate::dev_build() || !DEV_TERMS.contains(&term)
}

/// One thematic block of a page.
pub(super) struct Block {
    /// Heading, `help-<topic>-<block>-title`.
    pub(crate) title: &'static str,
    /// The paragraph that says what the block is for.
    pub(crate) lead: &'static str,
    /// Numbered steps, `-step-1` upwards; two to five of them.
    pub(crate) steps: &'static [&'static str],
    /// The clips under this block, as (gesture, the 1-based step it shows).
    pub(crate) clips: &'static [(HelpClip, usize)],
}

/// One page: its blocks, the glossary at its foot and the closing check line.
pub(super) struct Page {
    pub(crate) blocks: &'static [Block],
    pub(crate) glossary: &'static [(&'static str, &'static str)],
    pub(crate) check: Option<&'static str>,
}

/// Builds one block; the arguments are the heading, the lead, the steps and
/// the clips that belong to them.
pub(super) const fn b(
    title: &'static str,
    lead: &'static str,
    steps: &'static [&'static str],
    clips: &'static [(HelpClip, usize)],
) -> Block {
    Block {
        title,
        lead,
        steps,
        clips,
    }
}

/// One page; the arguments are the blocks, the glossary and the check line.
pub(super) const fn p(
    blocks: &'static [Block],
    glossary: &'static [(&'static str, &'static str)],
    check: Option<&'static str>,
) -> Page {
    Page {
        blocks,
        glossary,
        check,
    }
}

/// "First steps": install, language, a project or an import, the first look.
const START: Page = p(
    &[
        b(
            "help-start-install-title",
            "help-start-install-body",
            &[
                "help-start-install-step-1",
                "help-start-install-step-2",
                "help-start-language-body",
                "help-start-language-body-2",
            ],
            &[],
        ),
        b(
            "help-start-project-title",
            "help-start-project-body",
            &[
                "help-start-project-step-1",
                "help-start-project-step-2",
                "help-start-project-step-3",
            ],
            &[(HelpClip::StartImport, 1)],
        ),
        b(
            "help-start-scene-title",
            "help-start-2",
            &["help-start-1", "help-start-3", "help-start-4"],
            &[],
        ),
    ],
    &[
        ("help-start-project-term-1", "help-start-project-term-1-def"),
        ("help-start-project-term-2", "help-start-project-term-2-def"),
    ],
    Some("help-start-project-check"),
);

/// "The window at a glance": the shell, the camera, the datum.
const WINDOW: Page = p(
    &[
        b(
            "help-window-shell-title",
            "help-window-shell-body",
            &[
                "help-window-1",
                "help-window-2",
                "help-window-3",
                "help-window-4",
            ],
            &[],
        ),
        b(
            "help-window-panels-title",
            "help-window-panels-body",
            &[
                "help-window-panels-step-1",
                "help-window-panels-step-2",
                "help-window-panels-step-3",
                "help-window-panels-step-4",
            ],
            &[(HelpClip::WindowPanels, 1)],
        ),
        b(
            "help-window-camera-title",
            "help-window-move-body",
            &[
                "help-window-move-step-1",
                "help-window-move-step-2",
                "help-window-zoom-step",
                "help-window-move-step-3",
            ],
            &[
                (HelpClip::Pan, 2),
                (HelpClip::ZoomAt, 3),
                (HelpClip::Fit, 4),
            ],
        ),
        b(
            "help-window-datum-title",
            "help-window-datum-body",
            &["help-window-datum-step-1", "help-window-datum-step-2"],
            &[],
        ),
    ],
    &[
        ("help-window-hud-term-1", "help-window-hud-term-1-def"),
        ("help-window-chip-term", "help-window-chip-term-def"),
        ("help-window-move-term-1", "help-window-move-term-1-def"),
        ("help-window-units-term-1", "help-window-units-term-1-def"),
        ("help-window-units-term-2", "help-window-units-term-2-def"),
        ("help-window-datum-term-1", "help-window-datum-term-1-def"),
        ("help-window-check-term-1", "help-window-check-term-1-def"),
    ],
    Some("help-window-check"),
);

/// "Layers and picking": rows, painting order and stack, the selection filter.
const CAM: Page = p(
    &[
        b(
            "help-cam-rows-title",
            "help-cam-rows-body",
            &[
                "help-cam-rows-step-1",
                "help-cam-rows-step-2",
                "help-cam-rows-step-3",
                "help-cam-rows-step-4",
            ],
            &[(HelpClip::LayersHide, 1), (HelpClip::LayersReorder, 3)],
        ),
        b(
            "help-cam-order-title",
            "help-cam-order-body",
            &[
                "help-cam-order-step-1",
                "help-cam-stack-body",
                "help-cam-overlay-body",
                "help-cam-overlay-step-1",
            ],
            &[],
        ),
        b(
            "help-cam-transitions-title",
            "help-cam-transitions-body",
            &["help-cam-transitions-step-1", "help-cam-transitions-step-2"],
            &[],
        ),
        b(
            "help-cam-filter-title",
            "help-cam-filter-body",
            &["help-cam-3", "help-cam-4", "help-cam-filter-step-3"],
            &[(HelpClip::SelectFilter, 1)],
        ),
    ],
    &[
        ("help-cam-stack-term-1", "help-cam-stack-term-1-def"),
        ("help-cam-overlay-term-1", "help-cam-overlay-term-1-def"),
    ],
    Some("help-cam-check"),
);

/// "Selection and measure": click and box, what is picked, measure.
const SELECT: Page = p(
    &[
        b(
            "help-select-pick-title",
            "help-select-pick-body",
            &[
                "help-select-pick-step-1",
                "help-select-pick-step-2",
                "help-select-pick-step-3",
                "help-select-pick-step-4",
            ],
            &[(HelpClip::Pick, 1), (HelpClip::Box, 2)],
        ),
        b(
            "help-select-info-title",
            "help-select-info-body",
            &["help-select-info-step-1", "help-select-info-step-2"],
            &[],
        ),
        b(
            "help-select-measure-title",
            "help-select-measure-body",
            &[
                "help-select-measure-step-1",
                "help-select-measure-step-2",
                "help-select-measure-step-3",
                "help-select-measure-step-4",
            ],
            &[(HelpClip::Measure, 3)],
        ),
    ],
    &[
        ("help-select-terms-term-1", "help-select-terms-term-1-def"),
        ("help-select-terms-term-2", "help-select-terms-term-2-def"),
        ("help-select-terms-term-3", "help-select-terms-term-3-def"),
        ("help-select-terms-term-4", "help-select-terms-term-4-def"),
    ],
    Some("help-select-measure-check"),
);

/// "Editing": tool first, transforms, drawing, parts.
const EDIT: Page = p(
    &[
        b(
            "help-edit-rule-title",
            "help-edit-rule-body",
            &[
                "help-edit-rule-step-1",
                "help-edit-1",
                "help-edit-trim-step-1",
                "help-edit-trim-step-2",
                "help-edit-trim-cut-step",
            ],
            &[(HelpClip::TrimLine, 4), (HelpClip::TrimCut, 5)],
        ),
        b(
            "help-edit-transform-title",
            "help-edit-transform-body",
            &[
                "help-edit-transform-step-1",
                "help-edit-transform-step-2",
                "help-edit-transform-step-3",
                "help-edit-transform-step-undo",
            ],
            &[(HelpClip::Move, 1)],
        ),
        b(
            "help-edit-draw-title",
            "help-edit-draw-body",
            &[
                "help-edit-draw-step-1",
                "help-edit-draw-step-2",
                "help-edit-draw-step-4",
                "help-edit-draw-place-step",
                "help-edit-draw-step-other",
            ],
            &[(HelpClip::TraceDraw, 3), (HelpClip::TracePlace, 4)],
        ),
        b(
            "help-edit-parts-title",
            "help-edit-parts-body",
            &[
                "help-edit-parts-step-1",
                "help-edit-parts-quick-apply",
                "help-edit-parts-step-2",
                "help-edit-parts-step-3",
                "help-edit-parts-step-4",
            ],
            &[(HelpClip::QuickPartPick, 1), (HelpClip::QuickPartApply, 2)],
        ),
    ],
    &[
        ("help-edit-draw-term-1", "help-edit-draw-term-1-def"),
        ("help-edit-draw-term-2", "help-edit-draw-term-2-def"),
        ("help-edit-parts-term-1", "help-edit-parts-term-1-def"),
    ],
    Some("help-edit-parts-check"),
);

/// "Apertures": the editor, the library and Gerber, applying a shape.
const APERTURES: Page = p(
    &[
        b(
            "help-apertures-editor-title",
            "help-apertures-editor-body",
            &[
                "help-apertures-1",
                "help-apertures-editor-step-1",
                "help-apertures-editor-step-2",
                "help-apertures-editor-step-3",
            ],
            &[(HelpClip::ApertureEdit, 2)],
        ),
        b(
            "help-apertures-library-title",
            "help-apertures-library-body",
            &[
                "help-apertures-library-step-1",
                "help-apertures-2",
                "help-apertures-3",
                "help-apertures-4",
            ],
            &[],
        ),
        b(
            "help-apertures-apply-title",
            "help-apertures-apply-body",
            &["help-apertures-apply-step-1", "help-apertures-apply-step-2"],
            &[(HelpClip::ApertureApply, 1)],
        ),
    ],
    &[
        ("help-select-terms-term-1", "help-select-terms-term-1-def"),
        ("help-select-terms-term-2", "help-select-terms-term-2-def"),
    ],
    Some("help-apertures-check"),
);

/// "Panelisation": the array, separation and marks, the build.
const PANEL: Page = p(
    &[
        b(
            "help-panel-array-title",
            "help-panel-array-body",
            &[
                "help-panel-array-step-1",
                "help-panel-array-step-2",
                "help-panel-inner-rails-step-1",
                "help-panel-layers-step",
            ],
            &[(HelpClip::PanelSetup, 2)],
        ),
        b(
            "help-panel-features-title",
            "help-panel-features-body",
            &[
                "help-panel-features-step-1",
                "help-panel-features-step-2",
                "help-panel-fiducials-step-1",
                "help-panel-fiducials-step-2",
            ],
            &[],
        ),
        b(
            "help-panel-build-title",
            "help-panel-build-body",
            &[
                "help-panel-build-step-1",
                "help-panel-tabs-step-1",
                "help-panel-build-step-2",
            ],
            &[(HelpClip::Panel, 1)],
        ),
    ],
    &[
        ("help-panel-build-term-1", "help-panel-build-term-1-def"),
        ("help-panel-term-2", "help-panel-term-2-def"),
        ("help-panel-term-3", "help-panel-term-3-def"),
        ("help-panel-term-4", "help-panel-term-4-def"),
    ],
    Some("help-panel-check"),
);

/// "Stencil": generating paste, editing an opening, the job.
const STENCIL: Page = p(
    &[
        b(
            "help-stencil-generate-title",
            "help-stencil-generate-body",
            &[
                "help-stencil-1",
                "help-stencil-generate-step-1",
                "help-stencil-2",
                "help-stencil-recipes-body",
            ],
            &[(HelpClip::StencilPaste, 2)],
        ),
        b(
            "help-stencil-edit-title",
            "help-stencil-edit-body",
            &[
                "help-stencil-3",
                "help-stencil-4",
                "help-stencil-edit-step-3",
                "help-stencil-edit-step-4",
            ],
            &[],
        ),
        b(
            "help-stencil-job-title",
            "help-stencil-job-body",
            &[
                "help-stencil-job-step-1",
                "help-stencil-job-step-2",
                "help-stencil-job-step-3",
                "help-stencil-job-step-4",
            ],
            &[(HelpClip::StencilAperture, 2)],
        ),
        b(
            "help-stencil-fiducial-title",
            "help-stencil-fiducial-body",
            &[
                "help-stencil-fiducial-step-1",
                "help-stencil-fiducial-step-2",
                "help-stencil-fiducial-step-3",
            ],
            &[(HelpClip::StencilFiducial, 1)],
        ),
    ],
    &[("help-stencil-recipes-term", "help-stencil-recipes-term-def")],
    Some("help-stencil-check"),
);

/// "Design-rule checks": the profile, the run, narrowing the list.
const DFM: Page = p(
    &[
        b(
            "help-dfm-profile-title",
            "help-dfm-profile-body",
            &[
                "help-dfm-profile-step-1",
                "help-dfm-profile-body-2",
                "help-dfm-profile-step-3",
            ],
            &[],
        ),
        b(
            "help-dfm-run-title",
            "help-dfm-run-body",
            &[
                "help-dfm-1",
                "help-dfm-run-step-1",
                "help-dfm-run-step-3",
                "help-dfm-4",
            ],
            &[(HelpClip::Dfm, 1)],
        ),
        b(
            "help-dfm-filter-title",
            "help-dfm-filter-lead",
            &[
                "help-dfm-run-step-2",
                "help-dfm-filter-step-1",
                "help-dfm-filter-step-2",
                "help-dfm-filter-step-3",
            ],
            &[(HelpClip::DfmFilter, 2)],
        ),
    ],
    &[("help-dfm-profile-term-1", "help-dfm-profile-term-1-def")],
    Some("help-dfm-check"),
);

/// "Reports": the tabs, CSV and test points.
const REPORTS: Page = p(
    &[
        b(
            "help-reports-tabs-title",
            "help-reports-tabs-body",
            &["help-reports-1", "help-reports-2"],
            &[(HelpClip::ReportsTabs, 1)],
        ),
        b(
            "help-reports-filter-title",
            "help-reports-filter-body",
            &[
                "help-reports-sort-step-1",
                "help-reports-sort-step-2",
                "help-reports-sort-step-3",
            ],
            &[],
        ),
        b(
            "help-reports-save-title",
            "help-reports-save-body",
            &["help-reports-save-step-1", "help-reports-test-points-body"],
            &[(HelpClip::ReportsSave, 1)],
        ),
    ],
    &[],
    Some("help-reports-check"),
);

/// "Files": export, save and print, film compensation and coordinates.
const FILES: Page = p(
    &[
        b(
            "help-files-export-title",
            "help-files-export-body",
            &[
                "help-files-export-step-1",
                "help-files-export-step-2",
                "help-files-export-step-3",
                "help-files-export-step-4",
            ],
            &[(HelpClip::Export, 1)],
        ),
        b(
            "help-files-save-title",
            "help-files-save-body",
            &[
                "help-files-1",
                "help-files-4",
                "help-files-film-body",
                "help-files-coordinates-body",
            ],
            &[(HelpClip::SaveProject, 1)],
        ),
        b(
            "help-files-import-title",
            "help-files-import-body",
            &[
                "help-files-import-step-1",
                "help-files-import-step-2",
                "help-files-import-step-3",
                "help-files-import-step-4",
            ],
            &[],
        ),
    ],
    &[],
    Some("help-files-check"),
);

/// "Origins and snapping": the space origin, the other origins, snap.
const ORIGINS: Page = p(
    &[
        b(
            "help-origins-space-title",
            "help-origins-space-body",
            &["help-origins-1", "help-origins-3", "help-origins-menu-step"],
            &[(HelpClip::DatumStencil, 1)],
        ),
        b(
            "help-origins-snap-title",
            "help-origins-snap-body",
            &["help-origins-2", "help-origins-4"],
            &[],
        ),
    ],
    &[("help-origins-snap-term-1", "help-origins-snap-term-1-def")],
    None,
);

/// "Preferences": the window and what is remembered.
const PREFERENCES: Page = p(
    &[
        b(
            "help-preferences-open-title",
            "help-preferences-open-body",
            &[
                "help-preferences-open-step-1",
                "help-preferences-1",
                "help-preferences-2",
                "help-preferences-open-step-4",
            ],
            &[(HelpClip::RibbonDrag, 1)],
        ),
        b(
            "help-preferences-saved-title",
            "help-preferences-saved-body",
            &[
                "help-preferences-saved-body-2",
                "help-preferences-saved-step-1",
                "help-preferences-saved-step-2",
            ],
            &[(HelpClip::PreferencesApply, 1)],
        ),
    ],
    &[],
    Some("help-preferences-check"),
);

/// "Keyboard": the generated reference, and the bindings as a glossary.
const KEYS: Page = p(
    &[
        b(
            "help-keys-reference-title",
            "help-keys-reference-body",
            &["help-keys-1", "help-keys-2", "help-keys-3", "help-keys-4"],
            &[(HelpClip::ShortcutsOpen, 1)],
        ),
        b(
            "help-keys-table-title",
            "help-keys-table-body",
            &[
                "help-keys-table-step-1",
                "help-keys-table-step-2",
                "help-keys-table-step-3",
            ],
            &[],
        ),
    ],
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
);

/// "What this build does not do": the gaps, and where to go next.
const LIMITS: Page = p(
    &[
        b(
            "help-limits-gaps-title",
            "help-limits-gaps-body",
            &[
                "help-limits-1",
                "help-limits-2",
                "help-limits-3",
                "help-limits-4",
            ],
            &[(HelpClip::LimitNcMill, 1)],
        ),
        b(
            "help-limits-help-title",
            "help-limits-help-lead",
            &["help-limits-help-body", "help-limits-next-step"],
            &[],
        ),
    ],
    &[],
    None,
);

/// "If something went wrong": symptoms and the status line.
const TROUBLE: Page = p(
    &[
        b(
            "help-trouble-symptoms-title",
            "help-trouble-symptoms-body",
            &[
                "help-trouble-symptoms-step-1",
                "help-trouble-symptoms-step-2",
                "help-trouble-symptoms-step-3",
            ],
            &[(HelpClip::HiddenLayer, 2)],
        ),
        b(
            "help-trouble-status-title",
            "help-trouble-status-body",
            &["help-trouble-status-step-1", "help-trouble-status-step-2"],
            &[],
        ),
        b(
            "help-trouble-report-title",
            "help-trouble-report-body",
            &[
                "help-trouble-report-step-1",
                "help-trouble-report-step-2",
                "help-trouble-report-step-3",
            ],
            &[(HelpClip::ReportProblem, 1)],
        ),
    ],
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
);

/// The page of one topic, in reading order.
pub(crate) fn page(topic: crate::windows::help::HelpTopic) -> &'static Page {
    use crate::windows::help::HelpTopic;
    match topic {
        HelpTopic::Start => &START,
        HelpTopic::Window => &WINDOW,
        HelpTopic::Cam => &CAM,
        HelpTopic::Select => &SELECT,
        HelpTopic::Edit => &EDIT,
        HelpTopic::Apertures => &APERTURES,
        HelpTopic::Panel => &PANEL,
        HelpTopic::Stencil => &STENCIL,
        HelpTopic::Dfm => &DFM,
        HelpTopic::Reports => &REPORTS,
        HelpTopic::Files => &FILES,
        HelpTopic::Origins => &ORIGINS,
        HelpTopic::Prefs => &PREFERENCES,
        HelpTopic::Keys => &KEYS,
        HelpTopic::Limits => &LIMITS,
        HelpTopic::Trouble => &TROUBLE,
        HelpTopic::RefMenuFile => &super::help_reference::REF_MENU_FILE,
        HelpTopic::RefMenuTools => &super::help_reference::REF_MENU_TOOLS,
        HelpTopic::RefMenuView => &super::help_reference::REF_MENU_VIEW,
        HelpTopic::RefMenuHelp => &super::help_reference::REF_MENU_HELP,
        HelpTopic::RefRibbonFile => &super::help_reference::REF_RIBBON_FILE,
        HelpTopic::RefRibbonDraw => &super::help_reference::REF_RIBBON_DRAW,
        HelpTopic::RefRibbonDfm => &super::help_reference::REF_RIBBON_DFM,
        HelpTopic::RefRibbonModes => &super::help_reference::REF_RIBBON_MODES,
        HelpTopic::RefScreenShell => &super::help_reference::REF_SCREEN_SHELL,
        HelpTopic::RefScreenCam => &super::help_reference::REF_SCREEN_CAM,
        HelpTopic::RefScreenDfm => &super::help_reference::REF_SCREEN_DFM,
        HelpTopic::RefScreenPanel => &super::help_reference::REF_SCREEN_PANEL,
        HelpTopic::RefScreenStencil => &super::help_reference::REF_SCREEN_STENCIL,
        HelpTopic::RefScreenDock => &super::help_reference::REF_SCREEN_DOCK,
        HelpTopic::RefScreenDockOther => &super::help_reference::REF_SCREEN_DOCK_OTHER,
        HelpTopic::RefScreenCards => &super::help_reference::REF_SCREEN_CARDS,
        HelpTopic::RefWinOpenSave => &super::help_reference::REF_WIN_OPEN_SAVE,
        HelpTopic::RefWinImport => &super::help_reference::REF_WIN_IMPORT,
        HelpTopic::RefWinExport => &super::help_reference::REF_WIN_EXPORT,
        HelpTopic::RefWinPrint => &super::help_reference::REF_WIN_PRINT,
        HelpTopic::RefWinReports => &super::help_reference::REF_WIN_REPORTS,
        HelpTopic::RefWinProblem => &super::help_reference::REF_WIN_PROBLEM,
        HelpTopic::RefWinDfm => &super::help_reference::REF_WIN_DFM,
        HelpTopic::RefWinFilm => &super::help_reference::REF_WIN_FILM,
        HelpTopic::RefWinApp => &super::help_reference::REF_WIN_APP,
        HelpTopic::RefWinSelect => &super::help_reference::REF_WIN_SELECT,
        HelpTopic::RefWinRepair => &super::help_reference::REF_WIN_REPAIR,
        HelpTopic::RefWinApertures => &super::help_reference::REF_WIN_APERTURES,
        HelpTopic::RefWinStencil => &super::help_reference::REF_WIN_STENCIL,
        HelpTopic::RefWinDatum => &super::help_reference::REF_WIN_DATUM,
        HelpTopic::RefSettingsCards => &super::help_reference::REF_SETTINGS_CARDS,
        HelpTopic::RefSettingsEditing => &super::help_reference::REF_SETTINGS_EDITING,
        HelpTopic::RefSettingsFiles => &super::help_reference::REF_SETTINGS_FILES,
        HelpTopic::RefSettingsPerformance => &super::help_reference::REF_SETTINGS_PERFORMANCE,
        HelpTopic::RefKeysFileView => &super::help_reference::REF_KEYS_FILE_VIEW,
        HelpTopic::RefKeysToolsEdit => &super::help_reference::REF_KEYS_TOOLS_EDIT,
        HelpTopic::RefKeysWindows => &super::help_reference::REF_KEYS_WINDOWS,
    }
}

/// The clip of every block, in topic and reading order; each one has one home.
#[cfg(test)]
pub(crate) fn clips() -> Vec<HelpClip> {
    use crate::windows::help::HelpTopic;
    HelpTopic::ALL
        .into_iter()
        .flat_map(|topic| page(topic).blocks.iter().flat_map(|block| block.clips))
        .map(|(clip, _)| *clip)
        .collect()
}
