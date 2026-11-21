//! The ribbon's entries, one arrangement for every mode.
//!
//! The ribbon is data: one list, one stored order and one hidden set. Every mode
//! draws [`actions_for`] from that arrangement and skips the entries it cannot
//! run, so switching modes never rewrites what the user chose. Preferences lists
//! [`order`], which is the union of every mode's commands, including the hidden
//! ones.

use crate::icons::Icon;
use crate::shortcuts::Shortcut;
use crate::*;

/// One entry of the ribbon.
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
    /// Duplicate the selection.
    Copy,
    /// Rotate the selection a quarter turn.
    Rotate,
    /// Mirror the selection about an axis.
    Mirror,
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
    /// A command the tool table owns.
    Tool(Tool),
}

impl RibbonAction {
    /// Every entry, in the order a fresh session sees them.
    pub(crate) const ALL: [Self; 40] = [
        Self::New,
        Self::Save,
        Self::Open,
        Self::Import,
        Self::Origins,
        Self::Tool(Tool::Undo),
        Self::Tool(Tool::Redo),
        Self::Tool(Tool::Move),
        Self::Copy,
        Self::Rotate,
        Self::Mirror,
        Self::Tool(Tool::Delete),
        Self::Measure,
        Self::Align,
        Self::Oversize,
        Self::QuickPart,
        Self::Report,
        Self::Tool(Tool::Fit),
        Self::Tool(Tool::FitWindow),
        Self::Tool(Tool::Stackup),
        Self::Tool(Tool::Dfm),
        Self::Tool(Tool::Checklist),
        Self::Tool(Tool::ExtractNets),
        Self::Tool(Tool::Net),
        Self::Tool(Tool::Connect),
        Self::Tool(Tool::Cut),
        Self::Tool(Tool::Via),
        Self::Tool(Tool::FocusCopper),
        Self::Tool(Tool::FocusSilk),
        Self::Tool(Tool::FocusMask),
        Self::Tool(Tool::DrawTrace),
        Self::Tool(Tool::Pour),
        Self::Tool(Tool::GeneratePaste),
        Self::Tool(Tool::NewAperture),
        Self::Tool(Tool::ApertureLibrary),
        Self::Tool(Tool::Collect),
        Self::Tool(Tool::Apply),
        Self::Tool(Tool::SaveRecipe),
        Self::Tool(Tool::BuildPanel),
        Self::Tool(Tool::Labels),
    ];

    /// The stable name the layout stores.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Save => "save",
            Self::Open => "open",
            Self::Import => "import",
            Self::Origins => "origins",
            Self::Copy => "copy",
            Self::Rotate => "rotate",
            Self::Mirror => "mirror",
            Self::Measure => "measure",
            Self::Align => "align",
            Self::Oversize => "oversize",
            Self::QuickPart => "quick_part",
            Self::Report => "report",
            Self::Tool(tool) => tool_key(tool),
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
            Self::Copy => Icon::Copy,
            Self::Rotate => Icon::Rotate,
            Self::Mirror => Icon::Mirror,
            Self::Measure => Icon::Ruler,
            Self::Align => Icon::Align,
            Self::Oversize => Icon::Oversize,
            Self::QuickPart => Icon::Part,
            Self::Report => Icon::Report,
            Self::Tool(tool) => tool.icon(),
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
            Self::Copy => "action-copy",
            Self::Rotate => "action-rotate",
            Self::Mirror => "action-mirror",
            Self::Measure => "panel-measure",
            Self::Align => "action-align",
            Self::Oversize => "action-oversize",
            Self::QuickPart => "action-quick-part",
            Self::Report => "action-reports",
            Self::Tool(tool) => tool.key(),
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
            Self::Copy => Some(Shortcut::Copy),
            Self::Rotate => Some(Shortcut::RotateClockwise),
            Self::Mirror => None,
            Self::Measure => Some(Shortcut::Measure),
            Self::Align => None,
            Self::Oversize => None,
            Self::QuickPart => None,
            Self::Report => None,
            Self::Tool(tool) => tool_shortcut(tool),
        }
    }

    /// The group a separator is drawn between.
    pub(crate) const fn group(self) -> &'static str {
        match self {
            Self::New | Self::Save | Self::Open | Self::Import => "file",
            Self::Origins => "origin",
            Self::Copy | Self::Rotate | Self::Mirror => "edit",
            Self::Measure | Self::Align | Self::Oversize => "review",
            Self::QuickPart | Self::Report => "output",
            Self::Tool(tool) => tool_group(tool),
        }
    }

    /// Whether this command exists in `mode`.
    ///
    /// An entry that does not apply is skipped when the row is drawn; it stays
    /// in the stored order and hidden set, so every mode reads one arrangement.
    pub(crate) const fn applies(self, mode: Mode) -> bool {
        match self {
            Self::New | Self::Save | Self::Open | Self::Import => true,
            Self::Tool(Tool::Undo | Tool::Redo | Tool::Fit | Tool::FitWindow) => true,
            Self::Origins
            | Self::Copy
            | Self::Rotate
            | Self::Mirror
            | Self::Measure
            | Self::Align
            | Self::Oversize
            | Self::QuickPart
            | Self::Report => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Move | Tool::Delete | Tool::Pour) => {
                matches!(mode, Mode::Cam | Mode::Dfm)
            }
            Self::Tool(Tool::Stackup) => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Dfm) => matches!(mode, Mode::Dfm | Mode::Panelize),
            Self::Tool(
                Tool::Checklist
                | Tool::ExtractNets
                | Tool::Net
                | Tool::Connect
                | Tool::Cut
                | Tool::Via
                | Tool::FocusCopper
                | Tool::FocusSilk
                | Tool::FocusMask
                | Tool::DrawTrace,
            ) => matches!(mode, Mode::Dfm),
            Self::Tool(
                Tool::GeneratePaste
                | Tool::NewAperture
                | Tool::ApertureLibrary
                | Tool::Collect
                | Tool::Apply
                | Tool::SaveRecipe
                | Tool::Labels,
            ) => matches!(mode, Mode::Stencil),
            Self::Tool(Tool::BuildPanel) => matches!(mode, Mode::Panelize),
            Self::Tool(_) => false,
        }
    }
}

