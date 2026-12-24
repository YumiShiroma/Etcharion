//! Standalone editor for the stencil recipe book.

use crate::recipe::{StencilOverride, StencilRecipe};
use crate::*;

impl Shell {
    /// Draws the recipe editor over a snapshot of the book.
    pub(crate) fn recipe_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.show_recipe_editor;
        let mut close = false;
        let recipes = self.recipes.recipes.clone();
        window_above_chrome(self.localizer.tr("recipe-editor-title"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_size([640.0, 460.0])
            .show(ctx, |ui| {
                if self.recipe_editor_header(ui) {
                    // New recipe: reset the draft.
                    self.editors.recipe_editor_original = None;
                    self.editors.recipe_editor_name = "Recipe".to_owned();
                    self.editors.recipe_editor_expansion_mm = 0.0;
                    self.editors.recipe_editor_thickness_mm = 0.12;
                    self.editors.recipe_editor_overrides.clear();
                }
                ui.separator();
                ui.horizontal_top(|ui| {
                    self.recipe_editor_list(ui, &recipes);
                    ui.separator();
                    self.recipe_editor_form(ui);
                });
                ui.add_space(8.0);
                ui.separator();
                close = self.recipe_editor_footer(ui);
            });
        self.editors.show_recipe_editor = open && !close;
    }

    /// Top line with New; returns whether New was clicked.
    fn recipe_editor_header(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal(|ui| {
            ui.strong(self.localizer.tr("recipe-editor-title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.button(self.localizer.tr("recipe-new")).clicked()
            })
            .inner
        })
        .inner
    }

    /// The recipe book list on the left.
    fn recipe_editor_list(&mut self, ui: &mut egui::Ui, recipes: &[StencilRecipe]) {
        ui.allocate_ui_with_layout(
            egui::vec2(180.0, 330.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if recipes.is_empty() {
                    ui.weak(self.localizer.tr("recipe-editor-empty"));
                }
                for recipe in recipes {
                    let selected = self.editors.recipe_editor_original.as_deref()
                        == Some(recipe.name.as_str());
                    if ui.selectable_label(selected, &recipe.name).clicked() {
                        self.editors.recipe_editor_original = Some(recipe.name.clone());
                        self.editors.recipe_editor_name = recipe.name.clone();
                        self.editors.recipe_editor_expansion_mm = recipe.expansion_mm;
                        self.editors.recipe_editor_thickness_mm = recipe.thickness_mm;
                        self.editors.recipe_editor_overrides = recipe.overrides.clone();
                    }
                }
            },
        );
    }

    /// The editable fields and per-aperture overrides on the right.
    fn recipe_editor_form(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            egui::Grid::new("recipe-editor-fields")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-recipe-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.editors.recipe_editor_name)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-expansion"));
                    ui.add(
                        egui::DragValue::new(&mut self.editors.recipe_editor_expansion_mm)
                            .speed(0.01)
                            .range(-0.1..=0.3)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-thickness"));
                    ui.add(
                        egui::DragValue::new(&mut self.editors.recipe_editor_thickness_mm)
                            .speed(0.01)
                            .range(0.02..=0.5)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.label(self.localizer.tr("recipe-overrides"));
            let mut remove = None;
            egui::ScrollArea::vertical()
                .id_salt("recipe-editor-overrides")
                .max_height(140.0)
                .show(ui, |ui| {
                    egui::Grid::new("recipe-editor-override-grid")
                        .num_columns(4)
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label(self.localizer.tr("recipe-layer"));
                            ui.label(self.localizer.tr("recipe-code"));
                            ui.label(self.localizer.tr("panel-expansion"));
                            ui.label("");
                            ui.end_row();
                            for (index, entry) in
                                self.editors.recipe_editor_overrides.iter_mut().enumerate()
                            {
                                ui.add(
                                    egui::TextEdit::singleline(&mut entry.layer)
                                        .desired_width(110.0),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut entry.code)
                                        .speed(1.0)
                                        .range(0..=100_000),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut entry.expansion_mm)
                                        .speed(0.005)
                                        .range(-1.0..=1.0)
                                        .suffix(" mm"),
                                );
                                if ui.small_button(fonts::ICON_MINUS).clicked() {
                                    remove = Some(index);
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some(index) = remove {
                self.editors.recipe_editor_overrides.remove(index);
            }
            if ui
                .button(self.localizer.tr("recipe-add-override"))
                .clicked()
            {
                self.editors.recipe_editor_overrides.push(StencilOverride {
                    layer: String::new(),
                    code: 0,
                    expansion_mm: self.editors.recipe_editor_expansion_mm,
                });
            }
        });
    }

    /// Footer actions; returns whether the window should close.
    fn recipe_editor_footer(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        let mut delete = false;
        let mut save = false;
        ui.horizontal(|ui| {
            if ui.button(self.localizer.tr("action-delete")).clicked() {
                delete = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("aperture-close")).clicked() {
                    close = true;
                }
                if ui.button(self.localizer.tr("action-save-recipe")).clicked() {
                    save = true;
                }
            });
        });
        if delete && let Some(name) = self.editors.recipe_editor_original.clone() {
            let write = self.recipes.remove(&name);
            self.report_write(write);
            self.editors.recipe_editor_original = None;
            self.editors.recipe_editor_name = "Recipe".to_owned();
            self.editors.recipe_editor_expansion_mm = 0.0;
            self.editors.recipe_editor_thickness_mm = 0.12;
            self.editors.recipe_editor_overrides.clear();
            self.saved = Some(self.localizer.tr("recipe-deleted"));
        }
        if save {
            let name = self.editors.recipe_editor_name.trim().to_owned();
            let recipe = StencilRecipe {
                name: name.clone(),
                expansion_mm: self.editors.recipe_editor_expansion_mm,
                thickness_mm: self.editors.recipe_editor_thickness_mm,
                overrides: self.editors.recipe_editor_overrides.clone(),
            };
            let write = self
                .recipes
                .store(self.editors.recipe_editor_original.as_deref(), recipe);
            if write.is_ok() {
                self.editors.recipe_editor_original = Some(name);
                self.saved = Some(self.localizer.tr("recipe-saved"));
            }
            self.report_write(write);
        }
        close
    }
}
