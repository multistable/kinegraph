// SPDX-License-Identifier: Apache-2.0
//! A server's runner against settings §2: the two words that `runner.kind` takes, each read back as its runner, and no other.

use kinegraph_runs::ServerRunner;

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
