//! One icon pack, one loader.
//!
//! Every icon the interface draws is an SVG file on a 24 × 24 canvas with a
//! white stroke; the widgets tint it with the theme, so one file serves both
//! palettes. The files are compiled into the binary, and a user can drop a file
//! with the same name into the icons folder kept beside the layout, which is
//! drawn instead - no rebuild, no plugin, just a file.
//!
//! The pack is deliberately flat and named by what an icon *means*, not by the
//! window that first used it: `fit` is the same icon on every toolbar.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

/// One icon of the pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    /// Four corner marks: fit the board to the window.
    Fit,
    /// Shield with a check: run DFM.
    Run,
    /// A checklist.
    Checklist,
    /// A netlist page.
    Netlist,
    /// Net nodes.
    Net,
    /// Two chain links.
    Connect,
    /// Scissors.
    Cut,
    /// A via with its drill.
    Via,
    /// A stack of copper.
    Copper,
    /// A spool of silk.
    Silk,
    /// A mask shield.
    Mask,
    /// A four-way move.
    Move,
    /// A polyline with marked ends.
    Draw,
    /// A trash can.
    Delete,
    /// A stencil sheet with a squeegee.
    Generate,
    /// An aperture outline with a plus.
    Aperture,
    /// A stack of stored apertures.
    Library,
    /// An arrow into a tray.
    Collect,
    /// A stamp pressing onto a layer.
    Apply,
    /// A saved recipe sheet.
    Recipe,
    /// A tag.
    Labels,
    /// An undo arrow.
    Undo,
    /// A redo arrow.
    Redo,
    /// A page with a plus: a new project.
    New,
    /// An open folder.
    Open,
    /// A clock: recently opened files.
    Recent,
    /// A floppy: save the project.
    Save,
    /// An arrow into a tray.
    Import,
    /// An arrow out of a tray.
    Export,
    /// A printer.
    Print,
    /// A power symbol.
    Quit,
    /// A magnifier.
    Find,
    /// Two pages.
    Copy,
    /// A quarter turn with an arrow.
    Rotate,
    /// Two halves about a dashed axis.
    Mirror,
    /// A crosshair.
    Origins,
    /// A gear.
    Preferences,
    /// An information mark.
    About,
    /// A ruler.
    Ruler,
    /// A plus.
    Plus,
    /// A page with lines.
    Report,
    /// A table.
    Table,
    /// A chip with its pins.
    Footprint,
    /// A part with two leads.
    Part,
    /// A film strip.
    Film,
    /// A cube: the 3D view.
    Cube,
    /// A stack of sheets.
    Stack,
    /// Two offset squares.
    Layers,
    /// Two arrows in a circle.
    Reset,
    /// Four squares.
    Workspaces,
    /// A question mark: help.
    Help,
}

