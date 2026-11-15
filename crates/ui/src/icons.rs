//! One icon pack, one loader.
//!
//! Every icon the interface draws is an SVG file on a 24 × 24 canvas with a
//! white stroke; the widgets tint it with the theme, so one file serves both
//! palettes. The files are compiled into the binary, and a user can drop a file
//! with the same name into the icons folder kept beside the layout, which is
//! drawn instead - no rebuild, no plugin, just a file.
//!
//! The folder is read when the window opens and whenever the Preferences page
//! asks it to; a file that appears while the program runs needs that Reload.
//!
//! The pack is deliberately flat and named by what an icon *means*, not by the
//! window that first used it: `fit` is the same icon on every toolbar.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

/// A file larger than this is not an icon; it is a mistake worth reporting.
const MAX_ICON_BYTES: u64 = 256 * 1024;

/// Declares the pack: one line per icon, and the four lists that have to agree
/// about it - the enum, the order, the file name and the bundled bytes - are
/// written from that one line.
macro_rules! pack {
    ($( $variant:ident => $name:literal, $doc:literal; )*) => {
        /// One icon of the pack.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Icon {
            $( #[doc = $doc] $variant, )*
        }

        impl Icon {
            /// Every icon, in the order the Preferences window lists them.
            pub(crate) const ALL: &'static [Self] = &[ $( Self::$variant, )* ];

            /// The file name a user's copy must carry, without the extension.
            pub(crate) fn name(self) -> &'static str {
                match self { $( Self::$variant => $name, )* }
            }

            /// The file compiled into the binary.
            fn bundled(self) -> &'static [u8] {
                match self {
                    $( Self::$variant => include_bytes!(concat!(
                        "../assets/icons/", $name, ".svg"
                    )), )*
                }
            }
        }
    };
}

pack! {
    Fit => "fit", "Four corner marks: fit the board to the window.";
    Run => "run", "Shield with a check: run DFM.";
    Checklist => "checklist", "A checklist.";
    Netlist => "netlist", "A netlist page.";
    Net => "net", "Net nodes.";
    Connect => "connect", "Two chain links.";
    Cut => "cut", "Scissors.";
    Via => "via", "A via with its drill.";
    Copper => "copper", "A stack of copper.";
    Silk => "silk", "A spool of silk.";
    Mask => "mask", "A mask shield.";
    Move => "move", "A four-way move.";
    Draw => "draw", "A polyline with marked ends.";
    Polygon => "polygon", "A closed polygon: the contour tool.";
    Flash => "flash", "A pad flash: a square with its opening.";
    Text => "text", "A capital T: a text tool.";
    Trace => "trace", "A routed trace with its bend.";
    Delete => "delete", "A trash can.";
    Generate => "generate", "A stencil sheet with a squeegee.";
    Aperture => "aperture", "An aperture outline with a plus.";
    Library => "library", "A stack of stored apertures.";
    Collect => "collect", "An arrow into a tray.";
    Apply => "apply", "A stamp pressing onto a layer.";
    Recipe => "recipe", "A saved recipe sheet.";
    Labels => "labels", "A tag.";
    Undo => "undo", "An undo arrow.";
    Redo => "redo", "A redo arrow.";
    New => "new", "A page with a plus: a new project.";
    Open => "open", "An open folder.";
    Recent => "recent", "A clock: recently opened files.";
    Save => "save", "A floppy: save the project.";
    Import => "import", "An arrow into a tray.";
    Export => "export", "An arrow out of a tray.";
    Print => "print", "A printer.";
    Quit => "quit", "A power symbol.";
    Find => "find", "A magnifier: find and filter.";
    Recognise => "recognise", "A shape seen through corner brackets: recognise apertures.";
    Copy => "copy", "Two pages.";
    Rotate => "rotate", "A quarter turn with an arrow.";
    Mirror => "mirror", "Two halves about a dashed axis.";
    MirrorX => "mirror-x", "Two halves about a vertical axis.";
    MirrorY => "mirror-y", "Two halves about a horizontal axis.";
    Origins => "origins", "A crosshair.";
    SpaceOrigin => "space-origin", "A framed cross: the space origin.";
    GridOrigin => "grid-origin", "A lattice: the grid origin.";
    FilmBoxOrigin => "film-box-origin", "A film frame: the film box origin.";
    PanelArrayOrigin => "panel-array-origin", "One marked cell of four: the array origin.";
    DatumOrigin => "datum-origin", "A ring with ticks: place the datum origin.";
    ResetOrigins => "reset-origins", "An arrow round a point: reset the origins.";
    Preferences => "preferences", "A gear.";
    About => "about", "An information mark.";
    Ruler => "ruler", "A ruler.";
    Plus => "plus", "A plus.";
    Report => "report", "A page with lines.";
    Table => "table", "A table.";
    Footprint => "footprint", "A chip with its pins.";
    Part => "part", "A part with two leads.";
    Parts => "parts", "Two parts side by side: the parts list.";
    Film => "film", "A film strip.";
    Stack => "stack", "A stack of sheets.";
    Layers => "layers", "Two offset squares.";
    Reset => "reset", "Two arrows in a circle.";
    Oversize => "oversize", "A shape with arrows growing out of it.";
    Align => "align", "Two bars beside a guide line.";
    Workspaces => "workspaces", "Four squares.";
    Help => "help", "A question mark: help.";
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
    custom: Drawings,
    /// Files that carry an icon's name but cannot be drawn, and why.
    broken: Refusals,
    /// The URI each icon is drawn under, rebuilt when the folder is read.
    uris: BTreeMap<&'static str, String>,
    /// Where those files live; `None` when the platform has no config folder.
    folder: Option<PathBuf>,
    /// Bumped on every read, so a texture drawn from the old bytes is dropped.
    generation: u64,
}

