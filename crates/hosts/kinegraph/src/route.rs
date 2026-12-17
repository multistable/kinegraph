// SPDX-License-Identifier: Apache-2.0
//! The server's routes, by path, and what each answers: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; and the files of the web page, its index at `/`.
//!
//! Each takes `GET`, and `HEAD`, whose answer the listener sends without its body. A path of no route is answered 404, and another method 405, both with no body.

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{ALLOW, CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use listen::{Answers, Cut, Phase, Phases, read_off};
use ui_files::File;

use crate::serve::BOUNDS;

/// What a path names.
enum Route {
    /// Whether the server lives.
    Live,
    /// Whether the server is ready.
    Ready,
    /// What the program says of itself.
    Describe,
    /// A file of the web page.
    File(&'static File),
}

impl Route {
    /// Returns the route that `path` names, or none where no route has it.
    fn of(path: &str) -> Option<Self> {
        match path {
            "/livez" => Some(Self::Live),
            "/readyz" => Some(Self::Ready),
            "/v1/describe" => Some(Self::Describe),
            "/" => ui_files::file("index.html").map(Self::File),
            _ => ui_files::file(path.strip_prefix('/')?).map(Self::File),
        }
    }
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
}

impl Routes {
    /// Returns the routes of a server in `phases`, which answers `described` where it is asked what the program says of itself.
    pub(crate) fn new(described: String, phases: Phases) -> Self {
        Self {
            described: described.into(),
            phases,
        }
    }

    /// Returns the answer to a call of `method` on `path`.
    fn answered(&self, method: &Method, path: &str) -> Response<Full<Bytes>> {
        let Some(route) = Route::of(path) else {
            return empty(StatusCode::NOT_FOUND);
        };
        if method != Method::GET && method != Method::HEAD {
            let refused = empty(StatusCode::METHOD_NOT_ALLOWED);
            return with(refused, ALLOW, "GET, HEAD");
        }
        match route {
            Route::Live => empty(StatusCode::OK),
            Route::Ready => empty(match self.phases.now() {
                Phase::Serving => StatusCode::OK,
                Phase::Draining => StatusCode::SERVICE_UNAVAILABLE,
            }),
            Route::Describe => {
                let answer = Response::new(Full::new(self.described.clone()));
                with(answer, CONTENT_TYPE, "application/json")
            }
            Route::File(file) => {
                let answer = Response::new(Full::new(Bytes::from_static(file.bytes)));
                with(answer, CONTENT_TYPE, file.media_type)
            }
        }
    }
}

impl Answers for Routes {
    type Body = Full<Bytes>;

    async fn answer(&self, request: Request<Incoming>) -> Result<Response<Full<Bytes>>, Cut> {
        let (head, body) = request.into_parts();
        read_off(&head, body, &BOUNDS).await?;
        Ok(self.answered(&head.method, head.uri.path()))
    }
}

/// Returns the answer of `status` with no body.
fn empty(status: StatusCode) -> Response<Full<Bytes>> {
    let mut answer = Response::new(Full::default());
    *answer.status_mut() = status;
    answer
}

/// Returns `answer` with the header `name`, as `value`.
fn with(
    mut answer: Response<Full<Bytes>>,
    name: HeaderName,
    value: &'static str,
) -> Response<Full<Bytes>> {
    answer
        .headers_mut()
        .insert(name, HeaderValue::from_static(value));
    answer
}