impl Icon {
    /// Every icon, in the order the Preferences window lists them.
    pub(crate) const ALL: &'static [Self] = &[
        Self::Fit,
        Self::Run,
        Self::Checklist,
        Self::Netlist,
        Self::Net,
        Self::Connect,
        Self::Cut,
        Self::Via,
        Self::Copper,
        Self::Silk,
        Self::Mask,
        Self::Move,
        Self::Draw,
        Self::Delete,
        Self::Generate,
        Self::Aperture,
        Self::Library,
        Self::Collect,
        Self::Apply,
        Self::Recipe,
        Self::Labels,
        Self::Undo,
        Self::Redo,
        Self::Help,
        Self::New,
        Self::Open,
        Self::Recent,
        Self::Save,
        Self::Import,
        Self::Export,
        Self::Print,
        Self::Quit,
        Self::Find,
        Self::Copy,
        Self::Rotate,
        Self::Mirror,
        Self::Origins,
        Self::Preferences,
        Self::About,
        Self::Ruler,
        Self::Plus,
        Self::Report,
        Self::Table,
        Self::Footprint,
        Self::Part,
        Self::Film,
        Self::Cube,
        Self::Stack,
        Self::Layers,
        Self::Reset,
        Self::Workspaces,
    ];

    /// The file name a user's copy must carry, without the extension.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Fit => "fit",
            Self::Run => "run",
            Self::Checklist => "checklist",
            Self::Netlist => "netlist",
            Self::Net => "net",
            Self::Connect => "connect",
            Self::Cut => "cut",
            Self::Via => "via",
            Self::Copper => "copper",
            Self::Silk => "silk",
            Self::Mask => "mask",
            Self::Move => "move",
            Self::Draw => "draw",
            Self::Delete => "delete",
            Self::Generate => "generate",
            Self::Aperture => "aperture",
            Self::Library => "library",
            Self::Collect => "collect",
            Self::Apply => "apply",
            Self::Recipe => "recipe",
            Self::Labels => "labels",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::New => "new",
            Self::Open => "open",
            Self::Recent => "recent",
            Self::Save => "save",
            Self::Import => "import",
            Self::Export => "export",
            Self::Print => "print",
            Self::Quit => "quit",
            Self::Find => "find",
            Self::Copy => "copy",
            Self::Rotate => "rotate",
            Self::Mirror => "mirror",
            Self::Origins => "origins",
            Self::Preferences => "preferences",
            Self::About => "about",
            Self::Ruler => "ruler",
            Self::Plus => "plus",
            Self::Report => "report",
            Self::Table => "table",
            Self::Footprint => "footprint",
            Self::Part => "part",
            Self::Film => "film",
            Self::Cube => "cube",
            Self::Stack => "stack",
            Self::Layers => "layers",
            Self::Reset => "reset",
            Self::Workspaces => "workspaces",
            Self::Help => "help",
        }
    }

    /// The file compiled into the binary.
    fn bundled(self) -> &'static [u8] {
        match self {
            Self::Fit => include_bytes!("../assets/icons/fit.svg"),
            Self::Run => include_bytes!("../assets/icons/run.svg"),
            Self::Checklist => include_bytes!("../assets/icons/checklist.svg"),
            Self::Netlist => include_bytes!("../assets/icons/netlist.svg"),
            Self::Net => include_bytes!("../assets/icons/net.svg"),
            Self::Connect => include_bytes!("../assets/icons/connect.svg"),
            Self::Cut => include_bytes!("../assets/icons/cut.svg"),
            Self::Via => include_bytes!("../assets/icons/via.svg"),
            Self::Copper => include_bytes!("../assets/icons/copper.svg"),
            Self::Silk => include_bytes!("../assets/icons/silk.svg"),
            Self::Mask => include_bytes!("../assets/icons/mask.svg"),
            Self::Move => include_bytes!("../assets/icons/move.svg"),
            Self::Draw => include_bytes!("../assets/icons/draw.svg"),
            Self::Delete => include_bytes!("../assets/icons/delete.svg"),
            Self::Generate => include_bytes!("../assets/icons/generate.svg"),
            Self::Aperture => include_bytes!("../assets/icons/aperture.svg"),
            Self::Library => include_bytes!("../assets/icons/library.svg"),
            Self::Collect => include_bytes!("../assets/icons/collect.svg"),
            Self::Apply => include_bytes!("../assets/icons/apply.svg"),
            Self::Recipe => include_bytes!("../assets/icons/recipe.svg"),
            Self::Labels => include_bytes!("../assets/icons/labels.svg"),
            Self::Undo => include_bytes!("../assets/icons/undo.svg"),
            Self::Redo => include_bytes!("../assets/icons/redo.svg"),
            Self::New => include_bytes!("../assets/icons/new.svg"),
            Self::Open => include_bytes!("../assets/icons/open.svg"),
            Self::Recent => include_bytes!("../assets/icons/recent.svg"),
            Self::Save => include_bytes!("../assets/icons/save.svg"),
            Self::Import => include_bytes!("../assets/icons/import.svg"),
            Self::Export => include_bytes!("../assets/icons/export.svg"),
            Self::Print => include_bytes!("../assets/icons/print.svg"),
            Self::Quit => include_bytes!("../assets/icons/quit.svg"),
            Self::Find => include_bytes!("../assets/icons/find.svg"),
            Self::Copy => include_bytes!("../assets/icons/copy.svg"),
            Self::Rotate => include_bytes!("../assets/icons/rotate.svg"),
            Self::Mirror => include_bytes!("../assets/icons/mirror.svg"),
            Self::Origins => include_bytes!("../assets/icons/origins.svg"),
            Self::Preferences => include_bytes!("../assets/icons/preferences.svg"),
            Self::About => include_bytes!("../assets/icons/about.svg"),
            Self::Ruler => include_bytes!("../assets/icons/ruler.svg"),
            Self::Plus => include_bytes!("../assets/icons/plus.svg"),
            Self::Report => include_bytes!("../assets/icons/report.svg"),
            Self::Table => include_bytes!("../assets/icons/table.svg"),
            Self::Footprint => include_bytes!("../assets/icons/footprint.svg"),
            Self::Part => include_bytes!("../assets/icons/part.svg"),
            Self::Film => include_bytes!("../assets/icons/film.svg"),
            Self::Cube => include_bytes!("../assets/icons/cube.svg"),
            Self::Stack => include_bytes!("../assets/icons/stack.svg"),
            Self::Layers => include_bytes!("../assets/icons/layers.svg"),
            Self::Reset => include_bytes!("../assets/icons/reset.svg"),
            Self::Workspaces => include_bytes!("../assets/icons/workspaces.svg"),
            Self::Help => include_bytes!("../assets/icons/help.svg"),
        }
    }
}

