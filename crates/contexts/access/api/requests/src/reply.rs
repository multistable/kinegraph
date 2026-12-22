// SPDX-License-Identifier: Apache-2.0
//! A reply: one JSON object with status 200, or a problem (API §1, §4).

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::header::{CONTENT_TYPE, HeaderValue, WWW_AUTHENTICATE};
use hyper::{Response, StatusCode};
use output::{Problem, Refusal};
use serde::Serialize;

/// Returns the reply that refuses for `refusal`: its problem, as `application/problem+json`, with the problem's status.
///
/// A refusal for a credential, `unauthenticated` or `credential_refused`, carries `WWW-Authenticate: Bearer`, as HTTP asks of a 401 (API §4).
#[must_use]
pub fn problem(refusal: Refusal) -> Response<Full<Bytes>> {
    let challenged = match refusal {
        Refusal::Unauthenticated | Refusal::CredentialRefused(_) => true,
        Refusal::KeysUnavailable
        | Refusal::ForeignOrigin
        | Refusal::UnknownRoute
        | Refusal::NotFound
        | Refusal::Forbidden(_)
        | Refusal::UnsupportedMediaType
        | Refusal::TooLarge(_)
        | Refusal::Malformed(_)
        | Refusal::VersionUnspoken(_)
        | Refusal::StartRefused(_)
        | Refusal::DeploymentRefused(_)
        | Refusal::RunLive
        | Refusal::NotOpen
        | Refusal::MethodNotAllowed
        | Refusal::SenderUnproven(_)
        | Refusal::Unavailable
        | Refusal::InternalError => false,
    };
    let problem = Problem::from(refusal);
    let status =
        StatusCode::from_u16(problem.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    // A problem is written from texts, numbers and lists of them, which JSON always holds.
    let mut reply = Response::new(Full::from(serde_json::to_vec(&problem).unwrap_or_default()));
    *reply.status_mut() = status;
    let headers = reply.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(Problem::MEDIA_TYPE));
    if challenged {
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    reply
}

/// Returns the reply of a call that is done: status 200, and `answer` as `application/json`.
///
/// An answer that JSON cannot hold, which no type of the published language is, is answered as `internal_error`.
#[must_use]
pub fn json<A: Serialize>(answer: &A) -> Response<Full<Bytes>> {
    let Ok(bytes) = serde_json::to_vec(answer) else {
        return problem(Refusal::InternalError);
    };
    let mut reply = Response::new(Full::from(bytes));
    reply
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    reply
}
