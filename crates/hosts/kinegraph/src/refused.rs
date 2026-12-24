// SPDX-License-Identifier: Apache-2.0
//! What the program says of a refusal of its own, of the store or of where it listens: one line on standard error, its reason, its details as JSON and its fix, and the exit of its reason's class (command line §4, §5). `migrate` and `serve` say their refusals so.

use std::io::Write;
use std::process::ExitCode;

use output::{PROGRAM, ProgramRefusal};
use serde_json::Value;

/// Says `refusal` on `stderr`, and returns the exit of its reason's class.
pub(crate) fn refused(
    stderr: &mut impl Write,
    refusal: &ProgramRefusal,
) -> std::io::Result<ExitCode> {
    writeln!(stderr, "{PROGRAM}: {}", said(refusal))?;
    Ok(ExitCode::from(refusal.reason().code().exit_class()))
}

/// Returns what the program says of `refusal` on standard error: its reason, its details as JSON, and its fix.
pub(crate) fn said(refusal: &ProgramRefusal) -> String {
    let reason = refusal.reason();
    let details = Value::Object(refusal.details());
    format!("{} {details}: {}", reason.name(), reason.fix())
}

#[cfg(test)]
mod tests {
    use output::{ProgramRefusal, StoreUnreachable};

    use super::said;

    /// What the program says of a store that does not answer is its reason, what the system said, and that the same invocation is to be given again.
    ///
    /// Scenario: the program says the refusal of a store that does not answer, for a disk's fault of input and output.
    ///
    /// Expected behavior:
    /// - it is `store_unreachable`, its details with what the system said, and the fix to give the same invocation again once the store answers.
    #[test]
    fn a_store_that_does_not_answer_is_said_with_its_fix() {
        let refusal = ProgramRefusal::StoreUnreachable(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        });

        assert_eq!(
            said(&refusal),
            r#"store_unreachable {"why":"disk I/O error"}: Give the same invocation again once the store that the settings name answers."#
        );
    }
}
