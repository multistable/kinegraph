// SPDX-License-Identifier: Apache-2.0
//! The fit of a list to the room that a line leaves it: a list of a refusal's `details` holds its first items, in their order, as many as fit, and a count beside it says how many there are (command line §10 item 4); a server's problem so holds its first members that fit whole, and the first items of the list that is the first member not to fit whole, with `details_cut` and no count (item 4); a list of `args` so too, ended by the item `…` where it was cut (item 3).
//!
//! No item is passed over to reach a later one, so a reader of the line knows which items it was not given: those after the last one shown. Where the first alone does not fit, the list is empty. Each item is measured once, so the time grows with the number of items. A list that holds its last items, as `manifests_not_given`'s `said` does (project §7), is fitted the same way from its end: [`last_fitting`].
//!
//! A text that an event holds and no rule of §10 cuts, a line that a worker's program wrote, of `dev`'s `said`, and what a runner said, of `end`'s `runner_refused`, is cut by [`fitting_start`] to its longest start that keeps the event within its bound: a start ends between two characters, the empty start is taken to fit and is never asked of, and the longest is found by halving, between the longest start known to fit and the shortest known not to, so that the number of starts that it asks of grows with the logarithm of the text's length.

/// Returns how many of the first items of a list fit in `room` bytes, where each takes the bytes that `taken` gives in its order, and each after the first one more for its comma.
pub(crate) fn first_fitting(taken: impl IntoIterator<Item = usize>, room: usize) -> usize {
    let (mut used, mut kept) = (0_usize, 0);
    for bytes in taken {
        let comma = usize::from(kept > 0);
        let Some(after) = used
            .checked_add(bytes)
            .and_then(|sum| sum.checked_add(comma))
        else {
            break;
        };
        if after > room {
            break;
        }
        (used, kept) = (after, kept + 1);
    }
    kept
}

/// Returns how many of the last items of a list fit in `room` bytes, where each takes the bytes that `taken` gives in its order, and each but the last one more for its comma: the list measured from its end, as [`first_fitting`] measures one from its start.
pub(crate) fn last_fitting(taken: impl DoubleEndedIterator<Item = usize>, room: usize) -> usize {
    first_fitting(taken.rev(), room)
}

/// Returns the longest start of `text`, cut between two characters, of which `fits` holds, the whole where it holds of the whole: `fits` is asked of starts alone, and is to hold of each start shorter than one of which it holds, as of a start of a text that an event holds, which keeps the event within its bound where a longer one does.
pub fn fitting_start(text: &str, mut fits: impl FnMut(&str) -> bool) -> &str {
    let ends: Vec<usize> = (text.char_indices().map(|(at, _)| at))
        .chain([text.len()])
        .collect();
    let start = |count: usize| {
        text.get(..ends.get(count).copied().unwrap_or(0))
            .unwrap_or_default()
    };
    let (mut fitting, mut past) = (0, ends.len());
    while past - fitting > 1 {
        let middle = fitting + (past - fitting) / 2;
        if fits(start(middle)) {
            fitting = middle;
        } else {
            past = middle;
        }
    }
    start(fitting)
}

#[cfg(test)]
mod tests {
    use super::{first_fitting, last_fitting};

    /// A list holds its first items as many as fit, each after the first with its comma, and stops at the first that does not fit.
    ///
    /// Scenario: items of 3, 4, 2 and 1 bytes are fitted in rooms of 0, 3, 7, 8 and 13 bytes; then items of 9 and 1 byte in a room of 5.
    ///
    /// Expected behavior:
    /// - the rooms hold 0, 1, 1, 2 and 4 items: two take 3 + 1 + 4;
    /// - a first item that does not fit leaves the list empty, though the second would fit.
    #[test]
    fn a_list_holds_its_first_items_as_many_as_fit() {
        let fitted = [0, 3, 7, 8, 13].map(|room| first_fitting([3, 4, 2, 1], room));

        assert_eq!(fitted, [0, 1, 1, 2, 4]);
        assert_eq!(first_fitting([9, 1], 5), 0);
    }

    /// A list that holds its last items holds as many as fit, from its end, and stops at the first from the end that does not fit.
    ///
    /// Scenario: items of 1, 2, 4 and 3 bytes are fitted from their end in rooms of 0, 3, 7, 8 and 13 bytes; then items of 1 and 9 bytes in a room of 5.
    ///
    /// Expected behavior:
    /// - the rooms hold the last 0, 1, 1, 2 and 4 items;
    /// - a last item that does not fit leaves the list empty, though the one before it would fit.
    #[test]
    fn a_list_holds_its_last_items_as_many_as_fit() {
        let fitted = [0, 3, 7, 8, 13].map(|room| last_fitting([1, 2, 4, 3].into_iter(), room));

        assert_eq!(fitted, [0, 1, 1, 2, 4]);
        assert_eq!(last_fitting([1, 9].into_iter(), 5), 0);
    }
}
