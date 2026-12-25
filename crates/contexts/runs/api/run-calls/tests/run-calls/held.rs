// SPDX-License-Identifier: Apache-2.0
//! What a server of runs' routes stands at in a test, and holds open: the instant of its clock, how many requests it holds open at once, and a request refused for their number. It is `run-calls`' tests' own; the tests of runs' other crate of routes include this file by its path, beside `requests`' file of replies, which both name `replied`.

use serde_json::json;

use crate::replied::Replied;

/// The instant at which a server's clock stands until a test moves it.
pub(crate) const AT: &str = "2026-12-24T21:00:00Z";

/// How many requests a server holds open at once, unless a test says otherwise.
pub(crate) const HELD: usize = 4;

/// Holds that `reply` is `unavailable` with `Retry-After: 15`: a request refused for the number of the requests held open (API §6).
pub(crate) fn refused_for_their_number(reply: &Replied) {
    assert_eq!(reply.status, 503);
    assert_eq!(reply.problem(), ("unavailable".to_owned(), json!({})));
    assert_eq!(reply.headers["retry-after"], "15");
}
