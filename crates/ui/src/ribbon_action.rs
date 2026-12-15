//! What each ribbon entry is called, draws, and does in which mode.
//!
//! Split from `ribbon.rs` so the arrangement logic and the action table stay
//! under the file limit; the enum itself stays there.

use super::*;

impl RibbonAction {
    /// Every entry, in the order a fresh session sees them.
    pub(crate) const ALL: [Self; 64] = [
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
        Self::Tool(Tool::Trim),
        Self::Tool(Tool::Via),
        Self::Tool(Tool::FocusCopper),
        Self::Tool(Tool::FocusSilk),
        Self::Tool(Tool::FocusMask),
        Self::Tool(Tool::DrawTrace),
        Self::Tool(Tool::Pour),
        Self::Tool(Tool::GeneratePaste),
        Self::Tool(Tool::NewAperture),
        Self::Tool(Tool::StencilAperture),
        Self::Tool(Tool::FiducialLayer),
        Self::Tool(Tool::CollectFiducials),
        Self::Tool(Tool::ApertureLibrary),
        Self::Tool(Tool::Collect),
        Self::Tool(Tool::NewFootprint),
        Self::Tool(Tool::Apply),
        Self::Tool(Tool::SaveRecipe),
        Self::Tool(Tool::BuildPanel),
        Self::Tool(Tool::PlaceTab),
        Self::Tool(Tool::SelectTabs),
        Self::Tool(Tool::RotateTabs),
        Self::Tool(Tool::DeleteTabs),
        Self::Tool(Tool::Labels),
        Self::DrawFlash,
        Self::AddFlash,
        Self::AddText,
        Self::AddPolygon,
        Self::AddCircle,
        Self::AddEllipse,
        Self::AddArc,
        Self::Recognise,
        Self::Parts,
        Self::Film,
        Self::Find,
        Self::SaveAs,
        Self::Export,
        Self::Print,
        Self::Workspaces,
        Self::Preferences,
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
            Self::DrawFlash => "draw_flash",
            Self::AddFlash => "add_flash",
            Self::AddText => "add_text",
            Self::AddPolygon => "add_polygon",
            Self::AddCircle => "add_circle",
            Self::AddEllipse => "add_ellipse",
            Self::AddArc => "add_arc",
            Self::Recognise => "recognise",
            Self::Parts => "parts",
            Self::Film => "film",
            Self::Find => "find",
            Self::SaveAs => "save_as",
            Self::Export => "export",
            Self::Print => "print",
            Self::Workspaces => "workspaces",
            Self::Preferences => "preferences",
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
            Self::DrawFlash | Self::AddFlash => Icon::Flash,
            Self::AddText => Icon::Text,
            Self::AddPolygon => Icon::Polygon,
            Self::AddCircle => crate::round::RoundKind::Circle.icon(),
            Self::AddEllipse => crate::round::RoundKind::Ellipse.icon(),
            Self::AddArc => crate::round::RoundKind::Arc.icon(),
            Self::Recognise | Self::Find => Icon::Find,
            Self::Parts => Icon::Parts,
            Self::Film => Icon::Film,
            Self::SaveAs => Icon::Save,
            Self::Export => Icon::Export,
            Self::Print => Icon::Print,
            Self::Workspaces => Icon::Workspaces,
            Self::Preferences => Icon::Preferences,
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
            Self::DrawFlash => "action-draw-flash",
            Self::AddFlash => "action-add-flash",
            Self::AddText => "action-add-text",
            Self::AddPolygon => "action-add-polygon",
            Self::AddCircle => crate::round::RoundKind::Circle.label_key(),
            Self::AddEllipse => crate::round::RoundKind::Ellipse.label_key(),
            Self::AddArc => crate::round::RoundKind::Arc.label_key(),
            Self::Recognise => "action-recognise",
            Self::Parts => "action-parts",
            Self::Film => "panel-film",
            Self::Find => "action-find",
            Self::SaveAs => "action-save-as",
            Self::Export => "action-export",
            Self::Print => "action-print",
            Self::Workspaces => "action-workspaces",
            Self::Preferences => "menu-preferences",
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
            Self::Find => Some(Shortcut::Find),
            Self::SaveAs => Some(Shortcut::SaveAs),
            Self::Preferences => Some(Shortcut::Preferences),
            Self::DrawFlash
            | Self::AddFlash
            | Self::AddText
            | Self::AddPolygon
            | Self::AddCircle
            | Self::AddEllipse
            | Self::AddArc
            | Self::Recognise
            | Self::Parts
            | Self::Film
            | Self::Export
            | Self::Print
            | Self::Workspaces => None,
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
            Self::DrawFlash
            | Self::AddFlash
            | Self::AddText
            | Self::AddPolygon
            | Self::AddCircle
            | Self::AddEllipse
            | Self::AddArc => "draw",
            Self::Find => "edit",
            Self::SaveAs | Self::Export | Self::Print => "file",
            Self::Recognise | Self::Parts | Self::Film | Self::Workspaces | Self::Preferences => {
                "windows"
            }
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
            // Trim edits the board in front: the source in CAM, DFM and
            // Stencil, the stored array in Panel.
            Self::Tool(Tool::Trim) => true,
            // The datum and the measure tool act on whatever board is in front,
            // and every mode has one; the layer align edits that same board.
            //
            // Measure is the exception: DFM is a report, and a measurement
            // drawn into its checklist column is not one of its rows. The
            // predicate is a hint for the ribbon factory; the menus and the
            // palette are not restricted by it.
            Self::Measure => !matches!(mode, Mode::Dfm),
            Self::Origins => true,
            Self::Align => true,
            Self::Oversize | Self::QuickPart => matches!(mode, Mode::Cam | Mode::Panelize),
            Self::Report | Self::Tool(Tool::NewFootprint) => matches!(mode, Mode::Cam),
            // These edit the board in front: the source or the stored panel in
            // CAM, DFM, Stencil and Panel. A panel tab is edited by its own
            // tools, but the array is a board like any other now.
            Self::Copy | Self::Mirror => true,
            Self::Rotate => true,
            Self::Tool(Tool::Move) => true,
            Self::Tool(Tool::Delete) => true,
            Self::Tool(Tool::Pour) => matches!(mode, Mode::Cam | Mode::Dfm),
            Self::Tool(Tool::Stackup) => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Dfm) => matches!(mode, Mode::Dfm | Mode::Panelize),
            Self::Tool(
                Tool::Checklist
                | Tool::ExtractNets
                | Tool::Net
                | Tool::Connect
                | Tool::Via
                | Tool::FocusCopper
                | Tool::FocusSilk
                | Tool::FocusMask
                | Tool::DrawTrace,
            ) => matches!(mode, Mode::Dfm),
            Self::Tool(Tool::NewAperture | Tool::ApertureLibrary) => {
                matches!(mode, Mode::Stencil | Mode::Panelize)
            }
            Self::Tool(
                Tool::GeneratePaste
                | Tool::StencilAperture
                | Tool::FiducialLayer
                | Tool::CollectFiducials
                | Tool::Collect
                | Tool::Apply
                | Tool::SaveRecipe
                | Tool::Labels,
            ) => matches!(mode, Mode::Stencil),
            Self::Tool(
                Tool::BuildPanel
                | Tool::PlaceTab
                | Tool::SelectTabs
                | Tool::RotateTabs
                | Tool::DeleteTabs,
            ) => matches!(mode, Mode::Panelize),
            // The placement menu is disabled in DFM; every other menu row is
            // offered in every mode.
            Self::AddFlash
            | Self::AddText
            | Self::AddPolygon
            | Self::AddCircle
            | Self::AddEllipse
            | Self::AddArc => !matches!(mode, Mode::Dfm),
            Self::DrawFlash
            | Self::Recognise
            | Self::Parts
            | Self::Film
            | Self::Find
            | Self::SaveAs
            | Self::Export
            | Self::Print
            | Self::Workspaces
            | Self::Preferences => true,
        }
    }

    /// The hint a ribbon cell shows instead of the shortcut.
    pub(crate) fn hint_key(self) -> Option<&'static str> {
        match self {
            Self::Rotate => Some("hint-rotate"),
            Self::DrawFlash => Some("hint-tool-pick"),
            Self::AddFlash => Some("flash-hint"),
            Self::AddText => Some("text-hint"),
            Self::AddPolygon => Some("polygon-hint"),
            Self::AddCircle => Some(crate::round::RoundKind::Circle.hint_key()),
            Self::AddEllipse => Some(crate::round::RoundKind::Ellipse.hint_key()),
            Self::AddArc => Some(crate::round::RoundKind::Arc.hint_key()),
            Self::Recognise => Some("recognise-hint"),
            _ => None,
        }
    }
}

