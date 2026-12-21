//! Stencil recipe presets.
//!
//! A recipe is the pair that decides whether paste releases: the expansion and
//! the stencil thickness. Keeping named recipes turns a per-board calculation
//! into a choice, and the book is stored beside the layout for the same reason
//! workspaces are.

use serde::{Deserialize, Serialize};

/// One per-aperture expansion saved with a recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StencilOverride {
    /// Layer name at save time.
    pub(crate) layer: String,
    /// D-code on that layer.
    pub(crate) code: u32,
    /// Expansion in millimetres.
    pub(crate) expansion_mm: f32,
}

/// One named stencil recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StencilRecipe {
    /// Display name.
    pub(crate) name: String,
    /// Aperture expansion in millimetres; negative shrinks.
    pub(crate) expansion_mm: f32,
    /// Stencil thickness in millimetres.
    pub(crate) thickness_mm: f32,
    /// Per-aperture expansions, by layer name and D-code.
    #[serde(default)]
    pub(crate) overrides: Vec<StencilOverride>,
}

/// Every saved recipe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecipeBook {
    /// Recipes in the order they were saved.
    #[serde(default)]
    pub(crate) recipes: Vec<StencilRecipe>,
    /// What happened to a file one of whose entries could not be read.
    #[serde(skip)]
    pub(crate) load_note: Option<crate::layout_io::LayoutLoadNote>,
}

impl StencilRecipe {
    /// Checks the millimetre values a constructor cannot: each must fit the
    /// nanometre range, though a negative expansion is legal and shrinks.
    pub(crate) fn validate(&self) -> Result<(), String> {
        for (key, value) in [
            ("expansion_mm", self.expansion_mm),
            ("thickness_mm", self.thickness_mm),
        ] {
            if etcharion_model::Nm::from_mm_checked(f64::from(value)).is_none() {
                return Err(format!(
                    "recipe `{key}` is {value} mm, outside the nanometre range"
                ));
            }
        }
        for entry in &self.overrides {
            if etcharion_model::Nm::from_mm_checked(f64::from(entry.expansion_mm)).is_none() {
                return Err(format!(
                    "recipe override `{}` expansion is {} mm, outside the nanometre range",
                    entry.layer, entry.expansion_mm
                ));
            }
        }
        Ok(())
    }
}

