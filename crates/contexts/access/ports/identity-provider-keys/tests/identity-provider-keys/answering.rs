// SPDX-License-Identifier: Apache-2.0
//! An adapter of the port that answers by a function that it was given. It stands once, here, and the tests of the port's callers include it by its path.

use std::future::{Future, ready};

use kinegraph_identity_provider_keys::IdentityProviderKeys;
use kinegraph_principals::{Proof, Signed};

/// An adapter that answers by what it holds: a function, or one that keeps something of its own, such as a clock or how often it was asked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Answering<A = fn(&Signed) -> Proof>(pub(crate) A);

impl<A: Fn(&Signed) -> Proof> IdentityProviderKeys for Answering<A> {
    fn proof(&self, signed: &Signed) -> impl Future<Output = Proof> + Send {
        let Self(answer) = self;
        ready(answer(signed))
    }
}
