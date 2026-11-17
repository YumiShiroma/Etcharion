//! Rows of the data dock that change only with their inputs.
//!
//! The dock is drawn on every frame, but a board's folded findings change only
//! when a report is installed, the severity filter moves or the search is typed.
//! A cache here is keyed by exactly those inputs, so it can never answer for a
//! report, a filter or a search that is no longer on screen.

use std::sync::Arc;

use crate::widgets::{FindingGroup, group_findings};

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
}
