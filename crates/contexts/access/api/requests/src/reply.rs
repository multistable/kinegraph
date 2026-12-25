// SPDX-License-Identifier: Apache-2.0
//! A reply: one JSON object with status 200, or a problem (API §1, §4), `unavailable` among them with when to ask again (API §6).

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::header::{CONTENT_TYPE, HeaderValue, RETRY_AFTER, WWW_AUTHENTICATE};
use hyper::{Response, StatusCode};
use output::{Problem, Refusal};
use serde::Serialize;

/// Returns the reply that refuses for `refusal`: its problem, as `application/problem+json`, with the problem's status.
///
/// It carries `WWW-Authenticate` where the refusal's reason states a challenge, which the two 401s that API §3 gives do, `unauthenticated` and `credential_refused` (API §4).
#[must_use]
pub fn problem(refusal: Refusal) -> Response<Full<Bytes>> {
    let challenge = refusal.reason().challenge();
    let problem = Problem::from(refusal);
    let status =
        StatusCode::from_u16(problem.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    // A problem is written from texts, numbers and lists of them, which JSON always holds.
    let mut reply = Response::new(Full::from(serde_json::to_vec(&problem).unwrap_or_default()));
    *reply.status_mut() = status;
    let headers = reply.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(Problem::MEDIA_TYPE));
    if let Some(challenge) = challenge {
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static(challenge));
    }
    reply
}

/// How long a request that would be held open past as many as there may be is told to wait before it asks again, in seconds: the `Retry-After` of API §6, which each call that holds a request open gives [`unavailable_retry_after`].
pub const RETRY_AFTER_SECONDS: u32 = 15;

/// Returns the reply that refuses as `unavailable` and says when to ask again: its problem, with the header `Retry-After` of `seconds` (API §4, §6).
///
/// # Examples
///
/// ```
/// use kinegraph_requests::unavailable_retry_after;
///
/// let reply = unavailable_retry_after(15);
/// assert_eq!(reply.status(), 503);
/// assert_eq!(reply.headers()["retry-after"], "15");
/// ```
#[must_use]
pub fn unavailable_retry_after(seconds: u32) -> Response<Full<Bytes>> {
    let mut reply = problem(Refusal::Unavailable);
    reply
        .headers_mut()
        .insert(RETRY_AFTER, HeaderValue::from(seconds));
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
