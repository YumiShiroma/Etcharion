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
            // The layer row already keeps objects per code. A linear scan of
            // its aperture list inside this loop was quadratic in the layer's
            // D-codes: 76.9 ms for 4 000 codes in debug.
            let counts = layers.get(index).map(|row| &row.apertures);
            for (code, aperture) in &layer.apertures {
                let uses = counts
                    .and_then(|counts| counts.get(code))
                    .copied()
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

/// The three severity counts of one report, kept until the report changes.
///
/// `Report::count` walks every finding, and the DFM panel, its run button, the
/// footer and the top-bar badge ask for two or three severities on every frame;
/// with waivers present each call also builds a `BTreeSet` of the waived
/// indices. The counts depend on the report and on its waivers, so the key is
/// the shell's report epoch plus the number of waived findings. A waiver is only
/// ever appended or cleared wholesale, so the length moves whenever the set
/// does.
#[derive(Default)]
pub(crate) struct FindingCounts {
    /// Report epoch and waived count the answer belongs to.
    key: Option<(u64, usize)>,
    /// Errors, warnings and infos, in that order.
    counts: [usize; 3],
    /// Walks run by the last call, for the cache test.
    pub(crate) walked: usize,
}

impl FindingCounts {
    /// The counts of this report, walked once per report change.
    pub(crate) fn counts(&mut self, epoch: u64, report: &etcharion_dfm::Report) -> [usize; 3] {
        let key = (epoch, report.waived_count());
        self.walked = 0;
        if self.key != Some(key) {
            self.walked += 1;
            self.counts = [
                report.count(etcharion_dfm::Severity::Error),
                report.count(etcharion_dfm::Severity::Warning),
                report.count(etcharion_dfm::Severity::Info),
            ];
            self.key = Some(key);
        }
        self.counts
    }
}

/// The checklist's folded findings, kept until their inputs change.
#[derive(Default)]
pub(crate) struct FindingGroups {
    /// Which report the groups were folded from; bumped by the shell whenever a
    /// report is installed.
    epoch: u64,
    /// Number of waived findings the groups describe; a waiver applied or
    /// removed after the report arrived changes the dimming and the counts.
    waived: usize,
    /// Severity and rule in force when they were folded.
    filter: crate::windows::DfmFilter,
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
        filter: &crate::windows::DfmFilter,
        search: &str,
        report: &etcharion_dfm::Report,
        included: &[usize],
    ) -> Arc<Vec<FindingGroup>> {
        if self.valid
            && self.epoch == epoch
            && self.waived == report.waived_count()
            && self.filter == *filter
            && self.search == search
        {
            return Arc::clone(&self.groups);
        }
        let groups = Arc::new(group_findings(report, included));
        self.valid = true;
        self.epoch = epoch;
        self.waived = report.waived_count();
        self.filter = filter.clone();
        self.search.clear();
        self.search.push_str(search);
        self.groups = Arc::clone(&groups);
        groups
    }
}

/// One row of the dock's top-rules list.
///
/// The dock names the rule, the layers it fires on and its severity, so a
/// count alone would send the reader to the checklist to learn the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TopRule {
    /// Rule identifier, as the report writes it.
    pub(crate) rule: String,
    /// Instances the rule reported.
    pub(crate) count: usize,
    /// The worst severity the rule reports.
    pub(crate) severity: etcharion_dfm::Severity,
    /// Board layers the rule names, in report order, without duplicates.
    pub(crate) layers: Vec<String>,
}

/// The three rules that fire most often, kept until the report changes.
///
/// The dock names the top rules above the checklist, and folding a report of
/// thousands of findings every frame would repeat the work the checklist's own
/// cache already does once. The key is the report epoch: a waiver does not
/// change the ranking, because it silences rows rather than removing them from
/// the report.
#[derive(Default)]
pub(crate) struct TopRules {
    /// Report epoch the ranking belongs to.
    epoch: Option<u64>,
    /// Rule, count, severity and layers, largest first, at most three.
    rules: Arc<Vec<TopRule>>,
    /// Findings folded by the last call, for the cache test.
    pub(crate) folded: usize,
}

