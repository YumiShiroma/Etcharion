//! The drill-and-mill tab of the data dock.
//!
//! The Excellon header may mix plated and non-plated tools, so the rows come
//! from `Layer::drill_tools` and count the layer's objects per code.

use std::sync::Arc;

use crate::*;

impl Shell {
    /// One row per drill or mill tool: plating, hole class, size and counts.
    ///
    /// The Excellon header may mix plated and non-plated tools, so the table is
    /// built from `Layer::drill_tools` rather than from the layer kind.
    pub(crate) fn table_drill(&mut self, ui: &mut egui::Ui, needle: &str) {
        let quiet = self.theme.text_tertiary();
        let secondary = self.theme.text_secondary();
        crate::widgets::column_header(
            ui,
            &self.theme,
            &self.localizer,
            &[
                crate::widgets::HeaderCaption::new("panel-tool"),
                crate::widgets::HeaderCaption::new("panel-plating"),
                crate::widgets::HeaderCaption::new("panel-hole-type"),
            ],
            &[
                crate::widgets::HeaderCaption::new("panel-slots"),
                crate::widgets::HeaderCaption::new("panel-hits"),
                crate::widgets::HeaderCaption::new("panel-diameter"),
            ],
        );
        let rows = self
            .drill_rows
            .rows(&self.board, &self.localizer, &self.layout.language);
        let mut shown = 0usize;
        let mut current_layer = None;
        let mut toggled: Option<(String, u32, bool)> = None;
        for row in rows.iter() {
            if !needle.is_empty() && !row.search.contains(needle) {
                continue;
            }
            if current_layer != Some(row.layer) {
                current_layer = Some(row.layer);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&row.layer_name).size(9.0).color(quiet));
            }
            shown += 1;
            let hidden = self
                .ui
                .drill
                .hidden
                .get(&row.layer_name)
                .is_some_and(|codes| codes.contains(&row.code));
            ui.horizontal(|ui| {
                // The eye belongs to the tool, not the layer: two tools of one
                // file may sit on different boards and deserve separate shows.
                let mut visible = !hidden;
                if ui
                    .checkbox(&mut visible, "")
                    .on_hover_text(self.localizer.tr("filter-show"))
                    .changed()
                {
                    toggled = Some((row.layer_name.clone(), row.code, visible));
                }
                ui.monospace(row.label.as_str());
                if row.kind == etcharion_model::DrillKind::Mill {
                    ui.label(
                        egui::RichText::new(row.kind_name.as_str())
                            .size(9.0)
                            .color(secondary),
                    );
                }
                ui.label(
                    egui::RichText::new(row.plating_name.as_str())
                        .size(9.5)
                        .color(secondary),
                );
                ui.label(
                    egui::RichText::new(row.hole_name.as_str())
                        .size(9.0)
                        .color(quiet),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(
                        egui::RichText::new(format!("{}", row.slots))
                            .size(9.5)
                            .color(secondary),
                    );
                    ui.monospace(
                        egui::RichText::new(format!("{}", row.hits))
                            .size(9.5)
                            .color(secondary),
                    );
                    ui.monospace(
                        egui::RichText::new(row.size.as_str())
                            .size(9.5)
                            .color(secondary),
                    );
                });
            });
        }
        if let Some((layer, code, visible)) = toggled {
            let codes = self.ui.drill.hidden.entry(layer).or_default();
            if visible {
                codes.remove(&code);
            } else {
                codes.insert(code);
            }
            // The scene drops hidden tools at build time, so one toggle means
            // one rebuild; the dock is not a per-frame switch.
            self.rebuild();
        }
        if shown == 0 {
            let key = if needle.is_empty() {
                "panel-no-drill"
            } else {
                "panel-no-match"
            };
            ui.weak(self.localizer.tr(key));
        }
    }
}

/// Which drill tools the dock hides.
#[derive(Default)]
pub(crate) struct DrillUi {
    /// Hidden tools, by layer name and D-code; the name survives a reload.
    pub(crate) hidden: std::collections::BTreeMap<String, std::collections::BTreeSet<u32>>,
}

