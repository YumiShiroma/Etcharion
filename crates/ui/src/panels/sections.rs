//! Which table the data dock draws.
//!
//! A search used to stack every table under its own heading, so a designator
//! typed on Parts arrived below four empty sections. The plan is one table
//! either way: the tab in front.

/// One table of the data dock, in the order of its tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TableSection {
    Layers,
    Apertures,
    Drill,
    Parts,
    Nets,
    Findings,
}

/// Whether the dock's `tab` is the nets table.
///
/// A mode that reads no nets elsewhere still asks for the connectivity pass
/// while this tab is in front: the table is the one place its answers show.
#[cfg(test)]
pub(crate) fn tab_shows_nets(tab: usize) -> bool {
    sections_for(tab, false) == [TableSection::Nets]
}

/// The tables the dock draws for `tab`: the tab in front, and nothing else.
///
/// `has_query` records whether the search field is empty. The answer is the
/// same either way, and that is the point: a query narrows the dock to the
/// active tab instead of fanning out over every table.
/// `has_query` records whether the search field is empty. The answer is the
/// same either way, and that is the point: a query narrows the dock to the
/// active tab instead of fanning out over every table.
pub(crate) fn sections_for(tab: usize, _has_query: bool) -> &'static [TableSection] {
    match tab {
        1 => &[TableSection::Apertures],
        2 => &[TableSection::Drill],
        3 => &[TableSection::Parts],
        4 => &[TableSection::Nets],
        5 => &[TableSection::Findings],
        _ => &[TableSection::Layers],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table each tab opens, in tab order.
    const TABS: [TableSection; 6] = [
        TableSection::Layers,
        TableSection::Apertures,
        TableSection::Drill,
        TableSection::Parts,
        TableSection::Nets,
        TableSection::Findings,
    ];

    #[test]
    fn only_the_nets_tab_asks_for_connectivity() {
        assert!(tab_shows_nets(4), "the nets tab is tab four");
        for tab in [0, 1, 2, 3, 5, 6] {
            assert!(!tab_shows_nets(tab), "tab {tab} reads no nets");
        }
    }

    #[test]
    fn a_search_draws_only_the_tabs_own_table() {
        for (tab, section) in TABS.into_iter().enumerate() {
            assert_eq!(sections_for(tab, true), &[section]);
        }
    }

    #[test]
    fn an_empty_search_draws_only_the_tabs_own_table() {
        for (tab, section) in TABS.into_iter().enumerate() {
            assert_eq!(sections_for(tab, false), &[section]);
        }
    }
}
