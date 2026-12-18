// SPDX-License-Identifier: Apache-2.0
//! The verdict of CI's last job, `ci-ok`, which answers for the whole run: it is green only when every other job succeeded.
//!
//! It reads what GitHub gives a job as `needs`: each job that it waited for, with the one word of how that ended. `success` alone passes. A job that failed is a finding. A job that was cancelled, that was skipped, or that ended in a word this does not know has judged nothing, so it is no finding and no pass: the run has no verdict, and has to run again.

use std::io::{self, Write};

use serde_json::{Map, Value};

use crate::UNJUDGED;
use crate::finding::{Failure, Finding, Form};

/// The workflow whose jobs are judged.
const WORKFLOW: &str = ".github/workflows/ci.yml";

/// How a job ended.
enum Ended {
    /// It succeeded.
    Succeeded,
    /// It failed.
    Failed,
    /// It judged nothing, with GitHub's word for how it ended.
    Unjudged(String),
}

/// Prints the verdict on the jobs of the file `needs`, and returns the exit: 1 where a job failed, and 2 where none did and one judged nothing.
pub(crate) fn run(needs: &str, out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let jobs = std::fs::read_to_string(needs).ok();
    let jobs = jobs.and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok());
    let Some(jobs) = jobs.filter(|jobs| !jobs.is_empty()) else {
        return unjudged(&format!("`{needs}` names no job"), err);
    };
    let (mut failed, mut without) = (Vec::new(), Vec::new());
    for (job, said) in &jobs {
        match ended(said) {
            Ended::Succeeded => {}
            Ended::Failed => failed.push(job),
            Ended::Unjudged(word) => without.push((job, word)),
        }
    }
    for job in &failed {
        let finding = Finding {
            path: WORKFLOW.to_owned(),
            line: 1,
            rule: "ci-ok".to_owned(),
            message: format!("The job `{job}` failed."),
            fix: "Mend what the run's red jobs report. The job `checks` is one for each member, under the member's name.".to_owned(),
        };
        writeln!(out, "{}", finding.print(Form::Github)?)?;
    }
    for (job, word) in &without {
        if failed.is_empty() {
            unjudged(&format!("the job `{job}` ended `{word}`"), err)?;
        } else {
            writeln!(
                err,
                "note: the job `{job}` ended `{word}`, and judged nothing"
            )?;
        }
    }
    if failed.is_empty() && without.is_empty() {
        writeln!(out, "ci-ok: each of the {} jobs succeeded", jobs.len())?;
        return Ok(0);
    }
    Ok(if failed.is_empty() { UNJUDGED } else { 1 })
}

/// Returns how the job ended of which GitHub says `said`.
fn ended(said: &Value) -> Ended {
    match said.get("result").and_then(Value::as_str) {
        Some("success") => Ended::Succeeded,
        Some("failure") => Ended::Failed,
        other => Ended::Unjudged(other.unwrap_or("nothing").to_owned()),
    }
}

/// Says that there is no verdict, and why, and returns the exit.
fn unjudged(why: &str, err: &mut impl Write) -> io::Result<u8> {
    let failure = Failure::new(
        "ci-ok",
        &format!("No verdict, run again: {why}"),
        "Run what did not succeed again, by `gh run rerun <run> --failed`, or after 3 days the whole, without `--failed`, since what its jobs kept is gone. A job past its `timeout-minutes` is cancelled too: where it is again, its log says what waits",
    );
    writeln!(err, "{}", failure.print(Form::Github)).map(|()| UNJUDGED)
}
