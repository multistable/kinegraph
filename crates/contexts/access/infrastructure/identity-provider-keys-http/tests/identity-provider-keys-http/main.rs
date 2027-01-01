// SPDX-License-Identifier: Apache-2.0
//! The adapter against the port's suite, over keys that a server of the test's own gives; when it reads them and how long it keeps them; which keys count; and what it says in the log.

extern crate exchange as kinegraph_exchange;
extern crate principals as kinegraph_principals;

#[cfg(test)]
mod arranged;
#[cfg(test)]
mod counting;
#[cfg(test)]
#[path = "../../../../../../utils/exchange/tests/exchange/giving.rs"]
mod giving;
#[cfg(test)]
mod kept;
#[cfg(test)]
mod said;
#[cfg(test)]
mod signing;
#[cfg(test)]
mod suite;
