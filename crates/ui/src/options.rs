//! The options a window launch hands to the shell.
//!
//! Kept apart from `lib.rs` so the public type and its defaults can be read
//! without scrolling past the shell's field list.

use etcharion_render::GpuPreference;

/// Options for the shell.
#[derive(Clone, Debug)]
pub struct ViewOptions {
    /// Which GPU to ask for.
    pub preference: GpuPreference,
    /// Window title.
    pub title: String,
    /// Interface language.
    pub language: String,
    /// Request vertical sync.
    pub vsync: bool,
    /// Close the window after this many frames and print a summary, for
    /// measurement runs.
    pub exit_after: Option<u32>,
    /// Multiplier applied to the fit scale, so a run can start zoomed in.
    pub zoom: f32,
    /// Show D-code labels at startup.
    pub labels: bool,
    /// Record nothing in the recent lists and persist no path from this session
    /// into the layout file.
    pub no_recent: bool,
    /// Short git hash the binary was built from, or `unknown`.
    pub commit: &'static str,
    /// Date of that commit, or `unknown`.
    pub built: &'static str,
    /// What About prints as the version: the release, else the stage.
    pub version: &'static str,
    /// Sources that came with the board, for saving a project.
    pub sources: Vec<etcharion_project::SourceFile>,
    /// Where the board came from, if the command line named it.
    pub path: Option<std::path::PathBuf>,
    /// Paths to open once the window exists, instead of before it: a large
    /// board takes minutes to read, so the window opens empty and shows the
    /// load in progress.
    pub open: Vec<std::path::PathBuf>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            title: "Etcharion".to_owned(),
            language: "en".to_owned(),
            vsync: true,
            exit_after: None,
            zoom: 1.0,
            labels: false,
            no_recent: false,
            commit: "unknown",
            built: "unknown",
            version: "unknown",
            sources: Vec::new(),
            path: None,
            open: Vec::new(),
        }
    }
}
