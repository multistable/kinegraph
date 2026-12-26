// SPDX-License-Identifier: Apache-2.0
//! The bound of a call's body (API §1): the most bytes that a server reads of one, for every call but those that say more, and so the most that a client sends.

/// The most bytes of a call's body, for every call but those that say more (API §1): 2,097,152.
pub const LONGEST_BODY: usize = 2_097_152;
