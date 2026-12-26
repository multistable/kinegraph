// SPDX-License-Identifier: Apache-2.0
//! How a worker reaches its server: what it is told, and each call that it makes there.
//!
//! A worker is told its server, its space and its credential as a leaf of the command line is (worker §5, command line §6). What the code that starts it names wins over a variable, which is then not read, and the credential comes from its variable or its file alone. What it is told is judged where it starts, and a worker that a leaf's refusal would stop does not start: [`NotStarted`] says why, by the command line's own reason (command line §5). A space that the code names is a Rust text, so UTF-8 writes it; a variable is read as the bytes that the system holds, and one that UTF-8 does not write is refused.
//!
//! A call is a `POST` of one JSON body at the call's address (API §1), with the credential in the `Authorization` header and no `Origin` header (API §3), over a connection of its own that closes after the reply: one exchange of `kinegraph_exchange`, which says how a connection is made, secured and read. It is answered with the call's reply, read by its type, or with a refusal as a leaf says one: a server's problem whole, or the program's own reason where no problem came (command line §5), as `output::ReplyRead` reads a reply. What to do with a refusal is the caller's to say, by its class.
//!
//! A call runs on the runtime of the program that makes it, which tokio's sockets and time must be enabled on, as `enable_all` enables them: the library makes no runtime of its own.
//!
//! The body is written whole before the reply is read. So a problem that a server answers before it has read the body, and then closes on it, may be lost as the body is written, and the call refused as `server_unreachable`. kinegraph's server reads off the body of a request that it refuses, up to the most that any of its calls takes, and not one that it refuses as `too_large`, for being longer than its call's bound (API §4). So against it only a body longer than that bound meets this.
//!
//! Laws:
//! - the credential is read again for each call, and where what is read would refuse a leaf, the one read last is presented, and never none (worker §5);
//! - an `https://` server is verified against the machine's certificates, and nothing is asked of one that does not pass;
//! - a reply is waited for 60 seconds beyond the time for which the call asks the server to hold it (command line §6);
//! - the client installs nothing for the whole process: no crypto provider, no runtime and no hook.
//!
//! The client and the Python package's are twins, whose tests bear the same names, and they differ in thirteen ways, each for its reason:
//! - hyper refuses a reply's head whole, so a reply whose length is no number, or which has more than 100 headers, is `reply_unread` with no status, where Python's gives the status that it read;
//! - hyper refuses a head once it has read 64 KiB of it without its end, so a head of a little more that comes in one piece may be read, where Python's reader refuses a line past 64 KiB exactly;
//! - why a connection failed is said in io's, rustls's and hyper's words;
//! - the certificates that verify a server: the client reads `SSL_CERT_FILE` and `SSL_CERT_DIR` from the variables that [`Server::told`] is given, each file of a folder whatever its name, and where neither variable is given, reads the machine's as rustls-native-certs reads them, which honours the same two variables in the process's own environment; Python's reads neither from what `told` is given, and takes OpenSSL's defaults, which honour the two names in the process's own environment, a folder's files by their hashed names alone; and rustls takes a server's own certificate only where it says that it is no authority;
//! - a space that the code names is a Rust text, so the Python package's refusal of one that UTF-8 does not write has no twin;
//! - [`Server::call`] takes any of the six contexts that `output::Context` names, where Python's `call` takes the four of API §1 that take a call: Python narrows the generated set with a `Literal` of its members, where Rust would need a published type of its own, and the worker's loop names `runs` alone;
//! - Python's `Met.code` is [`Refused::class`] here: Python names what a call met `Met`, as it gives `Refused` to the exception of the class `refused` that its client raises, and keeps the problem's member by its name, as `class` is a word of its language, where the client names it as `output::ProblemRead::class` does;
//! - Python's `Server.told` makes a worker or a client of the runs, by the leaf that it is told it is, where this library is a worker's alone and holds no client: so the Python client's clauses, in `python/kinegraph/tests/runs/`, and what `told` says of a client, have no twin;
//! - Python's `call` takes the bytes that `written` wrote, once for every try of a call, so that a call asked again sends the bytes of its first (API §8), where [`Server::call`] takes the value and writes it at each try, as `serde_json` writes one value alike each time;
//! - the waits before a refused call is asked again stand in Python's `kinegraph.server`, which its worker and its client share, beside `ASKING_SECONDS`, the asking seconds that its client alone counts; here they stand in the worker's loop, as the library has no client: so Python's `test_a_refused_call_waits_its_retry_after_or_from_a_second_doubling_to_thirty` has no twin, and `a_worker_beats_within_its_page_and_waits_as_its_module_says` reads the waits here, where its Python twin reads the beat's bound alone;
//! - a host's name that the IDNA codec cannot write, as one with an empty label or a label past 63 characters, is refused by Python's as it connects, as `server_unreachable`, before any lookup, where here the name goes as it is to the system's resolver, whose answer is the system's and may ask the network: so `test_a_host_that_its_codec_cannot_write_is_no_reply` has no twin;
//! - a call is given up by its caller dropping it, as a Rust future is, which runs no line of the call: so the exchange ends its connection in what it drops, which `a_call_that_its_caller_gives_up_closes_its_connection` holds, where Python's is given up by a cancellation raised inside the call, which ends its connection in the `finally` that every end of the call runs: so that test has no twin;
//! - `serde_json` reads a reply and a problem that nest as deep as what is read may (`output::ReplyRead`, bounds §1), where Python's reader, pydantic's, refuses one that nests past 200, as `reply_unread`, or as `server_unreachable` beside a status that something in front of a server answers: that bound is pydantic's own, and no call that the package makes can move it. No reply of a server of this build nests past 132, a `take` whose job's configuration stands four levels down.

