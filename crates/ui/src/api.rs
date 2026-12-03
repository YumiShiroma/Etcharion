//! Types the application passes into the interface.

use std::sync::Arc;

use etcharion_model::Board;
use etcharion_render::{BoardGpu, Scene};

/// A format the export dialog can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// One Gerber or Excellon file per selected layer.
    Gerber,
    /// The paste layers as Gerber, read from the stencil datum.
    ///
    /// The Stencil mode exports the same Gerber files as [`ExportFormat::Gerber`]
    /// but writes their coordinates from the stencil origin, or from the space
    /// origin when the stencil job has none.
    StencilGerber,
    /// The whole board as an ODB++ job.
    Odb,
    /// The whole board as IPC-2581.
    Ipc,
    /// Every drill layer as Excellon.
    NcDrill,
    /// The selected layers as one 2D DXF drawing.
    Dxf,
}

/// Writes a board to a path.
///
/// The writers live in the application, which owns the parser crates; the
/// interface only chooses the format and the layers. The third and fourth
/// arguments are the stencil frame and the fiducial layer, already placed on the
/// stencil datum: the frame is tooling and the fiducials are board data, but
/// both are written beside the paste rather than appended to the board the
/// window opened, and only the stencil writer consumes them.
pub type ExportHook = Arc<
    dyn Fn(
            &Board,
            &[usize],
            Option<etcharion_model::Layer>,
            Option<etcharion_model::Layer>,
            ExportFormat,
            &std::path::Path,
            &crate::jobs::Progress,
        ) -> Result<usize, String>
        + Send
        + Sync,
>;

/// Where the plot sits on the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintPlacement {
    /// In the middle of the page.
    #[default]
    Centre,
    /// Top left of the margin box.
    TopLeft,
    /// Bottom left of the margin box.
    BottomLeft,
    /// Top right of the margin box.
    TopRight,
    /// Bottom right of the margin box.
    BottomRight,
}

impl PrintPlacement {
    /// Every choice, in the dialog's order.
    pub const ALL: [Self; 5] = [
        Self::Centre,
        Self::TopLeft,
        Self::BottomLeft,
        Self::TopRight,
        Self::BottomRight,
    ];

    /// Translation key for the label.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Centre => "placement-centre",
            Self::TopLeft => "placement-top-left",
            Self::BottomLeft => "placement-bottom-left",
            Self::TopRight => "placement-top-right",
            Self::BottomRight => "placement-bottom-right",
        }
    }
}

/// What the print dialog asks for.
#[derive(Clone, Debug)]
pub struct PrintOptions {
    /// Layers to plot, in draw order.
    pub layers: Vec<usize>,
    /// Colour from the layer palette, or black.
    pub colour: bool,
    /// Where the plot sits on the sheet.
    pub placement: PrintPlacement,
    /// Landscape instead of portrait.
    pub landscape: bool,
    /// Percentage of the fit-to-page scale.
    pub scale: f32,
    /// One page per selected layer instead of one page for all.
    pub separate: bool,
    /// Rotation in degrees: 0, 90, 180 or 270, counter-clockwise.
    pub rotate: u16,
    /// Mirror the plot horizontally.
    pub mirror: bool,
    /// Split the plot across as many sheets as it takes.
    pub tile: bool,
    /// Where the PDF goes.
    pub path: std::path::PathBuf,
    /// Send the plot to the default printer instead of writing the file.
    pub printer: bool,
}

/// A board read and its GPU buffers built, ready to install.
pub type LoadResult = Result<(OpenedBoard, Scene, BoardGpu), String>;

/// Writes the selected layers as a PDF.
pub type PrintHook = Arc<dyn Fn(&Board, &PrintOptions) -> Result<usize, String> + Send + Sync>;

/// A board opened through the application loader.
pub struct OpenedBoard {
    /// Parsed board.
    pub board: Board,
    /// Display name, usually the file or directory name.
    pub name: String,
    /// Sources that came with it, for saving a project.
    pub sources: Vec<etcharion_project::SourceFile>,
    /// Panel specification stored in the archive, if it had one.
    pub panel_spec: Option<etcharion_ops::PanelSpec>,
    /// Film compensation the archive was written with, if it was.
    pub film: Option<etcharion_ops::FilmNote>,
}

/// Opens a path from the interface, supplied by the application.
///
/// The parsers live in `etcharion-app`; the interface must not know Gerber from
/// ODB++, so the loader arrives as a function.
pub type OpenHook = Arc<
    dyn Fn(&[std::path::PathBuf], Option<(Arc<Board>, String)>) -> Result<OpenedBoard, String>
        + Send
        + Sync,
>;
