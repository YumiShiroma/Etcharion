//! Rows of the data dock that change only with their inputs.
//!
//! The dock is drawn on every frame, but a board's folded findings change only
//! when a report is installed, the severity filter moves or the search is typed.
//! A cache here is keyed by exactly those inputs, so it can never answer for a
//! report, a filter or a search that is no longer on screen.

use std::sync::Arc;

use crate::shared::SharedBoard;
use crate::widgets::{FindingGroup, group_findings};
use crate::*;

/// One row of the aperture list.
///
/// The code and the shape name are formatted once per board because the list is
/// redrawn on every frame and formats `D{code}` twice and the name once for each
/// row it shows.
pub(crate) struct ApertureRow {
    /// The D-code the row stands for.
    pub(crate) code: u32,
    /// `D{code}`, the monospace label.
    pub(crate) label: String,
    /// The same label lowercased, for the search.
    pub(crate) code_search: String,
    /// The shape's name in the interface language.
    pub(crate) name: String,
    /// The name lowercased, for the search.
    pub(crate) name_search: String,
    /// The shape of the first layer that carries the code.
    pub(crate) shape: etcharion_model::ApertureShape,
    /// Objects that use the code, summed over the layers that carry it.
    pub(crate) uses: usize,
    /// How many layers carry the code.
    pub(crate) layers: usize,
}

/// The aperture rows of the dock, kept until the board or the language changes.
#[derive(Default)]
pub(crate) struct ApertureRows {
    /// Board identity and revision the rows were built for.
    identity: usize,
    revision: u64,
    /// Language the shape names were written in; a language switch renames them
    /// without touching the board, so it is part of the key.
    language: String,
    /// Whether anything has been built yet; the default has no board.
    valid: bool,
    /// One row per D-code, ascending.
    rows: Arc<Vec<ApertureRow>>,
}

impl ApertureRows {
    /// The rows for the board in front, rebuilt only when the key moved.
    ///
    /// Keyed by the board's identity and revision, exactly as the net answers
    /// are, plus the interface language: a freshly loaded board starts at
    /// revision zero like the one it replaced, and the shape names follow the
    /// localiser rather than the board. The per-code use counts come from the
    /// layer rows the shell rebuilt for the same board.
    pub(crate) fn rows(
        &mut self,
        board: &SharedBoard,
        layers: &[LayerRow],
        language: &str,
        localizer: &Localizer,
    ) -> Arc<Vec<ApertureRow>> {
        if self.valid
            && self.identity == board.identity()
            && self.revision == board.revision()
            && self.language == language
        {
            return Arc::clone(&self.rows);
        }
        let mut codes: std::collections::BTreeMap<u32, ApertureRow> =
            std::collections::BTreeMap::new();
        for (index, layer) in board.layers.iter().enumerate() {
            for (code, aperture) in &layer.apertures {
                let uses = layers
                    .get(index)
                    .and_then(|row| {
                        row.apertures
                            .iter()
                            .find(|(used, _)| used == code)
                            .map(|(_, count)| *count)
                    })
                    .unwrap_or(0);
                let entry = codes.entry(*code).or_insert_with(|| {
                    let name = crate::object_info::aperture_name(localizer, &aperture.shape);
                    ApertureRow {
                        code: *code,
                        label: format!("D{code}"),
                        code_search: format!("d{code}"),
                        name_search: name.to_lowercase(),
                        name,
                        shape: aperture.shape.clone(),
                        uses: 0,
                        layers: 0,
                    }
                });
                entry.uses += uses;
                entry.layers += 1;
            }
        }
        let rows = Arc::new(codes.into_values().collect::<Vec<_>>());
        self.valid = true;
        self.identity = board.identity();
        self.revision = board.revision();
        self.language.clear();
        self.language.push_str(language);
        self.rows = Arc::clone(&rows);
        rows
    }
}

/// The checklist's folded findings, kept until their inputs change.
#[derive(Default)]
pub(crate) struct FindingGroups {
    /// Which report the groups were folded from; bumped by the shell whenever a
    /// report is installed.
    epoch: u64,
    /// Severity filter in force when they were folded.
    filter: Option<etcharion_dfm::Severity>,
    /// Search text in force when they were folded, as typed.
    search: String,
    /// Whether anything has been folded yet; the default has no report.
    valid: bool,
    /// One group per rule, in report order.
    groups: Arc<Vec<FindingGroup>>,
}