impl IconPack {
    /// Reads the icons folder and builds the pack.
    ///
    /// A missing or unreadable folder is not an error: the bundled set is the
    /// pack, and the folder is where a user's copies would go.
    pub(crate) fn load(ctx: &egui::Context) -> Self {
        let mut pack = Self::at(crate::layout::icons_dir());
        pack.refresh(Some(ctx));
        pack
    }

    /// A pack over one folder, without a context to forget images in.
    ///
    /// This is the seam the tests use: nothing here touches the real config
    /// folder or an egui context.
    pub(crate) fn at(folder: Option<PathBuf>) -> Self {
        let mut pack = Self {
            custom: BTreeMap::new(),
            broken: BTreeMap::new(),
            uris: BTreeMap::new(),
            folder,
            generation: 0,
        };
        pack.refresh(None);
        pack
    }

    /// Re-reads the icons folder, dropping the textures of the old read.
    pub(crate) fn reload(&mut self, ctx: &egui::Context) {
        self.refresh(Some(ctx));
    }

    /// Reads the folder into a fresh map and swaps it in only if the read
    /// worked: a transient failure must not wipe the user's icons from the
    /// picture.
    ///
    /// The URIs are rebuilt even when there is no folder at all - a machine
    /// with no config directory still draws the bundled pack, and an empty map
    /// of names would leave every icon without a URI, which is how the first
    /// version of this drew warning triangles instead of pictures.
    fn refresh(&mut self, ctx: Option<&egui::Context>) {
        if let Some(read) = self.folder.as_deref().and_then(read_folder) {
            self.custom = read.0;
            self.broken = read.1;
        }
        if let Some(ctx) = ctx {
            for uri in self.uris.values() {
                ctx.forget_image(uri);
            }
        }
        self.generation = self.generation.wrapping_add(1);
        self.uris = Icon::ALL
            .iter()
            .map(|icon| {
                (
                    icon.name(),
                    format!(
                        "bytes://etcharion/icons/{}/{}.svg",
                        icon.name(),
                        self.generation
                    ),
                )
            })
            .collect();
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

    /// Why a file with this icon's name is not drawn, when one was refused.
    pub(crate) fn broken(&self, icon: Icon) -> Option<&'static str> {
        self.broken.get(icon.name()).copied()
    }

