// SPDX-License-Identifier: Apache-2.0
//! How a case answers the attempts of a node's job.

use std::num::NonZeroU32;

use graphs::Name;
use kinegraph_runner::cases;

/// An attempt takes the answer at its place in its node's list, and past the list's end the last.
///
/// Scenario: the attempts 1 to 4 of `refund` are answered by the case `thin_retried`, which lists three answers, and attempt 1 of `shape`, which it does not answer.
///
/// Expected behavior:
/// - attempts 1, 2 and 3 take the first, the second and the third answer;
/// - attempt 4 takes the third;
/// - `shape` has none.
#[test]
fn an_attempt_takes_its_place_s_answer_and_past_the_end_the_last() {
    let case = cases()
        .into_iter()
        .find(|case| case.name == "thin_retried")
        .unwrap();
    let refund = Name("refund".to_owned());
    let listed = &case.answers[&refund];
    let answer = |attempt: u32| case.answer(&refund, NonZeroU32::new(attempt).unwrap());

    assert_eq!(
        (1..=4).map(answer).collect::<Vec<_>>(),
        [&listed[0], &listed[1], &listed[2], &listed[2]].map(Some)
    );
    assert_eq!(
        case.answer(&Name("shape".to_owned()), NonZeroU32::MIN),
        None
    );
}
