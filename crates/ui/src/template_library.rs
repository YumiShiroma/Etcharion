//! DFM templates the user installed, beside the profile store.
//!
//! A template is a fabricator's published capability table in a JSON file.
//! Five examples are compiled into the build and copied into the store when the
//! operator presses `Examples…`; the library lists the files in
//! `dfm-templates/`, imports one by validating and copying it, and deletes one
//! by name. Profiles are separate data: deleting a template never touches a
//! profile that was created from it.
//!
//! A file that does not validate stays in the list with its reason instead of
//! disappearing: a user who copied a table into the folder has to be able to
//! see why it is unusable and remove it. A directory that cannot be read is
//! reported once, not shown as an empty store.

use std::path::{Path, PathBuf};

use etcharion_dfm::Template;

/// One file in the template store, usable or not.
#[derive(Clone, Debug)]
pub(crate) struct TemplateEntry {
    /// The file on disk, which is also what Delete removes.
    pub(crate) path: PathBuf,
    /// The template's identifier; empty when the file did not validate.
    pub(crate) id: String,
    /// The template's name, or the file name when it did not validate.
    pub(crate) name: String,
    /// The parsed table, absent when the file did not validate.
    pub(crate) template: Option<Template>,
    /// Why the file cannot be used, in the reader's own words.
    pub(crate) error: Option<String>,
}

impl TemplateEntry {
    /// Whether the file validated and can be chosen for a profile.
    pub(crate) fn is_valid(&self) -> bool {
        self.template.is_some()
    }
}

/// The example tables this build carries.
///
/// They are the fabricators' published capability tables from the repository's
/// `docs/templates/`, compiled in so an installed copy can offer them: nothing
/// lands in the store until the operator presses `Examples…`.
const EXAMPLES: &[(&str, &str)] = &[
    (
        "rezonit-rigid.json",
        include_str!("../../../docs/templates/rezonit-rigid.json"),
    ),
    (
        "rezonit-flex.json",
        include_str!("../../../docs/templates/rezonit-flex.json"),
    ),
    (
        "jlcpcb-rigid.json",
        include_str!("../../../docs/templates/jlcpcb-rigid.json"),
    ),
    (
        "jlcpcb-flex.json",
        include_str!("../../../docs/templates/jlcpcb-flex.json"),
    ),
    (
        "jlcpcb-hdi.json",
        include_str!("../../../docs/templates/jlcpcb-hdi.json"),
    ),
];

/// The templates installed under the user's configuration directory.
#[derive(Clone, Debug, Default)]
pub(crate) struct TemplateLibrary {
    /// Valid templates in the store, sorted by name.
    pub(crate) templates: Vec<Template>,
    /// Every JSON file in the store, valid or broken, sorted for the list.
    pub(crate) entries: Vec<TemplateEntry>,
    /// Why the store could not be read, reported once instead of an empty list.
    pub(crate) error: Option<String>,
    /// The store this library was read from, so a delete re-reads the same one.
    dir: Option<PathBuf>,
}