/// One tool of a drill or mill layer, with the counts the dock shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DrillRow {
    /// Layer position in the board.
    pub(crate) layer: usize,
    /// Layer name.
    pub(crate) layer_name: String,
    /// Tool code.
    pub(crate) code: u32,
    /// Tool diameter in nanometres.
    pub(crate) diameter_nm: i64,
    /// Plating.
    pub(crate) plating: etcharion_model::Plating,
    /// Drill or mill.
    pub(crate) kind: etcharion_model::DrillKind,
    /// Hole class.
    pub(crate) hole: etcharion_model::HoleKind,
    /// Flash hits.
    pub(crate) hits: usize,
    /// Slots and routed paths.
    pub(crate) slots: usize,
    /// `T{code}`, the row's monospace label.
    pub(crate) label: String,
    /// Diameter in millimetres with three decimals.
    pub(crate) size: String,
    /// Plating name in the interface language.
    pub(crate) plating_name: String,
    /// Hole class in the interface language.
    pub(crate) hole_name: String,
    /// Drill or mill name in the interface language.
    pub(crate) kind_name: String,
    /// Every visible spelling lowercased, for the search field.
    pub(crate) search: String,
}

/// Collects every drill tool with its hits and slots.
///
/// The Excellon header can mix plated and non-plated tools, so the rows come
/// from `Layer::drill_tools` and count the layer's objects per code.
pub(crate) fn drill_rows(board: &Board, localizer: &Localizer) -> Vec<DrillRow> {
    let mut rows = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Drill {
            continue;
        }
        // Counted in one pass over the objects, not one pass per tool: a drill
        // file of a hundred tools walked its hundred thousand holes a hundred
        // times. The result is kept in [`DrillRows`], because the dock asks for
        // these rows on every frame it is open.
        let mut counts: std::collections::BTreeMap<u32, (usize, usize)> =
            std::collections::BTreeMap::new();
        for object in &layer.objects {
            let entry = counts.entry(object.aperture).or_default();
            match object.kind {
                ObjectKind::Flash => entry.0 += 1,
                ObjectKind::Trace | ObjectKind::Arc => entry.1 += 1,
                _ => {}
            }
        }
        for (code, aperture) in &layer.apertures {
            let tool = layer.drill_tools.get(code).copied().unwrap_or_default();
            let (hits, slots) = counts.get(code).copied().unwrap_or_default();
            let diameter_nm = match &aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get(),
                _ => 0,
            };
            let plating = crate::object_info::plating_name(localizer, tool.plating);
            let hole = crate::object_info::hole_kind_name(localizer, tool.hole);
            let kind = crate::object_info::drill_kind_name(localizer, tool.kind);
            let label = format!("T{code}");
            let size = format!("{:.3}", Nm::new(diameter_nm).to_mm());
            let search = format!(
                "{} {} {} {} {size} {}",
                label.to_lowercase(),
                layer.name,
                plating,
                hole,
                kind
            )
            .to_lowercase();
            rows.push(DrillRow {
                layer: layer_index,
                layer_name: layer.name.clone(),
                code: *code,
                diameter_nm,
                plating: tool.plating,
                kind: tool.kind,
                hole: tool.hole,
                hits,
                slots,
                label,
                size,
                plating_name: plating,
                hole_name: hole,
                kind_name: kind,
                search,
            });
        }
    }
    rows
}

/// The drill rows of the board in front, rebuilt only when the board moves.
///
/// `drill_rows` walks every object of every drill layer to count hits and
/// slots; on a hundred-thousand-hole file that is tens of milliseconds, and the
/// dock asked for the same rows once for its table and once for its footer on
/// every frame. The rows are keyed by the board's identity and revision,
/// exactly as the aperture rows are, so an edit rebuilds them and a redraw
/// does not.
#[derive(Default)]
pub(crate) struct DrillRows {
    /// Board identity and revision, plus the language the names are in.
    key: Option<(usize, u64, String)>,
    /// One row per tool, in board order.
    rows: Arc<Vec<DrillRow>>,
    /// Rows built by the last call, for the cache test.
    pub(crate) built: usize,
}

