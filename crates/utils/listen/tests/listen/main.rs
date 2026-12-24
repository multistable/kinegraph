// SPDX-License-Identifier: Apache-2.0
//! The listener's tests, each against one on the loopback address whose calls a script answers: the bounds on a head, on a body and on connections, and a stop at once and after a drain; and the places of the requests that a server holds open.

#[cfg(test)]
mod bodies;
#[cfg(test)]
mod bounds;
#[cfg(test)]
mod holds;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod stops;
