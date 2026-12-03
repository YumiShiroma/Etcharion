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
use etcharion_model::LayerSide;

/// An edit the operator chooses before choosing its objects.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Command {
    /// Duplicate the collected objects in place.
    Copy,
    /// Rotate the collected objects around the mode datum.
    Rotate(f64),
    /// Mirror the collected objects across the vertical axis.
    MirrorX,
    /// Mirror the collected objects across the horizontal axis.
    MirrorY,
    /// Delete the collected objects.
    Delete,
    /// Delete the collected parts.
    DeletePart,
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
    /// Collect copper pads and open the stencil aperture on them.
    StencilAperture,
    /// Collect pad flashes onto the stencil's fiducial layer.
    CollectFiducials,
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
        Self::DeletePart,
        Self::DrawFlash,
        Self::Oversize,
        Self::Align,
        Self::QuickPart,
        Self::Connect,
        Self::Net,
        Self::Via,
        Self::Trim(TrimMode::Object),
        Self::Trim(TrimMode::Line),
        Self::StencilAperture,
        Self::CollectFiducials,
    ];

    /// The waiting state the picking loop and the status line share.
    pub(crate) const fn pending(self) -> Pending {
        match self {
            Self::Copy => Pending::Copy,
            Self::Rotate(degrees) => Pending::Rotate(degrees),
            Self::MirrorX => Pending::MirrorX,
            Self::MirrorY => Pending::MirrorY,
            Self::Delete => Pending::Delete,
            Self::DeletePart => Pending::DeletePart,
            Self::DrawFlash => Pending::DrawFlash,
            Self::Oversize => Pending::Oversize,
            Self::Align => Pending::Align,
            Self::QuickPart => Pending::QuickPart,
            Self::Connect => Pending::Connect,
            Self::Net => Pending::Net,
            Self::Via => Pending::Via,
            Self::Trim(mode) => Pending::Trim(mode),
            Self::StencilAperture => Pending::StencilAperture,
            Self::CollectFiducials => Pending::CollectFiducials,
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
            Pending::DeletePart => Self::DeletePart,
            Pending::DrawFlash => Self::DrawFlash,
            Pending::Oversize => Self::Oversize,
            Pending::Align => Self::Align,
            Pending::QuickPart => Self::QuickPart,
            Pending::Connect => Self::Connect,
            Pending::Net => Self::Net,
            Pending::Via => Self::Via,
            Pending::Trim(mode) => Self::Trim(mode),
            Pending::StencilAperture => Self::StencilAperture,
            Pending::CollectFiducials => Self::CollectFiducials,
        }
    }
}

/// The layer an object sits on, for a command whose rule reads the side too.
///
/// Most commands accept a kind wherever it lives; the stencil aperture takes
/// only a flash on an outer copper layer, so the side travels with the kind.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerClass {
    /// The coarse layer kind.
    pub(crate) kind: LayerKind,
    /// The side the layer names.
    pub(crate) side: LayerSide,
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

    /// Every object as `(layer, object)`, primary first.
    ///
    /// A window is seeded from the pointer's last pick, then the earlier ones,
    /// so the pad the operator finished on owns the fields. The route hands the
    /// window this list; it never reads the shell's selection slots again.
    pub(crate) fn seed_order(&self) -> Vec<(usize, usize)> {
        let mut hits = self.hits();
        if let Some(primary) = self.primary {
            hits.retain(|other| *other != primary);
            hits.insert(0, primary);
        }
        hits.into_iter()
            .map(|hit| (hit.layer, hit.object))
            .collect()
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

/// Whether a command applies the filtered object list.
///
/// Rotate, Mirror, Oversize, DrawFlash and Copy read `selection_list`, which
/// the layer, aperture and net filter narrows; the rest read the unfiltered
/// picks, because a mark or a window is the operator's own decision.
pub(crate) const fn uses_filtered(command: Pending) -> bool {
    matches!(
        command,
        Pending::Copy
            | Pending::Rotate(_)
            | Pending::MirrorX
            | Pending::MirrorY
            | Pending::Oversize
            | Pending::DrawFlash
    )
}

/// The collection a command's confirmation must count.
///
/// A part set lives beside the board selection, so a part command that counted
/// the board slots would refuse every confirmation the operator collected. A
/// filtered board command counts what the filter lets through, so the number
/// in the status line is the number the command will move.
pub(crate) const fn confirmation_count(
    command: Pending,
    parts: usize,
    selection: usize,
    visible: usize,
) -> usize {
    if matches!(command, Pending::DeletePart) {
        parts
    } else if uses_filtered(command) {
        visible
    } else {
        selection
    }
}

/// The refusal a confirmation shows, counting what the command will apply.
///
/// A non-empty set that the filter hides is its own answer: saying "select
/// objects" over picked objects leaves the operator looking for a click that
/// already happened.
pub(crate) fn confirmation_refusal(
    command: Pending,
    parts: usize,
    selection: usize,
    visible: usize,
) -> Option<&'static str> {
    let count = confirmation_count(command, parts, selection, visible);
    if uses_filtered(command) && count == 0 && selection > 0 {
        return Some("status-filter-hides-picks");
    }
    refusal(command, count)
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
        // The window needs at least one pad; the command stays armed so the
        // missing click can still land.
        Pending::StencilAperture if count == 0 => Some("stencil-aperture-empty"),
        Pending::CollectFiducials if count == 0 => Some("fiducial-needs-flash"),
        Pending::Via if count != 1 => Some("via-needs-selection"),
        Pending::Connect if count != 2 => Some("connect-two"),
        Pending::Trim(TrimMode::Object) if count != 1 => Some("cut-needs-trace"),
        Pending::Net if count == 0 => Some("net-needs-selection"),
        Pending::DeletePart if count == 0 => Some("part-delete-needs-part"),
        _ if count == 0 => Some("status-pending"),
        _ => None,
    }
}

