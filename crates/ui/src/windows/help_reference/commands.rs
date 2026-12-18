//! Menu and ribbon reference pages.
//!
//! Kept beside `help_blocks` so the guide data stays under the file limit.

use crate::windows::help_blocks::{Page, b, p};

/// Full reference page: File and Edit menus.
pub(crate) const REF_MENU_FILE: Page = p(
    &[
        b(
            "help-ref-menu-file-file-title",
            "help-ref-menu-file-file-lead",
            &[
                "help-ref-menu-file-file-step-1",
                "help-ref-menu-file-file-step-2",
                "help-ref-menu-file-file-step-3",
                "help-ref-menu-file-file-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-menu-file-edit-title",
            "help-ref-menu-file-edit-lead",
            &[
                "help-ref-menu-file-edit-step-1",
                "help-ref-menu-file-edit-step-2",
                "help-ref-menu-file-edit-step-3",
                "help-ref-menu-file-edit-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Tools menu.
pub(crate) const REF_MENU_TOOLS: Page = p(
    &[
        b(
            "help-ref-menu-tools-draw-title",
            "help-ref-menu-tools-draw-lead",
            &[
                "help-ref-menu-tools-draw-step-1",
                "help-ref-menu-tools-draw-step-2",
                "help-ref-menu-tools-draw-step-3",
                "help-ref-menu-tools-draw-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-menu-tools-window-title",
            "help-ref-menu-tools-window-lead",
            &[
                "help-ref-menu-tools-window-step-1",
                "help-ref-menu-tools-window-step-2",
                "help-ref-menu-tools-window-step-3",
                "help-ref-menu-tools-window-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: View menu.
pub(crate) const REF_MENU_VIEW: Page = p(
    &[
        b(
            "help-ref-menu-view-chrome-title",
            "help-ref-menu-view-chrome-lead",
            &[
                "help-ref-menu-view-chrome-step-1",
                "help-ref-menu-view-chrome-step-2",
                "help-ref-menu-view-chrome-step-3",
                "help-ref-menu-view-chrome-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-menu-view-marks-title",
            "help-ref-menu-view-marks-lead",
            &[
                "help-ref-menu-view-marks-step-1",
                "help-ref-menu-view-marks-step-2",
                "help-ref-menu-view-marks-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Help menu and palette.
pub(crate) const REF_MENU_HELP: Page = p(
    &[
        b(
            "help-ref-menu-help-bar-title",
            "help-ref-menu-help-bar-lead",
            &[
                "help-ref-menu-help-bar-step-1",
                "help-ref-menu-help-bar-step-2",
            ],
            &[],
        ),
        b(
            "help-ref-menu-help-palette-title",
            "help-ref-menu-help-palette-lead",
            &[
                "help-ref-menu-help-palette-step-1",
                "help-ref-menu-help-palette-step-2",
                "help-ref-menu-help-palette-step-3",
                "help-ref-menu-help-palette-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Ribbon: file, edit and view.
pub(crate) const REF_RIBBON_FILE: Page = p(
    &[
        b(
            "help-ref-ribbon-file-rows-title",
            "help-ref-ribbon-file-rows-lead",
            &[
                "help-ref-ribbon-file-rows-step-1",
                "help-ref-ribbon-file-rows-step-2",
                "help-ref-ribbon-file-rows-step-3",
                "help-ref-ribbon-file-rows-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-file-lists-title",
            "help-ref-ribbon-file-lists-lead",
            &[
                "help-ref-ribbon-file-lists-step-1",
                "help-ref-ribbon-file-lists-step-2",
                "help-ref-ribbon-file-lists-step-3",
                "help-ref-ribbon-file-lists-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Ribbon: drawing, apertures and parts.
pub(crate) const REF_RIBBON_DRAW: Page = p(
    &[
        b(
            "help-ref-ribbon-draw-place-title",
            "help-ref-ribbon-draw-place-lead",
            &[
                "help-ref-ribbon-draw-place-step-1",
                "help-ref-ribbon-draw-place-step-2",
                "help-ref-ribbon-draw-place-step-3",
                "help-ref-ribbon-draw-place-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-draw-aperture-title",
            "help-ref-ribbon-draw-aperture-lead",
            &[
                "help-ref-ribbon-draw-aperture-step-1",
                "help-ref-ribbon-draw-aperture-step-2",
                "help-ref-ribbon-draw-aperture-step-3",
                "help-ref-ribbon-draw-aperture-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Ribbon: DFM and repairs.
pub(crate) const REF_RIBBON_DFM: Page = p(
    &[
        b(
            "help-ref-ribbon-dfm-rows-title",
            "help-ref-ribbon-dfm-rows-lead",
            &[
                "help-ref-ribbon-dfm-rows-step-1",
                "help-ref-ribbon-dfm-rows-step-2",
                "help-ref-ribbon-dfm-rows-step-3",
                "help-ref-ribbon-dfm-rows-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-dfm-behaviour-title",
            "help-ref-ribbon-dfm-behaviour-lead",
            &[
                "help-ref-ribbon-dfm-behaviour-step-1",
                "help-ref-ribbon-dfm-behaviour-step-2",
                "help-ref-ribbon-dfm-behaviour-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Ribbon: Stencil, Panel and behaviour.
pub(crate) const REF_RIBBON_MODES: Page = p(
    &[
        b(
            "help-ref-ribbon-modes-stencil-title",
            "help-ref-ribbon-modes-stencil-lead",
            &[
                "help-ref-ribbon-modes-stencil-step-1",
                "help-ref-ribbon-modes-stencil-step-2",
                "help-ref-ribbon-modes-stencil-step-3",
                "help-ref-ribbon-modes-stencil-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-modes-panel-title",
            "help-ref-ribbon-modes-panel-lead",
            &[
                "help-ref-ribbon-modes-panel-step-1",
                "help-ref-ribbon-modes-panel-step-2",
                "help-ref-ribbon-modes-panel-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-modes-factory-title",
            "help-ref-ribbon-modes-factory-lead",
            &[
                "help-ref-ribbon-modes-factory-step-1",
                "help-ref-ribbon-modes-factory-step-2",
                "help-ref-ribbon-modes-factory-step-3",
                "help-ref-ribbon-modes-factory-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-ribbon-modes-behaviour-title",
            "help-ref-ribbon-modes-behaviour-lead",
            &[
                "help-ref-ribbon-modes-behaviour-step-1",
                "help-ref-ribbon-modes-behaviour-step-2",
                "help-ref-ribbon-modes-behaviour-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);
