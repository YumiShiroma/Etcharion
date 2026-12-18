//! The Help topics: this is the one place a topic's five facts live.
//!
//! A topic used to spell its group, title, intro, keywords and windows in five
//! parallel `match`es, so a key copied into the wrong arm still compiled and
//! only a rendered page could notice. One row now carries all five, and the
//! lookup is the enum's discriminant, not a sixth `match`. The order of
//! [`TOPICS`] follows `HelpTopic::ALL`: a test walks both to keep them aligned.

use crate::windows::help::HelpTopic;

/// Everything one topic contributes to the list, the page and the search.
pub(crate) struct TopicFacts {
    /// The group heading above the topic in the list.
    pub(crate) group: &'static str,
    /// Title key.
    pub(crate) title: &'static str,
    /// One line saying what the page is for.
    pub(crate) intro: &'static str,
    /// The words a search should match beyond the title.
    pub(crate) keywords: &'static str,
    /// The windows this page talks about, as (name key, purpose key).
    pub(crate) windows: &'static [(&'static str, &'static str)],
}

/// One row per topic, in `HelpTopic::ALL` order.
const TOPICS: [TopicFacts; 53] = [
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-start",
        intro: "help-start-intro",
        keywords: "help-start-keywords",
        windows: &[("help-start-w1n", "help-start-w1p")],
    },
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-window",
        intro: "help-window-intro",
        keywords: "help-window-keywords",
        windows: &[("help-window-w1n", "help-window-w1p")],
    },
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-cam",
        intro: "help-cam-intro",
        keywords: "help-cam-keywords",
        windows: &[
            ("help-cam-w1n", "help-cam-w1p"),
            ("help-cam-w2n", "help-cam-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-select",
        intro: "help-select-intro",
        keywords: "help-select-keywords",
        windows: &[
            ("help-select-w1n", "help-select-w1p"),
            ("help-select-w2n", "help-select-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-edit",
        intro: "help-edit-intro",
        keywords: "help-edit-keywords",
        windows: &[
            ("help-edit-w1n", "help-edit-w1p"),
            ("help-edit-w2n", "help-edit-w2p"),
            ("help-edit-w3n", "help-edit-w3p"),
            ("help-edit-w4n", "help-edit-w4p"),
        ],
    },
    TopicFacts {
        group: "help-group-basics",
        title: "help-topic-apertures",
        intro: "help-apertures-intro",
        keywords: "help-apertures-keywords",
        windows: &[
            ("help-apertures-w1n", "help-apertures-w1p"),
            ("help-apertures-w2n", "help-apertures-w2p"),
            ("help-apertures-w3n", "help-apertures-w3p"),
        ],
    },
    TopicFacts {
        group: "help-group-modes",
        title: "help-topic-panel",
        intro: "help-panel-intro",
        keywords: "help-panel-keywords",
        windows: &[("help-panel-w1n", "help-panel-w1p")],
    },
    TopicFacts {
        group: "help-group-modes",
        title: "help-topic-stencil",
        intro: "help-stencil-intro",
        keywords: "help-stencil-keywords",
        windows: &[
            ("help-stencil-w1n", "help-stencil-w1p"),
            ("help-stencil-w2n", "help-stencil-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-modes",
        title: "help-topic-dfm",
        intro: "help-dfm-intro",
        keywords: "help-dfm-keywords",
        windows: &[
            ("help-dfm-w1n", "help-dfm-w1p"),
            ("help-dfm-w2n", "help-dfm-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-modes",
        title: "help-topic-reports",
        intro: "help-reports-intro",
        keywords: "help-reports-keywords",
        windows: &[
            ("help-reports-w1n", "help-reports-w1p"),
            ("help-reports-w2n", "help-reports-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-files",
        intro: "help-files-intro",
        keywords: "help-files-keywords",
        windows: &[
            ("help-files-w1n", "help-files-w1p"),
            ("help-files-w2n", "help-files-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-origins",
        intro: "help-origins-intro",
        keywords: "help-origins-keywords",
        windows: &[("help-origins-w1n", "help-origins-w1p")],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-preferences",
        intro: "help-preferences-intro",
        keywords: "help-preferences-keywords",
        windows: &[("help-preferences-w1n", "help-preferences-w1p")],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-keys",
        intro: "help-keys-intro",
        keywords: "help-keys-keywords",
        windows: &[("help-keys-w1n", "help-keys-w1p")],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-limits",
        intro: "help-limits-intro",
        keywords: "help-limits-keywords",
        windows: &[("help-limits-w1n", "help-limits-w1p")],
    },
    TopicFacts {
        group: "help-group-system",
        title: "help-topic-trouble",
        intro: "help-trouble-intro",
        keywords: "help-trouble-keywords",
        windows: &[
            ("help-trouble-w1n", "help-trouble-w1p"),
            ("help-trouble-w2n", "help-trouble-w2p"),
        ],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-menu-file",
        intro: "help-ref-menu-file-intro",
        keywords: "help-ref-menu-file-keywords",
        windows: &[("help-ref-menu-file-w1n", "help-ref-menu-file-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-menu-tools",
        intro: "help-ref-menu-tools-intro",
        keywords: "help-ref-menu-tools-keywords",
        windows: &[("help-ref-menu-tools-w1n", "help-ref-menu-tools-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-menu-view",
        intro: "help-ref-menu-view-intro",
        keywords: "help-ref-menu-view-keywords",
        windows: &[("help-ref-menu-view-w1n", "help-ref-menu-view-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-menu-help",
        intro: "help-ref-menu-help-intro",
        keywords: "help-ref-menu-help-keywords",
        windows: &[("help-ref-menu-help-w1n", "help-ref-menu-help-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-ribbon-file",
        intro: "help-ref-ribbon-file-intro",
        keywords: "help-ref-ribbon-file-keywords",
        windows: &[("help-ref-ribbon-file-w1n", "help-ref-ribbon-file-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-ribbon-draw",
        intro: "help-ref-ribbon-draw-intro",
        keywords: "help-ref-ribbon-draw-keywords",
        windows: &[("help-ref-ribbon-draw-w1n", "help-ref-ribbon-draw-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-ribbon-dfm",
        intro: "help-ref-ribbon-dfm-intro",
        keywords: "help-ref-ribbon-dfm-keywords",
        windows: &[("help-ref-ribbon-dfm-w1n", "help-ref-ribbon-dfm-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-commands",
        title: "help-topic-ref-ribbon-modes",
        intro: "help-ref-ribbon-modes-intro",
        keywords: "help-ref-ribbon-modes-keywords",
        windows: &[("help-ref-ribbon-modes-w1n", "help-ref-ribbon-modes-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-shell",
        intro: "help-ref-screen-shell-intro",
        keywords: "help-ref-screen-shell-keywords",
        windows: &[("help-ref-screen-shell-w1n", "help-ref-screen-shell-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-cam",
        intro: "help-ref-screen-cam-intro",
        keywords: "help-ref-screen-cam-keywords",
        windows: &[("help-ref-screen-cam-w1n", "help-ref-screen-cam-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-dfm",
        intro: "help-ref-screen-dfm-intro",
        keywords: "help-ref-screen-dfm-keywords",
        windows: &[("help-ref-screen-dfm-w1n", "help-ref-screen-dfm-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-panel",
        intro: "help-ref-screen-panel-intro",
        keywords: "help-ref-screen-panel-keywords",
        windows: &[("help-ref-screen-panel-w1n", "help-ref-screen-panel-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-stencil",
        intro: "help-ref-screen-stencil-intro",
        keywords: "help-ref-screen-stencil-keywords",
        windows: &[("help-ref-screen-stencil-w1n", "help-ref-screen-stencil-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-dock",
        intro: "help-ref-screen-dock-intro",
        keywords: "help-ref-screen-dock-keywords",
        windows: &[("help-ref-screen-dock-w1n", "help-ref-screen-dock-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-dock-other",
        intro: "help-ref-screen-dock-other-intro",
        keywords: "help-ref-screen-dock-other-keywords",
        windows: &[(
            "help-ref-screen-dock-other-w1n",
            "help-ref-screen-dock-other-w1p",
        )],
    },
    TopicFacts {
        group: "help-group-ref-screens",
        title: "help-topic-ref-screen-cards",
        intro: "help-ref-screen-cards-intro",
        keywords: "help-ref-screen-cards-keywords",
        windows: &[("help-ref-screen-cards-w1n", "help-ref-screen-cards-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-open-save",
        intro: "help-ref-win-open-save-intro",
        keywords: "help-ref-win-open-save-keywords",
        windows: &[("help-ref-win-open-save-w1n", "help-ref-win-open-save-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-import",
        intro: "help-ref-win-import-intro",
        keywords: "help-ref-win-import-keywords",
        windows: &[("help-ref-win-import-w1n", "help-ref-win-import-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-export",
        intro: "help-ref-win-export-intro",
        keywords: "help-ref-win-export-keywords",
        windows: &[("help-ref-win-export-w1n", "help-ref-win-export-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-print",
        intro: "help-ref-win-print-intro",
        keywords: "help-ref-win-print-keywords",
        windows: &[("help-ref-win-print-w1n", "help-ref-win-print-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-reports",
        intro: "help-ref-win-reports-intro",
        keywords: "help-ref-win-reports-keywords",
        windows: &[("help-ref-win-reports-w1n", "help-ref-win-reports-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-problem",
        intro: "help-ref-win-problem-intro",
        keywords: "help-ref-win-problem-keywords",
        windows: &[("help-ref-win-problem-w1n", "help-ref-win-problem-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-dfm",
        intro: "help-ref-win-dfm-intro",
        keywords: "help-ref-win-dfm-keywords",
        windows: &[("help-ref-win-dfm-w1n", "help-ref-win-dfm-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-film",
        intro: "help-ref-win-film-intro",
        keywords: "help-ref-win-film-keywords",
        windows: &[("help-ref-win-film-w1n", "help-ref-win-film-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-app",
        intro: "help-ref-win-app-intro",
        keywords: "help-ref-win-app-keywords",
        windows: &[("help-ref-win-app-w1n", "help-ref-win-app-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-select",
        intro: "help-ref-win-select-intro",
        keywords: "help-ref-win-select-keywords",
        windows: &[("help-ref-win-select-w1n", "help-ref-win-select-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-repair",
        intro: "help-ref-win-repair-intro",
        keywords: "help-ref-win-repair-keywords",
        windows: &[("help-ref-win-repair-w1n", "help-ref-win-repair-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-apertures",
        intro: "help-ref-win-apertures-intro",
        keywords: "help-ref-win-apertures-keywords",
        windows: &[("help-ref-win-apertures-w1n", "help-ref-win-apertures-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-stencil",
        intro: "help-ref-win-stencil-intro",
        keywords: "help-ref-win-stencil-keywords",
        windows: &[("help-ref-win-stencil-w1n", "help-ref-win-stencil-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-windows",
        title: "help-topic-ref-win-datum",
        intro: "help-ref-win-datum-intro",
        keywords: "help-ref-win-datum-keywords",
        windows: &[("help-ref-win-datum-w1n", "help-ref-win-datum-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-settings-cards",
        intro: "help-ref-settings-cards-intro",
        keywords: "help-ref-settings-cards-keywords",
        windows: &[("help-ref-settings-cards-w1n", "help-ref-settings-cards-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-settings-editing",
        intro: "help-ref-settings-editing-intro",
        keywords: "help-ref-settings-editing-keywords",
        windows: &[(
            "help-ref-settings-editing-w1n",
            "help-ref-settings-editing-w1p",
        )],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-settings-files",
        intro: "help-ref-settings-files-intro",
        keywords: "help-ref-settings-files-keywords",
        windows: &[("help-ref-settings-files-w1n", "help-ref-settings-files-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-settings-performance",
        intro: "help-ref-settings-performance-intro",
        keywords: "help-ref-settings-performance-keywords",
        windows: &[(
            "help-ref-settings-performance-w1n",
            "help-ref-settings-performance-w1p",
        )],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-keys-file-view",
        intro: "help-ref-keys-file-view-intro",
        keywords: "help-ref-keys-file-view-keywords",
        windows: &[("help-ref-keys-file-view-w1n", "help-ref-keys-file-view-w1p")],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-keys-tools-edit",
        intro: "help-ref-keys-tools-edit-intro",
        keywords: "help-ref-keys-tools-edit-keywords",
        windows: &[(
            "help-ref-keys-tools-edit-w1n",
            "help-ref-keys-tools-edit-w1p",
        )],
    },
    TopicFacts {
        group: "help-group-ref-settings",
        title: "help-topic-ref-keys-windows",
        intro: "help-ref-keys-windows-intro",
        keywords: "help-ref-keys-windows-keywords",
        windows: &[("help-ref-keys-windows-w1n", "help-ref-keys-windows-w1p")],
    },
];

/// The row for `topic`; the discriminant is the index into [`TOPICS`].
pub(crate) fn facts(topic: HelpTopic) -> &'static TopicFacts {
    &TOPICS[topic as usize]
}
