// SPDX-License-Identifier: Apache-2.0
//! The writer of a server's events, on a thread of its own, so that what the server serves never waits on its standard output (command line §1).
//!
//! The thread takes one event at a time, and no event waits for it: `ready` is handed to it before the server serves, and a `heartbeat` that it cannot take at once, since it is still writing the event before, is not written, so that none waits behind another. Once the system refuses a write, as it does once standard output's reader has gone, the thread writes no event more, and the server says so once on standard error, at its next beat or as it ends. `end` is written where the thread takes it at once, and the program then waits for its write no longer than [`ENDING`]; where the thread is still writing, `end` is not written and the program does not wait, so that a write held by a full pipe does not hold the exit, which is the authority.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::time::Duration;

use output::{Event, PROGRAM};

/// How long the program waits, as it ends, for the writer to write the `end` that it took: a write that a stream takes ends within microseconds, so a writer that has not ended by then is held by its stream.
const ENDING: Duration = Duration::from_secs(1);

/// The writer of a server's events.
pub(crate) struct Teller {
    /// What hands the thread an event: it holds none, so that an event is taken only where the thread waits for one.
    events: SyncSender<Event>,
    /// What the thread says went wrong, for standard error.
    said: Receiver<String>,
    /// What says that the thread has ended.
    ended: Receiver<()>,
}

impl Teller {
    /// Starts the writer, which writes each event on `out`.
    ///
    /// # Errors
    ///
    /// The system's refusal of a thread.
    pub(crate) fn start(out: impl Write + Send + 'static) -> std::io::Result<Self> {
        let (events, taken) = sync_channel(0);
        let (say, said) = channel();
        let (end, ended) = sync_channel(1);
        std::thread::Builder::new()
            .name("events".to_owned())
            .spawn(move || {
                written(&taken, out, &say);
                let _ended = end.send(());
            })?;
        Ok(Self {
            events,
            said,
            ended,
        })
    }

    /// Hands `event`, the first, to the writer, once it waits for it.
    pub(crate) fn first(&self, event: Event) {
        let _taken = self.events.send(event);
    }

    /// Hands `event` to the writer where it takes it at once, and drops it otherwise; then says on `stderr` what the writer said went wrong since. Returns whether the writer took it.
    pub(crate) fn tell(&self, event: Event, stderr: &mut impl Write) -> bool {
        let taken = self.events.try_send(event).is_ok();
        said(&self.said, stderr);
        taken
    }

    /// Hands `end`, the last event, to the writer where it takes it at once, and then waits no longer than [`ENDING`] for it to be written; says on `stderr` what the writer said went wrong.
    pub(crate) fn end(self, end: Event, stderr: &mut impl Write) {
        let Self {
            events,
            said: told,
            ended,
        } = self;
        let taken = events.try_send(end).is_ok();
        drop(events);
        if taken {
            let _ended = ended.recv_timeout(ENDING);
        }
        said(&told, stderr);
    }
}

/// Says on `stderr` each thing that the writer said went wrong, which `told` gives, since it was last asked.
fn said(told: &Receiver<String>, stderr: &mut impl Write) {
    for said in told.try_iter() {
        let _written = writeln!(stderr, "{PROGRAM}: {said}");
    }
}

