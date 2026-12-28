// SPDX-License-Identifier: Apache-2.0
//! The writer of a server's events, on a thread of its own, so that what the server serves never waits on its standard output (command line §1).
//!
//! The thread takes one event at a time, and no event waits for it: `ready` is handed to it before the server serves, and a `heartbeat` that it cannot take at once, since it is still writing the event before, is not written, so that none waits behind another. Once the system refuses a write, as it does once standard output's reader has gone, the thread writes no event more, and the server says so once, by the kind of the system's error, at its next beat or as it ends, through what it is handed to say it with: the program's log, at `warn`. `end` is the last event: the thread writes it once it has written what it took, whatever it was doing when the server was told to end, and the program waits for that no longer than [`ENDING`], so that a write held by a full pipe holds the exit no longer, since the exit is the authority (command line §1 item 5). Where `dev` ends with a fault that no reason names, the writer is closed with no `end`, and waited for as long, so that what it took is written before the fault is said.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};

use output::{ENDING, Event};

/// The writer of a server's events.
pub(crate) struct Teller {
    /// What hands the thread an event: it holds none, so that an event is taken only where the thread waits for one.
    events: SyncSender<Event>,
    /// What hands the thread `end`, which it writes once `events` has gone and it has written what it took.
    last: SyncSender<Event>,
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
        let ((events, taken), (last, ending)) = (sync_channel(0), sync_channel(1));
        let (say, said) = channel();
        let (end, ended) = sync_channel(1);
        std::thread::Builder::new()
            .name("events".to_owned())
            .spawn(move || {
                written(&taken, &ending, out, &say);
                let _ended = end.send(());
            })?;
        Ok(Self {
            events,
            last,
            said,
            ended,
        })
    }

    /// Hands `event`, the first, to the writer, once it waits for it.
    pub(crate) fn first(&self, event: Event) {
        let _taken = self.events.send(event);
    }

    /// Hands `event` to the writer where it takes it at once, and drops it otherwise; then says by `say` what the writer said went wrong since. Returns whether the writer took it.
    pub(crate) fn tell(&self, event: Event, say: impl FnMut(&str)) -> bool {
        let taken = self.events.try_send(event).is_ok();
        said(&self.said, say);
        taken
    }

    /// Returns what hands the writer an event and waits until it takes it, as `dev` hands over each of its events, which wait in its own queue; the writer writes `end` once every such hand has gone.
    pub(crate) fn sender(&self) -> SyncSender<Event> {
        self.events.clone()
    }

    /// Says by `say` what the writer said went wrong since it was last asked.
    pub(crate) fn say(&self, say: impl FnMut(&str)) {
        said(&self.said, say);
    }

    /// Hands `end`, the last event, to the writer, which writes it once it has written what it took; waits no longer than [`ENDING`] for that, and says by `say` what the writer said went wrong.
    ///
    /// Under `dev`, this wait is the second of two, which run one after the other: `dev` has already waited as it ended, for no longer than this, for the writer to take what its queue still held.
    pub(crate) fn end(self, end: Event, say: impl FnMut(&str)) {
        let _handed = self.last.try_send(end);
        self.close(say);
    }

    /// Closes the writer, which writes what it took and then the `end` that it was handed, where it was handed one, and no other; waits no longer than [`ENDING`] for that, and says by `say` what the writer said went wrong.
    pub(crate) fn close(self, say: impl FnMut(&str)) {
        let Self {
            events,
            last,
            said: told,
            ended,
        } = self;
        drop((events, last));
        let _ended = ended.recv_timeout(ENDING);
        said(&told, say);
    }
}

/// Says by `say` each thing that the writer said went wrong, which `told` gives, since it was last asked.
fn said(told: &Receiver<String>, mut say: impl FnMut(&str)) {
    for said in told.try_iter() {
        say(&said);
    }
}

