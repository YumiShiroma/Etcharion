//! The one way an edit command starts: the tool first, the objects after.
//!
//! Every entry point that edits the board — the ribbon, the Edit and Tools
//! menus, the shortcut table and the command palette — names a [`Command`] and
//! goes through [`route`]. A route never inspects the selection that exists when
//! the command is chosen: it drops it and waits for fresh picks, so the first
//! canvas click collects an object and the right button confirms the set. The
//! decision lives here, away from `Shell`, because it is the part that can be
//! tested without a GPU.

#[cfg(test)]
use crate::picking::toggle_hit;
use crate::*;

/// An edit the operator chooses before choosing its objects.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Command {
    /// Duplicate the collected objects in place.
    Copy,
    /// Rotate the collected objects around the space origin.
    Rotate(f64),
    /// Mirror the collected objects across the vertical axis.
    MirrorX,
    /// Mirror the collected objects across the horizontal axis.
    MirrorY,
    /// Delete the collected objects.
    Delete,
    /// Turn the collected regions and pads into flashes.
    DrawFlash,
    /// Grow or shrink the collected objects by the dialog's numbers.
    Oversize,
    /// Move one board layer onto another by a pair of picks.
    Align,
    /// Build a component from the collected pads.
    QuickPart,
    /// Connect exactly two collected objects with a trace.
    Connect,
    /// Assign a net name to the collected objects.
    Net,
    /// Place a through via at the collected pad.
    Via,
    /// Cut one collected object, or every object a drawn line crosses.
    Trim(TrimMode),
}

impl Command {
    /// Every command, for the table-driven arming test.
    #[cfg(test)]
    pub(crate) const ALL: &'static [Self] = &[
        Self::Copy,
        Self::Rotate(90.0),
        Self::Rotate(-90.0),
        Self::MirrorX,
        Self::MirrorY,
        Self::Delete,
        Self::DrawFlash,
        Self::Oversize,
        Self::Align,
        Self::QuickPart,
        Self::Connect,
        Self::Net,
        Self::Via,
        Self::Trim(TrimMode::Object),
        Self::Trim(TrimMode::Line),
    ];

    /// The waiting state the picking loop and the status line share.
    pub(crate) const fn pending(self) -> Pending {
        match self {
            Self::Copy => Pending::Copy,
            Self::Rotate(degrees) => Pending::Rotate(degrees),
            Self::MirrorX => Pending::MirrorX,
            Self::MirrorY => Pending::MirrorY,
            Self::Delete => Pending::Delete,
            Self::DrawFlash => Pending::DrawFlash,
            Self::Oversize => Pending::Oversize,
            Self::Align => Pending::Align,
            Self::QuickPart => Pending::QuickPart,
            Self::Connect => Pending::Connect,
            Self::Net => Pending::Net,
            Self::Via => Pending::Via,
            Self::Trim(mode) => Pending::Trim(mode),
        }
    }
}

impl From<Pending> for Command {
    fn from(pending: Pending) -> Self {
        match pending {
            Pending::Copy => Self::Copy,
            Pending::Rotate(degrees) => Self::Rotate(degrees),
            Pending::MirrorX => Self::MirrorX,
            Pending::MirrorY => Self::MirrorY,
            Pending::Delete => Self::Delete,
            Pending::DrawFlash => Self::DrawFlash,
            Pending::Oversize => Self::Oversize,
            Pending::Align => Self::Align,
            Pending::QuickPart => Self::QuickPart,
            Pending::Connect => Self::Connect,
            Pending::Net => Self::Net,
            Pending::Via => Self::Via,
            Pending::Trim(mode) => Self::Trim(mode),
        }
    }
}

/// What a chosen command starts with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Route {
    /// The command the canvas now waits for.
    pub(crate) pending: Pending,
    /// The objects it starts with: always none, whatever was selected.
    pub(crate) picks: Picks,
}

/// Routes a command chosen over `held` objects.
///
/// `held` is an argument on purpose. The route must be the same for zero, one
/// or a hundred selected objects, and the tests pass each number to prove it: a
/// command never applies to what happened to be selected before it was chosen.
pub(crate) fn route(command: Command, held: Picks) -> Route {
    let _ = held;
    Route {
        pending: command.pending(),
        picks: Picks::default(),
    }
}

/// The objects an armed command has collected.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Picks {
    /// The last object picked; the command's primary target.
    primary: Option<Hit>,
    /// The earlier picks.
    multi: Vec<Hit>,
}

impl Picks {
    /// Builds a collection from the shell's two selection slots.
    pub(crate) fn from_selection(primary: Option<Hit>, multi: Vec<Hit>) -> Self {
        Self { primary, multi }
    }

