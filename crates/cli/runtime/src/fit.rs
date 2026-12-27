// SPDX-License-Identifier: Apache-2.0
//! The fit of a list to the room that a line leaves it: a list of a refusal's `details` holds its first items, in their order, as many as fit, and a count beside it says how many there are (command line §10 item 4); a list of `args` so too, ended by the item `…` where it was cut (item 3).
//!
//! No item is passed over to reach a later one, so a reader of the line knows which items it was not given: those after the last one shown. Where the first alone does not fit, the list is empty. Each item is measured once, so the time grows with the number of items.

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

#[cfg(test)]
mod tests {
    use super::first_fitting;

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
}