/// The entries `mode` draws: the stored order, hidden entries dropped and the
/// commands the mode cannot run left out.
pub(crate) fn actions_for(layout: &Layout, mode: Mode) -> Vec<RibbonAction> {
    order(layout)
        .into_iter()
        .filter(|action| action.applies(mode) && !hidden(layout, *action))
        .collect()
}

/// Every entry, including the ones switched off, in the stored order.
///
/// This is the union of every mode's commands, and the list Preferences edits.
/// An entry the stored order does not mention is appended rather than dropped:
/// a build that gains one must not ship a ribbon without it.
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

/// Whether the user switched this entry off.
pub(crate) fn hidden(layout: &Layout, action: RibbonAction) -> bool {
    layout.ribbon_hidden.iter().any(|key| key == action.key())
}

/// Whether the arrangement differs from the default one.
pub(crate) fn is_customised(layout: &Layout) -> bool {
    !layout.ribbon_hidden.is_empty() || !layout.ribbon_order.is_empty()
}

/// Puts both lists back, in one place.
pub(crate) fn reset(layout: &mut Layout) {
    layout.ribbon_order.clear();
    layout.ribbon_hidden.clear();
    layout.save();
}

/// The stable name of a tool in the layout.
const fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit => "fit",
        Tool::FitWindow => "fit_window",
        Tool::Pour => "pour",
        Tool::Dfm => "dfm",
        Tool::Stackup => "stackup",
        Tool::Labels => "labels",
        Tool::Undo => "undo",
        Tool::Redo => "redo",
        Tool::BuildPanel => "build_panel",
        Tool::Collect => "collect",
        Tool::NewAperture => "new_aperture",
        Tool::ApertureLibrary => "aperture_library",
        Tool::NewFootprint => "new_footprint",
        Tool::Apply => "apply",
        Tool::GeneratePaste => "generate_paste",
        Tool::SaveRecipe => "save_recipe",
        Tool::ExtractNets => "extract_nets",
        Tool::Move => "move",
        Tool::Delete => "delete",
        Tool::Net => "net",
        Tool::Via => "via",
        Tool::Connect => "connect",
        Tool::Cut => "cut",
        Tool::Checklist => "checklist",
        Tool::FocusCopper => "focus_copper",
        Tool::FocusSilk => "focus_silk",
        Tool::FocusMask => "focus_mask",
        Tool::DrawTrace => "draw_trace",
    }
}

/// The binding a tool shows in its ribbon tooltip.
const fn tool_shortcut(tool: Tool) -> Option<Shortcut> {
    match tool {
        Tool::Fit => Some(Shortcut::Fit),
        Tool::FitWindow => Some(Shortcut::FitWindow),
        Tool::Labels => Some(Shortcut::Labels),
        Tool::Undo => Some(Shortcut::Undo),
        Tool::Redo => Some(Shortcut::Redo),
        Tool::Move => Some(Shortcut::Move),
        Tool::Delete => Some(Shortcut::Delete),
        Tool::NewAperture => Some(Shortcut::ApertureEditor),
        _ => None,
    }
}