impl DrillRows {
    /// The rows for the board in front, rebuilt only when its key moved.
    pub(crate) fn rows(
        &mut self,
        board: &crate::shared::SharedBoard,
        localizer: &Localizer,
        language: &str,
    ) -> Arc<Vec<DrillRow>> {
        let key = (board.identity(), board.revision(), language.to_owned());
        self.built = 0;
        if self.key == Some(key.clone()) {
            return Arc::clone(&self.rows);
        }
        let rows = Arc::new(drill_rows(board, localizer));
        self.built = rows.len();
        self.rows = Arc::clone(&rows);
        self.key = Some(key);
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en() -> Localizer {
        Localizer::new("en").expect("the locale loads")
    }
    use etcharion_model::{
        Aperture, ApertureShape, DrillKind, DrillTool, HoleKind, Layer, LayerSide, Nm, Plating,
        Point,
    };

    fn flash(layer: &mut Layer, code: u32, x: i64, y: i64) {
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }

    #[test]
    fn tool_rows_count_hits_and_slots_per_tool() {
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        drill.apertures.insert(
            2,
            Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        drill.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        drill.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );
        flash(&mut drill, 1, 0, 0);
        flash(&mut drill, 1, 1_000_000, 0);
        drill.add_object(
            ObjectKind::Trace,
            1,
            Nm::new(400_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
            ],
            &[],
        );
        flash(&mut drill, 2, 5_000_000, 0);
        let mut board = Board::new();
        board.push(drill);

        let rows = drill_rows(&board, &en());
        assert_eq!(rows.len(), 2);
        let via = rows.iter().find(|row| row.code == 1).expect("T1");
        assert_eq!(via.hits, 2);
        assert_eq!(via.slots, 1);
        assert_eq!(via.plating, Plating::Plated);
        assert_eq!(via.hole, HoleKind::Via);
        assert_eq!(via.diameter_nm, 400_000);
        let mounting = rows.iter().find(|row| row.code == 2).expect("T2");
        assert_eq!(mounting.hits, 1);
        assert_eq!(mounting.slots, 0);
        assert_eq!(mounting.plating, Plating::NonPlated);
        assert_eq!(mounting.hole, HoleKind::Component);
    }

    /// A board with one plated tool and one hole on it.
    fn drilled_board() -> Board {
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        flash(&mut drill, 1, 0, 0);
        let mut board = Board::new();
        board.push(drill);
        board
    }

    #[test]
    fn the_drill_rows_are_reused_until_the_board_or_its_revision_changes() {
        let first = crate::shared::SharedBoard::new(drilled_board());
        let mut cache = DrillRows::default();
        let rows = cache.rows(&first, &en(), "en");
        assert_eq!(rows.len(), 1, "the one tool has a row");
        assert_eq!(rows[0].hits, 1, "the one hole is counted");
        assert_eq!(cache.built, 1, "a cold cache builds the rows");
        let again = cache.rows(&first, &en(), "en");
        assert!(Arc::ptr_eq(&rows, &again), "a redraw reuses the rows");
        assert_eq!(cache.built, 0, "an unchanged board walks no object");
        // A freshly loaded board starts at revision zero like the one it
        // replaced, so the identity is half of the key.
        let second = crate::shared::SharedBoard::new(Board::new());
        assert!(
            cache.rows(&second, &en(), "en").is_empty(),
            "the new board's tools, not the old one's"
        );
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.707.
    ///
    /// A hundred thousand holes across 64 tools, as a full drill file: the
    /// per-call walk before the cache and a warm cache lookup after it. Debug
    /// figures are an upper bound; the test is ignored because the fixture is
    /// synthetic and the count is a benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_large_drill_file_measures_its_rows() {
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        for code in 1..=64u32 {
            drill.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(300_000),
                    },
                },
            );
        }
        for index in 0..100_000i64 {
            flash(
                &mut drill,
                1 + (index % 64) as u32,
                index * 1_000,
                (index % 97) * 1_000,
            );
        }
        let mut board = Board::new();
        board.push(drill);
        let shared = crate::shared::SharedBoard::new(board);
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let rows = drill_rows(&shared, &en());
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(&rows);
        }
        samples.sort_by(f64::total_cmp);
        println!("drill_rows, 100k holes: median {:.3} ms", samples[5]);

        let mut cache = DrillRows::default();
        let cold = cache.rows(&shared, &en(), "en");
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let rows = cache.rows(&shared, &en(), "en");
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(&rows);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "cached rows, 100k holes: median {:.5} ms, {} built",
            samples[5], cache.built
        );
        assert_eq!(cold.len(), cache.rows(&shared, &en(), "en").len());
    }

    #[test]
    fn artwork_layers_contribute_no_tool_rows() {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        flash(&mut copper, 10, 0, 0);
        let mut board = Board::new();
        board.push(copper);
        assert!(drill_rows(&board, &en()).is_empty());
    }
}
