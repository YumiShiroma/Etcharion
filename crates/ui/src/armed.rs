//! One answer to "what owns the next click".
//!
//! [`Shell::armed`](crate::Shell) copies its state into [`Owners`] and asks
//! [`Owners::armed`] once. The status line, the ribbon, the palette and the
//! cursor all read that answer, so no two surfaces can disagree about the
//! owner. The precedence below is the same order the status line used to read
//! the fields in; with [`Shell::disarm_all`](crate::Shell) in force only one
//! flag is ever set.

use eframe::egui;

use crate::{Armed, OriginKind, Pending, panels::PanelTool, round::RoundKind};

/// Which click owners are currently armed.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct Owners {
    pub(crate) panel: Option<PanelTool>,
    pub(crate) pending: Option<Pending>,
    pub(crate) trim_object: bool,
    pub(crate) move_tool: bool,
    pub(crate) measure: bool,
    pub(crate) trace: bool,
    pub(crate) polygon: bool,
    pub(crate) round: Option<RoundKind>,
    pub(crate) flash: bool,
    pub(crate) text: bool,
    pub(crate) library: bool,
    pub(crate) origin: Option<OriginKind>,
}

impl Owners {
    /// The one owner, or nothing when the next click is a plain pick.
    pub(crate) fn armed(self) -> Option<Armed> {
        if let Some(tool) = self.panel {
            return Some(Armed::Panel(tool));
        }
        if let Some(command) = self.pending {
            return Some(Armed::Pending(command));
        }
        if self.trim_object {
            return Some(Armed::TrimObject);
        }
        if self.move_tool {
            return Some(Armed::Move);
        }
        if self.measure {
            return Some(Armed::Measure);
        }
        if self.trace {
            return Some(Armed::Trace);
        }
        if self.polygon {
            return Some(Armed::Polygon);
        }
        if let Some(kind) = self.round {
            return Some(Armed::Round(kind));
        }
        if self.flash {
            return Some(Armed::Flash);
        }
        if self.text {
            return Some(Armed::Text);
        }
        if self.library {
            return Some(Armed::LibraryPlace);
        }
        self.origin.map(Armed::Origin)
    }

    /// Drops every owner and arms exactly `owner`.
    ///
    /// The arming rule in one place: a caller cannot leave a second flag set
    /// beside the new one, because the whole set is replaced, not edited.
    #[cfg(test)]
    pub(crate) fn arm(&mut self, owner: Armed) {
        *self = Self::default();
        match owner {
            Armed::Pending(command) => self.pending = Some(command),
            Armed::Move => self.move_tool = true,
            Armed::Measure => self.measure = true,
            Armed::Trace => self.trace = true,
            Armed::Polygon => self.polygon = true,
            Armed::Round(kind) => self.round = Some(kind),
            Armed::Flash => self.flash = true,
            Armed::Text => self.text = true,
            Armed::LibraryPlace => self.library = true,
            Armed::TrimObject => self.trim_object = true,
            Armed::Origin(kind) => self.origin = Some(kind),
            Armed::Panel(tool) => self.panel = Some(tool),
        }
    }
}

/// The pointer a canvas owner shows while it owns the next click.
///
/// One table for every surface: a pick, a cut, a measure or an origin names a
/// crosshair, a placement copies, the move tool moves and grabs, and a built
/// panel's tab tool points. `None` is a plain pick, which keeps the arrow.
pub(crate) fn cursor(armed: Option<Armed>, dragging_move: bool) -> Option<egui::CursorIcon> {
    let icon = match armed? {
        Armed::Panel(_) => egui::CursorIcon::PointingHand,
        Armed::Move if dragging_move => egui::CursorIcon::Grabbing,
        Armed::Move => egui::CursorIcon::Move,
        Armed::Flash | Armed::LibraryPlace => egui::CursorIcon::Copy,
        Armed::Measure | Armed::TrimObject | Armed::Origin(_) => egui::CursorIcon::Crosshair,
        Armed::Pending(Pending::Delete | Pending::DeletePart | Pending::Trim(_)) => {
            egui::CursorIcon::Crosshair
        }
        Armed::Pending(
            Pending::Copy
            | Pending::Rotate(_)
            | Pending::MirrorX
            | Pending::MirrorY
            | Pending::DrawFlash
            | Pending::Oversize
            | Pending::Align
            | Pending::QuickPart
            | Pending::Connect
            | Pending::Net
            | Pending::Via
            | Pending::StencilAperture
            | Pending::CollectFiducials,
        ) => egui::CursorIcon::Crosshair,
        Armed::Trace | Armed::Polygon | Armed::Round(_) | Armed::Text => {
            egui::CursorIcon::Crosshair
        }
    };
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNERS: [Armed; 12] = [
        Armed::Pending(Pending::Delete),
        Armed::Move,
        Armed::Measure,
        Armed::Trace,
        Armed::Polygon,
        Armed::Round(RoundKind::Circle),
        Armed::Flash,
        Armed::Text,
        Armed::LibraryPlace,
        Armed::TrimObject,
        Armed::Origin(OriginKind::Grid),
        Armed::Panel(PanelTool::Rotate),
    ];

    #[test]
    fn every_owner_is_the_one_answer_while_it_is_armed() {
        for owner in OWNERS {
            let mut owners = Owners::default();
            owners.arm(owner);
            assert_eq!(owners.armed(), Some(owner), "{owner:?}");
        }
    }

    #[test]
    fn arming_a_second_owner_drops_the_first() {
        for first in OWNERS {
            for second in OWNERS {
                let mut owners = Owners::default();
                owners.arm(first);
                owners.arm(second);
                assert_eq!(
                    owners.armed(),
                    Some(second),
                    "{first:?} survived {second:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_armed_is_a_plain_pick() {
        assert_eq!(Owners::default().armed(), None);
    }

    #[test]
    fn every_armed_state_names_a_cursor() {
        for owner in OWNERS {
            let icon = cursor(Some(owner), false).expect("an armed owner keeps the plain arrow");
            assert_ne!(
                icon,
                egui::CursorIcon::Default,
                "{owner:?} fell back to the plain arrow"
            );
        }
        assert_eq!(cursor(None, false), None, "a plain pick keeps the arrow");
    }

    #[test]
    fn the_cursor_table_names_each_family() {
        for tool in PanelTool::ALL {
            assert_eq!(
                cursor(Some(Armed::Panel(tool)), false),
                Some(egui::CursorIcon::PointingHand),
                "{tool:?}"
            );
        }
        for owner in [
            Armed::Measure,
            Armed::TrimObject,
            Armed::Origin(OriginKind::Grid),
            Armed::Pending(Pending::Delete),
            Armed::Pending(Pending::Trim(crate::TrimMode::Line)),
            Armed::Trace,
            Armed::Polygon,
            Armed::Round(RoundKind::Circle),
            Armed::Text,
        ] {
            assert_eq!(
                cursor(Some(owner), false),
                Some(egui::CursorIcon::Crosshair),
                "{owner:?}"
            );
        }
        for owner in [Armed::Flash, Armed::LibraryPlace] {
            assert_eq!(
                cursor(Some(owner), false),
                Some(egui::CursorIcon::Copy),
                "{owner:?}"
            );
        }
        assert_eq!(
            cursor(Some(Armed::Move), false),
            Some(egui::CursorIcon::Move)
        );
        assert_eq!(
            cursor(Some(Armed::Move), true),
            Some(egui::CursorIcon::Grabbing)
        );
    }
}
