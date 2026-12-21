// SPDX-License-Identifier: Apache-2.0
//! The checks of a file's text: strict JSON and no more, how deep it may nest, keys named twice, numbers as doubles, where each finding is, and a text written by `serde_json` parsed back.

#[cfg(test)]
mod keys;
#[cfg(test)]
mod locations;
#[cfg(test)]
mod nesting;
#[cfg(test)]
mod numbers;
#[cfg(test)]
mod parsing;
#[cfg(test)]
mod round_trip;
#[cfg(test)]
mod strict;