mod refusal;
mod told;

pub use refusal::{Answered, NotStarted, Refused, Unstarted};

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use exchange::{Address, Peer, Replied, Source, Unreplied, credential};
use output::{Context, ReplyRead};
use serde::de::DeserializeOwned;
use serde_json::Value;

use told::{ADDRESS, DEVELOPMENT, SPACE, unusable_said};

/// How long a reply is waited for, in seconds, beyond the time that the call asks the server to hold it (command line §6).
const REPLY_SECONDS: u64 = 60;

/// The server that a worker asks, in its one space, with the credential that it presents.
pub struct Server {
    /// The server's address, judged, with what verifies it where it is `https://`.
    peer: Peer,
    /// The space whose jobs the worker takes.
    space: String,
    /// Where the credential is read, where there is one.
    source: Option<Source>,
    /// The credential read last that is one.
    last: Mutex<Option<String>>,
}

impl fmt::Debug for Server {
    /// Writes the server's address and space, and nothing of its credential.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Server")
            .field("address", &self.address())
            .field("space", &self.space)
            .finish_non_exhaustive()
    }
}

impl Server {
    /// Returns the server that a worker is told of, or refuses its start as a leaf is refused.
    ///
    /// `server` and `space` are what the code that starts the worker names, and `variables` the program's environment, as `std::env::vars_os` gives it. A refusal is the first of the command line's order that holds: `invalid_variable`, `invalid_argument`, `no_space` and `credential_unusable`. The certificates that verify an `https://` server are read here, once: those that `SSL_CERT_FILE` and `SSL_CERT_DIR` name, where `variables` holds either, and where it holds neither, the machine's, as the TLS library reads them, which honours the same two variables in the process's own environment.
    ///
    /// # Errors
    ///
    /// Returns [`NotStarted`] where what the worker is told would refuse a leaf.
    pub fn told(
        server: Option<&str>,
        space: Option<&str>,
        variables: &HashMap<OsString, OsString>,
    ) -> Result<Self, NotStarted> {
        let read = |name: &str| variables.get(OsStr::new(name));
        let variable = read("KINEGRAPH_SERVER");
        if let (None, Some(variable)) = (server, variable)
            && variable.to_str().and_then(Address::parse).is_none()
        {
            return Err(NotStarted::new(
                format!(
                    "KINEGRAPH_SERVER holds no server's address: set it to {ADDRESS}, or unset it"
                ),
                Unstarted::InvalidVariable,
                &[("variable", "KINEGRAPH_SERVER"), ("expected", ADDRESS)],
            ));
        }
        let given = read("KINEGRAPH_CREDENTIAL");
        let named = read("KINEGRAPH_CREDENTIAL_FILE");
        if given.is_some() && named.is_some() {
            return Err(NotStarted::new(
                "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one, and keep either the credential or the file that holds it".to_owned(),
                Unstarted::InvalidVariable,
                &[
                    ("variable", "KINEGRAPH_CREDENTIAL_FILE"),
                    ("expected", "no value where KINEGRAPH_CREDENTIAL is set"),
                ],
            ));
        }
        let spaced = if space.is_none() {
            read("KINEGRAPH_SPACE")
        } else {
            None
        };
        let spaced = match spaced.map(|spaced| spaced.to_str()) {
            Some(None) => {
                return Err(NotStarted::new(
                    format!("KINEGRAPH_SPACE holds bytes that are not UTF-8: set it to {SPACE}"),
                    Unstarted::InvalidVariable,
                    &[("variable", "KINEGRAPH_SPACE"), ("expected", SPACE)],
                ));
            }
            Some(Some(spaced)) => Some(spaced),
            None => None,
        };
        let asked = server
            .or_else(|| variable.and_then(|variable| variable.to_str()))
            .unwrap_or(DEVELOPMENT);
        let Some(judged) = Address::parse(asked) else {
            return Err(NotStarted::new(
                format!("the server that the code names is no server's address: name {ADDRESS}"),
                Unstarted::InvalidArgument,
                &[("argument", "server"), ("expected", ADDRESS)],
            ));
        };
        let space = space.or(spaced).unwrap_or_default();
        if space.is_empty() {
            return Err(NotStarted::new(
                "no space is named: set KINEGRAPH_SPACE to the space whose jobs the worker takes, or name it where the worker is made".to_owned(),
                Unstarted::NoSpace,
                &[],
            ));
        }
        let source = match (given, named) {
            (_, Some(named)) => Some(Source::File(PathBuf::from(named))),
            (Some(given), None) => Some(Source::Given(given.clone())),
            (None, None) => None,
        };
        let last = match &source {
            None => None,
            Some(source) => {
                Some(presented(source).map_err(|why| unusable(source, &unusable_said(&why)))?)
            }
        };
        Ok(Self {
            peer: Peer::new(judged, variables),
            space: space.to_owned(),
            source,
            last: Mutex::new(last),
        })
    }