/// Writes each event that `taken` gives on `out` until it gives none more, or until the system refuses a write, and tells `say` what went wrong.
fn written(taken: &Receiver<Event>, mut out: impl Write, say: &Sender<String>) {
    for event in taken {
        match cli_runtime::print_event(&event, &mut out) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let _said = say.send(format!(
                    "standard output refused an event, and no event is written after it: {error}"
                ));
                return;
            }
            Err(unwritten) => {
                let _said = say.send(format!("an event was not written: {unwritten}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use output::{End, Ended, Event, Heartbeat, Readied, Ready, ServeReady};

    use super::Teller;

    /// Returns a server's `ready`.
    fn ready() -> Event {
        Event::Ready(Ready {
            command: "kinegraph serve".to_owned(),
            server: None,
            space: None,
            untrusted: false,
            readied: Readied::Serve(ServeReady {
                url: "http://127.0.0.1:5463".to_owned(),
            }),
        })
    }

    /// Returns a `heartbeat`.
    const fn heartbeat() -> Event {
        Event::Heartbeat(Heartbeat { untrusted: false })
    }

    /// Returns the `end` of a server that ended well.
    fn end() -> Event {
        Event::End(End::new(Ended::Well, Vec::new()).unwrap())
    }

    /// A stream that holds what is written on it, and tells `wrote` after each write.
    struct Kept {
        /// What was written.
        bytes: Arc<Mutex<Vec<u8>>>,
        /// Where each write is told.
        wrote: Sender<()>,
    }

    impl Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.bytes.lock().unwrap().extend_from_slice(bytes);
            self.wrote.send(()).unwrap();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A stream each of whose writes waits until `held` gives way, as a full pipe holds a write, and that counts each write and tells `begun` of it.
    struct Full {
        /// What gives way.
        held: Receiver<()>,
        /// How many writes were begun.
        count: Arc<Mutex<usize>>,
        /// Where each write is told as it begins.
        begun: Sender<()>,
    }

    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            *self.count.lock().unwrap() += 1;
            self.begun.send(()).unwrap();
            let _given = self.held.recv();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A stream that refuses every write, as a pipe whose reader has gone does, and counts each.
    struct Gone(Arc<Mutex<usize>>);

    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            *self.0.lock().unwrap() += 1;
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The writer writes `ready`, a heartbeat that it takes, and `end`, in their order, and says nothing on standard error.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that takes every write; once it is written, a heartbeat, told again until the writer takes it; once that is written, `end`.
    ///
    /// Expected behavior:
    /// - the stream holds the three events, one line each, in that order;
    /// - nothing is said on standard error.
    #[test]
    fn the_writer_writes_each_event_that_it_takes_in_its_order() {
        let (bytes, (wrote, written)) = (Arc::new(Mutex::new(Vec::new())), channel());
        let teller = Teller::start(Kept {
            bytes: Arc::clone(&bytes),
            wrote,
        })
        .unwrap();
        let mut stderr = Vec::new();

        teller.first(ready());
        written.recv().unwrap();
        while !teller.tell(heartbeat(), &mut stderr) {}
        written.recv().unwrap();
        teller.end(end(), &mut stderr);

        let lines = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        let events: Vec<&str> = (lines.lines())
            .map(|line| line.split('"').nth(3).unwrap())
            .collect();
        assert_eq!(events, ["ready", "heartbeat", "end"]);
        assert_eq!(stderr, b"");
    }

    /// While a full stream holds the writer, no heartbeat waits for it, none waits behind another, and `end` does not hold the exit.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that holds each write; once its write is begun, three heartbeats are told, then `end`; the stream then gives way.
    ///
    /// Expected behavior:
    /// - the three heartbeats are not taken, and they and `end` return within 5 seconds while the stream holds `ready`, `end` with no wait;
    /// - `ready` is the one write that was begun by then;
    /// - nothing is said on standard error.
    #[test]
    fn a_full_stream_holds_no_heartbeat_and_not_the_exit() {
        let ((give, held), (told, begun)) = (channel(), channel());
        let count = Arc::new(Mutex::new(0));
        let teller = Teller::start(Full {
            held,
            count: Arc::clone(&count),
            begun: told,
        })
        .unwrap();

        teller.first(ready());
        begun.recv().unwrap();
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let mut stderr = Vec::new();
            let taken = [(); 3].map(|()| teller.tell(heartbeat(), &mut stderr));
            teller.end(end(), &mut stderr);
            tell.send((taken, stderr)).unwrap();
        });
        let returned = told.recv_timeout(Duration::from_secs(5));
        let begun = *count.lock().unwrap();
        drop(give);

        let (taken, stderr) = returned.expect("a heartbeat or `end` waited on the stream");
        assert_eq!(taken, [false; 3]);
        assert_eq!(begun, 1);
        assert_eq!(stderr, b"");
    }

    /// Once the system refuses a write, the writer writes no event more, and the server says so once.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that refuses every write; heartbeats are told until the server says something on standard error; then two more events are handed to it, each waiting until the writer takes it or has ended; then `end`.
    ///
    /// Expected behavior:
    /// - one write was tried, that of `ready`;
    /// - standard error holds one line, which says that standard output refused an event and that no event is written after it, with what the system said.
    #[test]
    fn once_a_write_is_refused_no_event_is_written_and_it_is_said_once() {
        let tried = Arc::new(Mutex::new(0));
        let teller = Teller::start(Gone(Arc::clone(&tried))).unwrap();
        let mut stderr = Vec::new();

        teller.first(ready());
        while stderr.is_empty() {
            let _taken = teller.tell(heartbeat(), &mut stderr);
        }
        teller.first(heartbeat());
        teller.first(heartbeat());
        teller.end(end(), &mut stderr);

        let said = String::from_utf8(stderr).unwrap();
        assert_eq!(*tried.lock().unwrap(), 1);
        assert_eq!(said.lines().count(), 1, "{said}");
        assert!(
            said.starts_with(
                "kinegraph: standard output refused an event, and no event is written after it: "
            ),
            "{said}"
        );
    }
}
