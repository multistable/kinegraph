// SPDX-License-Identifier: Apache-2.0
//! A server's runner against settings §2: the two words that `runner.kind` takes, each read back as its runner, and no other; whose a store is, as a server of either runner finds it; and a queue's name, as `runner.temporal.queues` gives one.

use kinegraph_runs::{ServerRunner, Whose, is_queue, whose};

/// Each server's runner is named by the word that settings §2 gives it, and that word reads back as that runner; any other text reads as none.
///
/// Scenario: each runner of `ServerRunner::ALL` is named, and its name read back; then texts that are the word of neither are read.
///
/// Expected behavior:
/// - the names are `local` and `temporal`, in that order;
/// - each name reads back as its runner;
/// - `rehearsal`, which is a runner and no server's, `Local` and `temporal ` in another case or with a space, and the empty text read as none.
#[test]
fn each_runner_s_name_reads_back_as_it_and_another_word_as_none() {
    let names = ServerRunner::ALL.map(ServerRunner::name);

    assert_eq!(names, ["local", "temporal"]);
    assert_eq!(names.map(ServerRunner::named), ServerRunner::ALL.map(Some));
    for word in ["rehearsal", "Local", "temporal ", ""] {
        assert_eq!(ServerRunner::named(word), None, "{word:?}");
    }
}

/// A store is a server's own where the runner that it names is the server's, and another's where it is the other runner or none that the build knows.
///
/// Scenario: a server of each runner asks whose a store is that names the local runner, one that names the Temporal runner, and one whose word is no runner's.
///
/// Expected behavior:
/// - the local runner's server finds the first its own, and the other two another's;
/// - the Temporal runner's finds the second its own, and the other two another's.
#[test]
fn a_store_is_its_own_runner_s_and_another_s_to_every_other() {
    let named = [
        Some(ServerRunner::Local),
        Some(ServerRunner::Temporal),
        None,
    ];

    let found = ServerRunner::ALL.map(|runner| named.map(|named| whose(named, runner)));

    assert_eq!(
        found,
        [
            [Whose::This, Whose::Other, Whose::Other],
            [Whose::Other, Whose::This, Whose::Other]
        ]
    );
}

/// A queue's name is a text of one character or more that holds no `{` or `}` but in `{space}`, which stands for the job's space (settings §2).
///
/// Scenario: texts of each form are asked: with no brace, with `{space}` alone, beside other text and twice; then the empty text, and texts with another name in braces, one brace alone, `{space}` with a space in it, and a brace on each side of `{space}`.
///
/// Expected behavior:
/// - each of the first four is a queue's name;
/// - none of the others is.
#[test]
fn a_queue_s_name_holds_a_brace_in_the_mark_of_the_space_alone() {
    for name in ["shop", "{space}", "shop-{space}.jobs", "{space}{space}"] {
        assert!(is_queue(name), "{name:?}");
    }
    for name in ["", "{run}", "shop{", "}shop", "{ space}", "{{space}}"] {
        assert!(!is_queue(name), "{name:?}");
    }
}
