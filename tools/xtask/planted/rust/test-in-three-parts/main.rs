// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {}

/// One is one.
///
/// Expected behavior:
/// - it is.
#[test]
// The fault: it does not say what is done.
fn one_is_one() {
    assert_eq!("1".parse(), Ok(1));
}
