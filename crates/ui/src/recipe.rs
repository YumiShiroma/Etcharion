//! Stencil recipe presets.
//!
//! A recipe is the pair that decides whether paste releases: the expansion and
//! the stencil thickness. Keeping named recipes turns a per-board calculation
//! into a choice, and the book is stored beside the layout for the same reason
//! workspaces are.

use serde::{Deserialize, Serialize};

/// One named stencil recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StencilRecipe {
    /// Display name.
    pub(crate) name: String,
    /// Aperture expansion in millimetres; negative shrinks.
    pub(crate) expansion_mm: f32,
    /// Stencil thickness in millimetres.
    pub(crate) thickness_mm: f32,
}

/// Every saved recipe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecipeBook {
    /// Recipes in the order they were saved.
    pub(crate) recipes: Vec<StencilRecipe>,
}

impl RecipeBook {
    /// Reads the book, falling back to empty.
    #[must_use]
    pub(crate) fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the book, ignoring failures.
    pub(crate) fn save(&self) {
        let Some(path) = path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// Saves a recipe, replacing one with the same name, and writes the book.
    pub(crate) fn put(&mut self, recipe: StencilRecipe) {
        self.record(recipe);
        self.save();
    }

    /// Removes a recipe by name.
    pub(crate) fn remove(&mut self, name: &str) {
        self.recipes.retain(|recipe| recipe.name != name);
        self.save();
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
    fn the_same_name_replaces_in_place() {
        let mut book = RecipeBook::default();
        book.record(StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: -0.05,
            thickness_mm: 0.1,
        });
        book.record(StencilRecipe {
            name: "fine".to_owned(),
            expansion_mm: 0.0,
            thickness_mm: 0.12,
        });
        assert_eq!(book.recipes.len(), 1);
        assert_eq!(book.recipes[0].expansion_mm, 0.0);
    }
}
