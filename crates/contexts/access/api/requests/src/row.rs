// SPDX-License-Identifier: Apache-2.0
//! The table of calls: what each context states of each of its calls, and the call that a request's method and address name (API §3, step 2).

use access::Permission;
use output::Context;

/// The method of a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
}

/// How a call is asked, and the permission that it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// `POST /v1/spaces/{space}/{context}/{call}`: a call in a space, which always needs a permission there.
    InSpace {
        /// The context that the call is of.
        context: Context,
        /// The call's name.
        call: &'static str,
        /// The permission that it needs.
        permission: Permission,
    },
    /// A route outside every space, by its method and its path, as `POST /v1/access/whoami` is.
    Outside {
        /// Its method.
        method: Method,
        /// Its path.
        path: &'static str,
        /// The permission that it needs, which only a credential for every space can hold, or none.
        permission: Option<Permission>,
    },
}

/// One call, as its context states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// How it is asked, and the permission that it needs.
    pub route: Route,
    /// The most bytes that its body takes.
    pub body: usize,
}

impl Row {
    /// The most bytes of a body, which is twice what a value may be, for every call but those that say more (API §1).
    pub const BODY: usize = 2_097_152;
}

/// Every call that a server serves, each with what the program answers it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table<T>(Vec<(Row, T)>);

impl<T> FromIterator<(Row, T)> for Table<T> {
    fn from_iter<I: IntoIterator<Item = (Row, T)>>(rows: I) -> Self {
        Self(rows.into_iter().collect())
    }
}

/// A call of the table, `'t`, that a request's method and address, `'p`, name.
pub(crate) struct Named<'t, 'p, T> {
    /// The call's row.
    pub(crate) row: &'t Row,
    /// What the program answers it by.
    pub(crate) call: &'t T,
    /// Where it asks, and what it needs there.
    pub(crate) asked: Asked<'p>,
}

/// Where a named call asks, and the permission that it needs there.
pub(crate) enum Asked<'a> {
    /// In the space whose segment of the address is this text, which is not yet known to be a space's name.
    InSpace(&'a str, Permission),
    /// Outside every space.
    Outside(Option<Permission>),
}

impl<T> Table<T> {
    /// Returns the call that `method` and `path` name, or none where they name no route.
    pub(crate) fn named<'p>(
        &self,
        method: &hyper::Method,
        path: &'p str,
    ) -> Option<Named<'_, 'p, T>> {
        let in_space = path.strip_prefix("/v1/spaces/").and_then(|rest| {
            let mut segments = rest.split('/');
            let (Some(space), Some(context), Some(call), None) = (
                segments.next(),
                segments.next(),
                segments.next(),
                segments.next(),
            ) else {
                return None;
            };
            Some((space, context, call))
        });
        self.0.iter().find_map(|(row, call)| {
            let asked = match row.route {
                Route::InSpace {
                    context,
                    call: name,
                    permission,
                } => {
                    let (space, asked_context, asked_call) = in_space?;
                    let named = *method == hyper::Method::POST
                        && asked_context == segment(context)
                        && asked_call == name;
                    named.then_some(Asked::InSpace(space, permission))?
                }
                Route::Outside {
                    method: routed,
                    path: routed_path,
                    permission,
                } => (is(routed, method) && routed_path == path)
                    .then_some(Asked::Outside(permission))?,
            };
            Some(Named { row, call, asked })
        })
    }
}

/// Returns whether a route's method is the request's.
fn is(routed: Method, method: &hyper::Method) -> bool {
    match routed {
        Method::Get => *method == hyper::Method::GET,
        Method::Post => *method == hyper::Method::POST,
    }
}

/// Returns the segment of an address that names a context.
const fn segment(context: Context) -> &'static str {
    match context {
        Context::Intake => "intake",
        Context::Rehearsals => "rehearsals",
        Context::Runs => "runs",
        Context::Releases => "releases",
        Context::Graphs => "graphs",
        Context::Access => "access",
    }
}