    /// How many objects the set holds.
    ///
    /// A box selection keeps its primary inside the list, while a click set
    /// keeps it outside; counting the primary only when the list lacks it is
    /// the same number in both.
    pub(crate) fn count(&self) -> usize {
        self.multi.len() + usize::from(self.primary.is_some_and(|hit| !self.multi.contains(&hit)))
    }

    /// Whether the set holds nothing.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.primary.is_none() && self.multi.is_empty()
    }

    /// Every object, primary last and without duplicates.
    pub(crate) fn hits(&self) -> Vec<Hit> {
        let mut hits = self.multi.clone();
        if let Some(hit) = self.primary
            && !hits.contains(&hit)
        {
            hits.push(hit);
        }
        hits
    }

    /// Every object as `(layer, object)`.
    pub(crate) fn targets(&self) -> Vec<(usize, usize)> {
        self.hits()
            .into_iter()
            .map(|hit| (hit.layer, hit.object))
            .collect()
    }

    /// The shell's two selection slots, which the route always leaves empty.
    pub(crate) fn into_selection(self) -> (Option<Hit>, Vec<Hit>) {
        (self.primary, self.multi)
    }

    /// Adds a pick, or removes one the set already holds.
    #[cfg(test)]
    pub(crate) fn collect(&mut self, hit: Hit) {
        toggle_hit(&mut self.primary, &mut self.multi, hit);
    }
}

/// Why a command cannot run with `count` collected objects, if it cannot.
///
/// The message names the count the command needs, so a wrong pick keeps the
/// set and says what is missing instead of applying to something it did not
/// ask for.
pub(crate) fn refusal(command: Pending, count: usize) -> Option<&'static str> {
    match command {
        // Align and the Trim line count their own clicks: neither is armed
        // over a collection, so an empty set is the state they start in, not a
        // refusal.
        Pending::Align | Pending::Trim(TrimMode::Line) => None,
        Pending::Via if count != 1 => Some("via-needs-selection"),
        Pending::Connect if count != 2 => Some("connect-two"),
        Pending::Trim(TrimMode::Object) if count != 1 => Some("cut-needs-trace"),
        Pending::Net if count == 0 => Some("net-needs-selection"),
        _ if count == 0 => Some("status-pending"),
        _ => None,
    }
}

/// Whether a collected object can join the command's set.
///
/// A click on the wrong kind is refused when it lands, not after the right
/// button: the command keeps its set and says what it accepts.
pub(crate) fn accepts(command: Pending, kind: ObjectKind) -> bool {
    match command {
        Pending::QuickPart | Pending::Via => kind == ObjectKind::Flash,
        Pending::Trim(TrimMode::Object) => matches!(
            kind,
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Region
        ),
        // Delete marks whatever the operator clicks. Every drawn kind is
        // deletable, not only the pads a flash is made from.
        Pending::Delete => matches!(
            kind,
            ObjectKind::Flash
                | ObjectKind::Trace
                | ObjectKind::Arc
                | ObjectKind::Polygon
                | ObjectKind::Region
        ),
        _ => true,
    }
}

