//! DFM templates the user installed, beside the profile store.
//!
//! A template is a fabricator's published capability table in a JSON file, not
//! something the build ships. The library lists the files in
//! `dfm-templates/`, imports one by validating and copying it, and deletes one
//! by name. Profiles are separate data: deleting a template never touches a
//! profile that was created from it.

use std::path::{Path, PathBuf};

use etcharion_dfm::Template;

/// The templates installed under the user's configuration directory.
#[derive(Clone, Debug, Default)]
pub(crate) struct TemplateLibrary {
    /// Valid templates in the store, sorted by name.
    pub(crate) templates: Vec<Template>,
}

impl TemplateLibrary {
    /// Reads the store once, skipping files that do not validate.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(dir().as_deref())
    }

    /// Reads the store at `dir`.
    fn load_from(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else {
            return Self::default();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Self::default();
        };
        let mut templates: Vec<Template> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .filter_map(|path| Template::read(&path).ok())
            .collect();
        templates.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.id.cmp(&right.id))
        });
        Self { templates }
    }

    /// Validates a JSON file and copies it into the store under its identifier.
    ///
    /// An existing file with the same identifier is replaced, so importing a
    /// newer edition updates the table without leaving two copies.
    ///
    /// # Errors
    ///
    /// Returns the reader's message, naming the line or field, when the file is
    /// absent, malformed or has no useful provenance.
    pub(crate) fn import(&mut self, path: &Path) -> Result<String, String> {
        self.import_into(path, dir().as_deref())
    }

    /// Imports into an explicit directory, so the store is tested without
    /// touching the user's configuration.
    pub(crate) fn import_into(
        &mut self,
        path: &Path,
        dir: Option<&Path>,
    ) -> Result<String, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read `{}`: {error}", path.display()))?;
        let template = Template::from_json(&text).map_err(|error| error.to_string())?;
        let dir = dir.ok_or_else(|| "no configuration directory".to_owned())?;
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create `{}`: {error}", dir.display()))?;
        std::fs::write(dir.join(file_name(&template.id)), text)
            .map_err(|error| format!("cannot write `{}`: {error}", dir.display()))?;
        let id = template.id.clone();
        self.templates = Self::load_from(Some(dir)).templates;
        Ok(id)
    }

    /// Deletes the template file for `id`; its profiles stay as they are.
    pub(crate) fn remove(&mut self, id: &str) {
        if let Some(dir) = dir() {
            let _ = std::fs::remove_file(dir.join(file_name(id)));
        }
        self.templates.retain(|template| template.id != id);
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
    fn deleting_a_template_leaves_the_profile_created_from_it() {
        let template = Template::read(&example()).expect("example");
        let profile = template.create_profile("mine", "Mine", etcharion_dfm::Level::Basic, 35, 2);
        let mut book = crate::profile_book::ProfileBook::default();
        book.profiles.push(profile);
        let mut library = TemplateLibrary {
            templates: vec![template],
        };
        library.remove("rezonit");
        assert!(library.templates.is_empty());
        let kept = book.get("mine").expect("the profile is separate data");
        assert_eq!(
            kept.template_origin().map(|origin| origin.0),
            Some("rezonit".to_owned())
        );
        assert_eq!(kept.trace_width_nm, 200_000);
    }
}