impl TemplateLibrary {
    /// Reads the store once, keeping every file that does not validate.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(dir().as_deref())
    }

    /// Reads the store at `dir`.
    fn load_from(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else {
            return Self::default();
        };
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                return Self {
                    error: Some(format!("{}: {error}", dir.display())),
                    dir: Some(dir.to_path_buf()),
                    ..Self::default()
                };
            }
        };
        let mut files: Vec<TemplateEntry> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .map(|path| read_entry(&path))
            .collect();
        files.sort_by(|left, right| {
            right
                .is_valid()
                .cmp(&left.is_valid())
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                .then_with(|| left.id.cmp(&right.id))
                .then_with(|| left.path.cmp(&right.path))
        });
        let templates = files
            .iter()
            .filter_map(|entry| entry.template.clone())
            .collect();
        Self {
            templates,
            entries: files,
            error: None,
            dir: Some(dir.to_path_buf()),
        }
    }

    /// Validates a JSON file and copies it into the store under its identifier.
    ///
    /// An existing file with the same identifier is replaced, so importing a
    /// newer edition updates the table without leaving two copies. The file is
    /// read back immediately, so the list is what the store now holds.
    ///
    /// # Errors
    ///
    /// Returns the reader's message, naming the line or field, when the file is
    /// absent, malformed or has no useful provenance.
    pub(crate) fn import(&mut self, path: &Path) -> Result<String, String> {
        self.import_into(path, dir().as_deref())
    }

    /// Copies the examples the build carries into the store.
    ///
    /// An existing file is left alone: the operator may have edited it, and an
    /// example is a starting point, not an update. Returns how many files were
    /// written; zero means the store already had them.
    ///
    /// # Errors
    ///
    /// Returns the file-system message when the folder or a file cannot be
    /// written.
    pub(crate) fn install_examples(&mut self) -> Result<usize, String> {
        let dir = dir().ok_or_else(|| "no configuration directory".to_owned())?;
        self.install_examples_into(&dir)
    }

    /// The same, into an explicit directory, so the store is tested without
    /// touching the user's configuration.
    fn install_examples_into(&mut self, dir: &Path) -> Result<usize, String> {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create `{}`: {error}", dir.display()))?;
        let mut written = 0;
        for (name, text) in EXAMPLES {
            let path = dir.join(name);
            if path.exists() {
                continue;
            }
            std::fs::write(&path, text)
                .map_err(|error| format!("cannot write `{}`: {error}", path.display()))?;
            written += 1;
        }
        *self = Self::load_from(Some(dir));
        Ok(written)
    }

    /// Imports into an explicit directory, so the store is tested without
    /// touching the user's configuration.
    pub(crate) fn import_into(
        &mut self,
        path: &Path,
        dir: Option<&Path>,
    ) -> Result<String, String> {
        let text = etcharion_model::json::read_text(path)
            .map_err(|error| format!("cannot read `{}`: {error}", path.display()))?;
        let template = Template::from_json(&text).map_err(|error| error.to_string())?;
        let dir = dir.ok_or_else(|| "no configuration directory".to_owned())?;
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create `{}`: {error}", dir.display()))?;
        std::fs::write(dir.join(file_name(&template.id)), text)
            .map_err(|error| format!("cannot write `{}`: {error}", dir.display()))?;
        let id = template.id.clone();
        *self = Self::load_from(Some(dir));
        Ok(id)
    }

    /// Deletes one file by its path, valid or broken, then re-reads the store.
    ///
    /// Profiles are separate data: deleting a template never edits one.
    pub(crate) fn remove_path(&mut self, path: &Path) {
        let _ = std::fs::remove_file(path);
        match self.dir.clone() {
            Some(dir) => *self = Self::load_from(Some(&dir)),
            None => {
                self.entries.retain(|entry| entry.path != path);
                self.templates = self
                    .entries
                    .iter()
                    .filter_map(|entry| entry.template.clone())
                    .collect();
            }
        }
    }
}

/// One file as an entry: parsed and validated, or kept with its reason.
fn read_entry(path: &Path) -> TemplateEntry {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let parsed = etcharion_model::json::read_text(path)
        .map_err(|error| error.to_string())
        .and_then(|text| Template::from_json(&text).map_err(|error| error.to_string()));
    match parsed {
        Ok(template) => TemplateEntry {
            path: path.to_path_buf(),
            id: template.id.clone(),
            name: template.name.clone(),
            template: Some(template),
            error: None,
        },
        Err(error) => TemplateEntry {
            path: path.to_path_buf(),
            id: String::new(),
            name,
            template: None,
            error: Some(error),
        },
    }
}

/// The directory that holds user templates, beside `dfm-profiles.json`.
fn dir() -> Option<PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("dfm-templates"))
}

