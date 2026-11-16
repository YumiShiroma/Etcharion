//! The CAM ribbon's entries, in the order the layout keeps them.
//!
//! The ribbon is data: one enum, one default order, and a layout that may hold
//! the user's order and the entries they switched off. The ribbon draws what
//! this module returns, so a build that gains an entry shows it without the
//! stored order knowing about it.

use crate::icons::Icon;
use crate::shortcuts::Shortcut;
use crate::*;

/// One entry of the CAM ribbon.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RibbonAction {
    /// Start an empty project.
    New,
    /// Save the project.
    Save,
    /// Open a file.
    Open,
    /// Import sources into a new project.
    Import,
    /// Arm one of the origins.
    Origins,
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
    /// Arm the move tool.
    Move,
    /// Duplicate the selection.
    Copy,
    /// Rotate the selection a quarter turn.
    Rotate,
    /// Mirror the selection about an axis.
    Mirror,
    /// Delete the selection.
    Delete,
    /// Toggle the measure tool.
    Measure,
    /// Align objects across layers.
    Align,
    /// Grow or shrink the selection.
    Oversize,
    /// Turn the selection into a part.
    QuickPart,
    /// Open the reports window.
    Report,
}

impl RibbonAction {
    /// Every entry, in the order a session uses them.
    pub(crate) const ALL: [Self; 17] = [
        Self::New,
        Self::Save,
        Self::Open,
        Self::Import,
        Self::Origins,
        Self::Undo,
        Self::Redo,
        Self::Move,
        Self::Copy,
        Self::Rotate,
        Self::Mirror,
        Self::Delete,
        Self::Measure,
        Self::Align,
        Self::Oversize,
        Self::QuickPart,
        Self::Report,
    ];

    /// The stable name the layout stores.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Save => "save",
            Self::Open => "open",
            Self::Import => "import",
            Self::Origins => "origins",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Move => "move",
            Self::Copy => "copy",
            Self::Rotate => "rotate",
            Self::Mirror => "mirror",
            Self::Delete => "delete",
            Self::Measure => "measure",
            Self::Align => "align",
            Self::Oversize => "oversize",
            Self::QuickPart => "quick_part",
            Self::Report => "report",
        }
    }

    /// The entry a stored name stands for, if this build has one.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|action| action.key() == key)
    }

    /// The picture the ribbon draws.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::New => Icon::New,
            Self::Save => Icon::Save,
            Self::Open => Icon::Open,
            Self::Import => Icon::Import,
            Self::Origins => Icon::Origins,
            Self::Undo => Icon::Undo,
            Self::Redo => Icon::Redo,
            Self::Move => Icon::Move,
            Self::Copy => Icon::Copy,
            Self::Rotate => Icon::Rotate,
            Self::Mirror => Icon::Mirror,
            Self::Delete => Icon::Delete,
            Self::Measure => Icon::Ruler,
            Self::Align => Icon::Align,
            Self::Oversize => Icon::Oversize,
            Self::QuickPart => Icon::Part,
            Self::Report => Icon::Report,
        }
    }

    /// The localisation key of its name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::New => "action-new-project",
            Self::Save => "action-save",
            Self::Open => "action-open",
            Self::Import => "action-import",
            Self::Origins => "menu-origins",
            Self::Undo => "action-undo",
            Self::Redo => "action-redo",
            Self::Move => "action-move",
            Self::Copy => "action-copy",
            Self::Rotate => "action-rotate",
            Self::Mirror => "action-mirror",
            Self::Delete => "action-delete",
            Self::Measure => "panel-measure",
            Self::Align => "action-align",
            Self::Oversize => "action-oversize",
            Self::QuickPart => "action-quick-part",
            Self::Report => "action-reports",
        }
    }

    /// The binding its tooltip prints, when it has one.
    pub(crate) const fn shortcut(self) -> Option<Shortcut> {
        match self {
            Self::New => Some(Shortcut::NewProject),
            Self::Save => Some(Shortcut::Save),
            Self::Open => Some(Shortcut::OpenFile),
            Self::Import => Some(Shortcut::Import),
            Self::Origins => None,
            Self::Undo => Some(Shortcut::Undo),
            Self::Redo => Some(Shortcut::Redo),
            Self::Move => Some(Shortcut::Move),
            Self::Copy => Some(Shortcut::Copy),
            Self::Rotate => Some(Shortcut::RotateClockwise),
            Self::Mirror => None,
            Self::Delete => Some(Shortcut::Delete),
            Self::Measure => Some(Shortcut::Measure),
            Self::Align => None,
            Self::Oversize => None,
            Self::QuickPart => None,
            Self::Report => None,
        }
    }

    /// The group a separator is drawn between.
    pub(crate) const fn group(self) -> &'static str {
        match self {
            Self::New | Self::Save | Self::Open | Self::Import => "file",
            Self::Origins => "origin",
            Self::Undo | Self::Redo => "history",
            Self::Move | Self::Copy | Self::Rotate | Self::Mirror | Self::Delete => "edit",
            Self::Measure | Self::Align | Self::Oversize => "review",
            Self::QuickPart | Self::Report => "output",
        }
    }
}

