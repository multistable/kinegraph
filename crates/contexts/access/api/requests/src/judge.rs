// SPDX-License-Identifier: Apache-2.0
//! The judge: one order for every request (API §3), over the table that the program hands it.
//!
//! The first four steps read the head alone, so no byte of a body is read for a request that is refused by them: its body is read off and thrown away within the listener's bounds, unparsed, and its caller reads the refusal. The fifth reads the body with the bound of the call that the request names. A request that fails two steps is refused by the earlier, and what a later step would say changes nothing of its reply (API §10, H1).

use access::Space;
use hyper::body::Body;
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, ORIGIN};
use hyper::http::request::Parts;
use listen::{Bounds, Came, Cut, read_off, whole};
use output::{CredentialRefusedDetails, ForbiddenDetails, Refusal, TooLargeDetails};
use principals::{Authorization, Denied, Gate, NoPrincipal, Principal};
use serde_json::{Map, Value};

use crate::Table;
use crate::body::{DEEPEST, names_json, object};
use crate::row::{Asked, Row};

/// What judges every request that a server takes, but those of the routes that ask no credential (API §2).
#[derive(Clone, Debug)]
pub struct Judge<T> {
    /// The calls that the server serves.
    table: Table<T>,
    /// What the server knows of credentials.
    gate: Gate,
    /// The listener's bounds, within which a refused request's body is read off.
    bounds: Bounds,
}

/// What a request comes to.
#[derive(Debug)]
pub enum Judged<T> {
    /// It passed the five steps, and its call's own code judges the rest.
    Admitted(Admitted<T>),
    /// It was refused, and its body is read.
    Refused(Refusal),
}

/// A request that passed the five steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Admitted<T> {
    /// What the program answers its call by.
    pub call: T,
    /// Who asks.
    pub principal: Principal,
    /// The space that its address names, where it names one.
    pub space: Option<Space>,
    /// Its body: one JSON object.
    pub body: Map<String, Value>,
}

/// A call that the first four steps admit.
struct Passed<'a, T> {
    /// The call's row.
    row: &'a Row,
    /// What the program answers it by.
    call: &'a T,
    /// Who asks.
    principal: Principal,
    /// The space that its address names, where it names one.
    space: Option<Space>,
}

impl<T: Clone> Judge<T> {
    /// Returns the judge of the calls of `table`, which knows credentials by `gate` and reads a refused request's body off within `bounds`.
    #[must_use]
    pub const fn new(table: Table<T>, gate: Gate, bounds: Bounds) -> Self {
        Self {
            table,
            gate,
            bounds,
        }
    }

    /// Judges the request whose head is `head` and whose body is `body`, and reads its body, whole or off.
    ///
    /// # Errors
    ///
    /// [`Cut`] where the body does not come whole in its time, or its caller leaves: the connection is then closed with no reply.
    pub async fn judge<B: Body>(&self, head: &Parts, body: B) -> Result<Judged<T>, Cut> {
        let named = match self.named(head) {
            Ok(named) => named,
            Err(refusal) => return self.refused(head, body, refusal).await,
        };
        if !names_json(head.headers.get(CONTENT_TYPE)) {
            return self
                .refused(head, body, Refusal::UnsupportedMediaType)
                .await;
        }
        let bounds = Bounds {
            body: named.row.body,
            ..self.bounds
        };
        let read = match whole(head, body, &bounds).await? {
            Came::Over => Err(Refusal::TooLarge(TooLargeDetails {
                limit_bytes: u64::try_from(named.row.body).unwrap_or(u64::MAX),
            })),
            Came::Whole(bytes) => object(&bytes, DEEPEST).map_err(Refusal::Malformed),
        };
        Ok(match read {
            Ok(body) => Judged::Admitted(Admitted {
                call: named.call.clone(),
                principal: named.principal,
                space: named.space,
                body,
            }),
            Err(refusal) => Judged::Refused(refusal),
        })
    }

    /// Reads the body off within the listener's bounds, and returns the refusal.
    async fn refused<B: Body>(
        &self,
        head: &Parts,
        body: B,
        refusal: Refusal,
    ) -> Result<Judged<T>, Cut> {
        read_off(head, body, &self.bounds).await?;
        Ok(Judged::Refused(refusal))
    }

    /// Judges the first four steps, from the head alone: the credential, the route, the space and the permission.
    fn named(&self, head: &Parts) -> Result<Passed<'_, T>, Refusal> {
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
            .table
            .named(&head.method, head.uri.path())
            .ok_or(Refusal::UnknownRoute)?;
        let space = match named.asked {
            Asked::InSpace(segment, permission) => {
                let space: Space = segment.parse().map_err(|_| Refusal::NotFound)?;
                principal.in_space(&space, permission).map_err(denied)?;
                Some(space)
            }
            Asked::Outside(Some(permission)) => {
                principal.outside(permission).map_err(denied)?;
                None
            }
            Asked::Outside(None) => None,
        };
        Ok(Passed {
            row: named.row,
            call: named.call,
            principal,
            space,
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
