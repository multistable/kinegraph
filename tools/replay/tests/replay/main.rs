// SPDX-License-Identifier: Apache-2.0
//! The referee's tests. Each runs the built program, or the library with slots that stand in for an engine, over a folder of the test's own, and reads what it prints and how it exits.

#[cfg(test)]
mod cases;
#[cfg(test)]
mod closing;
#[cfg(test)]
mod comparing;
#[cfg(test)]
mod differing;
#[cfg(test)]
mod expressions;
#[cfg(test)]
mod folder;
#[cfg(test)]
mod holding;
#[cfg(test)]
mod ids;
#[cfg(test)]
mod listing;
#[cfg(test)]
mod orders;
#[cfg(test)]
mod passing;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod words;
