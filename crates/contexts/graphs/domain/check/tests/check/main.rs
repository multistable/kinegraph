// SPDX-License-Identifier: Apache-2.0
//! The checks of a file's text: strict JSON and no more, the characters that it may write, the first fault of a text that is not JSON, how deep it may nest, keys named twice, numbers as doubles, where each finding is and in what order, a text written by `serde_json` parsed back, and a text found to be JSON where `serde_json` finds it so. Then the checks of a document, and of a lock file, the rule of each finding, and the digests of a value, a document and a manifest.

#[cfg(test)]
extern crate kinegraph_check as check;

#[cfg(test)]
mod characters;
#[cfg(test)]
mod digests;
#[cfg(test)]
mod document;
#[cfg(test)]
mod first;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod locations;
#[cfg(test)]
mod lock;
#[cfg(test)]
mod mounted;
#[cfg(test)]
mod nesting;
#[cfg(test)]
mod numbers;
#[cfg(test)]
mod order;
#[cfg(test)]
mod parsing;
#[cfg(test)]
mod readers;
#[cfg(test)]
mod reads;
#[cfg(test)]
mod receives;
#[cfg(test)]
mod round_trip;
#[cfg(test)]
mod rules;
#[cfg(test)]
mod strict;
#[cfg(test)]
mod templates;
