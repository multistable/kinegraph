// SPDX-License-Identifier: Apache-2.0
//! How a request is judged and answered: the order of `docs/spec/api.md` §3, over the calls that the program serves.
//!
//! Each context states its own calls, a [`Call`] each, in a space or outside every space, and the program puts them together in one [`Calls`], which it hands a [`Judge`]. The judge judges every request in one order, and refuses it at the first step that it fails: its credential, with the origin rule, and, where an identity provider signed it, by what that one's keys say through access's port; its route; its space; its permission; its body, read with its call's own bound. A request refused before its body is read has the body read off and thrown away within the listener's bounds, so that its caller reads the refusal. What passes is [`Admitted`], with its space where its call is in one, and the call's own code judges the rest: of a body that a published schema states under `$defs`, what its call takes is read here too, by [`validated`] against the validator of its call's definition, [`definition`], by [`value_past_its_bound`] where a member carries a value, and then by its type, [`read_as`]; `whoami`'s, which holds no member, is read by its own answer. Every refusal is answered with a [`problem`].
//!
//! access's own call is `whoami` ([`WHOAMI`], [`answer_whoami`]).

mod body;
mod calls;
mod judge;
mod reply;
mod taken;
mod whoami;

pub use calls::{BODY, Call, Calls, InSpace, Method, Outside};
pub use judge::{Admitted, Judge, Judged, NoKeys};
pub use reply::{RETRY_AFTER_SECONDS, json, problem, unavailable_retry_after};
pub use taken::{definition, read_as, validated, value_past_its_bound};
pub use whoami::{WHOAMI, answer_whoami};
