//! One answer to "what owns the next click".
//!
//! [`Shell::armed`](crate::Shell) copies its state into [`Owners`] and asks
//! [`Owners::armed`] once. The status line, the ribbon, the palette and the
//! cursor all read that answer, so no two surfaces can disagree about the
//! owner. The precedence below is the same order the status line used to read
//! the fields in; with [`Shell::disarm_all`](crate::Shell) in force only one
//! flag is ever set.

use crate::{Armed, OriginKind, Pending, panels::PanelTool};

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
    pub(crate) round: bool,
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
        if self.round {
            return Some(Armed::Round);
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
            Armed::Round => self.round = true,
            Armed::Flash => self.flash = true,
            Armed::Text => self.text = true,
            Armed::LibraryPlace => self.library = true,
            Armed::TrimObject => self.trim_object = true,
            Armed::Origin(kind) => self.origin = Some(kind),
            Armed::Panel(tool) => self.panel = Some(tool),
        }
    }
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
        Armed::Round,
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
}