/// The line a refused pick leaves in the status bar.
pub(crate) const fn refusal_key(command: Pending) -> &'static str {
    match command {
        Pending::QuickPart => "quick-needs-flash",
        Pending::Via => "via-needs-selection",
        Pending::Trim(TrimMode::Object) => "cut-needs-trace",
        _ => "status-pending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(layer: usize, object: usize) -> Hit {
        Hit { layer, object }
    }

    #[test]
    fn every_command_arms_over_an_empty_collection() {
        let held = Picks::from_selection(Some(hit(1, 1)), vec![hit(2, 2), hit(3, 3)]);
        for &command in Command::ALL {
            let route = route(command, held.clone());
            assert_eq!(route.pending, command.pending(), "{command:?}");
            assert!(
                route.picks.is_empty(),
                "{command:?} started with a stale selection"
            );
        }
    }

    #[test]
    fn a_selection_present_never_changes_the_route() {
        let none = route(Command::MirrorX, Picks::default());
        let one = route(
            Command::MirrorX,
            Picks::from_selection(Some(hit(4, 5)), vec![]),
        );
        let many = route(
            Command::MirrorX,
            Picks::from_selection(Some(hit(1, 1)), vec![hit(2, 2), hit(3, 3)]),
        );
        assert_eq!(none, one);
        assert_eq!(one, many);
    }

    #[test]
    fn a_mirror_applies_only_to_the_objects_it_collected() {
        let stale = Picks::from_selection(Some(hit(8, 9)), vec![hit(7, 6)]);
        let mut picks = route(Command::MirrorY, stale).picks;
        assert!(picks.is_empty());
        picks.collect(hit(2, 4));
        picks.collect(hit(5, 1));
        assert_eq!(picks.targets(), vec![(2, 4), (5, 1)]);
        assert_eq!(picks.count(), 2);
    }

    #[test]
    fn an_object_trim_applies_only_to_the_objects_it_collected() {
        let stale = Picks::from_selection(Some(hit(3, 1)), vec![]);
        let mut picks = route(Command::Trim(TrimMode::Object), stale).picks;
        assert!(picks.is_empty());
        picks.collect(hit(6, 2));
        assert_eq!(picks.targets(), vec![(6, 2)]);
    }

    #[test]
    fn a_pick_can_join_and_leave_the_collection() {
        let mut picks = Picks::default();
        picks.collect(hit(1, 1));
        picks.collect(hit(2, 2));
        assert_eq!(picks.count(), 2);
        picks.collect(hit(1, 1));
        assert_eq!(picks.targets(), vec![(2, 2)]);
    }

    #[test]
    fn the_wrong_number_of_objects_is_refused_with_its_reason() {
        assert_eq!(refusal(Pending::Connect, 1), Some("connect-two"));
        assert_eq!(refusal(Pending::Connect, 2), None);
        assert_eq!(
            refusal(Pending::Trim(TrimMode::Object), 0),
            Some("cut-needs-trace")
        );
        assert_eq!(refusal(Pending::Trim(TrimMode::Object), 1), None);
        assert_eq!(refusal(Pending::Via, 2), Some("via-needs-selection"));
        assert_eq!(refusal(Pending::Net, 0), Some("net-needs-selection"));
        assert_eq!(refusal(Pending::Net, 4), None);
        assert_eq!(refusal(Pending::MirrorX, 0), Some("status-pending"));
        assert_eq!(refusal(Pending::Align, 0), None);
        assert_eq!(
            refusal(Pending::Trim(TrimMode::Line), 0),
            None,
            "a trim line starts from an empty board, not a selection"
        );
        assert_eq!(
            refusal(Pending::Trim(TrimMode::Line), 3),
            None,
            "the line ignores the collection count"
        );
    }

    #[test]
    fn a_pick_of_the_wrong_kind_is_refused() {
        assert!(!accepts(Pending::QuickPart, ObjectKind::Trace));
        assert!(accepts(Pending::QuickPart, ObjectKind::Flash));
        assert!(accepts(Pending::Via, ObjectKind::Flash));
        assert!(accepts(Pending::Trim(TrimMode::Object), ObjectKind::Trace));
        assert!(accepts(Pending::Trim(TrimMode::Object), ObjectKind::Region));
        assert!(!accepts(Pending::Trim(TrimMode::Object), ObjectKind::Flash));
        assert_eq!(
            refusal_key(Pending::Trim(TrimMode::Object)),
            "cut-needs-trace",
            "the flash is refused with the wording the cut has always used"
        );
        assert!(
            accepts(Pending::Trim(TrimMode::Line), ObjectKind::Flash),
            "a line is not a collection and refuses no kind"
        );
        assert!(accepts(Pending::Delete, ObjectKind::Flash));
    }

    #[test]
    fn the_cut_is_one_command_with_two_modes_and_no_third_arm() {
        // A match, not a list: adding an arm without a mode stops compiling,
        // and the removed Cut arm cannot come back unnoticed.
        for pending in [
            Pending::Copy,
            Pending::Rotate(90.0),
            Pending::MirrorX,
            Pending::MirrorY,
            Pending::Delete,
            Pending::DrawFlash,
            Pending::Oversize,
            Pending::Align,
            Pending::QuickPart,
            Pending::Connect,
            Pending::Net,
            Pending::Via,
            Pending::Trim(TrimMode::Object),
            Pending::Trim(TrimMode::Line),
        ] {
            match pending {
                Pending::Trim(mode) => assert!(TrimMode::ALL.contains(&mode)),
                Pending::Copy
                | Pending::Rotate(_)
                | Pending::MirrorX
                | Pending::MirrorY
                | Pending::Delete
                | Pending::DrawFlash
                | Pending::Oversize
                | Pending::Align
                | Pending::QuickPart
                | Pending::Connect
                | Pending::Net
                | Pending::Via => {}
            }
        }
        assert_ne!(
            Pending::Trim(TrimMode::Object),
            Pending::Trim(TrimMode::Line),
            "the two modes are two gestures"
        );
    }

    #[test]
    fn delete_marks_every_object_kind() {
        for kind in [
            ObjectKind::Flash,
            ObjectKind::Trace,
            ObjectKind::Arc,
            ObjectKind::Polygon,
            ObjectKind::Region,
        ] {
            assert!(accepts(Pending::Delete, kind), "Delete refused a {kind:?}");
        }
    }
}