impl RecipeBook {
    /// Reads the book, falling back to empty.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(path().as_deref())
    }

    /// Reads the book at `path`, or empty when it is absent or refused.
    fn load_from(path: Option<&std::path::Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let (recipes, load_note) =
            crate::layout_io::salvage(path, "recipes", |recipe: &StencilRecipe| {
                recipe.validate().is_ok()
            });
        Self { recipes, load_note }
    }

    /// Writes the book and reports a failure to the caller.
    ///
    /// The text goes to a temporary beside the file and is renamed over it, so
    /// a refused or short write leaves every recipe on disk untouched.
    pub(crate) fn save(&self) -> Result<(), String> {
        let Some(path) = path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    /// The write of [`Self::save`], for a chosen destination.
    fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        crate::layout_io::write_json(path, self)
    }

    /// Saves a recipe, replacing one with the same name, and writes the book.
    pub(crate) fn put(&mut self, recipe: StencilRecipe) -> Result<(), String> {
        self.record(recipe);
        self.save()
    }

    /// Saves a recipe under its name, replacing a renamed predecessor.
    pub(crate) fn store(
        &mut self,
        previous: Option<&str>,
        recipe: StencilRecipe,
    ) -> Result<(), String> {
        self.store_checked(previous, recipe)?;
        self.save()
    }

    fn store_checked(
        &mut self,
        previous: Option<&str>,
        recipe: StencilRecipe,
    ) -> Result<(), String> {
        if recipe.name.trim().is_empty() {
            return Err("recipe needs a name".to_owned());
        }
        recipe.validate()?;
        if let Some(previous) = previous
            && previous != recipe.name
        {
            self.recipes.retain(|entry| entry.name != previous);
        }
        self.record(recipe);
        Ok(())
    }

    #[cfg(test)]
    fn store_at(
        &mut self,
        previous: Option<&str>,
        recipe: StencilRecipe,
        path: &std::path::Path,
    ) -> Result<(), String> {
        self.store_checked(previous, recipe)?;
        self.save_to(path)
    }

    /// Removes a recipe by name.
    pub(crate) fn remove(&mut self, name: &str) -> Result<(), String> {
        self.recipes.retain(|recipe| recipe.name != name);
        self.save()
    }

    fn record(&mut self, recipe: StencilRecipe) {
        match self
            .recipes
            .iter_mut()
            .find(|existing| existing.name == recipe.name)
        {
            Some(existing) => *existing = recipe,
            None => self.recipes.push(recipe),
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("stencil-recipes.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_document_is_an_empty_book() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-recipes.json");
        std::fs::write(&path, "{}").unwrap();

        let book = RecipeBook::load_from(Some(&path));

        assert!(book.recipes.is_empty());
        assert!(
            book.load_note.is_none(),
            "an empty book was quarantined instead of read"
        );
        assert!(path.exists(), "the empty book was moved aside");
    }

    #[test]
    fn a_recipe_keeps_its_aperture_overrides() {
        let recipe = StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: -0.02,
            thickness_mm: 0.1,
            overrides: vec![StencilOverride {
                layer: "F.Cu".to_owned(),
                code: 28,
                expansion_mm: -0.05,
            }],
        };
        let text = serde_json::to_string(&recipe).unwrap();
        let back: StencilRecipe = serde_json::from_str(&text).unwrap();
        assert_eq!(back.overrides.len(), 1);
        assert_eq!(back.overrides[0].code, 28);
    }

    #[test]
    fn the_same_name_replaces_in_place() {
        let mut book = RecipeBook::default();
        book.record(StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: -0.05,
            thickness_mm: 0.1,
            overrides: Vec::new(),
        });
        book.record(StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: 0.0,
            thickness_mm: 0.12,
            overrides: Vec::new(),
        });
        assert_eq!(book.recipes.len(), 1);
        assert_eq!(book.recipes[0].expansion_mm, 0.0);
    }

    #[test]
    fn a_missing_book_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let book = RecipeBook::load_from(Some(&missing));
        assert!(book.recipes.is_empty());
    }

    #[test]
    fn an_infinite_expansion_is_refused_with_its_key() {
        let recipe = StencilRecipe {
            name: "bad".to_owned(),
            expansion_mm: f32::INFINITY,
            thickness_mm: 0.1,
            overrides: Vec::new(),
        };
        let error = recipe.validate().expect_err("infinite");
        assert!(error.contains("expansion_mm"), "{error}");
    }

    #[test]
    fn a_broken_entry_keeps_the_readable_recipes_and_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-recipes.json");
        let good = StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: -0.05,
            thickness_mm: 0.1,
            overrides: Vec::new(),
        };
        let value = serde_json::json!({
            "recipes": [
                serde_json::to_value(&good).unwrap(),
                { "name": 5 }
            ]
        });
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        let book = RecipeBook::load_from(Some(&path));

        assert_eq!(book.recipes.len(), 1, "the readable recipe was lost");
        assert_eq!(book.recipes[0].name, "fine");
        let note = book.load_note.expect("the loss is reported");
        assert!(note.moved, "the unreadable file was not set aside");
        assert!(
            std::fs::read_to_string(&note.kept)
                .unwrap()
                .contains("fine")
        );
    }

    #[test]
    fn storing_a_renamed_recipe_replaces_the_previous_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-recipes.json");
        let mut book = RecipeBook::default();
        book.store_at(
            None,
            StencilRecipe {
                name: "old".to_owned(),
                expansion_mm: 0.0,
                thickness_mm: 0.12,
                overrides: Vec::new(),
            },
            &path,
        )
        .unwrap();
        book.store_at(
            Some("old"),
            StencilRecipe {
                name: "new".to_owned(),
                expansion_mm: -0.02,
                thickness_mm: 0.1,
                overrides: Vec::new(),
            },
            &path,
        )
        .unwrap();
        let back = RecipeBook::load_from(Some(&path));
        assert_eq!(back.recipes.len(), 1);
        assert_eq!(back.recipes[0].name, "new");
        assert_eq!(back.recipes[0].expansion_mm, -0.02);
    }

    #[test]
    fn storing_a_blank_or_invalid_recipe_is_refused_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-recipes.json");
        let mut book = RecipeBook::default();
        assert!(
            book.store_at(
                None,
                StencilRecipe {
                    name: " ".to_owned(),
                    expansion_mm: 0.0,
                    thickness_mm: 0.12,
                    overrides: Vec::new(),
                },
                &path,
            )
            .is_err()
        );
        assert!(
            book.store_at(
                None,
                StencilRecipe {
                    name: "bad".to_owned(),
                    expansion_mm: f32::INFINITY,
                    thickness_mm: 0.12,
                    overrides: Vec::new(),
                },
                &path,
            )
            .is_err()
        );
        assert!(!path.exists());
    }

    #[test]
    fn a_refused_write_keeps_the_old_recipes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-recipes.json");
        let mut book = RecipeBook::default();
        book.record(StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: -0.05,
            thickness_mm: 0.1,
            overrides: Vec::new(),
        });
        book.save_to(&path).expect("the folder is writable");
        let before = std::fs::read_to_string(&path).unwrap();

        std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        book.record(StencilRecipe {
            name: "coarse".to_owned(),
            expansion_mm: 0.0,
            thickness_mm: 0.12,
            overrides: Vec::new(),
        });
        book.save_to(&path)
            .expect_err("the temporary cannot be written");

        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let back = RecipeBook::load_from(Some(&path));
        assert_eq!(back.recipes.len(), 1);
        assert_eq!(back.recipes[0].name, "fine");
    }
}
