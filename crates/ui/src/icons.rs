//! One icon pack, one loader.
//!
//! Every icon the interface draws is an SVG file on a 24 × 24 canvas with a
//! white stroke; the widgets tint it with the theme, so one file serves both
//! palettes. The files are compiled into the binary, and a user can replace
//! them with a pack: one `.zip` holding `manifest.json` and one
//! `icons/<key>.svg` per icon, imported from Preferences and kept beside the
//! layout. The pack is read at startup and whenever it is imported or removed;
//! the built-in drawings stay in the binary, so a missing, old or broken pack
//! never leaves a blank toolbar.
//!
//! The pack is deliberately flat and named by what an icon *means*, not by the
//! window that first used it: `fit` is the same icon on every toolbar. The
//! format is `docs/icons.md`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

/// A file larger than this is not an icon; it is a mistake worth reporting.
const MAX_ICON_BYTES: u64 = 256 * 1024;

/// The manifest at the root of a pack.
const MANIFEST: &str = "manifest.json";

/// The directory the manifest's drawings live in.
const ICON_DIR: &str = "icons/";

/// The only manifest version this build reads.
const VERSION: u64 = 1;

/// Side of the square each pack drawing is rasterised to.
///
/// The largest use is the ribbon's Large icon step: a 17-point glyph times 1.25
/// is 21.25 points, and at a 4x display with the interface at its 1.4 ceiling
/// that is 119 device pixels. 128 leaves the Large picture native at that
/// extreme while keeping one packed texture per icon small.
const RASTER: u32 = 128;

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
    Select => "select", "An arrow cursor: pick objects or a box.";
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
    Drive => "drive", "A storage drive: a root, a volume or a stick.";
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
    Fiducial => "fiducial", "A ring with a crosshair: the stencil fiducial layer.";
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
    /// A drawing the active pack carries.
    Pack,
}

/// The name and version a pack's manifest reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackInfo {
    /// The name the manifest gives the pack.
    pub(crate) name: String,
    /// The manifest version this build read.
    pub(crate) version: u64,
}

/// The icons in force: the bundled set, with the active pack's drawings on top.
pub(crate) struct IconPack {
    /// Rasterised drawings, by icon name.
    icons: BTreeMap<&'static str, Arc<egui::ColorImage>>,
    /// Keys the manifest names, whether or not a drawing loaded for them.
    keys: BTreeSet<&'static str>,
    /// Keys the pack carries but cannot draw, and why.
    broken: BTreeMap<&'static str, String>,
    /// Textures made from `icons`, built on first use and dropped on refresh.
    textures: RefCell<BTreeMap<&'static str, egui::TextureHandle>>,
    /// What the manifest says, when a pack is in force.
    info: Option<PackInfo>,
    /// Why the pack as a whole was not read, when it was not.
    error: Option<String>,
    /// The archive a pack would live in; `None` when there is no config folder.
    archive: Option<PathBuf>,
}

impl IconPack {
    /// Reads the pack kept in the config folder, if there is one.
    pub(crate) fn load() -> Self {
        Self::at(crate::layout::icons_zip())
    }

    /// A pack over one archive, without an egui context.
    ///
    /// This is the seam the tests use: nothing here touches the real config
    /// folder or an egui context.
    pub(crate) fn at(archive: Option<PathBuf>) -> Self {
        let mut pack = Self {
            icons: BTreeMap::new(),
            keys: BTreeSet::new(),
            broken: BTreeMap::new(),
            textures: RefCell::new(BTreeMap::new()),
            info: None,
            error: None,
            archive,
        };
        pack.refresh();
        pack
    }