impl TopRules {
    /// The three largest rule counts, ties ordered by rule name.
    pub(crate) fn top(&mut self, epoch: u64, report: &etcharion_dfm::Report) -> Arc<Vec<TopRule>> {
        self.folded = 0;
        if self.epoch == Some(epoch) {
            return Arc::clone(&self.rules);
        }
        let included = (0..report.findings.len()).collect::<Vec<_>>();
        let mut groups = group_findings(report, &included);
        self.folded = groups.len();
        groups.sort_by(|left, right| {
            right
                .count
                .cmp(&left.count)
                .then_with(|| left.rule.cmp(&right.rule))
        });
        groups.truncate(3);
        let rules = Arc::new(
            groups
                .into_iter()
                .map(|group| TopRule {
                    rule: group.rule,
                    count: group.count,
                    severity: group.severity,
                    layers: group.layers,
                })
                .collect(),
        );
        self.epoch = Some(epoch);
        self.rules = Arc::clone(&rules);
        rules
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
            layer_index: None,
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
            ipc_class: 2,
            template: None,
            level: None,
            foil_um: None,
            spacing: None,
            nets: 0,
            net_source: None,
            netlist: None,
            findings: vec![finding(rule)],
            waived: Vec::new(),
        }
    }

    #[test]
    fn the_groups_are_reused_until_a_report_a_filter_or_a_search_changes() {
        let report = report("copper.spacing");
        let included = [0];
        let mut cache = FindingGroups::default();
        let all = crate::windows::DfmFilter::default();
        let first = cache.groups(1, &all, "", &report, &included);
        assert_eq!(first.len(), 1, "the one finding is folded into a rule");
        let again = cache.groups(1, &all, "", &report, &included);
        assert!(
            Arc::ptr_eq(&first, &again),
            "the same inputs reuse the rows"
        );
        // A new report, a changed severity filter and a changed search each
        // stand for different rows, so each rebuilds.
        let rebuilt = cache.groups(2, &all, "", &report, &included);
        assert!(!Arc::ptr_eq(&first, &rebuilt), "a new report rebuilds");
        let severity = crate::windows::DfmFilter {
            severity: Some(Severity::Error),
            ..crate::windows::DfmFilter::default()
        };
        let filtered = cache.groups(2, &severity, "", &report, &included);
        assert!(!Arc::ptr_eq(&rebuilt, &filtered), "a filter rebuilds");
        let searched = cache.groups(2, &severity, "hole", &report, &included);
        assert!(!Arc::ptr_eq(&filtered, &searched), "a search rebuilds");
        let ruled = cache.groups(2, &severity, "hole", &report, &included);
        assert!(
            Arc::ptr_eq(&searched, &ruled),
            "the same rule key reuses the rows"
        );
        let by_rule = crate::windows::DfmFilter {
            rule: Some("copper.spacing".to_owned()),
            ..crate::windows::DfmFilter::default()
        };
        let narrowed = cache.groups(2, &by_rule, "hole", &report, &included);
        assert!(
            !Arc::ptr_eq(&searched, &narrowed),
            "a rule rebuilds the rows too"
        );
        // The rows themselves are the report's rules, not the search's matches.
        assert_eq!(searched[0].rule, "copper.spacing");
    }

    #[test]
    fn the_severity_counts_are_walked_once_per_report_and_waiver_set() {
        let report = report("copper.spacing");
        let mut cache = FindingCounts::default();
        assert_eq!(cache.counts(1, &report), [1, 0, 0]);
        assert_eq!(cache.walked, 1, "the first call walks the findings");
        assert_eq!(cache.counts(1, &report), [1, 0, 0]);
        assert_eq!(cache.walked, 0, "the same report reuses the answer");
        // A new report is a new walk even when its findings are identical.
        assert_eq!(cache.counts(2, &report), [1, 0, 0]);
        assert_eq!(cache.walked, 1, "a new epoch walks again");
        // A waiver changes the counts; it is recorded by its index and the key
        // moves with the number of waived findings.
        let mut waived = report.clone();
        waived.apply_waivers(&[etcharion_dfm::Waiver {
            rule: "copper.spacing".to_owned(),
            layer: None,
            position_mm: None,
            profile: Some("test".to_owned()),
            reason: None,
            created: None,
            count_at_time: None,
        }]);
        assert_eq!(cache.counts(2, &waived), [0, 0, 0]);
        assert_eq!(cache.walked, 1, "the waiver set moved the key");
        assert_eq!(cache.counts(2, &waived), [0, 0, 0]);
        assert_eq!(cache.walked, 0);
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.709.
    #[test]
    #[ignore]
    fn five_thousand_findings_measure_the_counts() {
        let findings = (0..5000)
            .map(|index| Finding {
                rule: "copper.spacing".to_owned(),
                severity: if index % 3 == 0 {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                layer: "F.Cu".to_owned(),
                layer_index: None,
                count: 1,
                measured_nm: 50_000,
                limit_nm: 100_000,
                position_nm: [index, 0],
                message: "close pair".to_owned(),
                sites: Vec::new(),
            })
            .collect();
        let report = Report {
            profile: "test".to_owned(),
            ipc_class: 2,
            template: None,
            level: None,
            foil_um: None,
            spacing: None,
            nets: 0,
            net_source: None,
            netlist: None,
            findings,
            waived: Vec::new(),
        };
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut total = 0;
            for _ in 0..6 {
                total += report.count(Severity::Error);
                total += report.count(Severity::Warning);
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(total);
        }
        samples.sort_by(f64::total_cmp);
        println!("counts, 12 calls, linear: {:.3} ms", samples[5]);

        let mut cache = FindingCounts::default();
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut total = 0;
            for _ in 0..6 {
                let [errors, warnings, _] = cache.counts(7, &report);
                total += errors + warnings;
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(total);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "counts, 12 calls, cached: {:.5} ms, {} walked",
            samples[5], cache.walked
        );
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

    /// The measurement behind `docs/metrics-log.md` 0.0.767.
    ///
    /// One layer with every D-code used once: the row build finds each code's
    /// use count in the layer row. Debug figures are an upper bound; the test
    /// is ignored because the fixture is synthetic and the timing is a
    /// benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_wide_aperture_layer_measures_its_code_lookups() {
        let mut layer =
            etcharion_model::Layer::new("F.CU", LayerKind::Copper, etcharion_model::LayerSide::Top);
        for code in 1..=4_000u32 {
            layer.apertures.insert(
                code,
                etcharion_model::Aperture {
                    code,
                    shape: etcharion_model::ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[Point::ORIGIN], &[]);
        }
        let mut board = Board::new();
        board.push(layer);
        let shared = SharedBoard::new(board);
        let rows = crate::widgets::layer_rows(&shared, &[true]);
        let en = Localizer::new("en").expect("the test locale loads");
        let mut samples = Vec::new();
        for _ in 0..10 {
            let mut cache = ApertureRows::default();
            let start = std::time::Instant::now();
            let built = cache.rows(&shared, &rows, "en", &en);
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(built);
        }
        samples.sort_by(f64::total_cmp);
        println!("aperture rows, 4000 codes: median {:.3} ms", samples[5]);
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
