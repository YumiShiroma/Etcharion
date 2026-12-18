//! Editing, output and program window reference pages.
//!
//! Kept beside `help_blocks` so the guide data stays under the file limit.

use crate::windows::help_blocks::{Page, b, p};

/// Full reference page: Open, Save and Unsaved windows.
pub(crate) const REF_WIN_OPEN_SAVE: Page = p(
    &[
        b(
            "help-ref-win-open-save-browser-title",
            "help-ref-win-open-save-browser-lead",
            &[
                "help-ref-win-open-save-browser-step-1",
                "help-ref-win-open-save-browser-step-2",
                "help-ref-win-open-save-browser-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-open-save-save-title",
            "help-ref-win-open-save-save-lead",
            &[
                "help-ref-win-open-save-save-step-1",
                "help-ref-win-open-save-save-step-2",
                "help-ref-win-open-save-save-step-3",
                "help-ref-win-open-save-save-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Import window.
pub(crate) const REF_WIN_IMPORT: Page = p(
    &[
        b(
            "help-ref-win-import-type-title",
            "help-ref-win-import-type-lead",
            &[
                "help-ref-win-import-type-step-1",
                "help-ref-win-import-type-step-2",
                "help-ref-win-import-type-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-import-source-title",
            "help-ref-win-import-source-lead",
            &[
                "help-ref-win-import-source-step-1",
                "help-ref-win-import-source-step-2",
                "help-ref-win-import-source-step-3",
                "help-ref-win-import-source-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Export and folder picker.
pub(crate) const REF_WIN_EXPORT: Page = p(
    &[
        b(
            "help-ref-win-export-formats-title",
            "help-ref-win-export-formats-lead",
            &[
                "help-ref-win-export-formats-step-1",
                "help-ref-win-export-formats-step-2",
                "help-ref-win-export-formats-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-export-destination-title",
            "help-ref-win-export-destination-lead",
            &[
                "help-ref-win-export-destination-step-1",
                "help-ref-win-export-destination-step-2",
                "help-ref-win-export-destination-step-3",
                "help-ref-win-export-destination-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Print dialog.
pub(crate) const REF_WIN_PRINT: Page = p(
    &[
        b(
            "help-ref-win-print-sheet-title",
            "help-ref-win-print-sheet-lead",
            &[
                "help-ref-win-print-sheet-step-1",
                "help-ref-win-print-sheet-step-2",
                "help-ref-win-print-sheet-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-print-output-title",
            "help-ref-win-print-output-lead",
            &[
                "help-ref-win-print-output-step-1",
                "help-ref-win-print-output-step-2",
                "help-ref-win-print-output-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Reports, preview and save.
pub(crate) const REF_WIN_REPORTS: Page = p(
    &[
        b(
            "help-ref-win-reports-window-title",
            "help-ref-win-reports-window-lead",
            &[
                "help-ref-win-reports-window-step-1",
                "help-ref-win-reports-window-step-2",
                "help-ref-win-reports-window-step-3",
                "help-ref-win-reports-window-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-reports-output-title",
            "help-ref-win-reports-output-lead",
            &[
                "help-ref-win-reports-output-step-1",
                "help-ref-win-reports-output-step-2",
                "help-ref-win-reports-output-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Report a problem and Stackup preview.
pub(crate) const REF_WIN_PROBLEM: Page = p(
    &[
        b(
            "help-ref-win-problem-report-title",
            "help-ref-win-problem-report-lead",
            &[
                "help-ref-win-problem-report-step-1",
                "help-ref-win-problem-report-step-2",
                "help-ref-win-problem-report-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-problem-stackup-title",
            "help-ref-win-problem-stackup-lead",
            &[
                "help-ref-win-problem-stackup-step-1",
                "help-ref-win-problem-stackup-step-2",
                "help-ref-win-problem-stackup-step-3",
                "help-ref-win-problem-stackup-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: DFM profile, template, netlist and check windows.
pub(crate) const REF_WIN_DFM: Page = p(
    &[
        b(
            "help-ref-win-dfm-profile-title",
            "help-ref-win-dfm-profile-lead",
            &[
                "help-ref-win-dfm-profile-step-1",
                "help-ref-win-dfm-profile-step-2",
                "help-ref-win-dfm-profile-step-3",
                "help-ref-win-dfm-profile-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-dfm-check-title",
            "help-ref-win-dfm-check-lead",
            &[
                "help-ref-win-dfm-check-step-1",
                "help-ref-win-dfm-check-step-2",
                "help-ref-win-dfm-check-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Film compensation and Workspaces.
pub(crate) const REF_WIN_FILM: Page = p(
    &[
        b(
            "help-ref-win-film-window-title",
            "help-ref-win-film-window-lead",
            &[
                "help-ref-win-film-window-step-1",
                "help-ref-win-film-window-step-2",
                "help-ref-win-film-window-step-3",
                "help-ref-win-film-window-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-workspaces-window-title",
            "help-ref-win-workspaces-window-lead",
            &[
                "help-ref-win-workspaces-window-step-1",
                "help-ref-win-workspaces-window-step-2",
                "help-ref-win-workspaces-window-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Help, Shortcuts, About and GPU recovery.
pub(crate) const REF_WIN_APP: Page = p(
    &[
        b(
            "help-ref-win-app-help-title",
            "help-ref-win-app-help-lead",
            &[
                "help-ref-win-app-help-step-1",
                "help-ref-win-app-help-step-2",
                "help-ref-win-app-help-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-win-app-about-title",
            "help-ref-win-app-about-lead",
            &[
                "help-ref-win-app-about-step-1",
                "help-ref-win-app-about-step-2",
                "help-ref-win-app-about-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Quick part, New footprint, Add text and Align.
pub(crate) const REF_WIN_SELECT: Page = p(
    &[
        b(
            "help-ref-win-select-part-title",
            "help-ref-win-select-part-lead",
            &[
                "help-ref-win-select-part-step-1",
                "help-ref-win-select-part-step-2",
                "help-ref-win-select-part-step-3",
                "help-ref-win-select-part-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-select-text-title",
            "help-ref-win-select-text-lead",
            &[
                "help-ref-win-select-text-step-1",
                "help-ref-win-select-text-step-2",
                "help-ref-win-select-text-step-3",
                "help-ref-win-select-text-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Oversize, Cut, Connect, Net and Via windows.
pub(crate) const REF_WIN_REPAIR: Page = p(
    &[
        b(
            "help-ref-win-repair-cut-title",
            "help-ref-win-repair-cut-lead",
            &[
                "help-ref-win-repair-cut-step-1",
                "help-ref-win-repair-cut-step-2",
                "help-ref-win-repair-cut-step-3",
                "help-ref-win-repair-cut-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-repair-net-title",
            "help-ref-win-repair-net-lead",
            &[
                "help-ref-win-repair-net-step-1",
                "help-ref-win-repair-net-step-2",
                "help-ref-win-repair-net-step-3",
                "help-ref-win-repair-net-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Aperture editor, library, Gerber import and recognition.
pub(crate) const REF_WIN_APERTURES: Page = p(
    &[
        b(
            "help-ref-win-apertures-editor-title",
            "help-ref-win-apertures-editor-lead",
            &[
                "help-ref-win-apertures-editor-step-1",
                "help-ref-win-apertures-editor-step-2",
                "help-ref-win-apertures-editor-step-3",
                "help-ref-win-apertures-editor-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-apertures-library-title",
            "help-ref-win-apertures-library-lead",
            &[
                "help-ref-win-apertures-library-step-1",
                "help-ref-win-apertures-library-step-2",
                "help-ref-win-apertures-library-step-3",
                "help-ref-win-apertures-library-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Stencil aperture, frames and Parts.
pub(crate) const REF_WIN_STENCIL: Page = p(
    &[
        b(
            "help-ref-win-stencil-aperture-title",
            "help-ref-win-stencil-aperture-lead",
            &[
                "help-ref-win-stencil-aperture-step-1",
                "help-ref-win-stencil-aperture-step-2",
                "help-ref-win-stencil-aperture-step-3",
                "help-ref-win-stencil-aperture-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-stencil-frames-title",
            "help-ref-win-stencil-frames-lead",
            &[
                "help-ref-win-stencil-frames-step-1",
                "help-ref-win-stencil-frames-step-2",
                "help-ref-win-stencil-frames-step-3",
                "help-ref-win-stencil-frames-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Datum origin and Measure.
pub(crate) const REF_WIN_DATUM: Page = p(
    &[
        b(
            "help-ref-win-datum-dialog-title",
            "help-ref-win-datum-dialog-lead",
            &[
                "help-ref-win-datum-dialog-step-1",
                "help-ref-win-datum-dialog-step-2",
                "help-ref-win-datum-dialog-step-3",
                "help-ref-win-datum-dialog-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-win-datum-measure-title",
            "help-ref-win-datum-measure-lead",
            &[
                "help-ref-win-datum-measure-step-1",
                "help-ref-win-datum-measure-step-2",
                "help-ref-win-datum-measure-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);