    /// How many icons the user has replaced.
    pub(crate) fn custom_count(&self) -> usize {
        self.custom.len()
    }

    /// The icon as an image, ready to tint and size.
    pub(crate) fn image(&self, icon: Icon) -> egui::Image<'static> {
        // The URI carries the generation: egui caches a rasterised texture by
        // URI, so a reload has to look like a different file or the old drawing
        // would stay on screen. The URI and the bytes themselves are made once
        // per read, so a menu drawn every frame costs a clone and nothing else.
        let uri = self
            .uris
            .get(icon.name())
            .cloned()
            .unwrap_or_else(|| format!("bytes://etcharion/icons/{}.svg", icon.name()));
        let bytes = match self.custom.get(icon.name()) {
            Some(bytes) => egui::load::Bytes::Shared(bytes.clone()),
            None => egui::load::Bytes::Static(icon.bundled()),
        };
        egui::Image::new(egui::ImageSource::Bytes {
            uri: std::borrow::Cow::Owned(uri),
            bytes,
        })
    }

    /// Writes the bundled drawing into the icons folder for editing.
    ///
    /// Never replaces a file: a copy already there is the user's work, and the
    /// caller is told so. Returns the file that now exists.
    pub(crate) fn save_copy(&self, icon: Icon) -> std::io::Result<PathBuf> {
        let folder = self
            .folder
            .clone()
            .ok_or_else(|| std::io::Error::other("no config folder"))?;
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}.svg", icon.name()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        std::io::Write::write_all(&mut file, icon.bundled())?;
        Ok(path)
    }

    /// Removes the user's copy, so the bundled drawing comes back.
    pub(crate) fn reset(&mut self, icon: Icon, ctx: &egui::Context) -> std::io::Result<bool> {
        let Some(folder) = self.folder.clone() else {
            return Ok(false);
        };
        let path = folder.join(format!("{}.svg", icon.name()));
        let removed = match std::fs::remove_file(&path) {
            Ok(()) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error),
        };
        // Either way the folder is read again: a file that vanished while the
        // window was open must stop being drawn.
        self.refresh(Some(ctx));
        Ok(removed)
    }
}

/// The drawings a folder holds, by icon name.
type Drawings = BTreeMap<&'static str, Arc<[u8]>>;

/// Why the files of a folder are not drawn, by icon name.
type Refusals = BTreeMap<&'static str, &'static str>;

/// The files in one folder, or `None` when the folder cannot be read.
///
/// A missing folder is the ordinary case, not an error: it is where a user's
/// copies would go.
fn read_folder(folder: &Path) -> Option<(Drawings, Refusals)> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut custom = BTreeMap::new();
    let mut broken = BTreeMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
        {
            continue;
        }
        let Some(icon) = named_icon(&path) else {
            // A file for an icon this build does not have is left alone: it
            // may belong to a newer version, and deleting it would lose the
            // user's work.
            continue;
        };
        match usable(&path) {
            Ok(bytes) => {
                custom.insert(icon.name(), bytes);
            }
            Err(reason) => {
                broken.insert(icon.name(), reason);
            }
        }
    }
    Some((custom, broken))
}

/// The icon a file is named after, if this build has one.
fn named_icon(path: &Path) -> Option<Icon> {
    let stem = path.file_stem()?.to_str()?;
    Icon::ALL.iter().copied().find(|icon| icon.name() == stem)
}

