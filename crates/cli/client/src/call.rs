// SPDX-License-Identifier: Apache-2.0
//! One call that a leaf makes, and the reasons that any call in a space may answer.
//!
//! A call is a `POST` of one JSON body at the call's address in the space (API §1), with the credential in the `Authorization` header and no `Origin` header (API §3): one exchange of `kinegraph_exchange`. Its reply is waited for 60 seconds beyond the time for which the call asks the server to hold it (command line §6). It is answered with the call's reply, a JSON object read as it came, so that a member of a later build passes through; or with a refusal as a leaf says one (command line §5): a server's problem, carried whole, or the program's own reason, by command line §5's own word for `why`. What the system said of a failed connection has no member in `server_unreachable`'s details, and is not kept: the runtime has no line on which to say it. The call is made once: a caller that meets `transient` runs the same invocation again, which command line §6 makes the same request.

use std::time::Duration;

use exchange::Unreplied;
use output::{
    Context, LeafError, ProblemRead, ProgramReason, ProgramRefusal, Reason, Refused, ReplyRead,
    ReplyUnread, ServerUnreachable, ServerUnverified, UnreachableWhy,
};
use serde_json::{Map, Value};

use crate::Client;

/// How long a reply is waited for, in seconds, beyond the time that the call asks the server to hold it (command line §6).
const REPLY_SECONDS: u64 = 60;

/// The program's own reasons that every leaf that asks a server about a space can meet, in command line §5's order: its words, then what it is told, then what its call meets.
const ASKING: [ProgramReason; 9] = [
    ProgramReason::UnknownOption,
    ProgramReason::InvalidVariable,
    ProgramReason::InvalidArgument,
    ProgramReason::NoSpace,
    ProgramReason::CredentialUnusable,
    ProgramReason::ServerUnreachable,
    ProgramReason::ServerUnverified,
    ProgramReason::LeafTimedOut,
    ProgramReason::ReplyUnread,
];

/// The reasons that any call in a space may answer, in the order of API §3's checks: of the credential, the route, the space, the permission and the body, and those that any call meets beside them. `foreign_origin` is not among them, since a leaf sends no `Origin` header, nor `unsupported_media_type`, since every call names `application/json`, nor `version_unspoken`, since no call of a leaf carries a `protocol`.
const ANY_CALL: [Reason; 10] = [
    Reason::Unauthenticated,
    Reason::CredentialRefused,
    Reason::KeysUnavailable,
    Reason::UnknownRoute,
    Reason::NotFound,
    Reason::Forbidden,
    Reason::TooLarge,
    Reason::Malformed,
    Reason::Unavailable,
    Reason::InternalError,
];

/// Returns the reasons that a leaf that asks a server about a space can meet: the program's own that every such leaf meets, then `own`, the leaf's, then those of any call in a space, then `answered`, those of the leaf's call.
#[must_use]
pub fn reasons(own: &[ProgramReason], answered: &[Reason]) -> Vec<LeafError> {
    let program = ASKING.iter().chain(own).copied().map(LeafError::Program);
    let server = ANY_CALL
        .iter()
        .chain(answered)
        .copied()
        .map(LeafError::Server);
    program.chain(server).collect()
}

/// Why a call gave no reply of its own: a refusal as a leaf says it.
#[derive(Clone, Debug, PartialEq)]
pub enum Met {
    /// The program's own reason, where no problem came.
    Program(ProgramRefusal),
    /// A server's problem, carried whole.
    Problem(ProblemRead),
}

impl From<&Met> for Refused {
    /// Returns the refusal that a line says of what the call met.
    fn from(met: &Met) -> Self {
        match met {
            Met::Program(refusal) => Self::from(refusal),
            Met::Problem(problem) => Self::from(problem),
        }
    }
}

impl Client {
    /// Returns what the server answers to one call in the space: the call's reply, a JSON object as it came, or the refusal.
    ///
    /// `context` is the context that takes the call (API §1), and `name` the call's name; `wait_seconds` is how long the call asks the server to hold it (API §6), beyond which a reply is waited for 60 seconds. The call runs on the runtime of the program that makes it, which tokio's sockets and time must be enabled on.
    ///
    /// # Errors
    ///
    /// [`Met`], boxed: the server's problem, or `server_unreachable`, `server_unverified` or `reply_unread` where no problem came.
    pub async fn call(
        &self,
        context: Context,
        name: &str,
        body: &Map<String, Value>,
        wait_seconds: u32,
    ) -> Result<Map<String, Value>, Box<Met>> {
        let path = format!(
            "/v1/spaces/{}/{}/{name}",
            quoted(&self.space),
            context.name()
        );
        let patience = u64::from(wait_seconds) + REPLY_SECONDS;
        let body = Value::Object(body.clone()).to_string().into_bytes();
        let exchanged = self.peer.exchanged(&path, body, self.credential.as_deref());
        let server = || crate::told::rewritten(self.peer.address());
        let unreachable = |why| {
            Box::new(Met::Program(ProgramRefusal::ServerUnreachable(
                ServerUnreachable {
                    server: server(),
                    why,
                },
            )))
        };
        let replied = match tokio::time::timeout(Duration::from_secs(patience), exchanged).await {
            Err(_) => return Err(unreachable(UnreachableWhy::NoReply)),
            Ok(Err(Unreplied::Connection(_))) => {
                return Err(unreachable(UnreachableWhy::ConnectionFailed));
            }
            Ok(Err(Unreplied::Unverified)) => {
                let unverified = ServerUnverified { server: server() };
                let refusal = ProgramRefusal::ServerUnverified(unverified);
                return Err(Box::new(Met::Program(refusal)));
            }
            Ok(Err(Unreplied::NotHttp)) => return Err(reply_unread(None)),
            Ok(Ok(replied)) => replied,
        };
        match ReplyRead::of(replied.status, &replied.body) {
            ReplyRead::Reply(reply) => Ok(reply),
            ReplyRead::Problem(problem) => Err(Box::new(Met::Problem(problem))),
            ReplyRead::InFront => Err(unreachable(UnreachableWhy::InFront)),
            ReplyRead::Unread => Err(reply_unread(Some(replied.status))),
        }
    }
}

/// Returns `reply_unread`, with the reply's status where it was read.
#[must_use]
pub fn reply_unread(status: Option<u16>) -> Box<Met> {
    let status = status.map(u32::from);
    Box::new(Met::Program(ProgramRefusal::ReplyUnread(ReplyUnread {
        status,
    })))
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
