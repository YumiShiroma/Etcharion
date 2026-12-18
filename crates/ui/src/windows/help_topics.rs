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
const TOPICS: [TopicFacts; 23] = [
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
        group: "help-group-reference",
        title: "help-topic-ref-menus",
        intro: "help-ref-menus-intro",
        keywords: "help-ref-menus-keywords",
        windows: &[("help-ref-menus-w1n", "help-ref-menus-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-ribbon",
        intro: "help-ref-ribbon-intro",
        keywords: "help-ref-ribbon-keywords",
        windows: &[("help-ref-ribbon-w1n", "help-ref-ribbon-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-screens",
        intro: "help-ref-screens-intro",
        keywords: "help-ref-screens-keywords",
        windows: &[("help-ref-screens-w1n", "help-ref-screens-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-edit-windows",
        intro: "help-ref-edit-windows-intro",
        keywords: "help-ref-edit-windows-keywords",
        windows: &[("help-ref-edit-windows-w1n", "help-ref-edit-windows-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-system-windows",
        intro: "help-ref-system-windows-intro",
        keywords: "help-ref-system-windows-keywords",
        windows: &[("help-ref-system-windows-w1n", "help-ref-system-windows-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-settings",
        intro: "help-ref-settings-intro",
        keywords: "help-ref-settings-keywords",
        windows: &[("help-ref-settings-w1n", "help-ref-settings-w1p")],
    },
    TopicFacts {
        group: "help-group-reference",
        title: "help-topic-ref-keys",
        intro: "help-ref-keys-intro",
        keywords: "help-ref-keys-keywords",
        windows: &[("help-ref-keys-w1n", "help-ref-keys-w1p")],
    },
];

/// The row for `topic`; the discriminant is the index into [`TOPICS`].
pub(crate) fn facts(topic: HelpTopic) -> &'static TopicFacts {
    &TOPICS[topic as usize]
}