/// Whether a collected object can join the command's set.
///
/// A click on the wrong kind is refused when it lands, not after the right
/// button: the command keeps its set and says what it accepts.
pub(crate) fn accepts(command: Pending, kind: ObjectKind, layer: LayerClass) -> bool {
    match command {
        // A paste opening is cut over a pad the stencil can reach: a flash on
        // top or bottom copper. A silkscreen mark, a pour or an inner layer
        // names no outer pad and would ask for an opening nobody can print.
        Pending::StencilAperture => {
            kind == ObjectKind::Flash
                && layer.kind == LayerKind::Copper
                && matches!(layer.side, LayerSide::Top | LayerSide::Bottom)
        }
        Pending::QuickPart | Pending::Via => kind == ObjectKind::Flash,
        // The fiducial collection copies the pad's own aperture, so only a
        // flash can join; a trace or a pour would name no opening to copy.
        Pending::CollectFiducials => kind == ObjectKind::Flash,
        Pending::Trim(TrimMode::Object) => matches!(
            kind,
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Region
        ),
        // A part is not a board object: the table and a pad click collect it
        // by its own index, so no object kind joins this set.
        Pending::DeletePart => false,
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
        Pending::StencilAperture => "stencil-aperture-needs-pad",
        Pending::CollectFiducials => "fiducial-needs-flash",
        Pending::QuickPart => "quick-needs-flash",
        Pending::Via => "via-needs-selection",
        Pending::Trim(TrimMode::Object) => "cut-needs-trace",
        Pending::DeletePart => "part-delete-needs-part",
        _ => "status-pending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(layer: usize, object: usize) -> Hit {
        Hit { layer, object }
    }

    fn layer(kind: LayerKind, side: LayerSide) -> LayerClass {
        LayerClass { kind, side }
    }

    fn outer(side: LayerSide) -> LayerClass {
        layer(LayerKind::Copper, side)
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
        let copper = outer(LayerSide::Top);
        assert!(!accepts(Pending::QuickPart, ObjectKind::Trace, copper));
        assert!(accepts(Pending::QuickPart, ObjectKind::Flash, copper));
        assert!(accepts(Pending::Via, ObjectKind::Flash, copper));
        assert!(accepts(
            Pending::Trim(TrimMode::Object),
            ObjectKind::Trace,
            copper
        ));
        assert!(accepts(
            Pending::Trim(TrimMode::Object),
            ObjectKind::Region,
            copper
        ));
        assert!(!accepts(
            Pending::Trim(TrimMode::Object),
            ObjectKind::Flash,
            copper
        ));
        assert_eq!(
            refusal_key(Pending::Trim(TrimMode::Object)),
            "cut-needs-trace",
            "the flash is refused with the wording the cut has always used"
        );
        assert!(
            accepts(Pending::Trim(TrimMode::Line), ObjectKind::Flash, copper),
            "a line is not a collection and refuses no kind"
        );
        assert!(accepts(Pending::Delete, ObjectKind::Flash, copper));
    }

    #[test]
    fn the_stencil_aperture_takes_only_a_flash_on_outer_copper() {
        for side in [LayerSide::Top, LayerSide::Bottom] {
            assert!(
                accepts(Pending::StencilAperture, ObjectKind::Flash, outer(side)),
                "a pad on {side:?} copper builds an opening"
            );
        }
        assert!(
            !accepts(
                Pending::StencilAperture,
                ObjectKind::Trace,
                outer(LayerSide::Top)
            ),
            "a trace is not a flash"
        );
        assert!(
            !accepts(
                Pending::StencilAperture,
                ObjectKind::Region,
                outer(LayerSide::Top)
            ),
            "a pour is not a pad"
        );
        for refused in [
            layer(LayerKind::Copper, LayerSide::Inner),
            layer(LayerKind::Silkscreen, LayerSide::Top),
            layer(LayerKind::Paste, LayerSide::Top),
        ] {
            assert!(
                !accepts(Pending::StencilAperture, ObjectKind::Flash, refused),
                "a flash on {refused:?} has no printable outer pad"
            );
        }
        assert_eq!(
            refusal_key(Pending::StencilAperture),
            "stencil-aperture-needs-pad",
            "the click says what it accepts"
        );
    }

    #[test]
    fn the_fiducial_collection_takes_flashes_and_refuses_the_rest() {
        let copper = outer(LayerSide::Top);
        assert!(accepts(
            Pending::CollectFiducials,
            ObjectKind::Flash,
            copper
        ));
        assert!(!accepts(
            Pending::CollectFiducials,
            ObjectKind::Trace,
            copper
        ));
        assert_eq!(
            refusal(Pending::CollectFiducials, 0),
            Some("fiducial-needs-flash")
        );
        assert_eq!(refusal(Pending::CollectFiducials, 1), None);
        assert_eq!(
            refusal_key(Pending::CollectFiducials),
            "fiducial-needs-flash"
        );
    }

    #[test]
    fn an_empty_stencil_aperture_is_refused_and_a_collected_pad_is_not() {
        assert_eq!(
            refusal(Pending::StencilAperture, 0),
            Some("stencil-aperture-empty")
        );
        assert_eq!(refusal(Pending::StencilAperture, 1), None);
        assert_eq!(refusal(Pending::StencilAperture, 4), None);
    }

    #[test]
    fn the_stencil_window_is_seeded_primary_first_from_the_collected_pads() {
        let mut picks = Picks::default();
        assert!(picks.seed_order().is_empty());
        picks.collect(hit(0, 1));
        picks.collect(hit(1, 2));
        assert_eq!(
            picks.seed_order(),
            vec![(1, 2), (0, 1)],
            "the last pick seeds the window, the earlier ones follow"
        );
    }

    #[test]
    fn an_armed_stencil_aperture_ignores_a_selection_made_before_it() {
        let stale = Picks::from_selection(Some(hit(0, 1)), vec![hit(1, 2)]);
        let mut picks = route(Command::StencilAperture, stale).picks;
        assert!(picks.is_empty(), "arming started with the old selection");
        picks.collect(hit(0, 3));
        picks.collect(hit(1, 4));
        assert_eq!(picks.count(), 2);
        picks.collect(hit(0, 3));
        assert_eq!(
            picks.targets(),
            vec![(1, 4)],
            "a second click takes the pad back out"
        );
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
            Pending::DeletePart,
            Pending::DrawFlash,
            Pending::Oversize,
            Pending::Align,
            Pending::QuickPart,
            Pending::Connect,
            Pending::Net,
            Pending::Via,
            Pending::Trim(TrimMode::Object),
            Pending::Trim(TrimMode::Line),
            Pending::StencilAperture,
            Pending::CollectFiducials,
        ] {
            match pending {
                Pending::Trim(mode) => assert!(TrimMode::ALL.contains(&mode)),
                Pending::Copy
                | Pending::Rotate(_)
                | Pending::MirrorX
                | Pending::MirrorY
                | Pending::Delete
                | Pending::DeletePart
                | Pending::DrawFlash
                | Pending::Oversize
                | Pending::Align
                | Pending::QuickPart
                | Pending::Connect
                | Pending::Net
                | Pending::Via
                | Pending::StencilAperture
                | Pending::CollectFiducials => {}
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
            assert!(
                accepts(
                    Pending::Delete,
                    kind,
                    LayerClass {
                        kind: LayerKind::Copper,
                        side: LayerSide::Top,
                    }
                ),
                "Delete refused a {kind:?}"
            );
        }
    }

    #[test]
    fn a_part_delete_counts_the_part_set_not_the_board_slots() {
        assert_eq!(confirmation_count(Pending::DeletePart, 2, 0, 0), 2);
        assert_eq!(
            confirmation_refusal(Pending::DeletePart, 2, 0, 0),
            None,
            "two collected parts are a confirmable set"
        );
        assert_eq!(
            confirmation_refusal(Pending::DeletePart, 0, 0, 0),
            Some("part-delete-needs-part")
        );
    }

    #[test]
    fn a_filtered_command_counts_what_the_filter_shows() {
        assert_eq!(confirmation_count(Pending::Rotate(90.0), 0, 2, 1), 1);
        assert_eq!(
            confirmation_refusal(Pending::Rotate(90.0), 0, 2, 1),
            None,
            "one visible object moves"
        );
        assert_eq!(
            confirmation_refusal(Pending::MirrorX, 0, 2, 0),
            Some("status-filter-hides-picks"),
            "picking on a hidden layer says the filter hides the set"
        );
        assert_eq!(
            confirmation_refusal(Pending::DrawFlash, 0, 0, 0),
            Some("status-pending"),
            "no picks at all is still the ordinary empty answer"
        );
        assert_eq!(
            confirmation_count(Pending::Delete, 0, 2, 0),
            2,
            "Delete uses the marks as collected, not the filter"
        );
    }
}
