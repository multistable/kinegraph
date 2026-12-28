// SPDX-License-Identifier: Apache-2.0
//! The lines that a worker's program writes on one of its streams, each as it comes (project §5).
//!
//! A line is kept as far as its first [`KEPT`] bytes, an event's bound, which no `said` event's text can be longer than however it is read, and the rest of it is read and dropped up to its line feed; so what `dev` holds of a program stays bounded however long its lines are. What the program wrote last, and ended with no line feed, is a line too. A stream that the system refuses to read is at its end.

use std::pin::Pin;
use std::task::{Context, Poll, ready};

use output::Line as Printed;
use tokio::io::{AsyncBufRead, AsyncRead, BufReader};

/// How many of a line's first bytes are kept: an event's bound (command line §10).
pub(crate) const KEPT: usize = Printed::RESULT_BYTES;

/// One line that a program wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// Its first bytes, as far as [`KEPT`], without its line feed.
    pub(crate) bytes: Vec<u8>,
    /// Whether it was longer than what is kept.
    pub(crate) past: bool,
}

/// The reader of a stream's lines.
pub(crate) struct Lines<R> {
    /// The stream.
    stream: BufReader<R>,
    /// The line that is being written: its first bytes, and whether it is longer.
    line: Line,
    /// Whether a byte of the line that is being written has come.
    open: bool,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    /// Returns the reader of `stream`'s lines.
    pub(crate) fn new(stream: R) -> Self {
        Self {
            stream: BufReader::new(stream),
            line: Line {
                bytes: Vec::new(),
                past: false,
            },
            open: false,
        }
    }

    /// Returns the next line that the stream gives, or none at its end.
    pub(crate) fn poll_line(&mut self, context: &mut Context<'_>) -> Poll<Option<Line>> {
        loop {
            let read = ready!(Pin::new(&mut self.stream).poll_fill_buf(context));
            let Ok(bytes) = read else {
                return Poll::Ready(self.ended());
            };
            if bytes.is_empty() {
                return Poll::Ready(self.ended());
            }
            let feed = bytes.iter().position(|&byte| byte == b'\n');
            let part = feed.map_or(bytes, |at| bytes.get(..at).unwrap_or_default());
            let room = KEPT.saturating_sub(self.line.bytes.len());
            self.line.past |= part.len() > room;
            self.line.bytes.extend(part.iter().take(room));
            self.open = true;
            let taken = feed.map_or(bytes.len(), |at| at + 1);
            Pin::new(&mut self.stream).consume(taken);
            if feed.is_some() {
                return Poll::Ready(Some(self.taken()));
            }
        }
    }

    /// Returns the line that was being written, where a byte of it came, at the stream's end.
    fn ended(&mut self) -> Option<Line> {
        self.open.then(|| self.taken())
    }

    /// Returns the line that was being written, and begins the next.
    fn taken(&mut self) -> Line {
        self.open = false;
        std::mem::replace(
            &mut self.line,
            Line {
                bytes: Vec::new(),
                past: false,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;

    use super::{KEPT, Line, Lines};

    /// A line is kept as far as its first bytes up to an event's bound, the rest dropped up to its line feed, and what a stream ends with, with no line feed, is a line too.
    ///
    /// Scenario: a stream gives `short`, a line of 10 bytes more than the bound, and `last` with no line feed, and ends.
    ///
    /// Expected behavior:
    /// - the lines are `short`, whole; the bound's first bytes of the long one, marked as longer; and `last`, whole;
    /// - then the stream gives none.
    #[test]
    fn a_line_is_kept_to_its_bound_and_the_last_needs_no_line_feed() {
        let mut stream = b"short\n".to_vec();
        stream.extend(vec![b'x'; KEPT + 10]);
        stream.extend(b"\nlast");

        let read = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let mut lines = Lines::new(stream.as_slice());
                let mut read = Vec::new();
                while let Some(line) = poll_fn(|context| lines.poll_line(context)).await {
                    read.push(line);
                }
                read
            });

        let whole = |text: &str| Line {
            bytes: text.as_bytes().to_vec(),
            past: false,
        };
        let long = Line {
            bytes: vec![b'x'; KEPT],
            past: true,
        };
        assert_eq!(read, [whole("short"), long, whole("last")]);
    }
}
