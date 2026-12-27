//! Preferences and key-binding reference pages.
//!
//! Kept beside `help_blocks` so the guide data stays under the file limit.

use crate::windows::help_blocks::{Page, b, p};

/// Full reference page: Preferences: cards, Look and Interface.
pub(crate) const REF_SETTINGS_CARDS: Page = p(
    &[
        b(
            "help-ref-settings-cards-grid-title",
            "help-ref-settings-cards-grid-lead",
            &[
                "help-ref-settings-cards-grid-step-1",
                "help-ref-settings-cards-grid-step-2",
                "help-ref-settings-cards-grid-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-settings-cards-look-title",
            "help-ref-settings-cards-look-lead",
            &[
                "help-ref-settings-cards-look-step-1",
                "help-ref-settings-cards-look-step-2",
                "help-ref-settings-cards-look-step-3",
                "help-ref-settings-cards-look-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-settings-cards-interface-title",
            "help-ref-settings-cards-interface-lead",
            &[
                "help-ref-settings-cards-interface-step-1",
                "help-ref-settings-cards-interface-step-2",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Preferences: Editing, shortcuts and Tools.
pub(crate) const REF_SETTINGS_EDITING: Page = p(
    &[
        b(
            "help-ref-settings-editing-input-title",
            "help-ref-settings-editing-input-lead",
            &[
                "help-ref-settings-editing-input-step-1",
                "help-ref-settings-editing-input-step-2",
                "help-ref-settings-editing-input-step-3",
                "help-ref-settings-editing-input-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-settings-editing-shortcuts-title",
            "help-ref-settings-editing-shortcuts-lead",
            &[
                "help-ref-settings-editing-shortcuts-step-1",
                "help-ref-settings-editing-shortcuts-step-2",
                "help-ref-settings-editing-shortcuts-step-3",
                "help-ref-settings-editing-shortcuts-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Preferences: Files.
pub(crate) const REF_SETTINGS_FILES: Page = p(
    &[
        b(
            "help-ref-settings-files-recent-title",
            "help-ref-settings-files-recent-lead",
            &[
                "help-ref-settings-files-recent-step-1",
                "help-ref-settings-files-recent-step-2",
            ],
            &[],
        ),
        b(
            "help-ref-settings-files-autosave-title",
            "help-ref-settings-files-autosave-lead",
            &[
                "help-ref-settings-files-autosave-step-1",
                "help-ref-settings-files-autosave-step-2",
            ],
            &[],
        ),
        b(
            "help-ref-settings-files-folders-title",
            "help-ref-settings-files-folders-lead",
            &[
                "help-ref-settings-files-folders-step-1",
                "help-ref-settings-files-folders-step-2",
                "help-ref-settings-files-folders-step-3",
                "help-ref-settings-files-folders-step-4",
                "help-ref-settings-files-folders-step-5",
            ],
            &[],
        ),
        b(
            "help-ref-settings-files-export-title",
            "help-ref-settings-files-export-lead",
            &[
                "help-ref-settings-files-export-step-1",
                "help-ref-settings-files-export-step-2",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Preferences: Performance and footer.
pub(crate) const REF_SETTINGS_PERFORMANCE: Page = p(
    &[
        b(
            "help-ref-settings-performance-render-title",
            "help-ref-settings-performance-render-lead",
            &[
                "help-ref-settings-performance-render-step-1",
                "help-ref-settings-performance-render-step-2",
                "help-ref-settings-performance-render-step-3",
                "help-ref-settings-performance-render-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-settings-performance-footer-title",
            "help-ref-settings-performance-footer-lead",
            &[
                "help-ref-settings-performance-footer-step-1",
                "help-ref-settings-performance-footer-step-2",
                "help-ref-settings-performance-footer-step-3",
                "help-ref-settings-performance-footer-step-4",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Keys: file, view and pointer.
pub(crate) const REF_KEYS_FILE_VIEW: Page = p(
    &[
        b(
            "help-ref-keys-file-view-bindings-title",
            "help-ref-keys-file-view-bindings-lead",
            &[
                "help-ref-keys-file-view-bindings-step-1",
                "help-ref-keys-file-view-bindings-step-2",
                "help-ref-keys-file-view-bindings-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-keys-file-view-pointer-title",
            "help-ref-keys-file-view-pointer-lead",
            &[
                "help-ref-keys-file-view-pointer-step-1",
                "help-ref-keys-file-view-pointer-step-2",
                "help-ref-keys-file-view-pointer-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Keys: tools, history and transforms.
pub(crate) const REF_KEYS_TOOLS_EDIT: Page = p(
    &[
        b(
            "help-ref-keys-tools-edit-tools-title",
            "help-ref-keys-tools-edit-tools-lead",
            &[
                "help-ref-keys-tools-edit-tools-step-1",
                "help-ref-keys-tools-edit-tools-step-2",
                "help-ref-keys-tools-edit-tools-step-3",
                "help-ref-keys-tools-edit-tools-step-4",
            ],
            &[],
        ),
        b(
            "help-ref-keys-tools-edit-nudge-title",
            "help-ref-keys-tools-edit-nudge-lead",
            &[
                "help-ref-keys-tools-edit-nudge-step-1",
                "help-ref-keys-tools-edit-nudge-step-2",
            ],
            &[],
        ),
    ],
    &[],
    None,
);

/// Full reference page: Keys: windows, typing and rebinding.
pub(crate) const REF_KEYS_WINDOWS: Page = p(
    &[
        b(
            "help-ref-keys-windows-keys-title",
            "help-ref-keys-windows-keys-lead",
            &[
                "help-ref-keys-windows-keys-step-1",
                "help-ref-keys-windows-keys-step-2",
                "help-ref-keys-windows-keys-step-3",
            ],
            &[],
        ),
        b(
            "help-ref-keys-windows-rebind-title",
            "help-ref-keys-windows-rebind-lead",
            &[
                "help-ref-keys-windows-rebind-step-1",
                "help-ref-keys-windows-rebind-step-2",
                "help-ref-keys-windows-rebind-step-3",
            ],
            &[],
        ),
    ],
    &[],
    None,
);
