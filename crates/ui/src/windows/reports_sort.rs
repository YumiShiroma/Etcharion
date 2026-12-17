//! Sorting for the Reports window's tables.
//!
//! A report is stored in its own order; the window keeps only the chosen column
//! and direction, so the same order serves the table, the CSV and the printed
//! sheet. Numbers compare numerically and names in natural order, so `D2` comes
//! before `D10` and `9` before `10`.

use etcharion_ops::Report;
use std::cmp::Ordering;

/// The column and direction a report is ordered by; `None` is report order.
pub(crate) type ReportSort = Option<(usize, bool)>;

/// The next state of a caption's sort: default, up, down, default.
pub(crate) fn next_sort(current: ReportSort, column: usize) -> ReportSort {
    match current {
        Some((chosen, false)) if chosen == column => Some((column, true)),
        Some((chosen, true)) if chosen == column => None,
        _ => Some((column, false)),
    }
}

/// The report's row indices in the chosen order, without the filter applied.
///
/// The sort is stable: rows whose key compares equal keep report order.
pub(crate) fn ordered_indices(report: &Report, sort: ReportSort) -> Vec<usize> {
    let mut indices = (0..report.rows.len()).collect::<Vec<_>>();
    if let Some((column, descending)) = sort {
        indices.sort_by(|&left, &right| {
            compare_rows(
                report.rows.get(left),
                report.rows.get(right),
                column,
                descending,
            )
        });
    }
    indices
}

/// Compares two report rows by one column.
pub(crate) fn compare_rows(
    left: Option<&Vec<String>>,
    right: Option<&Vec<String>>,
    column: usize,
    descending: bool,
) -> Ordering {
    let left = left
        .and_then(|row| row.get(column))
        .map_or("", String::as_str);
    let right = right
        .and_then(|row| row.get(column))
        .map_or("", String::as_str);
    let order = compare_cells(left, right);
    if descending { order.reverse() } else { order }
}

/// Numeric cells compare as finite floats; everything else uses natural,
/// case-insensitive text order.
fn compare_cells(left: &str, right: &str) -> Ordering {
    let left = left.trim();
    let right = right.trim();
    if let (Ok(a), Ok(b)) = (left.parse::<f64>(), right.parse::<f64>())
        && a.is_finite()
        && b.is_finite()
    {
        return a.total_cmp(&b);
    }
    natural_cmp(left, right)
}

/// Compares two strings with their digit runs as numbers.
fn natural_cmp(left: &str, right: &str) -> Ordering {
    use std::iter::Peekable;
    use std::str::Chars;

    fn number(chars: &mut Peekable<Chars<'_>>) -> u128 {
        let mut value = 0_u128;
        while let Some(character) = chars.peek().copied() {
            if !character.is_ascii_digit() {
                break;
            }
            value = value
                .saturating_mul(10)
                .saturating_add(u128::from(character as u8 - b'0'));
            chars.next();
        }
        value
    }

    let mut left = left.chars().peekable();
    let mut right = right.chars().peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                match number(&mut left).cmp(&number(&mut right)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(_), Some(_)) => {
                let a = left.next().unwrap_or_default().to_ascii_lowercase();
                let b = right.next().unwrap_or_default().to_ascii_lowercase();
                match a.cmp(&b) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Report {
        Report {
            headers: vec!["Code".to_owned(), "Count".to_owned()],
            rows: vec![
                vec!["D10".to_owned(), "2".to_owned()],
                vec!["D2".to_owned(), "10".to_owned()],
                vec!["D1".to_owned(), "9".to_owned()],
            ],
            ..Report::default()
        }
    }

    #[test]
    fn a_caption_walks_default_up_down_and_back() {
        assert_eq!(next_sort(None, 0), Some((0, false)));
        assert_eq!(next_sort(Some((0, false)), 0), Some((0, true)));
        assert_eq!(next_sort(Some((0, true)), 0), None);
        assert_eq!(next_sort(Some((0, true)), 1), Some((1, false)));
    }

    #[test]
    fn codes_sort_naturally_and_counts_sort_as_numbers() {
        let report = report();
        let by_code = ordered_indices(&report, Some((0, false)));
        assert_eq!(by_code, vec![2, 1, 0], "D1, D2, D10");
        let by_code_down = ordered_indices(&report, Some((0, true)));
        assert_eq!(by_code_down, vec![0, 1, 2], "D10, D2, D1");
        let by_count = ordered_indices(&report, Some((1, false)));
        assert_eq!(by_count, vec![0, 2, 1], "2, 9, 10 rather than 10, 2, 9");
        assert_eq!(ordered_indices(&report, None), vec![0, 1, 2]);
    }
}