impl FindingGroups {
    /// The groups for these inputs, folded once and reused while they hold.
    ///
    /// The report is named by the epoch the shell bumps when it installs one, so
    /// a second report with the same findings is still a new report and rebuilds
    /// the groups. The search is compared as typed: any text that could change
    /// the rows is a different key, so an equivalent search only costs a refold,
    /// never a stale row.
    pub(crate) fn groups(
        &mut self,
        epoch: u64,
        filter: Option<etcharion_dfm::Severity>,
        search: &str,
        report: &etcharion_dfm::Report,
        included: &[usize],
    ) -> Arc<Vec<FindingGroup>> {
        if self.valid && self.epoch == epoch && self.filter == filter && self.search == search {
            return Arc::clone(&self.groups);
        }
        let groups = Arc::new(group_findings(report, included));
        self.valid = true;
        self.epoch = epoch;
        self.filter = filter;
        self.search.clear();
        self.search.push_str(search);
        self.groups = Arc::clone(&groups);
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_dfm::{Finding, Report, Severity};

    fn finding(rule: &str) -> Finding {
        Finding {
            rule: rule.to_owned(),
            severity: Severity::Error,
            layer: "F.Cu".to_owned(),
            count: 1,
            measured_nm: 50_000,
            limit_nm: 100_000,
            position_nm: [0, 0],
            message: "close pair".to_owned(),
            sites: Vec::new(),
        }
    }

    fn report(rule: &str) -> Report {
        Report {
            profile: "test".to_owned(),
            findings: vec![finding(rule)],
            waived: Vec::new(),
        }
    }

    #[test]
    fn the_groups_are_reused_until_a_report_a_filter_or_a_search_changes() {
        let report = report("copper.spacing");
        let included = [0];
        let mut cache = FindingGroups::default();
        let first = cache.groups(1, None, "", &report, &included);
        assert_eq!(first.len(), 1, "the one finding is folded into a rule");
        let again = cache.groups(1, None, "", &report, &included);
        assert!(
            Arc::ptr_eq(&first, &again),
            "the same inputs reuse the rows"
        );
        // A new report, a changed severity filter and a changed search each
        // stand for different rows, so each rebuilds.
        let rebuilt = cache.groups(2, None, "", &report, &included);
        assert!(!Arc::ptr_eq(&first, &rebuilt), "a new report rebuilds");
        let filtered = cache.groups(2, Some(Severity::Error), "", &report, &included);
        assert!(!Arc::ptr_eq(&rebuilt, &filtered), "a filter rebuilds");
        let searched = cache.groups(2, Some(Severity::Error), "hole", &report, &included);
        assert!(!Arc::ptr_eq(&filtered, &searched), "a search rebuilds");
        // The rows themselves are the report's rules, not the search's matches.
        assert_eq!(searched[0].rule, "copper.spacing");
    }

    /// One copper layer carrying a single circle flash on D10.
    fn aperture_board() -> Board {
        let mut layer =
            etcharion_model::Layer::new("F.CU", LayerKind::Copper, etcharion_model::LayerSide::Top);
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn the_aperture_rows_are_reused_until_the_board_or_the_language_changes() {
        let first = SharedBoard::new(aperture_board());
        let rows = crate::widgets::layer_rows(&first, &[true]);
        let en = Localizer::new("en").expect("the test locale loads");
        let mut cache = ApertureRows::default();
        let built = cache.rows(&first, &rows, "en", &en);
        assert_eq!(built.len(), 1, "one code is one row");
        assert_eq!(built[0].label, "D10");
        assert_eq!(built[0].code_search, "d10");
        assert_eq!(built[0].uses, 1, "the flash is counted");
        assert_eq!(built[0].layers, 1);
        // The same board and language keep the rows.
        let again = cache.rows(&first, &rows, "en", &en);
        assert!(
            Arc::ptr_eq(&built, &again),
            "the same board reuses the rows"
        );
        // A language switch renames the shapes without touching the board.
        let ru = Localizer::new("ru").expect("the other test locale loads");
        let spoken = cache.rows(&first, &rows, "ru", &ru);
        assert!(!Arc::ptr_eq(&built, &spoken), "a language switch rebuilds");
        // A freshly loaded board starts at revision zero like the old one.
        let second = SharedBoard::new(aperture_board());
        let second_rows = crate::widgets::layer_rows(&second, &[true]);
        let other = cache.rows(&second, &second_rows, "en", &en);
        assert!(!Arc::ptr_eq(&built, &other), "a new board rebuilds");
    }
}
