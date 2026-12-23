// SPDX-License-Identifier: Apache-2.0
//! The two sentences of each reason: its title, which says what happened, and its fix, which says what the client does next.
//!
//! Both are the same each time that a reason is given, so a client never reads them to learn what happened: what differs is in the details. A fix never repeats its title.

use crate::Reason;

impl Reason {
    /// Returns the reason's title: one sentence that says what happened.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Unauthenticated => "The request presents no credential, and is to present one.",
            Self::CredentialRefused => "The request's credential fails a check.",
            Self::KeysUnavailable => {
                "The server cannot read the identity provider's keys, so it cannot check the credential."
            }
            Self::ForeignOrigin => {
                "The request's origin is not the server's own address, and its principal does not come from its Authorization header."
            }
            Self::UnknownRoute => "The request's method and address name no route.",
            Self::NotFound => {
                "What the request names is not there, or not there for its principal."
            }
            Self::Forbidden => {
                "The principal's role does not hold the permission that the request needs, or the request needs a credential for every space and its credential is for some."
            }
            Self::UnsupportedMediaType => "The request names a media type that is not JSON.",
            Self::TooLarge => "The request's body is longer than its route takes.",
            Self::Malformed => {
                "The request's body is not a JSON object that holds what its route takes and nothing else."
            }
            Self::VersionUnspoken => {
                "The request's protocol is a version that the server does not speak."
            }
            Self::StartRefused => "The start is refused, and no run was made.",
            Self::DeploymentRefused => "The deployment is refused, and was not made.",
            Self::RunLive => "The run is live, so its record cannot be deleted.",
            Self::NotOpen => {
                "The request names no open approval or held firing, or gives what it names an answer that is not one of its own."
            }
            Self::AnswerRefused => {
                "The value given to the question does not pass the question's answer schema."
            }
            Self::MethodNotAllowed => "The trigger takes no request of this method.",
            Self::SenderUnproven => "The request does not prove its sender as its trigger asks.",
            Self::Unavailable => {
                "The server could not finish what was asked, which may or may not have been done, or it holds as many requests open as it may."
            }
            Self::InternalError => "The server met a fault of its own.",
        }
    }

    /// Returns the reason's fix: one sentence that says what the client does next.
    #[must_use]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::Unauthenticated => {
                "Send the header Authorization, with the word Bearer, a space and a credential, or sign in where the server's pages offer it."
            }
            Self::CredentialRefused => {
                "Present a credential that passes the check that the details name; whoever gave the credential can give a new one."
            }
            Self::KeysUnavailable => "Make the same request again later.",
            Self::ForeignOrigin => {
                "Make the request from a page at the server's own address, or present a credential in the Authorization header."
            }
            Self::UnknownRoute => {
                "Ask by a method and an address that the API names and this server serves."
            }
            Self::NotFound => {
                "Name what is there: a space in which the principal has a role, and something in it; at the door, a live trigger's slug."
            }
            Self::Forbidden => {
                "Have whoever runs the server give the principal a role that holds the permission that the details name, or, where they name no role, a credential that is for every space."
            }
            Self::UnsupportedMediaType => {
                "Send the body as application/json, or name no media type."
            }
            Self::TooLarge => "Send a body of no more bytes than the details give.",
            Self::Malformed => {
                "Mend the body at the position that the details name, to what they say is taken there."
            }
            Self::VersionUnspoken => "Speak one of the versions that the details list.",
            Self::StartRefused => "Mend the start at the step that the details name.",
            Self::DeploymentRefused => {
                "Mend what each of the details' reasons names, and deploy again."
            }
            Self::RunLive => {
                "Delete the record once the run has ended; asking the run to stop ends it sooner."
            }
            Self::NotOpen => {
                "Read the run again, and answer what is open with one of its own answers."
            }
            Self::AnswerRefused => {
                "Give a value that passes the question's answer schema, mended where the violation points."
            }
            Self::MethodNotAllowed => "Send the request by a method that the Allow header lists.",
            Self::SenderUnproven => {
                "Prove the sender as the trigger asks, from the step that the details name where they name one."
            }
            Self::Unavailable => {
                "Make the same request again, after the time that the header Retry-After gives where the reply has one; the API says what the request does when it is made again."
            }
            Self::InternalError => "Tell whoever runs the server, with the time of the request.",
        }
    }
}
