// SPDX-License-Identifier: Apache-2.0
//! The judge: one order for every request (API §3), over the calls that the program hands it.
//!
//! The first four steps read the head alone, so no byte of a body is read for a request that is refused by them: its body is read off and thrown away within the listener's bounds, and its caller reads the refusal. A refused body stays unparsed because `read_off` hands back no byte, which a reader holds: a suite sees no more than the reply. The fifth reads the body with the bound of the call that the request names. A request that fails two steps is refused by the earlier, and what a later step would say changes nothing of its reply (API §10, H1).

use access::Space;
use hyper::body::Body;
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, ORIGIN};
use hyper::http::request::Parts;
use listen::{Bounds, Came, Cut, read_off, whole};
use output::{CredentialRefusedDetails, ForbiddenDetails, Refusal, TooLargeDetails};
use principals::{Authorization, Denied, Gate, NoPrincipal, Principal};
use serde_json::{Map, Value};

use crate::Calls;
use crate::body::{DEEPEST, names_json, object};
use crate::calls::Named;

/// What judges every request that a server takes, but those of the routes that ask no credential (API §2), over calls of which those in a space are answered by `S` and those outside every space by `O`.
#[derive(Clone, Debug)]
pub struct Judge<S, O> {
    /// The calls that the server serves.
    calls: Calls<S, O>,
    /// What the server knows of credentials.
    gate: Gate,
    /// The listener's bounds, within which a refused request's body is read off.
    bounds: Bounds,
}

/// What a request comes to.
#[derive(Debug)]
pub enum Judged<S, O> {
    /// It passed the five steps, and its call's own code judges the rest.
    Admitted(Admitted<S, O>),
    /// It was refused, and its body is read.
    Refused(Refusal),
}

/// A request that passed the five steps: a call in a space, which is handed its space, or one outside every space, which is handed none.
#[derive(Clone, Debug, PartialEq)]
pub enum Admitted<S, O> {
    /// A call in a space.
    InSpace {
        /// What the program answers its call by.
        answered: S,
        /// Who asks.
        principal: Principal,
        /// The space that its address names.
        space: Space,
        /// Its body: one JSON object.
        body: Map<String, Value>,
    },
    /// A call outside every space.
    Outside {
        /// What the program answers its call by.
        answered: O,
        /// Who asks.
        principal: Principal,
        /// Its body: one JSON object.
        body: Map<String, Value>,
    },
}

impl<S, O> Admitted<S, O> {
    /// Returns its body, which the fifth step fills once it is read.
    const fn body_mut(&mut self) -> &mut Map<String, Value> {
        match self {
            Self::InSpace {
                answered: _,
                principal: _,
                space: _,
                body,
            }
            | Self::Outside {
                answered: _,
                principal: _,
                body,
            } => body,
        }
    }
}

/// A call that the first four steps admit: the most bytes that its body takes, and what it is handed, its body still empty.
struct Passed<S, O> {
    /// The most bytes that its body takes.
    body: usize,
    /// What it is handed, its body aside.
    admitted: Admitted<S, O>,
}

impl<S: Clone, O: Clone> Judge<S, O> {
    /// Returns the judge of `calls`, which knows credentials by `gate` and reads a refused request's body off within `bounds`.
    #[must_use]
    pub const fn new(calls: Calls<S, O>, gate: Gate, bounds: Bounds) -> Self {
        Self {
            calls,
            gate,
            bounds,
        }
    }

    /// Judges the request whose head is `head` and whose body is `body`, and reads its body, whole or off.
    ///
    /// # Errors
    ///
    /// [`Cut`] where the body does not come whole in its time, or its caller leaves: the connection is then closed with no reply.
    pub async fn judge<B: Body>(&self, head: &Parts, body: B) -> Result<Judged<S, O>, Cut> {
        let passed = match self.named(head) {
            Ok(passed) => passed,
            Err(refusal) => return self.refused(head, body, refusal).await,
        };
        if !names_json(head.headers.get(CONTENT_TYPE)) {
            return self
                .refused(head, body, Refusal::UnsupportedMediaType)
                .await;
        }
        let bounds = Bounds {
            body: passed.body,
            ..self.bounds
        };
        let read = match whole(head, body, &bounds).await? {
            Came::Over => Err(Refusal::TooLarge(TooLargeDetails {
                limit_bytes: u64::try_from(passed.body).unwrap_or(u64::MAX),
            })),
            Came::Whole(bytes) => object(&bytes, DEEPEST).map_err(Refusal::Malformed),
        };
        Ok(match read {
            Ok(read) => {
                let mut admitted = passed.admitted;
                *admitted.body_mut() = read;
                Judged::Admitted(admitted)
            }
            Err(refusal) => Judged::Refused(refusal),
        })
    }

    /// Reads the body off within the listener's bounds, and returns the refusal.
    async fn refused<B: Body>(
        &self,
        head: &Parts,
        body: B,
        refusal: Refusal,
    ) -> Result<Judged<S, O>, Cut> {
        read_off(head, body, &self.bounds).await?;
        Ok(Judged::Refused(refusal))
    }

    /// Judges the first four steps, from the head alone: the credential, the route, the space and the permission.
    fn named(&self, head: &Parts) -> Result<Passed<S, O>, Refusal> {
        let origin = head.headers.get(ORIGIN).map(HeaderValue::as_bytes);
        let principal = self
            .gate
            .principal(authorization(&head.headers), origin)
            .map_err(|no| match no {
                NoPrincipal::Unauthenticated => Refusal::Unauthenticated,
                NoPrincipal::CredentialRefused(check) => {
                    Refusal::CredentialRefused(CredentialRefusedDetails { check })
                }
                NoPrincipal::ForeignOrigin => Refusal::ForeignOrigin,
            })?;
        let named = self
            .calls
            .named(&head.method, head.uri.path())
            .ok_or(Refusal::UnknownRoute)?;
        Ok(match named {
            Named::InSpace(stated, answered, segment) => {
                let space: Space = segment.parse().map_err(|_| Refusal::NotFound)?;
                (principal.in_space(&space, stated.route.permission)).map_err(denied)?;
                Passed {
                    body: stated.body,
                    admitted: Admitted::InSpace {
                        answered: answered.clone(),
                        principal,
                        space,
                        body: Map::new(),
                    },
                }
            }
            Named::Outside(stated, answered) => {
                if let Some(permission) = stated.route.permission {
                    principal.outside(permission).map_err(denied)?;
                }
                Passed {
                    body: stated.body,
                    admitted: Admitted::Outside {
                        answered: answered.clone(),
                        principal,
                        body: Map::new(),
                    },
                }
            }
        })
    }
}

/// Returns what a request's `Authorization` headers hold.
fn authorization(headers: &HeaderMap) -> Authorization<'_> {
    let mut given = headers.get_all(AUTHORIZATION).iter();
    match (given.next(), given.next()) {
        (None, _) => Authorization::Absent,
        (Some(one), None) => Authorization::One(one.as_bytes()),
        (Some(_), Some(_)) => Authorization::Several,
    }
}

/// Returns the refusal of a principal that may not make a call.
const fn denied(denied: Denied) -> Refusal {
    match denied {
        Denied::NotFound => Refusal::NotFound,
        Denied::Forbidden { permission, role } => {
            Refusal::Forbidden(ForbiddenDetails { permission, role })
        }
    }
}