/// Writes each event that `taken` gives on `out` until it gives none more, then waits for the one that `ending` gives, or for its giver to go, and writes it, unless the system refuses a write first; and tells `say` what went wrong.
fn written(
    taken: &Receiver<Event>,
    ending: &Receiver<Event>,
    mut out: impl Write,
    say: &Sender<String>,
) {
    let last = std::iter::once_with(|| ending.recv().ok()).flatten();
    for event in taken.iter().chain(last) {
        match cli_runtime::print_event(&event, &mut out) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let _said = say.send(format!(
                    "standard output refused an event, and no event is written after it: {}",
                    cli_log::kind_of(&error)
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
    use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use output::{End, Ended, Event, Heartbeat, Readied, Ready, ServeReady};

    use super::{Teller, written};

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
            let _told = self.begun.send(());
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

    /// A stream that holds what is written on it, tells `begun` as each write begins, and returns from each a while later, as a stream takes a write in its own time.
    struct Slow {
        /// What was written.
        bytes: Arc<Mutex<Vec<u8>>>,
        /// Where each write is told as it begins.
        begun: Sender<()>,
        /// A channel on which nothing is sent, which paces each write.
        pace: Receiver<()>,
    }

    impl Write for Slow {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let _told = self.begun.send(());
            let _paced = self.pace.recv_timeout(Duration::from_millis(50));
            self.bytes.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// How long a test waits for what it runs on the writer before it fails: far past a write that a stream takes, and past `ENDING`.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// Returns what `body` returns, run on a thread of its own, and fails the test where it has not returned within [`PATIENCE`], so that a wait that does not end is a failure and not a hang.
    fn bounded<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let _told = tell.send(body());
        });
        told.recv_timeout(PATIENCE)
            .expect("the test waited on the writer past its patience")
    }

    /// Returns the name of each event that `bytes` hold, one line each.
    fn names(bytes: &Mutex<Vec<u8>>) -> Vec<String> {
        let lines = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        (lines.lines())
            .map(|line| line.split('"').nth(3).unwrap().to_owned())
            .collect()
    }

    /// The writer writes `ready`, a heartbeat that it takes, and `end`, in their order, and says nothing on standard error.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that takes every write; once it is written, a heartbeat, told again until the writer takes it; once that is written, `end`.
    ///
    /// Expected behavior:
    /// - the stream holds the three events, one line each, in that order;
    /// - nothing is said.
    #[test]
    fn the_writer_writes_each_event_that_it_takes_in_its_order() {
        let (bytes, (wrote, written)) = (Arc::new(Mutex::new(Vec::new())), channel());
        let teller = Teller::start(Kept {
            bytes: Arc::clone(&bytes),
            wrote,
        })
        .unwrap();

        let told = bounded(move || {
            let mut said = Vec::<String>::new();
            let mut say = |line: &str| said.push(line.to_owned());
            teller.first(ready());
            written.recv().unwrap();
            while !teller.tell(heartbeat(), &mut say) {}
            written.recv().unwrap();
            teller.end(end(), &mut say);
            said
        });

        assert_eq!(names(&bytes), ["ready", "heartbeat", "end"]);
        assert_eq!(told, Vec::<String>::new());
    }

    /// `end` is the last event written wherever the stream takes its writes, though the writer is still writing as the server is told to end.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that takes each write 50 milliseconds after it begins; once its write is begun, `end` is handed over.
    ///
    /// Expected behavior:
    /// - the stream holds `ready`, then `end`;
    /// - nothing is said.
    #[test]
    fn end_is_written_last_though_the_writer_is_still_writing() {
        let (bytes, (told, begun)) = (Arc::new(Mutex::new(Vec::new())), channel());
        let (_paced, pace) = channel();
        let teller = Teller::start(Slow {
            bytes: Arc::clone(&bytes),
            begun: told,
            pace,
        })
        .unwrap();

        let told = bounded(move || {
            let mut said = Vec::<String>::new();
            let mut say = |line: &str| said.push(line.to_owned());
            teller.first(ready());
            begun.recv().unwrap();
            teller.end(end(), &mut say);
            said
        });

        assert_eq!(names(&bytes), ["ready", "end"]);
        assert_eq!(told, Vec::<String>::new());
    }

    /// `end` is written though the events close before it is handed over, since the writer then waits for it.
    ///
    /// Scenario: the writer is started on a stream that takes every write; what hands it events goes first, and `end` is handed over 50 milliseconds after.
    ///
    /// Expected behavior:
    /// - the writer ends within 5 seconds;
    /// - the stream holds `end`, and nothing else;
    /// - nothing is said.
    #[test]
    fn end_is_written_though_the_events_close_before_it_is_handed_over() {
        let (bytes, (wrote, _written)) = (Arc::new(Mutex::new(Vec::new())), channel());
        let (kept, (say, said)) = (Arc::clone(&bytes), channel());

        bounded(move || {
            let ((events, taken), (last, ending)) = (sync_channel(0), sync_channel(1));
            let writer = std::thread::spawn(move || {
                written(&taken, &ending, Kept { bytes: kept, wrote }, &say);
            });
            drop(events);
            let (_pacer, pace) = channel::<()>();
            let _paced = pace.recv_timeout(Duration::from_millis(50));
            let _handed = last.send(end());
            writer.join().unwrap();
        });

        assert_eq!(names(&bytes), ["end"]);
        assert_eq!(said.try_iter().count(), 0);
    }

    /// While a full stream holds the writer, no heartbeat waits for it, none waits behind another, and `end` holds the exit no longer than `ENDING`.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that holds each write; once its write is begun, three heartbeats are told, then `end`; the stream then gives way.
    ///
    /// Expected behavior:
    /// - the three heartbeats are not taken, and they and `end` return while the stream holds `ready`, within 5 seconds;
    /// - `ready` is the one write that was begun by then;
    /// - nothing is said.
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

        let counted = Arc::clone(&count);
        let (taken, told, begun) = bounded(move || {
            let mut said = Vec::<String>::new();
            let mut say = |line: &str| said.push(line.to_owned());
            teller.first(ready());
            begun.recv().unwrap();
            let taken = [(); 3].map(|()| teller.tell(heartbeat(), &mut say));
            teller.end(end(), &mut say);
            let begun = *counted.lock().unwrap();
            (taken, said, begun)
        });
        drop(give);

        assert_eq!(taken, [false; 3]);
        assert_eq!(begun, 1);
        assert_eq!(told, Vec::<String>::new());
    }

    /// Once the system refuses a write, the writer writes no event more, and the server says so once.
    ///
    /// Scenario: `ready` is handed to a writer on a stream that refuses every write; then two heartbeats, each handed over once the writer takes it or has ended; then `end`.
    ///
    /// Expected behavior:
    /// - one write was tried, that of `ready`;
    /// - one thing is said: that standard output refused an event and that no event is written after it, with the kind of the system's error alone.
    #[test]
    fn once_a_write_is_refused_no_event_is_written_and_it_is_said_once() {
        let tried = Arc::new(Mutex::new(0));
        let teller = Teller::start(Gone(Arc::clone(&tried))).unwrap();

        let told = bounded(move || {
            let mut said = Vec::<String>::new();
            let mut say = |line: &str| said.push(line.to_owned());
            teller.first(ready());
            teller.first(heartbeat());
            teller.first(heartbeat());
            teller.end(end(), &mut say);
            said
        });

        assert_eq!(*tried.lock().unwrap(), 1);
        assert_eq!(
            told,
            ["standard output refused an event, and no event is written after it: broken_pipe"]
        );
    }
}
