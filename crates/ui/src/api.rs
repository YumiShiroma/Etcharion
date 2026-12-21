//! Types the application passes into the interface.

use std::sync::Arc;

use etcharion_model::Board;
use etcharion_render::{BoardGpu, Scene};
use serde::{Deserialize, Serialize};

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

/// Units a written file may use.
///
/// There is no separate inch choice: a file is either millimetres or mils, and
/// mil is the inch form of the file with a mil grid for the figures. DXF carries
/// mils as a unit of its own; Gerber and Excellon have only inches, so their
/// writers convert.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportUnits {
    /// Millimetres.
    #[default]
    Mm,
    /// Mils: the file is written in inches, the figures read in mils.
    Mil,
}

/// How a Gerber package names its files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GerberNames {
    /// After the layer's own name, as it was imported.
    #[default]
    AsIs,
    /// Protel extensions: `.gtl`, `.gbl`, `.gts`, …
    Protel,
    /// KiCad names: `-F_Cu`, `-B_Paste`, `-Edge_Cuts`, … with `.gbr`.
    Kicad,
}

/// Zero suppression of a fixed-format Excellon file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillZeros {
    /// Decimal coordinates; zeros carry no meaning.
    #[default]
    Decimal,
    /// Leading zeros written, fixed format.
    Leading,
    /// Trailing zeros written, fixed format.
    Trailing,
}

/// Fractional digits of a Gerber coordinate; the integer part is always four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GerberPrecision {
    /// 4:4, 0.1 µm per unit.
    Four,
    /// 4:5, 0.01 µm per unit.
    Five,
    /// 4:6, one nanometre per unit, the model's own resolution.
    #[default]
    Six,
}

/// The fixed number format of a drill file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillFormat {
    /// Follow the units: 3:3 in millimetres, 2:4 in inches.
    #[default]
    Auto,
    /// Two integer digits and four decimals: 0.0001 in, 0.1 mil.
    TwoFour,
    /// Three integer digits and three decimals: 0.001 mm.
    ThreeThree,
}

/// Whether the plated and non-plated holes share one Excellon file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillFiles {
    /// One file per drill layer, as the board holds them.
    #[default]
    Separate,
    /// One file with plated and non-plated sections.
    Single,
}

/// How an oval hole is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillSlots {
    /// A routed path (`G00`/`G01`).
    #[default]
    Routed,
    /// A `G85` slot.
    G85,
}

/// What each export format writes.
///
/// The defaults are the bytes the writers produced before the options existed,
/// so a package written without touching the dialog stays where the golden
/// tests pin it. Every field is defaulted on its own, so a file written by a
/// later build that gains a key still opens here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOptions {
    /// How a Gerber package names its files.
    #[serde(default)]
    pub gerber_names: GerberNames,
    /// Write the layer's X2 attributes beside polarity and the generator.
    #[serde(default = "x2_on")]
    pub x2_attributes: bool,
    /// Units of the Gerber files.
    #[serde(default)]
    pub gerber_units: ExportUnits,
    /// Digits after the point of a Gerber coordinate.
    #[serde(default)]
    pub gerber_precision: GerberPrecision,
    /// Units of the Excellon files.
    #[serde(default)]
    pub drill_units: ExportUnits,
    /// Zero suppression of a fixed-format drill file.
    #[serde(default)]
    pub drill_zeros: DrillZeros,
    /// The integer and decimal digits of a drill coordinate.
    #[serde(default)]
    pub drill_format: DrillFormat,
    /// One file per drill layer, or one for the whole board.
    #[serde(default)]
    pub drill_files: DrillFiles,
    /// How an oval hole is written.
    #[serde(default)]
    pub drill_slots: DrillSlots,
    /// Units of the DXF drawing.
    #[serde(default)]
    pub dxf_units: ExportUnits,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            gerber_names: GerberNames::AsIs,
            x2_attributes: true,
            gerber_units: ExportUnits::Mm,
            gerber_precision: GerberPrecision::Six,
            drill_units: ExportUnits::Mm,
            drill_zeros: DrillZeros::Decimal,
            drill_format: DrillFormat::Auto,
            drill_files: DrillFiles::Separate,
            drill_slots: DrillSlots::Routed,
            dxf_units: ExportUnits::Mm,
        }
    }
}

/// Serde default for a switch that is on.
fn x2_on() -> bool {
    true
}

/// Writes a board to a path.
///
/// The writers live in the application, which owns the parser crates; the
/// interface only chooses the format and the layers. The third and fourth
/// arguments are the stencil frame and the fiducial layer, already placed on the
/// stencil datum: the frame is tooling and the fiducials are board data, but
/// both are written beside the paste rather than appended to the board the
/// window opened, and only the stencil writer consumes them. The options carry
/// what the dialog and the CLI chose: units, names and the drill layout.
pub type ExportHook = Arc<
    dyn Fn(
            &Board,
            &[usize],
            Option<etcharion_model::Layer>,
            Option<etcharion_model::Layer>,
            ExportFormat,
            ExportOptions,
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
pub type LoadResult = Result<(OpenedBoard, Scene, BoardGpu), OpenError>;

/// Why a load from the interface stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// An ordinary failure; the text is shown as the status line.
    Message(String),
    /// The project has a password slot and needs the password to open.
    PasswordRequired,
    /// The supplied password did not unlock the project.
    WrongPassword,
}

/// Marker the application loader returns for a protected project.
pub const PASSWORD_REQUIRED_MESSAGE: &str =
    "this project is password-protected (use --password-file or ETCHARION_PROJECT_PASSWORD_FILE)";
/// Marker the application loader returns for a wrong password.
pub const WRONG_PASSWORD_MESSAGE: &str =
    "wrong password (check --password-file or ETCHARION_PROJECT_PASSWORD_FILE)";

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
    /// The stored panel board the archive carried, if it did.
    pub panel: Option<etcharion_project::PanelDocument>,
    /// Film compensation the archive was written with, if it was.
    pub film: Option<etcharion_ops::FilmNote>,
    /// The stencil document the archive carried, if it did.
    pub stencil: Option<Board>,
}

/// What an import starts from: the open document and the copies it carries.
///
/// An import rewrites the source board; the panel, its specification and the
/// stencil copy are documents of their own and travel through unchanged.
pub struct OpenBase {
    /// The board the import joins.
    pub board: Arc<Board>,
    /// Its display name.
    pub name: String,
    /// The panel specification, when the job has an array.
    pub panel_spec: Option<etcharion_ops::PanelSpec>,
    /// The stored panel board, when there is one.
    pub panel: Option<etcharion_project::PanelDocument>,
    /// The stencil copy, when there is one.
    pub stencil: Option<Arc<Board>>,
}

/// Opens a path from the interface, supplied by the application.
///
/// The parsers live in `etcharion-app`; the interface must not know Gerber from
/// ODB++, so the loader arrives as a function.
pub type OpenHook = Arc<
    dyn Fn(&[std::path::PathBuf], Option<OpenBase>, Option<&str>) -> Result<OpenedBoard, OpenError>
        + Send
        + Sync,
>;
