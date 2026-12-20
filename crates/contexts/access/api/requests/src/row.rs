// SPDX-License-Identifier: Apache-2.0
//! The table of calls: what each context states of each of its calls, and the call that a request's method and address name (API §3, step 2).
//!
//! A call in a space and one outside every space are rows of two kinds, so that what answers a call in a space is always handed its space, and what answers one outside is handed none.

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

/// A call in a space: `POST /v1/spaces/{space}/{context}/{call}`, which always needs a permission there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InSpace {
    /// The context that the call is of.
    pub context: Context,
    /// The call's name.
    pub call: &'static str,
    /// The permission that it needs.
    pub permission: Permission,
}

/// A route outside every space, by its method and its path, as `POST /v1/access/whoami` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outside {
    /// Its method.
    pub method: Method,
    /// Its path.
    pub path: &'static str,
    /// The permission that it needs, which only a credential for every space can hold, or none.
    pub permission: Option<Permission>,
}

/// One call, as its context states it: how it is asked, [`InSpace`] or [`Outside`], and the most bytes that its body takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row<R> {
    /// How it is asked, and the permission that it needs.
    pub route: R,
    /// The most bytes that its body takes: [`BODY`], but for a call that says more.
    pub body: usize,
}

/// The most bytes of a body, which is twice what a value may be, for every call but those that say more (API §1). It is also what the listener reads off a refused request.
pub const BODY: usize = 2_097_152;

/// Every call that a server serves: those in a space, each with what the program answers it by, `S`, and those outside every space, each with what it answers it by, `O`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table<S, O> {
    /// The calls in a space.
    in_space: Vec<(Row<InSpace>, S)>,
    /// The calls outside every space.
    outside: Vec<(Row<Outside>, O)>,
}

/// A call of the table, `'t`, that a request's method and address, `'p`, name.
pub(crate) enum Named<'t, 'p, S, O> {
    /// A call in the space whose segment of the address is the text, which is not yet known to be a space's name.
    InSpace(&'t Row<InSpace>, &'t S, &'p str),
    /// A call outside every space.
    Outside(&'t Row<Outside>, &'t O),
}

impl<S, O> Table<S, O> {
    /// Returns the table of the calls `in_space` and `outside`, each with what the program answers it by.
    #[must_use]
    pub fn new(
        in_space: impl IntoIterator<Item = (Row<InSpace>, S)>,
        outside: impl IntoIterator<Item = (Row<Outside>, O)>,
    ) -> Self {
        Self {
            in_space: in_space.into_iter().collect(),
            outside: outside.into_iter().collect(),
        }
    }

    /// Returns each call in a space, in the order given.
    pub fn in_space(&self) -> impl Iterator<Item = &Row<InSpace>> {
        self.in_space.iter().map(|(row, _)| row)
    }

    /// Returns each call outside every space, in the order given.
    pub fn outside(&self) -> impl Iterator<Item = &Row<Outside>> {
        self.outside.iter().map(|(row, _)| row)
    }

    /// Returns the call that `method` and `path` name, or none where they name no route.
    pub(crate) fn named<'p>(
        &self,
        method: &hyper::Method,
        path: &'p str,
    ) -> Option<Named<'_, 'p, S, O>> {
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
        let in_space = in_space.and_then(|(space, context, call)| {
            let (row, answered) = self.in_space.iter().find(|(row, _)| {
                *method == hyper::Method::POST
                    && context == segment(row.route.context)
                    && call == row.route.call
            })?;
            Some(Named::InSpace(row, answered, space))
        });
        in_space.or_else(|| {
            let (row, answered) = self
                .outside
                .iter()
                .find(|(row, _)| is(row.route.method, method) && row.route.path == path)?;
            Some(Named::Outside(row, answered))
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
