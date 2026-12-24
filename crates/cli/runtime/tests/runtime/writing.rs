// SPDX-License-Identifier: Apache-2.0
//! The one writer: a line on the stream that it is handed, with its one line feed, and the exit class that the program ends with, the line's even where the system refuses the write (command line §1, §4).

use std::io::{self, Write};

use kinegraph_cli_runtime::{Printed, print};

use crate::planted::words;

/// A stream that refuses every write, as a pipe whose reader has gone does.
pub(crate) struct Gone;

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A refusal of the reader's is written as one line, the text of its line with one line feed, and gives its code's exit class, whether or not the stream takes it.
///
/// Scenario: the refusal of `serv` is written on a stream that takes it, and on one that refuses every write.
///
/// Expected behavior:
/// - the stream holds the line's text alone, which ends with its one line feed, and opens as the page's refusal of `kinegraph chek` does;
/// - the exit is `2`, the class of `usage`, and the write was taken;
/// - on the stream that refuses, the exit is `2` still, and what the system said is held.
#[test]
fn a_line_is_written_with_its_exit_class_whether_or_not_the_stream_takes_it() {
    let line = words("serv").unwrap_err().line().unwrap();
    let mut out = Vec::new();
    let printed = print(&line, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text, line.text().unwrap());
    assert_eq!(text.matches('\n').count(), 1);
    assert!(text.ends_with('\n'));
    assert!(text.starts_with(r#"{"format_version":1,"ok":false,"command":"kinegraph serv","error":{"code":"usage","reason":"unknown_leaf","answers":"caller","#));
    assert!(matches!(printed, Printed::Written { exit: 2 }));
    let refused = print(&line, &mut Gone).unwrap();
    assert_eq!(refused.exit(), 2);
    assert!(
        matches!(refused, Printed::Refused { exit: 2, error } if error.kind() == io::ErrorKind::BrokenPipe)
    );
}
