//! Applying the command that waits for its objects.
//!
//! The arming side lives with each entry point; this module is the confirm
//! side. Splitting it out keeps the shell's state transitions together and
//! leaves the count the right button checks next to the branch that applies it.

use super::*;

impl Shell {
    /// Arms Rotate for the document in front.
    ///
    /// The built panel turns tabs, the source board turns objects, and the
    /// ribbon, the menu and both rotate keys reach this one decision so they
    /// cannot arm different documents.
    pub(crate) fn arm_rotate(&mut self, degrees: f64) {
        if self.tab_tools_in_front() {
            self.rotate_selected_tab();
        } else {
            self.arm_command(Command::Rotate(degrees));
        }
    }

    /// Runs the command that was waiting for its objects.
    ///
    /// Called when the right button confirms the picks, never on a single pick:
    /// a command that needs several objects must not fire after the first one.
    pub(crate) fn apply_pending(&mut self) {
        let Some(command) = self.pending else {
            return;
        };
        // Alignment counts its own picks: one object per layer, and the right
        // button only confirms when both are there.
        if command == Pending::Align && !self.align_ready() {
            self.saved = Some(self.localizer.tr("align-pick-more"));
            return;
        }
        // A trim line needs both clicks before the right button can apply it;
        // one end stays armed so the missing click can still land.
        if command == Pending::Trim(TrimMode::Line) && !self.trim_ready() {
            self.saved = Some(self.localizer.tr("trim-needs-two"));
            return;
        }
        // The count is the collection the command will apply, not whatever the
        // shell's board slots happen to hold: a part command reads the part
        // table's picks, and a filtered command reads what the filter lets
        // through.
        if let Some(key) = commands::confirmation_refusal(
            command,
            self.editors.part_picks.len(),
            self.selection_count(),
            self.selection_list().len(),
        ) {
            self.saved = Some(self.localizer.tr(key));
            return;
        }
        self.note_action(format!("command: {command:?}"));
        self.pending = None;
        match command {
            Pending::Copy => self.begin_copy_flow(),
            Pending::Rotate(degrees) => self.edit_selected(EditAction::Rotate(degrees), 0.0),
            Pending::MirrorX => self.edit_selected(EditAction::MirrorX, 0.0),
            Pending::MirrorY => self.edit_selected(EditAction::MirrorY, 0.0),
            Pending::Delete => {
                self.delete_selected_objects();
            }
            Pending::DeletePart => {
                self.delete_selected_parts();
            }
            Pending::DrawFlash => self.draw_selection_to_flash(),
            Pending::Oversize => self.apply_oversize(),
            Pending::Align => self.apply_align(),
            Pending::QuickPart => self.begin_quick_part(),
            Pending::Connect => self.open_connect_repair(),
            Pending::Net => self.open_net_repair(),
            Pending::Via => self.open_via_repair(),
            Pending::Trim(TrimMode::Object) => self.open_cut_repair(),
            Pending::Trim(TrimMode::Line) => self.apply_trim_line(),
            Pending::StencilAperture => {
                // The window takes the collected pads with it; the shell's
                // selection slots play no part in what it shows.
                let pads = self.picks().seed_order();
                self.open_stencil_aperture(pads);
                self.clear_selection();
            }
            Pending::CollectFiducials => self.collect_fiducial_picks(),
        }
    }
}