/// The separator group a tool belongs to.
const fn tool_group(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit | Tool::FitWindow | Tool::Stackup | Tool::Labels => "view",
        Tool::FocusCopper | Tool::FocusSilk | Tool::FocusMask => "focus",
        Tool::Dfm
        | Tool::Checklist
        | Tool::ExtractNets
        | Tool::Net
        | Tool::Connect
        | Tool::Cut
        | Tool::Via
        | Tool::DrawTrace => "review",
        Tool::Pour
        | Tool::GeneratePaste
        | Tool::SaveRecipe
        | Tool::BuildPanel
        | Tool::NewAperture
        | Tool::ApertureLibrary
        | Tool::Collect
        | Tool::Apply => "output",
        Tool::NewFootprint => "library",
        Tool::Undo | Tool::Redo => "history",
        Tool::Move | Tool::Delete => "edit",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(order: &[RibbonAction]) -> Layout {
        Layout {
            ribbon_order: order.iter().map(|action| action.key().to_owned()).collect(),
            ..Layout::default()
        }
    }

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
        let actions = actions_for(&Layout::default(), Mode::Cam);
        assert_eq!(actions[0], RibbonAction::New);
        assert!(actions.contains(&RibbonAction::Tool(Tool::Delete)));
        assert!(actions.contains(&RibbonAction::QuickPart));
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
        let actions = actions_for(&layout, Mode::Cam);
        assert_eq!(actions[0], RibbonAction::Report);
        assert_eq!(actions[1], RibbonAction::Tool(Tool::Undo));
        for action in RibbonAction::ALL {
            assert!(
                order(&layout).contains(&action),
                "{} fell out of the arrangement",
                action.key()
            );
            assert!(
                actions.contains(&action) || !action.applies(Mode::Cam),
                "{} fell out of the CAM ribbon",
                action.key()
            );
        }
    }

    #[test]
    fn a_hidden_entry_is_left_out_of_every_mode() {
        let layout = Layout {
            ribbon_hidden: vec!["copy".to_owned(), "undo".to_owned()],
            ..Layout::default()
        };
        for mode in Mode::ALL {
            let actions = actions_for(&layout, mode);
            assert!(!actions.contains(&RibbonAction::Copy), "{mode:?}");
            assert!(
                !actions.contains(&RibbonAction::Tool(Tool::Undo)),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn one_order_and_one_hidden_set_serve_every_mode() {
        let mut layout = moved(&RibbonAction::ALL);
        layout.ribbon_order.swap(0, 4);
        layout.ribbon_hidden.push("save".to_owned());
        let expected = RibbonAction::from_key(&layout.ribbon_order[0]).unwrap();
        for mode in Mode::ALL {
            let actions = actions_for(&layout, mode);
            assert!(!actions.is_empty(), "{mode:?} has no ribbon");
            assert!(
                !actions.contains(&RibbonAction::Save),
                "{mode:?} showed a hidden entry"
            );
            if expected.applies(mode) {
                assert_eq!(actions[0], expected, "{mode:?} ignored the shared order");
            }
        }
    }

    #[test]
    fn a_mode_skips_a_command_it_lacks_without_dropping_it() {
        let layout = moved(&RibbonAction::ALL);
        let cam = actions_for(&layout, Mode::Cam);
        let dfm = actions_for(&layout, Mode::Dfm);
        assert!(cam.contains(&RibbonAction::Align));
        assert!(!dfm.contains(&RibbonAction::Align));
        assert!(order(&layout).contains(&RibbonAction::Align));
        assert_eq!(layout.ribbon_order.len(), RibbonAction::ALL.len());
    }

    #[test]
    fn a_hidden_entry_survives_a_mode_switch_and_a_restart() {
        let layout = Layout {
            ribbon_hidden: vec!["copy".to_owned()],
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        for mode in Mode::ALL {
            assert!(
                !actions_for(&back, mode).contains(&RibbonAction::Copy),
                "{mode:?} lost the hidden set"
            );
        }
        assert!(order(&back).contains(&RibbonAction::Copy));
        assert!(is_customised(&back));
    }

    #[test]
    fn the_preferences_list_is_the_union_of_every_mode() {
        let layout = Layout::default();
        let listed = order(&layout);
        assert_eq!(listed, RibbonAction::ALL.to_vec());
        for action in &listed {
            assert!(
                Mode::ALL
                    .into_iter()
                    .any(|mode| actions_for(&layout, mode).contains(action)),
                "{} is listed but no mode can run it",
                action.key()
            );
        }
    }

    #[test]
    fn a_legacy_global_order_keeps_its_meaning() {
        // The pre-0.0.771 value listed the CAM row only; those names still map
        // to the same entries, and the modes added since are appended.
        let layout = Layout {
            ribbon_order: vec!["report".to_owned(), "quick_part".to_owned()],
            ..Layout::default()
        };
        let listed = order(&layout);
        assert_eq!(listed[0], RibbonAction::Report);
        assert_eq!(listed[1], RibbonAction::QuickPart);
        assert_eq!(listed.len(), RibbonAction::ALL.len());
    }

    #[test]
    fn reset_puts_both_lists_back() {
        let mut layout = Layout {
            ribbon_order: vec!["report".to_owned()],
            ribbon_hidden: vec!["copy".to_owned()],
            ..Layout::default()
        };
        reset(&mut layout);
        assert!(!is_customised(&layout));
        assert_eq!(order(&layout), RibbonAction::ALL.to_vec());
        assert_eq!(
            actions_for(&layout, Mode::Cam)[0],
            RibbonAction::New,
            "the fresh CAM row is the default one again"
        );
    }
}
