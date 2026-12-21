// SPDX-License-Identifier: Apache-2.0
//! How a test names a space: one by its name, and a set of spaces by theirs. It stands once, here, and the tests of other crates include it by its path, naming this crate `kinegraph_access`.

use std::collections::BTreeSet;

use kinegraph_access::Space;

/// Returns a space by its name, or none where the name is no space's.
pub(crate) fn space(name: &str) -> Option<Space> {
    name.parse().ok()
}

/// Returns the spaces of `names`, or none where one is no space's name.
pub(crate) fn spaces(names: &[&str]) -> Option<BTreeSet<Space>> {
    names.iter().copied().map(space).collect()
}