    /// Returns the server's address, as it was told.
    #[must_use]
    pub fn address(&self) -> &str {
        self.peer.address().written()
    }

    /// Returns the space whose jobs the worker takes.
    ///
    /// It is the text that the worker is told, and not `access::Space`: the command line refuses only a space that is not given (`no_space`, command line §6), and names a space in a next action only where it is written as principals §1 writes one, so it supposes that a leaf may be told a space of another form, which the server is left to refuse.
    #[must_use]
    pub fn space(&self) -> &str {
        &self.space
    }

    /// Returns the credential to present: read again, or the one read last where what is read is none.
    #[must_use]
    pub fn credential(&self) -> Option<String> {
        let source = self.source.as_ref()?;
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok(read) = presented(source) {
            *last = Some(read);
        }
        last.clone()
    }

    /// Returns what the server answers to one call: the call's reply, read as `R`, or the refusal.
    ///
    /// `context` is the context that takes the call (API §1), and `name` the call's name. `body` is the call's body, written as it is: a model's value, or the body of `settle` that an attempt gives, which may no longer be in its model's form once a secret was withheld from it, and which the engine judges. `wait_seconds` is how long the call asks the server to hold it (API §6), beyond which a reply is waited for 60 seconds.
    ///
    /// # Errors
    ///
    /// Returns the [`Refused`] of the server's problem, or of the program's own reason where no problem came.
    pub async fn call<R: DeserializeOwned>(
        &self,
        context: Context,
        name: &str,
        body: &Value,
        wait_seconds: u32,
    ) -> Result<Answered<R>, Refused> {
        let path = format!(
            "/v1/spaces/{}/{}/{name}",
            quoted(&self.space),
            context.name()
        );
        let credential = self.credential();
        let patience = u64::from(wait_seconds) + REPLY_SECONDS;
        let exchanged =
            self.peer
                .exchanged(&path, body.to_string().into_bytes(), credential.as_deref());
        let replied = tokio::time::timeout(Duration::from_secs(patience), exchanged)
            .await
            .map_err(|_| {
                Refused::unreachable(
                    self.address(),
                    &format!("no reply came within {patience} seconds"),
                    None,
                )
            })?
            .map_err(|unreplied| self.unreplied(unreplied))?;
        self.read(&replied)
    }

    /// Returns the refusal of an exchange that gave no reply.
    fn unreplied(&self, unreplied: Unreplied) -> Refused {
        match unreplied {
            Unreplied::Connection(why) => Refused::unreachable(
                self.address(),
                &format!("the connection failed: {why}"),
                None,
            ),
            Unreplied::Unverified => Refused::unverified(self.address()),
            Unreplied::NotHttp => Refused::unread(None),
        }
    }

    /// Returns the call's reply that a reply holds, or the refusal that it says.
    fn read<R: DeserializeOwned>(&self, replied: &Replied) -> Result<Answered<R>, Refused> {
        let (status, wait) = (replied.status, replied.retry_after_seconds);
        match ReplyRead::of(status, &replied.body) {
            ReplyRead::Reply(reply) => Ok(Answered { reply }),
            ReplyRead::Problem(problem) => Err(Refused::new(
                problem.class(),
                problem.reason_name(),
                problem.title(),
                problem.details().clone(),
                problem.fix(),
                wait,
            )),
            ReplyRead::InFront => Err(Refused::unreachable(
                self.address(),
                &format!("status {status}, with no problem"),
                wait,
            )),
            ReplyRead::Unread => Err(Refused::unread(Some(status))),
        }
    }
}

/// Returns the credential that `source` holds, of at most as many bytes as a server reads, or why what it holds is none.
fn presented(source: &Source) -> Result<String, exchange::Unusable> {
    credential(source, access::LONGEST_CREDENTIAL)
}

/// Returns the refusal of a start whose credential is none, saying where it was read and why.
fn unusable(source: &Source, why: &str) -> NotStarted {
    let (what, fix, from) = match source {
        Source::File(_) => (
            "the file that KINEGRAPH_CREDENTIAL_FILE names",
            "set KINEGRAPH_CREDENTIAL_FILE to a file that holds the credential alone",
            "file",
        ),
        Source::Given(_) => (
            "KINEGRAPH_CREDENTIAL",
            "set it to the credential alone",
            "variable",
        ),
    };
    NotStarted::new(
        format!("{what} {why}: {fix}"),
        Unstarted::CredentialUnusable,
        &[("source", from), ("why", why)],
    )
}

/// Returns a space's name as one segment of a path: each byte but a letter, a digit and `-._~` written as `%` and its two hexadecimal digits.
fn quoted(space: &str) -> String {
    space
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