/// The entries this layout asks for, in its order.
///
/// An entry the stored order does not mention is appended rather than dropped:
/// a build that gains one must not ship a ribbon without it. Entries the user
/// switched off are the ones that go.
pub(crate) fn actions(layout: &Layout) -> Vec<RibbonAction> {
    let hidden = &layout.ribbon_hidden;
    order(layout)
        .into_iter()
        .filter(|action| !hidden.iter().any(|key| key == action.key()))
        .collect()
}

/// Every entry, including the ones switched off, in the order they sit in.
///
/// The preferences list the rows this way, so carrying one up and down moves it
/// through the ribbon the user sees once it is switched back on.
pub(crate) fn order(layout: &Layout) -> Vec<RibbonAction> {
    let mut actions = if layout.ribbon_order.is_empty() {
        RibbonAction::ALL.to_vec()
    } else {
        layout
            .ribbon_order
            .iter()
            .filter_map(|key| RibbonAction::from_key(key))
            .collect::<Vec<_>>()
    };
    for action in RibbonAction::ALL {
        if !actions.contains(&action) {
            actions.push(action);
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_a_unique_name_and_reads_back() {
        let mut keys = Vec::new();
        for action in RibbonAction::ALL {
            assert!(
                !keys.contains(&action.key()),
                "{} is used twice",
                action.key()
            );
            keys.push(action.key());
            assert_eq!(RibbonAction::from_key(action.key()), Some(action));
        }
        assert_eq!(keys.len(), RibbonAction::ALL.len());
        assert_eq!(RibbonAction::from_key("nonsense"), None);
    }

    #[test]
    fn a_layout_without_a_ribbon_gets_every_entry_in_work_order() {
        let actions = actions(&Layout::default());
        assert_eq!(actions.as_slice(), &RibbonAction::ALL[..]);
    }

    #[test]
    fn the_stored_order_wins_and_an_unlisted_entry_is_appended() {
        let layout = Layout {
            ribbon_order: vec![
                "report".to_owned(),
                "undo".to_owned(),
                "nonsense".to_owned(),
            ],
            ..Layout::default()
        };
        let actions = actions(&layout);
        assert_eq!(actions[0], RibbonAction::Report);
        assert_eq!(actions[1], RibbonAction::Undo);
        assert!(!actions.is_empty());
        for action in RibbonAction::ALL {
            assert!(
                actions.contains(&action),
                "{} fell out of the ribbon",
                action.key()
            );
        }
    }

    #[test]
    fn a_hidden_entry_is_left_out() {
        let layout = Layout {
            ribbon_hidden: vec!["copy".to_owned(), "quick_part".to_owned()],
            ..Layout::default()
        };
        let actions = actions(&layout);
        assert!(!actions.contains(&RibbonAction::Copy));
        assert!(!actions.contains(&RibbonAction::QuickPart));
        assert!(actions.contains(&RibbonAction::Move));
    }
}
