// SPDX-License-Identifier: Apache-2.0
//! What more than one file of the tests reads: the test server that a worker's calls are made to, and the replies that it writes, what is given beside it, and what a written text is held to. The library's own tests of its worker read all but `held.rs`.

pub(crate) mod desk;
pub(crate) mod given;
pub(crate) mod held;
#[expect(
    dead_code,
    reason = "a reply held for what the worker asks orders the library's own tests of its worker, which these do not hold"
)]
pub(crate) mod replies;
