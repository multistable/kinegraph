// SPDX-License-Identifier: Apache-2.0
//! The machine's core against `docs/spec/foundations.md` §2.2 and §2.3: what a join comes to over every combination of the states of its in-edges, the state that an edge reads from a firing, the phase of a firing, which moves only forward, and against `docs/spec/machine.md` §4 the keys that the machine makes.

#[cfg(test)]
mod edges;
#[cfg(test)]
mod joins;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod phases;

/// Returns every list of `length` items drawn from `items`, with each item in each place.
#[cfg(test)]
fn every<T: Copy>(items: &[T], length: usize) -> Vec<Vec<T>> {
    (0..length).fold(vec![vec![]], |lists, _| {
        (lists.iter())
            .flat_map(|list| {
                items
                    .iter()
                    .map(|&item| [list.as_slice(), &[item]].concat())
            })
            .collect()
    })
}