/// A template identifier as one file name.
fn file_name(id: &str) -> String {
    let name: String = id
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    format!("{name}.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/templates/rezonit-rigid.json")
    }

    fn second_example() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/templates/jlcpcb-rigid.json")
    }

    fn scratch(_name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let path = dir.path().to_path_buf();
        (dir, path)
    }

    #[test]
    fn an_empty_install_has_no_template() {
        let (_dir, dir) = scratch("empty");
        let library = TemplateLibrary::load_from(Some(&dir));
        assert!(library.templates.is_empty());
        assert!(library.entries.is_empty());
        assert!(library.error.is_none());
    }

    #[test]
    fn importing_the_example_lists_it_with_its_rows() {
        let (_dir, dir) = scratch("import");
        let mut library = TemplateLibrary::default();
        let id = library
            .import_into(&example(), Some(&dir))
            .expect("the example imports");
        assert_eq!(id, "rezonit");
        assert_eq!(library.templates.len(), 1);
        assert_eq!(library.templates[0].id, "rezonit");
        assert!(!library.templates[0].rows.is_empty());
        assert!(library.templates[0].row("trace_width").is_some());
        assert!(dir.join("rezonit.json").exists());
    }

    #[test]
    fn an_imported_file_is_read_back_immediately() {
        let (_dir, dir) = scratch("read-back");
        let mut library = TemplateLibrary::default();
        library
            .import_into(&example(), Some(&dir))
            .expect("the example imports");
        let loaded = TemplateLibrary::load_from(Some(&dir));
        assert_eq!(loaded.templates.len(), 1);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.templates[0].id, "rezonit");
        assert!(loaded.entries[0].is_valid());
    }

    #[test]
    fn importing_the_second_example_lists_it_with_its_board_type() {
        let (_dir, dir) = scratch("import-jlcpcb");
        let mut library = TemplateLibrary::default();
        let id = library
            .import_into(&second_example(), Some(&dir))
            .expect("the JLCPCB example imports");
        assert_eq!(id, "jlcpcb");
        assert_eq!(library.templates.len(), 1);
        assert_eq!(library.templates[0].id, "jlcpcb");
        assert_eq!(
            library.templates[0].board_type,
            Some(etcharion_dfm::BoardType::Rigid)
        );
        assert!(library.templates[0].row("trace_width").is_some());
        assert_eq!(library.templates[0].foils(), vec![35, 70]);
        assert!(dir.join("jlcpcb.json").exists());
    }

    #[test]
    fn every_board_type_example_imports_beside_the_others() {
        let (_dir, dir) = scratch("import-all");
        let mut library = TemplateLibrary::default();
        for name in [
            "rezonit-rigid",
            "rezonit-flex",
            "jlcpcb-rigid",
            "jlcpcb-flex",
            "jlcpcb-hdi",
        ] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../docs/templates/{name}.json"));
            library
                .import_into(&path, Some(&dir))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        assert_eq!(library.templates.len(), 5);
        let mut counts = [0; 3];
        for template in &library.templates {
            match template.board_type.expect("a board type") {
                etcharion_dfm::BoardType::Rigid => counts[0] += 1,
                etcharion_dfm::BoardType::Flex => counts[1] += 1,
                etcharion_dfm::BoardType::RigidFlex => panic!("no example is rigid-flex"),
                etcharion_dfm::BoardType::Hdi => counts[2] += 1,
            }
        }
        assert_eq!(counts, [2, 2, 1]);
    }

    #[test]
    fn a_template_without_a_source_is_refused_before_it_is_copied() {
        let (_dir, dir) = scratch("nosource");
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let source = dir.join("input.json");
        std::fs::write(
            &source,
            r#"{"id":"x","name":"X","source":"","retrieved":"2026-11-28","note":"","level_note":"","rows":[]}"#,
        )
        .expect("write");
        let mut library = TemplateLibrary::default();
        let error = library
            .import_into(&source, Some(&dir))
            .expect_err("a source is required");
        assert!(error.contains("`source`"), "{error}");
        assert!(!dir.join("x.json").exists());
    }

    #[test]
    fn a_broken_file_is_listed_with_its_reason_and_cannot_be_chosen() {
        let (_dir, dir) = scratch("broken");
        std::fs::write(dir.join("broken.json"), "{ not json").expect("write");
        let library = TemplateLibrary::load_from(Some(&dir));
        assert!(library.templates.is_empty());
        assert_eq!(library.entries.len(), 1);
        let entry = &library.entries[0];
        assert_eq!(entry.name, "broken.json");
        assert!(!entry.is_valid());
        assert_eq!(entry.id, "");
        let error = entry.error.as_deref().expect("a reason");
        assert!(
            error.contains("line") || error.contains("column"),
            "{error}"
        );
    }

    #[test]
    fn deleting_a_broken_file_removes_it_and_keeps_valid_ones() {
        let (_dir, dir) = scratch("delete-broken");
        let mut library = TemplateLibrary::default();
        library
            .import_into(&example(), Some(&dir))
            .expect("the example imports");
        std::fs::write(dir.join("broken.json"), "{ not json").expect("write");
        let mut library = TemplateLibrary::load_from(Some(&dir));
        assert_eq!(library.entries.len(), 2);
        let broken = library
            .entries
            .iter()
            .find(|entry| !entry.is_valid())
            .expect("the broken file is listed")
            .path
            .clone();
        library.remove_path(&broken);
        assert_eq!(library.entries.len(), 1);
        assert_eq!(library.templates.len(), 1);
        assert!(!broken.exists());
    }

    #[test]
    fn an_unreadable_folder_is_reported_once() {
        let (_dir, dir) = scratch("unreadable");
        let missing = dir.join("absent");
        let library = TemplateLibrary::load_from(Some(&missing));
        assert!(library.templates.is_empty());
        assert!(library.entries.is_empty());
        let error = library.error.as_deref().expect("the folder error");
        assert!(error.contains("absent"), "{error}");
    }

    #[test]
    fn deleting_a_template_leaves_the_profile_created_from_it() {
        let template = Template::read(&example()).expect("example");
        let profile = template.create_profile("mine", "Mine", etcharion_dfm::Level::Basic, 35, 2);
        let mut book = crate::profile_book::ProfileBook::default();
        book.profiles.push(profile);
        let mut library = TemplateLibrary {
            templates: vec![template.clone()],
            entries: vec![TemplateEntry {
                path: PathBuf::from("/nonexistent/rezonit.json"),
                id: template.id.clone(),
                name: template.name.clone(),
                template: Some(template),
                error: None,
            }],
            error: None,
            dir: None,
        };
        library.remove_path(Path::new("/nonexistent/rezonit.json"));
        assert!(library.templates.is_empty());
        assert!(library.entries.is_empty());
        let kept = book.get("mine").expect("the profile is separate data");
        assert_eq!(
            kept.template_origin().map(|origin| origin.0),
            Some("rezonit".to_owned())
        );
        assert_eq!(kept.trace_width_nm, 200_000);
    }
}

#[cfg(test)]
mod example_tests {
    use super::*;

    #[test]
    fn every_carried_example_is_a_valid_template() {
        assert!(!EXAMPLES.is_empty());
        for (name, text) in EXAMPLES {
            let template =
                Template::from_json(text).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(!template.id.is_empty(), "{name} has no identifier");
        }
    }

    #[test]
    fn installing_examples_writes_them_once_and_keeps_edits() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let mut library = TemplateLibrary::default();
        let written = library
            .install_examples_into(dir.path())
            .expect("the examples are written");
        assert_eq!(written, EXAMPLES.len());
        assert_eq!(library.templates.len(), EXAMPLES.len());

        let edited = dir.path().join(EXAMPLES[0].0);
        std::fs::write(&edited, "{}").expect("the example is edited");
        let again = library
            .install_examples_into(dir.path())
            .expect("the second pass reads the store");
        assert_eq!(again, 0, "nothing is overwritten");
        assert_eq!(
            std::fs::read_to_string(&edited).expect("the edit stays"),
            "{}"
        );
    }
}
