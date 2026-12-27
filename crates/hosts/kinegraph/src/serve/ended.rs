// SPDX-License-Identifier: Apache-2.0
//! The `end` of a leaf that serves, `serve` or `dev`, and the exit that the program ends with (command line §1 item 5): it ended well, or badly with the refusal that it met, followed by the leaf's description, and holds `untrusted` where the leaf's description states it.
//!
//! An event is bounded as a result's line is (command line §1 item 5, §10), and `runner_refused`'s `said` is what the runner said, in its words, of no bound of its own. No rule of §10 cuts such a text: item 3 cuts a text that the caller gave, and `said` is the runner's. So where `said` would take `end` past its bound, it is cut to its first characters that keep `end` within it, followed by `…`, as the runtime ends a text that it cuts, so that `end` is always written.

use output::{
    End, Ended, Event, LeafDescription, ProgramRefusal, Refused, RunnerRefused, Unmade, Unwritten,
};

/// Returns the `end` of `leaf`, which serves and ended as `served` says, and the exit that the program ends with: `0` where it ended well, and the class of its refusal's code where it did not, with `runner_refused`'s `said` cut as the module's head says.
///
/// # Errors
///
/// [`Unmade`], beside the exit, where `end` is not made, which it never is: one that ended badly is followed by the leaf's description.
pub(crate) fn end_of(
    leaf: &LeafDescription,
    served: Result<(), ProgramRefusal>,
) -> (Result<Event, Unmade>, u8) {
    let trusted = |end: End| {
        if leaf.leaf().untrusted {
            end.untrusted()
        } else {
            end
        }
    };
    let refusal = match served {
        Ok(()) => {
            return (
                End::new(Ended::Well, Vec::new())
                    .map(trusted)
                    .map(Event::End),
                0,
            );
        }
        Err(refusal) => refusal,
    };
    let made = |refusal: &ProgramRefusal| {
        let Refused { error, fix, .. } = Refused::from(refusal);
        let exit = error.code().exit_class();
        let next = vec![cli_runtime::describe_leaf(&leaf.leaf().path)];
        (
            End::new(Ended::Badly { error, fix }, next)
                .map(trusted)
                .map(Event::End),
            exit,
        )
    };
    let whole = made(&refusal);
    let ProgramRefusal::RunnerRefused(RunnerRefused { said }) = &refusal else {
        return whole;
    };
    let past = |made: &(Result<Event, Unmade>, u8)| {
        matches!(
            made.0.as_ref().map(Event::text),
            Ok(Err(Unwritten::PastBound { .. }))
        )
    };
    if !past(&whole) {
        return whole;
    }
    let cut = |kept: usize| {
        made(&ProgramRefusal::RunnerRefused(RunnerRefused {
            said: said.chars().take(kept).chain(['…']).collect(),
        }))
    };
    let (mut fits, mut past_at) = (0, said.chars().count());
    while past_at - fits > 1 {
        let middle = fits + (past_at - fits) / 2;
        if past(&cut(middle)) {
            past_at = middle;
        } else {
            fits = middle;
        }
    }
    cut(fits)
}

#[cfg(test)]
mod tests {
    use output::{Line, ProgramRefusal, RunnerRefused};
    use serde_json::Value;

    use super::end_of;
    use crate::leaves;

    /// A server whose runner said, as it stopped, far more than an event holds writes an `end` within an event's bound, with what the runner said cut to its first characters, followed by `…` (command line §1 item 5, §10).
    ///
    /// Scenario: the end of `serve` is made of `runner_refused` whose `said` is 20,000 characters, an opening sentence and then `é` again and again.
    ///
    /// Expected behavior:
    /// - the exit is 4, `refused`;
    /// - `end` is written, within a result's line's 8,192 bytes, as `runner_refused`;
    /// - its `said` opens as the runner's did, and is a part of it followed by `…`;
    /// - the part is the longest that fits: the runner's next character is an `é`, and its two bytes would take `end` past that bound.
    #[test]
    fn what_the_runner_said_past_an_event_s_bound_is_cut_so_that_end_is_within_it() {
        let tree = leaves::tree().unwrap();
        let serve = tree.leaf("serve").unwrap();
        let opening = "Temporal's library ended the server's worker: ";
        let said: String = opening
            .chars()
            .chain(std::iter::repeat_n('é', 20_000 - opening.chars().count()))
            .collect();
        let refusal = ProgramRefusal::RunnerRefused(RunnerRefused { said: said.clone() });

        let (end, exit) = end_of(serve, Err(refusal));

        assert_eq!(exit, 4);
        let text = end.unwrap().text().unwrap();
        assert!(text.len() <= Line::RESULT_BYTES, "{}", text.len());
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written["error"]["reason"], "runner_refused");
        let cut = written["error"]["details"]["said"].as_str().unwrap();
        let kept = cut.strip_suffix('…').unwrap();
        assert!(kept.starts_with(opening), "{cut}");
        assert!(said.starts_with(kept), "{cut}");
        let next = said.strip_prefix(kept).unwrap().chars().next();
        assert_eq!(next, Some('é'), "{cut}");
        assert!(
            text.len() + 'é'.len_utf8() > Line::RESULT_BYTES,
            "{}",
            text.len()
        );
    }
}