    /// Reads the archive into fresh maps and swaps them in only if the read
    /// worked: a transient failure must not wipe the user's icons from the
    /// picture.
    ///
    /// A pack that is absent is the ordinary case; a pack that is present but
    /// cannot be read falls back to the built-in drawings with the reason kept
    /// for Preferences.
    fn refresh(&mut self) {
        self.textures.get_mut().clear();
        self.icons.clear();
        self.keys.clear();
        self.broken.clear();
        self.info = None;
        self.error = None;
        let Some(path) = self.archive.clone() else {
            return;
        };
        match std::fs::metadata(&path) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                self.error = Some(format!("cannot read {}: {error}", path.display()));
                return;
            }
        }
        match read_pack(&path) {
            Ok(loaded) => {
                self.icons = loaded.icons;
                self.keys = loaded.keys;
                self.broken = loaded.broken;
                self.info = Some(loaded.info);
            }
            Err(error) => self.error = Some(format!("{}: {error}", path.display())),
        }
    }

    /// The archive the pack is read from.
    pub(crate) fn archive(&self) -> Option<&Path> {
        self.archive.as_deref()
    }

    /// The active pack's name and version, when one is in force.
    pub(crate) fn info(&self) -> Option<&PackInfo> {
        self.info.as_ref()
    }

    /// Why the pack was not read, when it was not.
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Where the icon in force comes from.
    pub(crate) fn source(&self, icon: Icon) -> Source {
        if self.icons.contains_key(icon.name()) {
            Source::Pack
        } else {
            Source::Bundled
        }
    }

    /// Whether the manifest names this key, whether or not a drawing loaded.
    pub(crate) fn manifest_has(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    /// Why a drawing with this icon's key is not used, when one was refused.
    pub(crate) fn broken(&self, icon: Icon) -> Option<&str> {
        self.broken.get(icon.name()).map(String::as_str)
    }

    /// The icon as an image, ready to tint and size.
    pub(crate) fn image(&self, ctx: &egui::Context, icon: Icon) -> egui::Image<'static> {
        match self.icons.get(icon.name()) {
            Some(drawing) => {
                let texture = self.texture(ctx, icon, drawing);
                egui::Image::from_texture(egui::load::SizedTexture::new(
                    texture,
                    egui::vec2(RASTER as f32, RASTER as f32),
                ))
            }
            None => egui::Image::new(egui::ImageSource::Bytes {
                uri: std::borrow::Cow::Owned(format!(
                    "bytes://etcharion/icons/{}.svg",
                    icon.name()
                )),
                bytes: egui::load::Bytes::Static(icon.bundled()),
            }),
        }
    }

    /// The texture for a pack drawing, made once per read and kept until the
    /// next refresh.
    fn texture(
        &self,
        ctx: &egui::Context,
        icon: Icon,
        drawing: &Arc<egui::ColorImage>,
    ) -> egui::TextureId {
        let mut textures = self.textures.borrow_mut();
        if let Some(handle) = textures.get(icon.name()) {
            return handle.id();
        }
        let handle = ctx.load_texture(
            format!("etcharion/pack/{}/{}.svg", icon.name(), icon.name()),
            Arc::clone(drawing),
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        textures.insert(icon.name(), handle);
        id
    }

    /// Installs `source` as the pack, replacing every icon at once.
    ///
    /// The source is read and every drawing it names is rasterised before the
    /// installed file is touched, so a refused archive leaves the previous pack
    /// in force. The installed file is written beside the old one and renamed
    /// over it, which is one atomic replacement.
    ///
    /// # Errors
    ///
    /// Returns the reason when the source cannot be read, is refused by the
    /// archive rules, names a drawing that cannot be parsed (the key is in the
    /// message), or cannot be installed.
    pub(crate) fn import(&mut self, source: &Path) -> Result<(), String> {
        let loaded = read_pack(source)?;
        if let Some((key, why)) = loaded.broken.iter().next() {
            return Err(format!("`{key}` refused: {why}"));
        }
        let Some(target) = self.archive.clone() else {
            return Err("no config folder on this system".to_owned());
        };
        let parent = target
            .parent()
            .ok_or_else(|| format!("{} has no folder", target.display()))?;
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        let staged = target.with_extension("zip.import");
        std::fs::copy(source, &staged)
            .map_err(|error| format!("cannot stage {}: {error}", source.display()))?;
        if let Err(error) = std::fs::rename(&staged, &target) {
            let _ = std::fs::remove_file(&staged);
            return Err(format!("cannot replace {}: {error}", target.display()));
        }
        self.refresh();
        match self.error.clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Removes the installed pack, so every built-in drawing comes back.
    ///
    /// The icons are swapped in the same frame, and the textures are dropped
    /// with the map, so no restart is needed.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when the file exists and cannot be removed.
    pub(crate) fn remove(&mut self) -> Result<bool, String> {
        let Some(path) = self.archive.clone() else {
            return Ok(false);
        };
        let removed = match std::fs::remove_file(&path) {
            Ok(()) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(format!("cannot remove {}: {error}", path.display())),
        };
        self.refresh();
        Ok(removed)
    }
}

/// A pack read from disk, before it is swapped into [`IconPack`].
#[derive(Debug)]
struct Loaded {
    /// What the manifest says.
    info: PackInfo,
    /// The keys the manifest names that this build has.
    keys: BTreeSet<&'static str>,
    /// The drawings that parsed.
    icons: BTreeMap<&'static str, Arc<egui::ColorImage>>,
    /// Keys the manifest names but no drawing could be made for.
    broken: BTreeMap<&'static str, String>,
}

/// The manifest of a pack. Unknown fields are ignored.
#[derive(serde::Deserialize)]
struct Manifest {
    /// The pack's name, shown in Preferences.
    #[serde(default)]
    name: String,
    /// The format version.
    #[serde(default)]
    version: u64,
    /// The keys the pack carries; absent means "the drawings that are there".
    #[serde(default)]
    keys: Option<Vec<String>>,
}

/// Reads one archive through the project entry policy.
///
/// The zip reader is the project's [`etcharion_project::Archive`], so the entry
/// count, byte, ratio and name limits of the archive guard apply here too; this
/// module adds only the icon-sized cap and the SVG parse.
fn read_pack(path: &Path) -> Result<Loaded, String> {
    let file = std::fs::File::open(path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut archive = etcharion_project::Archive::open(file).map_err(|error| error.to_string())?;
    let manifest = archive
        .read(MANIFEST)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{MANIFEST} is absent"))?;
    let manifest: Manifest = etcharion_model::json::from_slice(&manifest)
        .map_err(|error| format!("{MANIFEST}: {error}"))?;
    if manifest.name.trim().is_empty() {
        return Err(format!("{MANIFEST} has no name"));
    }
    if manifest.version != VERSION {
        return Err(format!(
            "pack version {} is not version {VERSION}",
            manifest.version
        ));
    }
    let keys: BTreeSet<String> = match manifest.keys {
        Some(keys) => keys.into_iter().collect(),
        None => archive
            .names()
            .filter_map(member_key)
            .map(str::to_owned)
            .collect(),
    };
    let mut loaded = Loaded {
        info: PackInfo {
            name: manifest.name,
            version: manifest.version,
        },
        keys: BTreeSet::new(),
        icons: BTreeMap::new(),
        broken: BTreeMap::new(),
    };
    for key in keys {
        let Some(icon) = Icon::ALL
            .iter()
            .copied()
            .find(|icon| icon.name() == key.as_str())
        else {
            // A key this build does not have may belong to a newer version;
            // it is ignored so the built-in set still draws.
            continue;
        };
        loaded.keys.insert(icon.name());
        let member = format!("{ICON_DIR}{key}.svg");
        let Some(bytes) = archive.read(&member).map_err(|error| error.to_string())? else {
            loaded
                .broken
                .insert(icon.name(), format!("`{key}`: the pack has no {member}"));
            continue;
        };
        if bytes.len() as u64 > MAX_ICON_BYTES {
            loaded.broken.insert(
                icon.name(),
                format!("`{key}`: {member} is larger than {MAX_ICON_BYTES} bytes"),
            );
            continue;
        }
        match rasterise(&bytes) {
            Ok(drawing) => {
                loaded.icons.insert(icon.name(), Arc::new(drawing));
            }
            Err(error) => {
                loaded
                    .broken
                    .insert(icon.name(), format!("`{key}`: {error}"));
            }
        }
    }
    Ok(loaded)
}

/// The icon key of an archive member, when it is `icons/<key>.svg`.
fn member_key(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(ICON_DIR)?;
    let key = rest.strip_suffix(".svg")?;
    if key.is_empty() || key.contains('/') || key.contains('\\') {
        None
    } else {
        Some(key)
    }
}

/// Parses and draws one SVG into a square raster.
///
/// The drawing is scaled to fit the square and centred, so a pack may use any
/// canvas size and still line up with the built-in 24 × 24 set.
fn rasterise(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default())
        .map_err(|error| error.to_string())?;
    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) {
        return Err("the drawing has no size".to_owned());
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(RASTER, RASTER)
        .ok_or_else(|| "cannot allocate the drawing".to_owned())?;
    let square = RASTER as f32;
    let scale = (square / size.width()).min(square / size.height());
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(
        (square - size.width() * scale) / 2.0,
        (square - size.height() * scale) / 2.0,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(egui::ColorImage::from_rgba_premultiplied(
        [RASTER as usize, RASTER as usize],
        pixmap.data(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write as _};

    /// A folder of this test's own; the name keeps parallel tests apart.
    fn scratch(_name: &str) -> tempfile::TempDir {
        tempfile::tempdir().expect("a scratch folder")
    }

    /// Writes one archive of `entries` and returns its folder and path.
    fn pack(name: &str, entries: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, PathBuf) {
        let dir = scratch(name);
        let path = dir.path().join("icons.zip");
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (member, data) in entries {
                writer.start_file(*member, options).expect("a member");
                writer.write_all(data).expect("the bytes");
            }
            writer.finish().expect("a finished archive");
        }
        std::fs::write(&path, cursor.into_inner()).expect("the archive file");
        (dir, path)
    }

    /// A drawing with enough of a shape for the rasteriser.
    fn svg() -> &'static [u8] {
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect x="2" y="2" width="20" height="20" fill="#fff"/></svg>"##
    }

    fn manifest(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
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
    fn a_pack_with_two_icons_loads_and_reports_its_name() {
        let (_dir, path) = pack(
            "two",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"Shop Pack","version":1,"keys":["fit","run"]}"#),
                ),
                ("icons/fit.svg", svg().to_vec()),
                ("icons/run.svg", svg().to_vec()),
            ],
        );
        let pack = IconPack::at(Some(path));
        let info = pack.info().expect("a pack in force");
        assert_eq!(info.name, "Shop Pack");
        assert_eq!(info.version, 1);
        assert_eq!(pack.error(), None);
        assert_eq!(pack.source(Icon::Fit), Source::Pack);
        assert_eq!(pack.source(Icon::Run), Source::Pack);
        assert_eq!(pack.broken(Icon::Fit), None);
    }

    #[test]
    fn an_unknown_key_falls_back_to_the_built_in_icon() {
        let (_dir, path) = pack(
            "unknown",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"Partial","version":1,"keys":["fit","nope"]}"#),
                ),
                ("icons/fit.svg", svg().to_vec()),
                ("icons/nope.svg", svg().to_vec()),
            ],
        );
        let pack = IconPack::at(Some(path));
        assert_eq!(pack.source(Icon::Fit), Source::Pack);
        // Every icon the pack does not name keeps its bundled drawing.
        assert_eq!(pack.source(Icon::Run), Source::Bundled);
        assert_eq!(pack.broken(Icon::Run), None);
    }

    #[test]
    fn a_malformed_drawing_is_refused_with_its_key() {
        let (_dir, path) = pack(
            "malformed",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"Bad","version":1,"keys":["fit","run"]}"#),
                ),
                ("icons/fit.svg", b"not an svg".to_vec()),
                ("icons/run.svg", svg().to_vec()),
            ],
        );
        let pack = IconPack::at(Some(path.clone()));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
        let reason = pack.broken(Icon::Fit).expect("a reported key");
        assert!(reason.contains("`fit`"), "{reason}");
        assert_eq!(pack.source(Icon::Run), Source::Pack);
        // Importing the same archive is refused, and the message names the key.
        let target = scratch("malformed-target");
        let mut empty = IconPack::at(Some(target.path().join("icons.zip")));
        let error = empty.import(&path).expect_err("a refused import");
        assert!(error.contains("`fit`"), "{error}");
        assert_eq!(empty.source(Icon::Fit), Source::Bundled);
    }

    #[test]
    fn an_entry_that_leaves_the_root_is_refused_with_its_name() {
        let (_dir, path) = pack(
            "traversal",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"Escape","version":1}"#),
                ),
                ("../evil.svg", svg().to_vec()),
            ],
        );
        let error = read_pack(&path).expect_err("a refused archive");
        assert!(error.contains("../evil.svg"), "{error}");
        let pack = IconPack::at(Some(path));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
    }

    #[test]
    fn a_manifest_without_keys_uses_the_drawings_that_are_there() {
        let (_dir, path) = pack(
            "no-keys",
            &[
                ("manifest.json", manifest(r#"{"name":"Bare","version":1}"#)),
                ("icons/fit.svg", svg().to_vec()),
                ("icons/run.svg", svg().to_vec()),
                ("icons/extra.svg", svg().to_vec()),
            ],
        );
        let pack = IconPack::at(Some(path));
        assert_eq!(pack.source(Icon::Fit), Source::Pack);
        assert_eq!(pack.source(Icon::Run), Source::Pack);
        assert_eq!(pack.info().map(|info| info.name.as_str()), Some("Bare"));
    }

    #[test]
    fn removing_the_pack_brings_the_built_ins_back() {
        let (_source_dir, source) = pack(
            "remove-source",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"Short Lived","version":1,"keys":["fit"]}"#),
                ),
                ("icons/fit.svg", svg().to_vec()),
            ],
        );
        let target = scratch("remove");
        let mut pack = IconPack::at(Some(target.path().join("icons.zip")));
        pack.import(&source).expect("an imported pack");
        assert_eq!(pack.source(Icon::Fit), Source::Pack);
        assert!(pack.remove().expect("a removal"));
        assert_eq!(pack.source(Icon::Fit), Source::Bundled);
        assert_eq!(pack.info(), None);
        assert!(!pack.remove().expect("a second removal finds nothing"));
    }

    #[test]
    fn a_bundled_icon_loads() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let pack = IconPack::at(None);
        match pack
            .image(&ctx, Icon::Fit)
            .load_for_size(&ctx, egui::vec2(16.0, 16.0))
        {
            Ok(_) => {}
            Err(error) => panic!("the icon does not load: {error:?}"),
        }
    }

    #[test]
    fn a_pack_drawing_makes_one_texture() {
        let (_dir, path) = pack(
            "texture",
            &[
                (
                    "manifest.json",
                    manifest(r#"{"name":"One","version":1,"keys":["fit"]}"#),
                ),
                ("icons/fit.svg", svg().to_vec()),
            ],
        );
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let pack = IconPack::at(Some(path));
        let first = pack.image(&ctx, Icon::Fit);
        let _second = pack.image(&ctx, Icon::Fit);
        assert_eq!(pack.textures.borrow().len(), 1);
        match first.load_for_size(&ctx, egui::vec2(16.0, 16.0)) {
            Ok(egui::load::TexturePoll::Ready { texture }) => {
                assert_eq!(texture.size, egui::vec2(RASTER as f32, RASTER as f32));
            }
            Ok(egui::load::TexturePoll::Pending { .. }) => panic!("the pack icon is pending"),
            Err(error) => panic!("the pack icon does not load: {error:?}"),
        }
    }
}