/// A window a ribbon entry opens, shared by the menus so both routes set the
/// same flag.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RibbonWindow {
    /// The aperture recognition window.
    Recognition,
    /// The Parts window.
    Parts,
    /// Film compensation.
    Film,
    /// The workspace manager.
    Workspaces,
    /// Preferences.
    Preferences,
}

impl RibbonAction {
    /// The window this entry opens, when it opens one.
    pub(crate) const fn window(self) -> Option<RibbonWindow> {
        match self {
            Self::Recognise => Some(RibbonWindow::Recognition),
            Self::Parts => Some(RibbonWindow::Parts),
            Self::Film => Some(RibbonWindow::Film),
            Self::Workspaces => Some(RibbonWindow::Workspaces),
            Self::Preferences => Some(RibbonWindow::Preferences),
            _ => None,
        }
    }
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
        Tool::PlaceTab => "place_tab",
        Tool::SelectTabs => "select_tabs",
        Tool::RotateTabs => "rotate_tabs",
        Tool::DeleteTabs => "delete_tabs",
        Tool::Collect => "collect",
        Tool::NewAperture => "new_aperture",
        Tool::StencilAperture => "stencil_aperture",
        Tool::FiducialLayer => "fiducial_layer",
        Tool::CollectFiducials => "collect_fiducials",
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
        Tool::Trim => "trim_line",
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
        Tool::RotateTabs => Some(Shortcut::RotateTab),
        // The contextual Delete key arms this tool on the panel, but it is the
        // same key the board Delete tool advertises. The tab tool keeps no
        // second hint of its own rather than claiming the board's binding.
        Tool::DeleteTabs => None,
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
        | Tool::Via
        | Tool::DrawTrace => "review",
        Tool::Pour
        | Tool::GeneratePaste
        | Tool::SaveRecipe
        | Tool::BuildPanel
        | Tool::PlaceTab
        | Tool::SelectTabs
        | Tool::RotateTabs
        | Tool::DeleteTabs
        | Tool::NewAperture
        | Tool::StencilAperture
        | Tool::FiducialLayer
        | Tool::CollectFiducials
        | Tool::ApertureLibrary
        | Tool::Collect
        | Tool::Apply => "output",
        Tool::NewFootprint => "library",
        Tool::Undo | Tool::Redo => "history",
        Tool::Move | Tool::Delete | Tool::Trim => "edit",
    }
}