/// The bytes of a file that can be drawn, or the reason it cannot.
fn usable(path: &Path) -> Result<Arc<[u8]>, &'static str> {
    let meta = std::fs::metadata(path).map_err(|_| "prefs-icons-broken")?;
    if meta.len() == 0 {
        return Err("prefs-icons-empty");
    }
    if meta.len() > MAX_ICON_BYTES {
        return Err("prefs-icons-too-big");
    }
    let bytes = std::fs::read(path).map_err(|_| "prefs-icons-broken")?;
    if !bytes.windows(4).any(|window| window == b"<svg") {
        return Err("prefs-icons-not-svg");
    }
    Ok(Arc::from(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own; the name keeps parallel tests apart.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("etcharion-icons-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    #[test]
    fn every_icon_has_one_name_and_one_drawing() {
        let mut names: Vec<&str> = Icon::ALL.iter().map(|icon| icon.name()).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "two icons share a file name");
        for icon in Icon::ALL {
            let svg = icon.bundled();
            assert!(!svg.is_empty(), "{} has no drawing", icon.name());
            assert!(
                svg.windows(4).any(|window| window == b"<svg"),
                "{} is not an SVG",
                icon.name()
            );
        }
    }

    #[test]
    fn a_pack_with_no_folder_still_names_its_icons() {
        // The regression this guards: an empty name map left every icon with no
        // URI, and egui drew a warning triangle for all of them.
        let pack = IconPack::at(None);
        for icon in Icon::ALL {
            let uri = pack
                .uris
                .get(icon.name())
                .unwrap_or_else(|| panic!("{} has no uri", icon.name()));
            assert!(uri.ends_with(".svg"), "{uri}");
        }
    }

    #[test]
    fn a_bundled_icon_loads() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let pack = IconPack::at(None);
        match pack
            .image(Icon::Fit)
            .load_for_size(&ctx, egui::vec2(16.0, 16.0))
        {
            Ok(_) => {}
            Err(error) => panic!("the icon does not load: {error:?}"),
        }
    }

    #[test]
    fn a_file_with_an_icon_name_becomes_custom() {
        let dir = scratch("custom");
        std::fs::write(dir.join("fit.svg"), "<svg></svg>").expect("a drawing");
        let pack = IconPack::at(Some(dir.clone()));
        assert_eq!(pack.source(Icon::Fit), Source::Custom);
        assert_eq!(pack.custom_count(), 1);
        assert_eq!(pack.broken(Icon::Fit), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_cannot_be_drawn_is_reported_and_not_used() {
        let dir = scratch("refused");
        std::fs::write(dir.join("fit.svg"), "").expect("an empty file");
        std::fs::write(dir.join("run.svg"), "not an icon").expect("a text file");
        std::fs::write(dir.join("nope.svg"), "<svg></svg>").expect("an unknown icon");
        let pack = IconPack::at(Some(dir.clone()));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
        assert_eq!(pack.broken(Icon::Fit), Some("prefs-icons-empty"));
        assert_eq!(pack.broken(Icon::Run), Some("prefs-icons-not-svg"));
        assert_eq!(pack.custom_count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_copy_never_replaces_a_file() {
        let dir = scratch("copy");
        let pack = IconPack::at(Some(dir.clone()));
        assert!(pack.save_copy(Icon::Fit).is_ok());
        let error = pack.save_copy(Icon::Fit).expect_err("the second copy");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reset_brings_the_bundled_drawing_back() {
        let dir = scratch("reset");
        std::fs::write(dir.join("fit.svg"), "<svg></svg>").expect("a drawing");
        let mut pack = IconPack::at(Some(dir.clone()));
        assert_eq!(pack.source(Icon::Fit), Source::Custom);
        let ctx = egui::Context::default();
        assert!(pack.reset(Icon::Fit, &ctx).expect("a reset"));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
        // A second reset finds nothing to remove and still tells the truth.
        assert!(!pack.reset(Icon::Fit, &ctx).expect("a second reset"));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
        let _ = std::fs::remove_dir_all(dir);
    }
}
