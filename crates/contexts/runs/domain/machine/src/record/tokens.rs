// SPDX-License-Identifier: Apache-2.0
//! Each token as a record holds it (record §2.4).

use std::num::NonZeroU64;

use runs::Instant;
use runs::record::Token;
use runs::state::{self, TokenId};

use crate::keys::arrival_token_id;
use crate::token_id;

/// Returns every token of the run, in the order in which the machine took them, as the write numbered `next` holds them, after a step made at `now` whose state's log is `log`, of the run whose tokens were `before`.
///
/// The log only grows (law 3), so the record's tokens are the start of it: each of them stays as it was written, and each token past them was taken in this step, at `now`, and is added at `next`.
pub(super) fn written(
    before: &[Token],
    log: &[state::Token],
    now: Instant,
    next: NonZeroU64,
) -> Vec<Token> {
    let taken = log.iter().skip(before.len()).map(|token| Token {
        id: match &token.id {
            TokenId::Firing => token_id(&token.node, &token.tag, &token.port),
            TokenId::Arrival(id) => arrival_token_id(id),
        },
        node: token.node.clone(),
        tag: token.tag.clone(),
        port: token.port.clone(),
        payload: token.payload.clone(),
        at: now,
        changed: next,
    });
    before.iter().cloned().chain(taken).collect()
}
