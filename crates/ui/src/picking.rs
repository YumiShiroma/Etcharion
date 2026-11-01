//! The set a command collects before the right button confirms it.
//!
//! Commands follow one order: the command first, the objects second, the right
//! button last. While a tool waits, every click and every rubber band adds to
//! the same set, the picks may sit anywhere on the board, and a click on a
//! member takes it back out.

use crate::*;

/// Adds a hit to a picking set or drops it, keeping one primary.
///
/// A command waiting for objects collects them click by click: the new hit
/// becomes the primary, the previous one joins the rest, and a second click on
/// any member takes it back out.
pub(crate) fn toggle_hit(primary: &mut Option<Hit>, multi: &mut Vec<Hit>, hit: Hit) {
    if *primary == Some(hit) {
        *primary = multi.pop();
        return;
    }
    if let Some(position) = multi.iter().position(|other| *other == hit) {
        multi.remove(position);
        return;
    }
    if let Some(previous) = primary.replace(hit) {
        multi.push(previous);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_set_grows_across_the_board_and_drops_on_a_second_click() {
        let first = Hit {
            layer: 0,
            object: 1,
        };
        let second = Hit {
            layer: 3,
            object: 7,
        };
        let mut primary = None;
        let mut multi = Vec::new();

        toggle_hit(&mut primary, &mut multi, first);
        assert_eq!(primary, Some(first), "the first pick becomes the primary");
        assert!(multi.is_empty());

        toggle_hit(&mut primary, &mut multi, second);
        assert_eq!(primary, Some(second));
        assert_eq!(multi, vec![first], "a pick in another place joins the set");

        toggle_hit(&mut primary, &mut multi, second);
        assert_eq!(primary, Some(first), "a second click takes it back out");
        assert!(multi.is_empty());

        toggle_hit(&mut primary, &mut multi, first);
        assert_eq!(primary, None);
        assert!(multi.is_empty(), "an empty set has no primary");
    }
}