/// Where an icon currently comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// The file compiled into the binary.
    Bundled,
    /// A file the user put in the icons folder.
    Custom,
}

/// The icons in force: the bundled set, with the user's files on top.
pub(crate) struct IconPack {
    /// Files found in the icons folder, by icon name.
    custom: BTreeMap<&'static str, Arc<[u8]>>,
    /// Where those files live; `None` when the platform has no config folder.
    folder: Option<PathBuf>,
    /// Bumped on every reload, so a texture drawn from old bytes is not reused.
    generation: u64,
}

impl IconPack {
    /// Reads the icons folder and builds the pack.
    ///
    /// A missing or unreadable folder is not an error: the bundled set is the
    /// pack, and the folder is where a user's copies would go.
    pub(crate) fn load() -> Self {
        let folder = crate::layout::icons_dir();
        let mut pack = Self {
            custom: BTreeMap::new(),
            generation: 0,
            folder,
        };
        pack.reload();
        pack
    }

    /// Re-reads the icons folder.
    pub(crate) fn reload(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.custom.clear();
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("svg") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let Some(icon) = Icon::ALL.iter().copied().find(|icon| icon.name() == stem) else {
                // A file for an icon this build does not have is left alone:
                // it may belong to a newer version, and deleting it would lose
                // the user's work.
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.is_empty() {
                continue;
            }
            self.custom.insert(icon.name(), Arc::from(bytes));
        }
    }

    /// The folder a user's copies are read from.
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Where the icon in force comes from.
    pub(crate) fn source(&self, icon: Icon) -> Source {
        if self.custom.contains_key(icon.name()) {
            Source::Custom
        } else {
            Source::Bundled
        }
    }

    /// The bytes the icon is drawn from.
    fn bytes(&self, icon: Icon) -> Arc<[u8]> {
        match self.custom.get(icon.name()) {
            Some(bytes) => bytes.clone(),
            None => Arc::from(icon.bundled()),
        }
    }

    /// The icon as an image, ready to tint and size.
    pub(crate) fn image(&self, icon: Icon) -> egui::Image<'static> {
        // The URI carries the generation: egui caches a rasterised texture by
        // URI, so a reload has to look like a different file or the old
        // drawing would stay on screen.
        let uri = format!(
            "bytes://etcharion/icons/{}/{}.svg",
            icon.name(),
            self.generation
        );
        egui::Image::new(egui::ImageSource::Bytes {
            uri: std::borrow::Cow::Owned(uri),
            bytes: egui::load::Bytes::from(self.bytes(icon)),
        })
    }

    /// Writes the bundled drawing into the icons folder for editing.
    ///
    /// Returns the file the user now owns; the caller opens the folder, so the
    /// next step is in whatever editor they already have.
    pub(crate) fn save_copy(&self, icon: Icon) -> std::io::Result<PathBuf> {
        let folder = self
            .folder
            .clone()
            .ok_or_else(|| std::io::Error::other("no config folder"))?;
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}.svg", icon.name()));
        std::fs::write(&path, icon.bundled())?;
        Ok(path)
    }

    /// Removes the user's copy, so the bundled drawing comes back.
    pub(crate) fn reset(&mut self, icon: Icon) -> std::io::Result<bool> {
        let Some(folder) = self.folder.clone() else {
            return Ok(false);
        };
        let path = folder.join(format!("{}.svg", icon.name()));
        match std::fs::remove_file(&path) {
            Ok(()) => {
                self.reload();
                Ok(true)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// How many icons the user has replaced.
    pub(crate) fn custom_count(&self) -> usize {
        self.custom.len()
    }
}
