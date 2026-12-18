//! Screen, panel and readout reference pages.
//!
//! Kept beside `help_blocks` so the guide data stays under the file limit.

use crate::windows::help_blocks::{Page, b, p};

/// Full reference page: Shell and canvas.
pub(crate) const REF_SCREEN_SHELL: Page = p(
    &[
        b(
            "help-ref-screen-shell-bars-title",
            "help-ref-screen-shell-bars-lead",
            &[
                "help-ref-screen-shell-bars-step-1",
                "help-ref-screen-shell-bars-step-2",
                "help-ref-screen-shell-bars-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-screen-shell-canvas-title",
            "help-ref-screen-shell-canvas-lead",
            &[
                "help-ref-screen-shell-canvas-step-1",
                "help-ref-screen-shell-canvas-step-2",
                "help-ref-screen-shell-canvas-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: CAM screen.
pub(crate) const REF_SCREEN_CAM: Page = p(
    &[
        b(
            "help-ref-screen-cam-left-title",
            "help-ref-screen-cam-left-lead",
            &[
                "help-ref-screen-cam-left-step-1",
                "help-ref-screen-cam-left-step-2",
                "help-ref-screen-cam-left-step-3",
                "help-ref-screen-cam-left-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-screen-cam-right-title",
            "help-ref-screen-cam-right-lead",
            &[
                "help-ref-screen-cam-right-step-1",
                "help-ref-screen-cam-right-step-2",
                "help-ref-screen-cam-right-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: DFM screen.
pub(crate) const REF_SCREEN_DFM: Page = p(
    &[
        b(
            "help-ref-screen-dfm-left-title",
            "help-ref-screen-dfm-left-lead",
            &[
                "help-ref-screen-dfm-left-step-1",
                "help-ref-screen-dfm-left-step-2",
                "help-ref-screen-dfm-left-step-3",
                "help-ref-screen-dfm-left-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-screen-dfm-right-title",
            "help-ref-screen-dfm-right-lead",
            &[
                "help-ref-screen-dfm-right-step-1",
                "help-ref-screen-dfm-right-step-2",
                "help-ref-screen-dfm-right-step-3",
                "help-ref-screen-dfm-right-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Panel screen.
pub(crate) const REF_SCREEN_PANEL: Page = p(
    &[
        b(
            "help-ref-screen-panel-steps-title",
            "help-ref-screen-panel-steps-lead",
            &[
                "help-ref-screen-panel-steps-step-1",
                "help-ref-screen-panel-steps-step-2",
                "help-ref-screen-panel-steps-step-3",
                "help-ref-screen-panel-steps-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-screen-panel-result-title",
            "help-ref-screen-panel-result-lead",
            &[
                "help-ref-screen-panel-result-step-1",
                "help-ref-screen-panel-result-step-2",
                "help-ref-screen-panel-result-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Stencil screen.
pub(crate) const REF_SCREEN_STENCIL: Page = p(
    &[
        b(
            "help-ref-screen-stencil-left-title",
            "help-ref-screen-stencil-left-lead",
            &[
                "help-ref-screen-stencil-left-step-1",
                "help-ref-screen-stencil-left-step-2",
                "help-ref-screen-stencil-left-step-3",
                "help-ref-screen-stencil-left-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-screen-stencil-right-title",
            "help-ref-screen-stencil-right-lead",
            &[
                "help-ref-screen-stencil-right-step-1",
                "help-ref-screen-stencil-right-step-2",
                "help-ref-screen-stencil-right-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Data dock and tables.
pub(crate) const REF_SCREEN_DOCK: Page = p(
    &[
        b(
            "help-ref-screen-dock-structure-title",
            "help-ref-screen-dock-structure-lead",
            &[
                "help-ref-screen-dock-structure-step-1",
                "help-ref-screen-dock-structure-step-2",
                "help-ref-screen-dock-structure-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-screen-dock-tables-title",
            "help-ref-screen-dock-tables-lead",
            &[
                "help-ref-screen-dock-tables-step-1",
                "help-ref-screen-dock-tables-step-2",
                "help-ref-screen-dock-tables-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Drill, Parts, Nets and Findings tabs.
pub(crate) const REF_SCREEN_DOCK_OTHER: Page = p(
    &[
        b(
            "help-ref-screen-dock-other-tabs-title",
            "help-ref-screen-dock-other-tabs-lead",
            &[
                "help-ref-screen-dock-other-tabs-step-1",
                "help-ref-screen-dock-other-tabs-step-2",
                "help-ref-screen-dock-other-tabs-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-screen-dock-other-comms-title",
            "help-ref-screen-dock-other-comms-lead",
            &[
                "help-ref-screen-dock-other-comms-step-1",
                "help-ref-screen-dock-other-comms-step-2",
                "help-ref-screen-dock-other-comms-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Coords, inspector and readouts.
pub(crate) const REF_SCREEN_CARDS: Page = p(
    &[
        b(
            "help-ref-screen-cards-coords-title",
            "help-ref-screen-cards-coords-lead",
            &[
                "help-ref-screen-cards-coords-step-1",
                "help-ref-screen-cards-coords-step-2",
                "help-ref-screen-cards-coords-step-3",
                "help-ref-screen-cards-coords-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-screen-cards-info-title",
            "help-ref-screen-cards-info-lead",
            &[
                "help-ref-screen-cards-info-step-1",
                "help-ref-screen-cards-info-step-2",
                "help-ref-screen-cards-info-step-3",
                "help-ref-screen-cards-info-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);
